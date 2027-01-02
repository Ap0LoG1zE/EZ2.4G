//! 浮层：动画状态（Scene，不碰系统，可测试、可用虚拟时钟）、绘制、以及分层窗口和输入。

use std::{cell::RefCell, time::Instant};

use windows::{
    Win32::{
        Foundation::{BOOL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{Dwm::*, Gdi::*},
        System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            Controls::WM_MOUSELEAVE,
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::{Result, w},
};

use crate::{
    acrylic::{self, Acrylic},
    anim::*,
    app::Op,
    dialogs::KIND_CHOICES,
    editor::Editor,
    gfx::{Canvas, Gfx, Rect, over, rect},
    pages::{self, Content, Control, Kind, Metrics, Page, Pointer},
    rows::Mode,
    settings,
    shadow::{self, CORNER},
    theme::{Color, Theme, rgb, transparency_on},
    tips::Tips,
    view::{INTERVALS, Model},
};

const EDGE: f64 = 12.0;
const BAR: f64 = 64.0;
const MARGIN: f32 = 28.0;
/// 点托盘图标时浮层先因失焦关掉，随后到达的右键不能又把它弹出来
const REOPEN_GUARD: f64 = 350.0;
const GRACE: f64 = 600.0;
/// 换到格子页时旧内容先走完，新内容再进来
const TURN_OUT_MS: f64 = 180.0;
const TURN_IN_MS: f64 = 260.0;

/// 图标所在屏幕的信息，物理像素。
#[derive(Clone, Copy, Debug)]
pub struct Env {
    pub scale: f64,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    /// 图标中心横坐标
    pub cx: i32,
    /// 任务栏在屏幕上方
    pub on_top: bool,
}

impl Env {
    /// 宽 w 的浮层左边界：以图标为中心，不超出屏幕边距。
    pub fn span(&self, w: f64) -> f64 {
        let m = EDGE * self.scale;
        (f64::from(self.right) - m - w).min(f64::from(self.cx) - w / 2.0).max(f64::from(self.left) + m)
    }

    fn rest(&self) -> f64 {
        let m = EDGE * self.scale;
        if self.on_top { f64::from(self.top) + m } else { f64::from(self.bottom) - m }
    }

    /// 整个藏到任务栏后面时，贴边一侧的坐标。
    fn hidden(&self, h: f64) -> f64 {
        if self.on_top { f64::from(self.top) - h } else { f64::from(self.bottom) + h }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Hidden,
    Open,
    Closing,
}

pub struct Scene {
    pub env: Env,
    pub state: State,
    pub page: Page,
    pub content: Content,
    /// 正在淡出的旧页面
    old: Vec<(Page, Track)>,
    fade_in: Track,
    x: Track,
    w: Track,
    h: Track,
    /// 贴任务栏那一侧的坐标
    b: Track,
    closed_at: f64,
    closed_by_focus: bool,
}

impl Scene {
    pub fn new(model: Model) -> Self {
        let zero = Track::fixed(0.0);
        Scene {
            env: Env { scale: 1.0, left: 0, top: 0, right: 0, bottom: 0, cx: 0, on_top: false },
            state: State::Hidden,
            page: Page { kind: Kind::Main, t0: 0.0, ask: None },
            content: Content::new(model),
            old: Vec::new(),
            fade_in: Track::fixed(1.0),
            x: zero,
            w: zero,
            h: zero,
            b: zero,
            closed_at: -1e9,
            closed_by_focus: false,
        }
    }

    fn full_size(&self) -> (f64, f64) {
        let (w, mut h) = pages::size(self.page.kind, self.content.len());
        if self.page.kind == Kind::Settings && self.content.menu_open {
            h = h.max(settings::menu_height(Metrics::default()));
        }
        (f64::from(w) * self.env.scale, f64::from(h) * self.env.scale)
    }

    /// 第一段：正方形从任务栏后面升起；第二段：以图标为中心展开成长方形。
    pub fn open(&mut self, env: Env, t: f64) {
        self.open_at(env, Kind::Main, t);
    }

    /// 直接打开在某一页上（询问添加设备时）。
    pub fn open_at(&mut self, env: Env, kind: Kind, t: f64) {
        self.env = env;
        self.content.reset();
        self.page = self.new_page(kind, t);
        self.old.clear();
        self.fade_in = if kind == Kind::Main { Track::fixed(1.0) } else { Track::new(0.0, 1.0, t + MORPH_AT, 200.0, DECELERATE) };
        let sq = BAR * env.scale;
        let (w, h) = self.full_size();
        self.b = Track::new(env.hidden(sq), env.rest(), t, POP_MS, DECELERATE);
        self.x = Track::new(env.span(sq), env.span(w), t + MORPH_AT, MORPH_MS, STANDARD);
        self.w = Track::new(sq, w, t + MORPH_AT, MORPH_MS, STANDARD);
        self.h = Track::new(sq, h, t + MORPH_AT, MORPH_MS, STANDARD);
        self.state = State::Open;
    }

    /// 是否应当忽略这次打开请求。
    pub fn guarded(&self, t: f64) -> bool {
        self.closed_by_focus && t - self.closed_at < REOPEN_GUARD
    }

    /// 收起途中又要打开：从当前位置折返。
    pub fn reopen(&mut self, t: f64) {
        self.state = State::Open;
        self.b = Track::new(self.b.at(t), self.env.rest(), t, POP_MS, DECELERATE);
        self.morph(t);
    }

    /// 换页：同一个窗口连续形变，旧内容淡出、新内容淡入。
    pub fn go(&mut self, kind: Kind, t: f64) {
        if self.state != State::Open {
            return;
        }
        let opacity = self.fade_in.at(t);
        let tiles = |k| k == Kind::Icons;
        let in_turn = (tiles(kind) || tiles(self.page.kind)) && kind != Kind::Add;
        self.content.set_menu(false, t);
        let out = if in_turn { TURN_OUT_MS } else { FADE_MS };
        self.old.push((self.page.clone(), Track::new(opacity, 0.0, t, out, DECELERATE)));
        let t0 = if kind == Kind::Main { t - CELL_AT + 40.0 } else { t };
        if kind == Kind::Settings {
            self.content.rows.clear();
        }
        self.page = self.new_page(kind, t0);
        self.fade_in = if in_turn {
            Track::new(0.0, 1.0, t + out, TURN_IN_MS, DECELERATE)
        } else {
            Track::new(0.0, 1.0, t + 70.0, 180.0, DECELERATE)
        };
        self.morph(t);
    }

    fn new_page(&self, kind: Kind, t0: f64) -> Page {
        let ask = (kind == Kind::Add).then(|| self.content.model.ask.clone()).flatten();
        Page { kind, t0, ask }
    }

    /// 换上新数据；开着时尺寸跟着设备数连续变化。
    pub fn set_model(&mut self, model: Model, t: f64) {
        self.content.set(model, t);
        if self.state == State::Open && self.full_size() != (self.w.b, self.h.b) {
            self.morph(t);
        }
    }

    pub fn set_menu(&mut self, open: bool, t: f64) {
        self.content.set_menu(open, t);
        self.morph(t);
    }

    fn morph(&mut self, t: f64) {
        let (w, h) = self.full_size();
        self.x.retarget(self.env.span(w), t, MORPH_MS, STANDARD);
        self.w.retarget(w, t, MORPH_MS, STANDARD);
        self.h.retarget(h, t, MORPH_MS, STANDARD);
    }

    pub fn dismiss(&mut self, t: f64, by_focus: bool) {
        if self.state != State::Open {
            return;
        }
        self.state = State::Closing;
        self.closed_at = t;
        self.closed_by_focus = by_focus;
        self.b = Track::new(self.b.at(t), self.env.hidden(self.h.at(t)), t, HIDE_MS, ACCELERATE);
    }

    /// 面板的位置和大小：(left, top, width, height)。
    pub fn panel(&self, t: f64) -> (i32, i32, i32, i32) {
        let (x, w, h, b) = (self.x.at(t), self.w.at(t), self.h.at(t), self.b.at(t));
        let (left, right) = (x.round() as i32, (x + w).round() as i32);
        let h = h.round() as i32;
        let top = if self.env.on_top { b.round() as i32 } else { b.round() as i32 - h };
        (left, top, right - left, h)
    }

    fn moving(&self, t: f64) -> bool {
        ![self.x, self.w, self.h, self.b].iter().all(|tr| tr.done(t))
    }

    /// 推进状态，返回是否还需要下一帧。
    pub fn advance(&mut self, t: f64) -> bool {
        self.old.retain(|(_, f)| !f.done(t));
        self.content.rows.prune(t);
        if self.state == State::Closing && !self.moving(t) {
            self.state = State::Hidden;
            self.old.clear();
        }
        match self.state {
            State::Hidden => false,
            _ => self.moving(t) || !self.old.is_empty() || !self.fade_in.done(t) || !self.page.settled(t, &self.content),
        }
    }
}

/// 一帧要用到的外观。
pub struct Look<'a> {
    pub theme: &'a Theme,
    /// 面板内容层的底色
    pub fill: Color,
    pub pointer: Pointer,
    pub metrics: Metrics,
}

/// 把阴影、底板和页面画进 canvas，返回 (窗口左上角, 窗口大小)。
pub fn paint(gfx: &mut Gfx, canvas: &mut Option<Canvas>, shade: &mut shadow::Cache, scene: &Scene, t: f64, look: &Look) -> Result<((i32, i32), (i32, i32))> {
    let (left, top, w, h) = scene.panel(t);
    let s = scene.env.scale as f32;
    let m = (MARGIN * s).round() as i32;
    let size = (w + 2 * m, h + 2 * m);
    let (need_w, need_h) = (size.0 as usize, size.1 as usize);
    if canvas.as_ref().is_none_or(|c| c.width < need_w || c.height < need_h) {
        // 按最大的页面一次分配，形变途中不反复重建
        let n = scene.content.len();
        let (pw, ph) = pages::size(Kind::Settings, n);
        let pw = pw.max(pages::size(Kind::Main, n).0);
        let ph = ph.max(settings::menu_height(look.metrics));
        let full = |v: f32| (v * s).ceil() as usize + 2 * m as usize + 2;
        let old = canvas.take().map_or((0, 0), |c| (c.width, c.height));
        shade.clear();
        *canvas = Some(Canvas::new(need_w.max(full(pw)).max(old.0), need_h.max(full(ph)).max(old.1))?);
    }
    let Some(canvas) = canvas.as_mut() else { return Err(windows::core::Error::empty()) };
    let stride = canvas.width;
    let panel = shadow::Panel { x: m as usize, y: m as usize, w: w as usize, h: h as usize };
    shade.draw(canvas.pixels(), stride, panel, m as usize, s, look.theme.edge);

    gfx.begin(canvas.width, canvas.height, (w as usize, h as usize), s, look.fill)?;
    gfx.offset(0.0, 0.0);
    let area = rect(0.0, 0.0, w as f32 / s, h as f32 / s);
    gfx.push_clip(area);
    let gfx: &Gfx = gfx;
    let draw = |page: &Page, opacity: f64, pointer: Pointer| {
        if opacity <= 0.0 {
            return;
        }
        if opacity < 1.0 {
            gfx.push_opacity(area, opacity as f32);
        }
        page.draw(gfx, look.theme, t, pointer, look.metrics, &scene.content);
        if opacity < 1.0 {
            gfx.pop_opacity();
        }
    };
    for (page, fade) in &scene.old {
        draw(page, fade.at(t), Pointer::default());
    }
    draw(&scene.page, scene.fade_in.at(t), look.pointer);
    gfx.pop_clip();
    gfx.end()?;
    gfx.blend_into(canvas.pixels(), stride, (m as usize, m as usize, w as usize, h as usize), CORNER * s)?;
    Ok(((left - m, top - m), size))
}

/// 窗口过程只记录事件，状态统一在主循环里改，避免重入。
#[derive(Clone, Copy, Debug)]
pub enum Event {
    TrayRight(u32),
    TrayLeft,
    /// 又启动了一个实例，让我们打开浮层
    Show,
    /// 开机后的安静期过了
    HoldOver,
    /// 在输入框里按了回车
    Submit,
    /// 定时刷新到点
    Timer,
    /// 插拔过设备
    Hotplug,
    /// 后台线程有新结果
    Backend,
    Quit,
    /// 滚轮，true 表示向下
    Wheel(bool),
    ThemeChanged,
    TaskbarCreated,
    TrayRetry,
    MouseMove(i32, i32),
    MouseLeave,
    MouseDown(i32, i32),
    MouseUp(i32, i32),
    Escape,
    Close,
    Foreground(isize),
    Deactivated,
}

thread_local! {
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

pub fn push_event(e: Event) {
    EVENTS.with_borrow_mut(|v| v.push(e));
    // 发送型消息不会让主循环醒来，补一条空消息
    unsafe {
        let _ = PostThreadMessageW(GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0));
    }
}

pub fn take_events() -> Vec<Event> {
    EVENTS.with_borrow_mut(std::mem::take)
}

extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let x = i32::from(l.0 as u16 as i16);
    let y = i32::from((l.0 >> 16) as u16 as i16);
    match msg {
        WM_MOUSEMOVE => push_event(Event::MouseMove(x, y)),
        WM_MOUSELEAVE => push_event(Event::MouseLeave),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            unsafe { SetCapture(hwnd) };
            push_event(Event::MouseDown(x, y));
        }
        WM_LBUTTONUP => {
            unsafe {
                let _ = ReleaseCapture();
            }
            push_event(Event::MouseUp(x, y));
        }
        WM_MOUSEWHEEL => push_event(Event::Wheel(((w.0 >> 16) as u16 as i16) < 0)),
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => push_event(Event::Escape),
        WM_ACTIVATE if w.0 & 0xFFFF == WA_INACTIVE as usize => push_event(Event::Deactivated),
        WM_CLOSE => push_event(Event::Close),
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    LRESULT(0)
}

unsafe extern "system" fn foreground_hook(_: HWINEVENTHOOK, _: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    push_event(Event::Foreground(hwnd.0 as isize));
}

/// 找到图标所在屏幕的工作区和缩放；没有图标位置时用鼠标位置。
pub fn locate(icon: Option<RECT>) -> Env {
    unsafe {
        let mut pt = POINT::default();
        match icon {
            Some(r) => pt = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 },
            None => {
                let _ = GetCursorPos(&mut pt);
            }
        }
        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let (mut dpi, mut unused) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused);
        let work = info.rcWork;
        Env {
            scale: f64::from(dpi) / 96.0,
            left: work.left,
            top: work.top,
            right: work.right,
            bottom: work.bottom,
            cx: pt.x,
            on_top: work.top > info.rcMonitor.top,
        }
    }
}

