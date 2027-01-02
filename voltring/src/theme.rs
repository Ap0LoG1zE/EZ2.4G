//! Fluent 配色，跟随系统深浅色和强调色。

use windows::{
    UI::ViewManagement::{UIColorType, UISettings},
    Win32::Graphics::Gdi::{COLOR_HIGHLIGHT, GetSysColor},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

impl Color {
    pub fn alpha(self, a: f32) -> Color {
        Color { a: (a * 255.0).round() as u8, ..self }
    }
}

/// 亚克力的两层纯色，alpha 就是该层的强度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipe {
    pub luminosity: Color,
    pub tint: Color,
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub light: bool,
    pub text: Color,
    pub text2: Color,
    /// 次要图标、没读到值的设备名、关着的开关边框
    pub text3: Color,
    pub track: Color,
    pub divider: Color,
    pub hover: Color,
    pub press: Color,
    pub border: Color,
    pub card: Color,
    pub control: Color,
    pub solid: Color,
    pub tint: Color,
    pub acrylic: Recipe,
    /// 浮层外描边的不透明度（黑色）
    pub edge: u8,
    pub accent: Color,
    pub on_accent: Color,
    /// 系统的选中底色；原生输入框只能用它，D2D 画的改名框跟着用
    pub highlight: Color,
}

impl Theme {
    pub fn new(light: bool, accent: Color) -> Self {
        let ink = |a: f32, dark_a: f32| {
            if light { rgb(0, 0, 0).alpha(a) } else { rgb(255, 255, 255).alpha(dark_a) }
        };
        let white = |a: u8| Color { r: 255, g: 255, b: 255, a };
        let (hi, lo) = (accent.r.max(accent.g).max(accent.b), accent.r.min(accent.g).min(accent.b));
        // SAFETY: 只读系统颜色
        let bgr = unsafe { GetSysColor(COLOR_HIGHLIGHT) };
        Theme {
            highlight: rgb(bgr as u8, (bgr >> 8) as u8, (bgr >> 16) as u8),
            light,
            text: ink(0.894, 1.0),
            text2: ink(0.605, 0.786),
            text3: ink(0.446, 0.544),
            track: ink(0.10, 0.12),
            divider: ink(0.08, 0.0837),
            hover: ink(0.0373, 0.0605),
            press: ink(0.0241, 0.0419),
            border: ink(0.0578, 0.0698),
            card: white(if light { 179 } else { 13 }),
            control: white(if light { 179 } else { 15 }),
            solid: if light { rgb(0xF9, 0xF9, 0xF9) } else { rgb(0x2C, 0x2C, 0x2C) },
            tint: if light {
                Color { r: 243, g: 243, b: 243, a: 200 }
            } else {
                Color { r: 36, g: 36, b: 36, a: 240 }
            },
            // 深色按系统快速设置面板实测校准；浅色用 WinUI 浅色浮层的官方值
            acrylic: if light {
                let base = rgb(0xFC, 0xFC, 0xFC);
                Recipe { luminosity: base.alpha(0.85), tint: base.alpha(0.0) }
            } else {
                let base = rgb(0x2C, 0x2C, 0x2C);
                Recipe { luminosity: base.alpha(0.96), tint: base.alpha(0.5) }
            },
            edge: if light { 15 } else { 51 },
            accent,
            on_accent: if (u32::from(hi) + u32::from(lo)) < 255 { rgb(255, 255, 255) } else { rgb(0, 0, 0) },
        }
    }

    /// 不透明底色上的正文颜色（系统提示气泡用，它不支持半透明）。
    pub fn text_on_solid(&self) -> Color {
        if self.light { rgb(25, 25, 25) } else { rgb(255, 255, 255) }
    }

    /// 读系统当前的深浅色和强调色（走 WinRT，不直接读注册表）。
    pub fn system() -> Self {
        let read = || -> windows::core::Result<Theme> {
            let ui = UISettings::new()?;
            let light = ui.GetColorValue(UIColorType::Background)?.R > 128;
            let c = ui.GetColorValue(if light { UIColorType::AccentDark1 } else { UIColorType::AccentLight2 })?;
            Ok(Theme::new(light, rgb(c.R, c.G, c.B)))
        };
        read().unwrap_or_else(|_| Theme::new(false, rgb(0x4C, 0xC2, 0xFF)))
    }
}

/// 系统的“透明效果”开关。
pub fn transparency_on() -> bool {
    UISettings::new().and_then(|u| u.AdvancedEffectsEnabled()).unwrap_or(true)
}

/// 电量颜色，取自 Windows 11 的系统状态色；托盘和浮层共用。
pub fn level_color(level: u8, light: bool) -> Color {
    match (level, light) {
        (60.., true) => rgb(15, 123, 15),
        (60.., false) => rgb(108, 203, 95),
        (30.., true) => rgb(193, 119, 0),
        (30.., false) => rgb(252, 194, 0),
        (_, true) => rgb(196, 43, 28),
        (_, false) => rgb(255, 110, 120),
    }
}
