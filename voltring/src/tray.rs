//! 系统托盘：每台设备一个电量圆环。定时刷新和插拔通知也走这个窗口。

use std::collections::HashMap;

use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::{
            LibraryLoader::{GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
            Threading::Sleep,
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{PCSTR, Result, w},
};

use crate::{
    flyout::{Event, push_event},
    theme::{level_color, rgb},
    view::TrayItem,
};

const WM_TRAYICON: u32 = WM_APP + 1;
/// 后台线程叫醒主线程
const WM_BACKEND: u32 = WM_APP + 2;
/// 第二个实例请第一个打开浮层
const WM_SHOW: u32 = WM_APP + 3;
const TIMER_REFRESH: usize = 1;
const TIMER_HOTPLUG: usize = 2;
const TIMER_HOLD: usize = 3;
const TIMER_RETRY: usize = 100;
const DBT_DEVNODES_CHANGED: usize = 7;
const TITLE: &str = "Voltring";

thread_local! {
    static TASKBAR_CREATED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_TRAYICON => match l.0 as u32 & 0xFFFF {
            WM_RBUTTONUP => push_event(Event::TrayRight(w.0 as u32)),
            WM_LBUTTONUP => push_event(Event::TrayLeft),
            _ => {}
        },
        WM_TIMER if w.0 == TIMER_REFRESH => push_event(Event::Timer),
        WM_TIMER => {
            unsafe {
                let _ = KillTimer(hwnd, w.0);
            }
            push_event(match w.0 {
                TIMER_HOTPLUG => Event::Hotplug,
                TIMER_HOLD => Event::HoldOver,
                _ => Event::TrayRetry,
            });
        }
        WM_DEVICECHANGE => {
            if w.0 == DBT_DEVNODES_CHANGED {
                // 插拔一次会连发多条，合并到最后一条之后再处理
                unsafe { SetTimer(hwnd, TIMER_HOTPLUG, 500, None) };
            }
            return LRESULT(1);
        }
        WM_BACKEND => push_event(Event::Backend),
        WM_SHOW => push_event(Event::Show),
        WM_CLOSE => push_event(Event::Quit),
        WM_SETTINGCHANGE => {
            let name = l.0 as *const u16;
            if !name.is_null() && unsafe { windows::core::PCWSTR(name).to_string() }.is_ok_and(|s| s == "ImmersiveColorSet") {
                push_event(Event::ThemeChanged);
            }
        }
        _ if msg == TASKBAR_CREATED.get() && msg != 0 => push_event(Event::TaskbarCreated),
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    LRESULT(0)
}

/// 让已经在运行的那个实例打开浮层。它可能刚启动、托盘窗口还没建好，稍等一下。
pub fn wake_other() {
    for _ in 0..20 {
        unsafe {
            if let Ok(hwnd) = FindWindowW(w!("VoltringTray"), None) {
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                // 用户刚点了我们，把抢焦点的资格让给它
                let _ = AllowSetForegroundWindow(pid);
                let _ = PostMessageW(hwnd, WM_SHOW, WPARAM(0), LPARAM(0));
                return;
            }
            Sleep(100);
        }
    }
}

/// 任务栏的深浅色和应用的分开设置；用 uxtheme 的 138 号导出查询，取不到按深色算。
fn taskbar_light() -> bool {
    unsafe {
        let Ok(lib) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return false };
        match GetProcAddress(lib, PCSTR(138 as *const u8)) {
            Some(f) => {
                let dark: unsafe extern "system" fn() -> u8 = std::mem::transmute(f);
                dark() == 0
            }
            None => false,
        }
    }
}

/// 按几何距离直接算出抗锯齿圆环（预乘 BGRA）。没有电量时只画灰色底环。
fn ring_pixels(level: Option<u8>, light: bool, size: usize) -> Vec<u32> {
    use std::f32::consts::{PI, TAU};
    let c = size as f32 / 2.0;
    let thick = size as f32 * 0.15;
    let radius = c - thick / 2.0 - size as f32 * 0.03;
    let fg = level.map_or(rgb(138, 138, 138), |l| level_color(l, light));
    let fg = [f32::from(fg.r), f32::from(fg.g), f32::from(fg.b)];
    let (track, track_a) = if light { (0.0, 0.28) } else { (255.0, 0.30) };
    let sweep = level.map_or(0.0, |l| f32::from(l.clamp(2, 100)) / 100.0);
    let mut out = vec![0; size * size];
    for y in 0..size {
        let dy = y as f32 + 0.5 - c;
        for x in 0..size {
            let dx = x as f32 + 0.5 - c;
            let cover = (thick / 2.0 + 0.5 - (dx.hypot(dy) - radius).abs()).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let on = if sweep >= 1.0 {
                1.0
            } else if sweep <= 0.0 {
                0.0
            } else {
                // 从 12 点顺时针的角度比例；弧两端按像素弧长做过渡
                let a = (dx.atan2(-dy) / (2.0 * PI)).rem_euclid(1.0);
                let edge = if a <= sweep { a.min(sweep - a) } else { (sweep - a).max(a - 1.0) };
                (edge * TAU * radius + 0.5).clamp(0.0, 1.0)
            };
            let alpha = track_a * (1.0 - on) + on;
            let ch = |i: usize| ((track * track_a * (1.0 - on) + fg[i] * on) * cover) as u32;
            out[y * size + x] = (((255.0 * alpha * cover) as u32) << 24) | (ch(0) << 16) | (ch(1) << 8) | ch(2);
        }
    }
    out
}