/// 打开期间才有的绘图资源。
struct Surface {
    gfx: Gfx,
    canvas: Option<Canvas>,
    shade: shadow::Cache,
}

/// 点击之后需要上层处理的事。
#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    Refresh,
    Quit,
    /// 打开了设置页，要重新看一下开机自启的状态
    EnteredSettings,
    ToggleStartup,
    Op(Op),
}

pub struct Flyout {
    hwnd: HWND,
    pub scene: Scene,
    surface: Option<Surface>,
    glass: Option<Acrylic>,
    glass_tried: bool,
    theme: Theme,
    see_through: bool,
    metrics: Metrics,
    pointer: Pointer,
    editor: Option<Editor>,
    tips: Option<Tips>,
    tracking: bool,
    last: Option<(i32, i32, i32, i32)>,
    hook: Option<HWINEVENTHOOK>,
    foreground: isize,
    opened_at: f64,
    /// 测速时不抢焦点，也不因失焦关闭
    pub passive: bool,
    /// 还需要逐帧推进
    pub running: bool,
    /// 静止时画面有变化，补画一帧
    pub dirty: bool,
}

impl Flyout {
    pub fn new(model: Model) -> Result<Self> {
        let hwnd = unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("VoltringFlyout");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: class,
                ..Default::default()
            });
            let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
            CreateWindowExW(ex, class, w!("Voltring"), WS_POPUP, 0, 0, 1, 1, None, None, instance, None)?
        };
        Ok(Flyout {
            hwnd,
            scene: Scene::new(model),
            surface: None,
            glass: None,
            glass_tried: false,
            // 占位，打开时再读系统设置，只有托盘时不加载 WinRT
            theme: Theme::new(false, rgb(0, 0, 0)),
            see_through: false,
            metrics: Metrics::default(),
            pointer: Pointer::default(),
            editor: None,
            tips: None,
            tracking: false,
            last: None,
            hook: None,
            foreground: 0,
            opened_at: 0.0,
            passive: false,
            running: false,
            dirty: false,
        })
    }

    /// 右键托盘图标：开着就关，收着就开。
    pub fn toggle(&mut self, icon: Option<RECT>, t: f64) {
        // 还有没回答的新设备时，先问它
        if self.scene.content.model.ask.is_some() {
            self.show_ask(icon, t);
            return;
        }
        match self.scene.state {
            State::Open => self.dismiss(t, false),
            _ if self.scene.guarded(t) => {}
            State::Closing => {
                self.scene.reopen(t);
                self.activate(t);
                self.restack(self.scene.panel(t));
                self.running = true;
            }
            State::Hidden => self.show(icon, Kind::Main, true, t),
        }
    }

    /// 打开浮层（不关已经开着的）。
    pub fn reveal(&mut self, icon: Option<RECT>, t: f64) {
        if self.scene.content.model.ask.is_some() {
            self.show_ask(icon, t);
        } else if self.scene.state == State::Hidden {
            self.show(icon, Kind::Main, true, t);
        } else {
            if self.scene.state == State::Closing {
                self.toggle(icon, t);
            }
            self.activate(t);
        }
    }

    /// 弹出添加设备的询问；不抢焦点。
    pub fn show_ask(&mut self, icon: Option<RECT>, t: f64) {
        match self.scene.state {
            State::Open if self.scene.page.kind == Kind::Add => {}
            State::Open => self.go(Kind::Add, t),
            State::Closing => {
                self.scene.reopen(t);
                self.restack(self.scene.panel(t));
                self.go(Kind::Add, t);
            }
            State::Hidden => self.show(icon, Kind::Add, false, t),
        }
    }

    /// 回答完一台之后：还有就接着问；加了就回主页面，没加就收起。
    pub fn answered(&mut self, model: Model, added: bool, t: f64) {
        self.scene.set_model(model, t);
        if self.scene.state != State::Open || self.scene.page.kind != Kind::Add {
            return;
        }
        if self.scene.content.model.ask.is_some() {
            self.go(Kind::Add, t);
        } else if added {
            self.go(Kind::Main, t);
        } else {
            self.dismiss(t, false);
        }
    }

    fn show(&mut self, icon: Option<RECT>, kind: Kind, focus: bool, t: f64) {
        if let Err(e) = self.open(locate(icon), kind, focus, t) {
            eprintln!("打开失败: {e}");
            self.scene = Scene::new(self.scene.content.model.clone());
            self.hide();
        }
    }

    fn open(&mut self, env: Env, kind: Kind, focus: bool, t: f64) -> Result<()> {
        let began = Instant::now();
        let gfx = Gfx::new()?;
        self.metrics = Metrics::measure(&gfx, &self.scene.content.model.every);
        self.surface = Some(Surface { gfx, canvas: None, shade: shadow::Cache::default() });
        self.theme = Theme::system();
        if !self.glass_tried {
            self.glass_tried = true;
            self.glass = Acrylic::new(self.theme.acrylic).ok();
        }
        if let Some(g) = &mut self.glass {
            g.set_recipe(self.theme.acrylic);
        }
        self.see_through = self.glass.is_some() && transparency_on();
        self.tips = Tips::new(self.hwnd, &self.theme, env.scale).ok();
        self.pointer = Pointer::default();
        self.last = None;
        self.scene.open_at(env, kind, t);
        // 先隐身，摆好位置再露面，避免闪一帧
        self.cloak(true);
        self.render(t);
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        // 抢焦点会把窗口提到任务栏上面，之后再排回去，最后才露面
        if focus {
            self.activate(t);
        } else {
            self.foreground = unsafe { GetForegroundWindow() }.0 as isize;
            self.opened_at = t;
        }
        self.restack(self.scene.panel(t));
        if self.see_through
            && let Some(g) = &self.glass
        {
            g.show(true);
        }
        self.cloak(false);
        // 建资源和抢焦点花掉的时间不算进动画，首次打开也从头升起
        let t = t + began.elapsed().as_secs_f64() * 1000.0;
        self.scene.open_at(env, kind, t);
        self.opened_at = t;
        self.running = true;
        Ok(())
    }

    fn activate(&mut self, t: f64) {
        if self.passive {
            return;
        }
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.watch(t);
    }

    /// 从现在起，焦点跑到别处就关闭。
    fn watch(&mut self, t: f64) {
        if self.passive {
            return;
        }
        unsafe {
            self.foreground = GetForegroundWindow().0 as isize;
            if self.hook.is_none() {
                let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(foreground_hook), 0, 0, WINEVENT_OUTOFCONTEXT);
                self.hook = (!hook.is_invalid()).then_some(hook);
            }
        }
        self.opened_at = t;
    }

    fn cloak(&self, on: bool) {
        let v = BOOL::from(on);
        unsafe {
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_CLOAK, (&raw const v).cast(), 4);
        }
    }

    /// 排在任务栏后面：浮层看起来是从任务栏里升起来的。
    fn restack(&mut self, panel: (i32, i32, i32, i32)) {
        unsafe {
            let bar = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or(HWND_TOPMOST);
            let _ = SetWindowPos(self.hwnd, bar, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
        self.place_glass(panel);
    }

    fn place_glass(&mut self, panel: (i32, i32, i32, i32)) {
        if self.see_through
            && let Some(g) = &mut self.glass
        {
            g.place(panel.0, panel.1, panel.2, panel.3, CORNER * self.scene.env.scale as f32, self.hwnd);
        }
    }

    fn render(&mut self, t: f64) {
        let panel = self.scene.panel(t);
        let fill = self.fill();
        let Some(surface) = &mut self.surface else { return };
        let look = Look {
            theme: &self.theme,
            fill,
            pointer: self.pointer,
            metrics: self.metrics,
        };
        match paint(&mut surface.gfx, &mut surface.canvas, &mut surface.shade, &self.scene, t, &look) {
            Ok((pos, size)) => {
                if let Some(c) = &surface.canvas {
                    c.present(self.hwnd, pos, size);
                }
            }
            Err(e) => eprintln!("绘制失败: {e}"),
        }
        if self.last != Some(panel) {
            self.last = Some(panel);
            self.place_glass(panel);
        }
        self.dirty = false;
    }

    /// 后台读到了新结果。
    pub fn set_model(&mut self, model: Model, t: f64) {
        if self.scene.content.model == model {
            return;
        }
        self.scene.set_model(model, t);
        if self.scene.state != State::Open {
            return;
        }
        // 设备数可能变了，原来悬停的按钮不一定还在原处
        self.pointer = Pointer::default();
        self.running = true;
        let content = &self.scene.content;
        match self.scene.page.kind {
            // 询问途中被拔掉了：换下一台，没有就收起
            Kind::Add if content.model.ask != self.scene.page.ask => {
                if content.model.ask.is_some() {
                    self.go(Kind::Add, t);
                } else {
                    self.dismiss(t, false);
                }
            }
            Kind::Icons if content.index_of(&content.icon_key).is_none() => self.go(Kind::Settings, t),
            _ => {}
        }
    }

    /// 刚进设置页时按实际状态直接摆好开关，不播滑动动画。
    pub fn show_startup(&mut self, model: Model, t: f64) {
        let on = model.startup;
        self.set_model(model, t);
        self.scene.content.knob = Track::fixed(f64::from(u8::from(on)));
    }

    /// 画一帧；收起完成时释放资源。
    pub fn tick(&mut self, t: f64) {
        self.running = self.scene.advance(t);
        if self.scene.state == State::Hidden {
            self.hide();
        } else {
            self.render(t);
            self.sync_editor(t);
            self.sync_tips(t);
        }
    }

    /// 输入框只在改名框展开完、浮层开着的时候存在，位置跟着浮层走。
    fn sync_editor(&mut self, t: f64) {
        let shown = self.scene.state == State::Open && self.scene.page.kind == Kind::Settings;
        let Some(b) = shown.then(|| settings::name_box(&self.scene.content, t)).flatten() else {
            self.close_editor();
            return;
        };
        let (left, top, _, _) = self.scene.panel(t);
        let s = self.scene.env.scale as f32;
        let px = |v: f32| (v * s).round() as i32;
        let (x, middle, w) = (left + px(b.x + 8.0), top + px(b.y + b.h / 2.0), px(b.w - 16.0));
        if self.editor.is_none() {
            let text = self.scene.content.rows.editing().map_or_else(String::new, |e| e.text.clone());
            let back = self.field_color(left + px(b.x + 3.0), middle);
            let Ok(mut editor) = Editor::new(self.hwnd, &text, px(14.0), self.theme.text_on_solid(), back) else { return };
            editor.place(x, middle, w);
            if !self.passive {
                editor.focus();
            }
            self.editor = Some(editor);
        } else if let Some(editor) = &mut self.editor {
            editor.place(x, middle, w);
        }
    }

    /// 输入框的底色：直接取屏幕上改名框现在的颜色，背后透出什么都能接上；取不到就按纯色底算。
    fn field_color(&self, x: i32, y: i32) -> Color {
        unsafe {
            let _ = DwmFlush();
            if WindowFromPoint(POINT { x, y }) == self.hwnd {
                let dc = GetDC(None);
                let c = GetPixel(dc, x, y).0;
                ReleaseDC(None, dc);
                if c != CLR_INVALID {
                    return rgb(c as u8, (c >> 8) as u8, (c >> 16) as u8);
                }
            }
        }
        let premultiplied = |c: Color| {
            let mul = |v: u8| (u32::from(v) * u32::from(c.a) + 127) / 255;
            (u32::from(c.a) << 24) | (mul(c.r) << 16) | (mul(c.g) << 8) | mul(c.b)
        };
        let t = &self.theme;
        let out = over(premultiplied(t.control), over(premultiplied(t.card), premultiplied(t.solid)));
        rgb((out >> 16) as u8, (out >> 8) as u8, out as u8)
    }

    /// 收掉输入框，打到一半的字留给 D2D 接着画。
    fn close_editor(&mut self) {
        let Some(editor) = self.editor.take() else { return };
        self.scene.content.rows.set_text(editor.text());
        // 焦点还在输入框上时先交还浮层，免得系统把它给了别的窗口
        if !self.passive && unsafe { GetForegroundWindow() } == editor.window() {
            unsafe {
                let _ = SetForegroundWindow(self.hwnd);
            }
        }
        self.dirty = true;
    }

    /// 页面静止时登记提示区域，动起来时撤掉。
    fn sync_tips(&mut self, t: f64) {
        let mut list = Vec::new();
        if self.scene.state == State::Open && !self.running && !self.scene.content.menu_open {
            let content = &self.scene.content;
            let kind = self.scene.page.kind;
            let s = self.scene.env.scale as f32;
            let m = (MARGIN * s).round();
            let mut add = |r: Rect, text: &str| {
                let px = |v: f32| (m + v * s).round() as i32;
                list.push((RECT { left: px(r.x), top: px(r.y), right: px(r.x + r.w), bottom: px(r.y + r.h) }, text.to_string()));
            };
            if kind == Kind::Main {
                for (i, d) in content.model.items.iter().enumerate() {
                    if let Some(r) = pages::cell_rect(content, i, t) {
                        add(r, &d.tip);
                    }
                }
            }
            for (c, r) in pages::controls(kind, self.metrics, content.spot(t)) {
                let hidden = settings::in_list(c) && !settings::in_view(content.len(), r.y + r.h / 2.0);
                if let Some(text) = tip_of(c).filter(|_| !hidden) {
                    add(r, text);
                }
            }
        }
        if let Some(tips) = &mut self.tips {
            tips.set(list);
        }
    }

    fn hide(&mut self) {
        self.close_editor();
        self.tips = None;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            if let Some(h) = self.hook.take() {
                let _ = UnhookWinEvent(h);
            }
        }
        if let Some(g) = &self.glass {
            g.show(false);
        }
        // 位图和字体缓存都还回去，只留托盘
        self.surface = None;
        self.tracking = false;
        self.running = false;
        self.dirty = false;
    }

    /// 当前实际用上的亚克力；None 是纯色底。
    pub fn acrylic(&self) -> Option<acrylic::Kind> {
        self.glass.as_ref().filter(|_| self.see_through).map(|g| g.kind)
    }

    fn fill(&self) -> Color {
        match self.acrylic() {
            // 全透明的像素会让点击穿到后面的窗口，留 1/255
            Some(acrylic::Kind::Layered) => Color { r: 0, g: 0, b: 0, a: 1 },
            Some(acrylic::Kind::Plain) => self.theme.tint,
            None => self.theme.solid,
        }
    }

    pub fn dismiss(&mut self, t: f64, by_focus: bool) {
        if self.scene.state == State::Open {
            // 没保存的改名就此放弃；输入框要赶在浮层往下落之前收掉
            self.close_editor();
            self.scene.set_menu(false, t);
            self.scene.content.rows.cancel(t);
            if let Some(tips) = &mut self.tips {
                tips.set(Vec::new());
            }
            self.scene.dismiss(t, by_focus);
            self.pointer = Pointer::default();
            self.running = true;
            // 点过浮层之后它可能浮到任务栏上面了，动之前排回去
            self.restack(self.scene.panel(t));
        }
    }

    pub fn go(&mut self, kind: Kind, t: f64) {
        if self.scene.state == State::Open {
            self.close_editor();
            if self.scene.page.kind == Kind::Add && kind != Kind::Add {
                // 询问页不因失焦关闭，离开它才开始看焦点
                self.watch(t);
            }
            self.scene.go(kind, t);
            self.pointer = Pointer::default();
            self.running = true;
            self.restack(self.scene.panel(t));
        }
    }

    pub fn theme_changed(&mut self, t: f64) {
        self.theme = Theme::system();
        if self.scene.state != State::Open {
            return;
        }
        self.tips = Tips::new(self.hwnd, &self.theme, self.scene.env.scale).ok();
        if let Some(g) = &mut self.glass {
            g.set_recipe(self.theme.acrylic);
        }
        let see_through = self.glass.is_some() && transparency_on();
        if see_through != self.see_through {
            self.see_through = see_through;
            self.last = None;
            if let Some(g) = &self.glass {
                g.show(see_through);
            }
        }
        self.go(self.scene.page.kind, t);
    }

    /// 点到浮层外面就关闭；系统没给焦点时也能正确关闭。
    fn watch_focus(&mut self, fg: isize, t: f64) {
        // 询问页不因为点到别处就消失
        if self.scene.page.kind == Kind::Add {
            return;
        }
        // 改名的小弹窗也是自己人
        let me = self.hwnd.0 as isize;
        let editor = self.editor.as_ref().map_or(me, |e| e.window().0 as isize);
        let mine = |h: isize| h == me || h == editor;
        if mine(fg) || (!mine(self.foreground) && t - self.opened_at < GRACE) {
            // 刚打开时焦点还在切换，以稳定后的为准
            self.foreground = fg;
        } else if fg != self.foreground {
            self.dismiss(t, true);
        }
    }

    fn logical(&self, x: i32, y: i32) -> (f32, f32) {
        let s = self.scene.env.scale as f32;
        let m = (MARGIN * s).round();
        ((x as f32 - m) / s, (y as f32 - m) / s)
    }

    fn control_at(&self, x: i32, y: i32, t: f64) -> Option<Control> {
        let (x, y) = self.logical(x, y);
        let (_, _, w, h) = self.scene.panel(t);
        let s = self.scene.env.scale as f32;
        if !rect(0.0, 0.0, w as f32 / s, h as f32 / s).contains(x, y) {
            return None;
        }
        pages::hit(self.scene.page.kind, self.metrics, self.scene.content.spot(t), x, y)
    }

    fn click(&mut self, c: Control, t: f64) -> Action {
        let item = |i: usize| self.scene.content.model.items.get(i).map(|d| (d.key.clone(), d.name.clone()));
        match c {
            Control::More => {
                self.go(Kind::Settings, t);
                return Action::EnteredSettings;
            }
            Control::Back if self.scene.page.kind == Kind::Settings => self.go(Kind::Main, t),
            Control::Back => self.go(Kind::Settings, t),
            Control::Reload => return Action::Refresh,
            Control::Quit => return Action::Quit,
            Control::Startup => return Action::ToggleStartup,
            Control::Every => {
                let open = !self.scene.content.menu_open;
                // 下拉会盖住下面的行，正在编辑的先放弃
                self.cancel_edit(t);
                self.set_menu(open, t);
            }
            Control::Pick(i) => {
                self.set_menu(false, t);
                if let Some((seconds, _)) = INTERVALS.get(i) {
                    return Action::Op(Op::SetInterval(*seconds));
                }
            }
            Control::Icon(i) => {
                if let Some((key, _)) = item(i) {
                    self.scene.content.icon_key = key;
                    self.go(Kind::Icons, t);
                }
            }
            Control::Edit(i) | Control::Delete(i) => {
                if let Some((key, name)) = item(i) {
                    let mode = if matches!(c, Control::Edit(_)) { Mode::Rename } else { Mode::Confirm };
                    self.close_editor();
                    self.scene.content.rows.begin(&key, mode, &name, t);
                    self.pointer = Pointer::default();
                    self.running = true;
                }
            }
            Control::Save(_) => return self.submit(t),
            Control::Cancel(_) | Control::Keep(_) => self.cancel_edit(t),
            Control::Confirm(i) => {
                if let Some((key, _)) = item(i) {
                    self.cancel_edit(t);
                    return Action::Op(Op::Remove(key));
                }
            }
            Control::Tile(i) => {
                let key = self.scene.content.icon_key.clone();
                self.go(Kind::Settings, t);
                if let Some((kind, _)) = KIND_CHOICES.get(i) {
                    return Action::Op(Op::SetKind(key, (*kind).into()));
                }
            }
            Control::Yes | Control::No => {
                if let Some(p) = &self.scene.page.ask {
                    return Action::Op(Op::Answer { vid: p.vid, pid: p.pid, add: c == Control::Yes });
                }
            }
        }
        Action::None
    }

    /// 保存改名框里的字；空名字当作没改。
    fn submit(&mut self, t: f64) -> Action {
        self.close_editor();
        let edit = self.scene.content.rows.editing().filter(|e| e.to == Mode::Rename);
        let Some((key, name)) = edit.map(|e| (e.key.clone(), e.text.trim().to_string())) else { return Action::None };
        self.cancel_edit(t);
        if name.is_empty() { Action::None } else { Action::Op(Op::Rename(key, name)) }
    }

    fn set_menu(&mut self, open: bool, t: f64) {
        self.scene.set_menu(open, t);
        self.pointer = Pointer::default();
        self.running = true;
        self.restack(self.scene.panel(t));
    }

    fn cancel_edit(&mut self, t: f64) {
        self.close_editor();
        self.scene.content.rows.cancel(t);
        self.pointer = Pointer::default();
        self.running = true;
    }

    /// 改名输入框的窗口和位置（屏幕像素），测试用。
    #[cfg(test)]
    pub fn editor(&self) -> Option<(HWND, RECT)> {
        self.editor.as_ref().map(|e| (e.input(), e.rect()))
    }

    pub fn handle(&mut self, e: Event, t: f64) -> Action {
        let open = self.scene.state == State::Open;
        match e {
            Event::MouseMove(x, y) if open => {
                if !self.tracking {
                    let mut ev = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.hwnd,
                        dwHoverTime: 0,
                    };
                    self.tracking = unsafe { TrackMouseEvent(&mut ev) }.is_ok();
                }
                let hover = self.control_at(x, y, t);
                self.dirty |= hover != self.pointer.hover;
                self.pointer.hover = hover;
            }
            Event::MouseLeave => {
                self.tracking = false;
                self.dirty |= self.pointer.hover.is_some();
                self.pointer.hover = None;
            }
            Event::MouseDown(x, y) if open => {
                let (lx, ly) = self.logical(x, y);
                let (_, _, w, h) = self.scene.panel(t);
                let s = self.scene.env.scale as f32;
                // 点在阴影上等于点在浮层外面
                if !rect(0.0, 0.0, w as f32 / s, h as f32 / s).contains(lx, ly) {
                    if self.scene.page.kind != Kind::Add {
                        self.dismiss(t, false);
                    }
                } else {
                    self.pointer.down = self.control_at(x, y, t);
                    self.pointer.hover = self.pointer.down;
                    self.dirty = true;
                    // 点在下拉外面只收起下拉
                    if self.pointer.down.is_none() && self.scene.content.menu_open {
                        self.set_menu(false, t);
                    }
                }
            }
            Event::MouseUp(x, y) if open => {
                let down = self.pointer.down.take();
                self.dirty = true;
                if let Some(c) = down
                    && down == self.control_at(x, y, t)
                {
                    return self.click(c, t);
                }
            }
            Event::Wheel(down) if open => {
                if self.scene.content.wheel(self.scene.page.kind, down, t) {
                    self.pointer = Pointer::default();
                    self.running = true;
                }
            }
            Event::Escape if open && self.scene.content.menu_open => self.set_menu(false, t),
            // 正在编辑时 Esc 只放弃编辑
            Event::Escape if open && self.scene.content.rows.editing().is_some() => self.cancel_edit(t),
            Event::Escape if open => match self.scene.page.kind {
                Kind::Settings => self.go(Kind::Main, t),
                Kind::Icons => self.go(Kind::Settings, t),
                Kind::Main | Kind::Add => self.dismiss(t, false),
            },
            Event::Submit if open => return self.submit(t),
            Event::Close => self.dismiss(t, false),
            Event::Deactivated if open && !self.passive => {
                let fg = unsafe { GetForegroundWindow() }.0 as isize;
                self.watch_focus(fg, t);
            }
            Event::Foreground(fg) if open && !self.passive => self.watch_focus(fg, t),
            _ => {}
        }
        Action::None
    }
}

