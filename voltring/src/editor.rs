//! 改名用的输入框。分层窗口画不出子窗口，所以把原生 EDIT 放在一个由浮层拥有的小弹窗里，
//! 只盖住改名框里放文字的那一块；框的边和底线还是 D2D 画的。

use std::cell::Cell;

use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, w},
};

use crate::{
    flyout::{Event, push_event},
    theme::Color,
};

const MAX_CHARS: usize = 40;

thread_local! {
    /// (文字颜色, 底色, 底色画刷)；同一时间只有一个输入框
    static PAINT: Cell<(u32, u32, isize)> = const { Cell::new((0, 0, 0)) };
    static EDIT: Cell<isize> = const { Cell::new(0) };
}

fn colorref(c: Color) -> u32 {
    u32::from(c.r) | (u32::from(c.g) << 8) | (u32::from(c.b) << 16)
}

extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_CTLCOLOREDIT => {
            let (ink, back, brush) = PAINT.get();
            let dc = HDC(w.0 as *mut _);
            unsafe {
                SetTextColor(dc, COLORREF(ink));
                SetBkColor(dc, COLORREF(back));
            }
            return LRESULT(brush);
        }
        WM_ACTIVATE if w.0 & 0xFFFF == WA_INACTIVE as usize => push_event(Event::Deactivated),
        WM_ACTIVATE => unsafe {
            if let Ok(child) = GetWindow(hwnd, GW_CHILD) {
                let _ = SetFocus(child);
            }
        },
        WM_MOUSEWHEEL => push_event(Event::Wheel(((w.0 >> 16) as u16 as i16) < 0)),
        // Alt+F4 关的是整个浮层，不能只把这个小窗销毁掉
        WM_CLOSE => push_event(Event::Close),
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    LRESULT(0)
}

/// 主循环派发消息之前问一下：回车、Esc 这几个键要拦下来。
/// 输入法正在组字时按键是 VK_PROCESSKEY，不会被拦。
pub fn intercept(msg: &MSG) -> bool {
    if msg.hwnd.0 as isize != EDIT.get() || msg.hwnd.is_invalid() {
        return false;
    }
    let key = msg.wParam.0 as u16;
    match msg.message {
        WM_KEYDOWN if key == VK_RETURN.0 => push_event(Event::Submit),
        WM_KEYDOWN if key == VK_ESCAPE.0 => push_event(Event::Escape),
        WM_KEYDOWN if key == u16::from(b'A') && unsafe { GetKeyState(i32::from(VK_CONTROL.0)) } < 0 => unsafe {
            SendMessageW(msg.hwnd, EM_SETSEL, WPARAM(0), LPARAM(-1));
        },
        // 老式 EDIT 把 Ctrl+Backspace 当成一个看不见的字符插进去
        WM_CHAR if key == 0x7F => {}
        _ => return false,
    }
    true
}

pub struct Editor {
    host: HWND,
    edit: HWND,
    font: HFONT,
    brush: HBRUSH,
    line: i32,
    at: Option<(i32, i32, i32)>,
}

impl Editor {
    /// px 是字号（物理像素）。建好时还没显示，place 之后才露面。
    pub fn new(owner: HWND, text: &str, px: i32, ink: Color, back: Color) -> Result<Editor> {
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("VoltringEdit");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, ..Default::default() });
            let font = CreateFontW(
                -px,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0.into(),
                OUT_DEFAULT_PRECIS.0.into(),
                CLIP_DEFAULT_PRECIS.0.into(),
                ANTIALIASED_QUALITY.0.into(),
                0,
                // 系统给 Segoe UI 配了中文回退字体
                w!("Segoe UI"),
            );
            let brush = CreateSolidBrush(COLORREF(colorref(back)));
            PAINT.set((colorref(ink), colorref(back), brush.0 as isize));
            let dc = GetDC(None);
            let old = SelectObject(dc, font);
            let mut metrics = TEXTMETRICW::default();
            let _ = GetTextMetricsW(dc, &mut metrics);
            SelectObject(dc, old);
            ReleaseDC(None, dc);

            let mut editor = Editor { host: HWND::default(), edit: HWND::default(), font, brush, line: metrics.tmHeight, at: None };
            editor.host = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class, w!("设备名称"), WS_POPUP, 0, 0, 1, 1, owner, None, instance, None)?;
            let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
            editor.edit =
                CreateWindowExW(Default::default(), w!("EDIT"), &HSTRING::from(text), style, 0, 0, 1, 1, editor.host, None, instance, None)?;
            SendMessageW(editor.edit, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(0));
            SendMessageW(editor.edit, EM_SETLIMITTEXT, WPARAM(MAX_CHARS), LPARAM(0));
            SendMessageW(editor.edit, EM_SETMARGINS, WPARAM((EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize), LPARAM(0));
            EDIT.set(editor.edit.0 as isize);
            Ok(editor)
        }
    }

    /// 放到屏幕上：左边界 x，宽 w，文字行在 middle 这个高度上居中。
    pub fn place(&mut self, x: i32, middle: i32, w: i32) {
        let at = (x, middle - self.line / 2, w);
        if self.at == Some(at) {
            return;
        }
        let first = self.at.replace(at).is_none();
        unsafe {
            let _ = MoveWindow(self.edit, 0, 0, w, self.line, true);
            let _ = SetWindowPos(self.host, HWND_TOPMOST, x, at.1, w, self.line, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            if first {
                // 全选且光标在开头，长名字从第一个字开始显示
                let len = GetWindowTextLengthW(self.edit).max(0);
                SendMessageW(self.edit, EM_SETSEL, WPARAM(len as usize), LPARAM(0));
            }
        }
    }

    pub fn focus(&self) {
        unsafe {
            let _ = SetForegroundWindow(self.host);
            let _ = SetFocus(self.edit);
        }
    }

    pub fn window(&self) -> HWND {
        self.host
    }

    #[cfg(test)]
    pub fn input(&self) -> HWND {
        self.edit
    }

    #[cfg(test)]
    pub fn rect(&self) -> windows::Win32::Foundation::RECT {
        let mut r = Default::default();
        unsafe {
            let _ = GetWindowRect(self.host, &mut r);
        }
        r
    }

    pub fn text(&self) -> String {
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(self.edit, &mut buf) }.max(0) as usize;
        String::from_utf16_lossy(&buf[..n.min(buf.len())])
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        EDIT.set(0);
        unsafe {
            if !self.host.is_invalid() {
                let _ = DestroyWindow(self.host);
            }
            let _ = DeleteObject(self.font);
            let _ = DeleteObject(self.brush);
        }
    }
}
