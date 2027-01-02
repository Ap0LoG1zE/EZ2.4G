//! 选图标的格子页和添加设备的询问页。

use crate::{
    app::Pending,
    gfx::{Align, Font, Gfx, Rect, rect},
    pages::{self, Content, Control, Kind, PAD, Pointer, RADIUS, Style, push_button},
    theme::Theme,
    view::{G_DEVICE, glyph},
};

const G_AUTO: &str = "\u{E721}";
/// 选图标页的选项；空串是自动识别
pub const KIND_CHOICES: [(&str, &str); 6] = [
    ("mouse", "鼠标"),
    ("keyboard", "键盘"),
    ("headset", "耳机"),
    ("gamepad", "手柄"),
    ("other", "其他"),
    ("", "自动识别"),
];
const WIDE: f32 = 360.0;
const ASK_W: f32 = 320.0;

pub fn size(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Icons => (WIDE, 283.0),
        _ => (ASK_W, 131.0),
    }
}

/// 3 列格子里的第 i 个。
fn tile_rect(i: usize) -> Rect {
    rect(PAD + (i % 3) as f32 * 112.0, 107.0 + (i / 3) as f32 * 84.0, 104.0, 76.0)
}

pub fn controls(kind: Kind) -> Vec<(Control, Rect)> {
    if kind == Kind::Add {
        return vec![(Control::Yes, rect(PAD, 83.0, 140.0, 32.0)), (Control::No, rect(164.0, 83.0, 140.0, 32.0))];
    }
    let mut v = vec![(Control::Back, pages::back_rect())];
    v.extend((0..6).map(|i| (Control::Tile(i), tile_rect(i))));
    v
}

/// 格子的底和边框。
fn tile(g: &Gfx, theme: &Theme, ptr: Pointer, i: usize, r: Rect, chosen: bool) {
    let id = Some(Control::Tile(i));
    let fill = if ptr.down == id && ptr.hover == id {
        theme.press
    } else if ptr.hover == id {
        theme.hover
    } else {
        theme.control
    };
    let (line, color) = if chosen { (2.0, theme.accent) } else { (1.0, theme.border) };
    let inner = r.inset(line / 2.0);
    g.fill_round(inner, RADIUS, fill);
    g.stroke_round(inner, RADIUS, line, color);
}

pub fn draw_icons(g: &Gfx, theme: &Theme, ptr: Pointer, content: &Content) {
    pages::header(g, theme, ptr, pages::back_rect(), "选择图标");
    let Some(item) = content.index_of(&content.icon_key).map(|i| &content.model.items[i]) else { return };
    let width = WIDE - 2.0 * PAD;
    g.text(&item.name, Font::Text(14), rect(PAD, 56.0, width, 19.0), Align::Left, theme.text);
    let hint = rect(PAD, 79.0, width, 16.0);
    g.text("选“自动识别”会按接收器的功能重新判断", Font::Text(12), hint, Align::Left, theme.text2);
    for (i, (kind, text)) in KIND_CHOICES.into_iter().enumerate() {
        let r = tile_rect(i);
        let on = item.chosen == kind;
        tile(g, theme, ptr, i, r, on);
        let icon = if kind.is_empty() { G_AUTO } else { glyph(kind) };
        let ink = if on { theme.accent } else { theme.text };
        g.text(icon, Font::Icon(24), rect(r.x, r.y + 10.0, r.w, 34.0), Align::Center, ink);
        let ink = if on { theme.text } else { theme.text2 };
        g.text(text, Font::Text(12), rect(r.x, r.y + 46.0, r.w, 20.0), Align::Center, ink);
    }
}

pub fn draw_add(g: &Gfx, theme: &Theme, ptr: Pointer, ask: Option<&Pending>) {
    let Some(p) = ask else { return };
    let icon = if p.kind.is_empty() { G_DEVICE } else { glyph(&p.kind) };
    g.text(icon, Font::Icon(28), rect(PAD, PAD, 28.0, 51.0), Align::Center, theme.text);
    let width = ASK_W - 60.0 - PAD;
    g.text("发现新设备", Font::Text(12), rect(60.0, PAD, width, 16.0), Align::Left, theme.text2);
    g.text(&p.name, Font::Text(14), rect(60.0, 32.0, width, 19.0), Align::Left, theme.text);
    let level = p.level.map_or_else(|| "暂时读不到电量".into(), |l| format!("电量 {l}%"));
    let line = format!("{:04X}:{:04X} · {level}", p.vid, p.pid);
    g.text(&line, Font::Text(12), rect(60.0, 51.0, width, 16.0), Align::Left, theme.text2);
    let [yes, no] = [Control::Yes, Control::No];
    let buttons = controls(Kind::Add);
    push_button(g, theme, ptr, yes, buttons[0].1, Style::Accent, "添加");
    push_button(g, theme, ptr, no, buttons[1].1, Style::Standard, "这次不加");
}