impl Drop for Flyout {
    fn drop(&mut self) {
        self.hide();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn tip_of(c: Control) -> Option<&'static str> {
    Some(match c {
        Control::More => "设置",
        Control::Back => "返回",
        Control::Every => "自动刷新间隔",
        Control::Icon(_) => "更改图标",
        Control::Edit(_) => "改名",
        Control::Delete(_) => "删除",
        Control::Save(_) => "保存",
        Control::Cancel(_) => "取消",
        Control::Reload => "立即刷新",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENV: Env = Env { scale: 2.0, left: 0, top: 0, right: 2000, bottom: 1000, cx: 1000, on_top: false };

    #[test]
    fn panel_is_clamped_to_work_area() {
        assert_eq!(ENV.span(600.0), 700.0);
        assert_eq!(Env { cx: 1990, ..ENV }.span(600.0), 2000.0 - 24.0 - 600.0);
        assert_eq!(Env { cx: 5, ..ENV }.span(600.0), 24.0);
        assert_eq!(Env { left: -1920, right: 0, cx: -1, ..ENV }.span(600.0), -624.0);
    }

    #[test]
    fn open_ends_above_taskbar_and_below_top_bar() {
        for on_top in [false, true] {
            let mut s = Scene::new(Model::demo(String::new()));
            s.open(Env { on_top, top: if on_top { 96 } else { 0 }, ..ENV }, 0.0);
            let (_, top, w, h) = s.panel(5000.0);
            assert_eq!((w, h), (592, 128));
            assert_eq!(top, if on_top { 96 + 24 } else { 1000 - 24 - 128 });
        }
    }

    #[test]
    fn interrupting_never_jumps() {
        let mut s = Scene::new(Model::demo(String::new()));
        s.open(ENV, 0.0);
        let same = |s: &mut Scene, t: f64, act: &dyn Fn(&mut Scene)| {
            let before = s.panel(t);
            act(s);
            assert_eq!(s.panel(t), before, "t={t}");
        };
        same(&mut s, 200.0, &|s| s.go(Kind::Settings, 200.0));
        same(&mut s, 300.0, &|s| s.go(Kind::Main, 300.0));
        same(&mut s, 350.0, &|s| s.dismiss(350.0, false));
        same(&mut s, 400.0, &|s| s.reopen(400.0));
        assert!(!s.advance(5000.0));
        assert_eq!(s.state, State::Open);
    }
}