fn make_icon(level: Option<u8>, light: bool, size: usize) -> Result<HICON> {
    let pixels = ring_pixels(level, light, size);
    let mut canvas = crate::gfx::Canvas::new(size, size)?;
    canvas.pixels().copy_from_slice(&pixels);
    // DIB 还选在 canvas 的 DC 里，图标要另拷一份位图
    unsafe {
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, None);
        let color = canvas.bitmap_copy()?;
        let icon = CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmMask: mask, hbmColor: color, ..Default::default() });
        let _ = DeleteObject(mask);
        let _ = DeleteObject(color);
        icon
    }
}

pub struct Tray {
    hwnd: HWND,
    items: Vec<TrayItem>,
    /// 第 i 个图标（uID = i+1）是否已经在托盘里
    added: Vec<bool>,
    icons: HashMap<(Option<u8>, bool, usize), HICON>,
}

impl Tray {
    pub fn new(items: Vec<TrayItem>) -> Result<Self> {
        let hwnd = unsafe {
            TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("VoltringTray");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, ..Default::default() });
            CreateWindowExW(Default::default(), class, w!("Voltring"), Default::default(), 0, 0, 0, 0, None, None, instance, None)?
        };
        let mut tray = Tray { hwnd, items, added: Vec::new(), icons: HashMap::new() };
        tray.sync();
        Ok(tray)
    }

    /// 换一组图标。
    pub fn set(&mut self, items: Vec<TrayItem>) {
        if self.items != items {
            self.items = items;
            self.sync();
        }
    }

    /// 后台线程用它叫醒主线程。
    pub fn waker(&self) -> impl Fn() + Send + 'static {
        let hwnd = self.hwnd.0 as isize;
        move || unsafe {
            let _ = PostMessageW(HWND(hwnd as *mut _), WM_BACKEND, WPARAM(0), LPARAM(0));
        }
    }

    /// ms 毫秒后发一次 Event::HoldOver。
    pub fn start_hold(&self, ms: u32) {
        unsafe { SetTimer(self.hwnd, TIMER_HOLD, ms, None) };
    }

    /// 每隔 seconds 秒发一次 Event::Timer。
    pub fn start_timer(&self, seconds: u32) {
        unsafe { SetTimer(self.hwnd, TIMER_REFRESH, seconds * 1000, None) };
    }

    fn data(&self, i: usize) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: i as u32 + 1,
            ..Default::default()
        }
    }

    fn icon(&mut self, level: Option<u8>, light: bool, size: usize) -> Option<HICON> {
        if let Some(&h) = self.icons.get(&(level, light, size)) {
            return Some(h);
        }
        let h = make_icon(level, light, size).ok()?;
        self.icons.insert((level, light, size), h);
        Some(h)
    }

    /// 按当前内容增减、更新图标。
    pub fn sync(&mut self) {
        let light = taskbar_light();
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as usize;
        let items = std::mem::take(&mut self.items);
        for i in items.len()..self.added.len() {
            self.delete(i);
        }
        self.added.resize(items.len(), false);
        for (i, item) in items.iter().enumerate() {
            let Some(icon) = self.icon(item.level, light, size) else { continue };
            let mut nid = self.data(i);
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAYICON;
            nid.hIcon = icon;
            copy_text(&mut nid.szTip, &item.tip);
            let op = if self.added[i] { NIM_MODIFY } else { NIM_ADD };
            let ok = unsafe { Shell_NotifyIconW(op, &nid) }.as_bool();
            if !self.added[i] {
                self.added[i] = ok;
                if !ok {
                    // 刚开机任务栏还没就绪：稍后再试
                    unsafe { SetTimer(self.hwnd, TIMER_RETRY + i, 1000, None) };
                }
            }
        }
        self.items = items;
    }

    /// 在第一个图标上弹系统通知，返回是否发出去了。
    pub fn notify(&mut self, text: &str) -> bool {
        if self.added.first() != Some(&true) {
            return false;
        }
        let size = 64;
        let Some(icon) = self.icon(Some(100), taskbar_light(), size) else { return false };
        let mut nid = self.data(0);
        nid.uFlags = NIF_INFO;
        copy_text(&mut nid.szInfo, text);
        copy_text(&mut nid.szInfoTitle, TITLE);
        nid.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        nid.hBalloonIcon = icon;
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) }.as_bool()
    }

    /// Explorer 重启后图标都没了，重新添加。
    pub fn restore(&mut self) {
        self.added.clear();
        self.sync();
    }

    pub fn theme_changed(&mut self) {
        self.sync();
    }

    pub fn icon_rect(&self, uid: u32) -> Option<RECT> {
        let id = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.hwnd,
            uID: uid,
            ..Default::default()
        };
        unsafe { Shell_NotifyIconGetRect(&id) }.ok()
    }

    fn delete(&mut self, i: usize) {
        if self.added.get(i) == Some(&true) {
            let nid = self.data(i);
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
        }
    }
}

/// 写进定长的 UTF-16 字段，留一个结尾 0。
fn copy_text(field: &mut [u16], text: &str) {
    let room = field.len().saturating_sub(1);
    field.fill(0);
    for (dst, src) in field[..room].iter_mut().zip(text.encode_utf16()) {
        *dst = src;
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        for i in 0..self.added.len() {
            self.delete(i);
        }
        for (_, h) in self.icons.drain() {
            unsafe {
                let _ = DestroyIcon(h);
            }
        }
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
