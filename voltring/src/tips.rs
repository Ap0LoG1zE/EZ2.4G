//! 悬停提示，用系统的 tooltip 控件：出现、消失的时机和位置都由它管。
//! 没有清单文件时用的是老版控件，正好可以直接指定颜色和字体。

use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM},
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, WindowsAndMessaging::*},
    },
    core::{PWSTR, Result, w},
};

use crate::theme::{Color, Theme};

pub struct Tips {
    hwnd: HWND,
    owner: HWND,
    font: HFONT,
    /// 现在登记着的区域（浮层客户区像素）和文字
    current: Vec<(RECT, String)>,
}

fn colorref(c: Color) -> u32 {
    u32::from(c.r) | (u32::from(c.g) << 8) | (u32::from(c.b) << 16)
}

/// 半透明的描边色叠在底色上。
fn flatten(over: Color, base: Color) -> Color {
    let mix = |a: u8, b: u8| ((u32::from(a) * u32::from(over.a) + u32::from(b) * (255 - u32::from(over.a))) / 255) as u8;
    Color { r: mix(over.r, base.r), g: mix(over.g, base.g), b: mix(over.b, base.b), a: 255 }
}

impl Tips {
    pub fn new(owner: HWND, theme: &Theme, scale: f64) -> Result<Tips> {
        unsafe {
            let classes = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES };
            let _ = InitCommonControlsEx(&classes);
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let style = WS_POPUP | WINDOW_STYLE(TTS_NOPREFIX | TTS_ALWAYSTIP);
            let hwnd = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, w!(""), style, 0, 0, 0, 0, owner, None, instance, None)?;
            let px = |v: f64| (v * scale).round() as i32;
            let font = CreateFontW(
                -px(12.0),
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
                CLEARTYPE_QUALITY.0.into(),
                0,
                w!("Segoe UI"),
            );
            let send = |msg: u32, w: usize, l: isize| SendMessageW(hwnd, msg, WPARAM(w), LPARAM(l));
            send(WM_SETFONT, font.0 as usize, 0);
            send(TTM_SETTIPBKCOLOR, colorref(theme.solid) as usize, 0);
            send(TTM_SETTIPTEXTCOLOR, colorref(theme.text_on_solid()) as usize, 0);
            let margin = RECT { left: px(6.0), top: px(3.0), right: px(6.0), bottom: px(3.0) };
            send(TTM_SETMARGIN, 0, &raw const margin as isize);
            // 设了最大宽度，文字里的换行才生效
            send(TTM_SETMAXTIPWIDTH, 0, px(320.0) as isize);
            let round = DWMWCP_ROUNDSMALL;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
            let border = colorref(flatten(theme.border, theme.solid));
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, (&raw const border).cast(), 4);
            Ok(Tips { hwnd, owner, font, current: Vec::new() })
        }
    }

    fn info(&self, id: usize, rect: RECT, text: &mut [u16]) -> TTTOOLINFOW {
        TTTOOLINFOW {
            // 老版控件不认结构末尾的 lpReserved
            cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32,
            uFlags: TTF_SUBCLASS,
            hwnd: self.owner,
            uId: id,
            rect,
            lpszText: PWSTR(text.as_mut_ptr()),
            ..Default::default()
        }
    }

    fn send(&self, msg: u32, info: &TTTOOLINFOW) {
        unsafe {
            SendMessageW(self.hwnd, msg, WPARAM(0), LPARAM(std::ptr::from_ref(info) as isize));
        }
    }

    /// 换一批区域；和现在的一样就什么都不做，正在显示的提示不受打扰。
    pub fn set(&mut self, list: Vec<(RECT, String)>) {
        if self.current == list {
            return;
        }
        for (id, (rect, _)) in self.current.iter().enumerate() {
            self.send(TTM_DELTOOLW, &self.info(id, *rect, &mut [0]));
        }
        self.current = list;
        for (id, (rect, text)) in self.current.iter().enumerate() {
            let mut wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
            self.send(TTM_ADDTOOLW, &self.info(id, *rect, &mut wide));
        }
    }
}

impl Drop for Tips {
    fn drop(&mut self) {
        self.set(Vec::new());
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteObject(self.font);
        }
    }
}
