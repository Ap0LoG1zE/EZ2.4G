//! 设置页：两张开关卡片、可滚动的设备列表和行内编辑。

use crate::{
    gfx::{Align, Font, Gfx, Rect, rect},
    pages::{self, Content, Control, Kind, Metrics, PAD, Pointer, RADIUS, SETTINGS_W, Spot, Style, button, button_face, push_button},
    rows::{Mode, Swap},
    theme::Theme,
    view::{INTERVALS, Item},
};

/// 列表最多露出几行
pub const MAX_ROWS: usize = 4;
pub const ROW: f32 = 60.0;
const ROWS_TOP: f32 = 199.0;
const CARD_H: f32 = 56.0;
const SCROLLBAR: f32 = 6.0;

const G_EDIT: &str = "\u{E70F}";
const G_DELETE: &str = "\u{E74D}";
const G_REFRESH: &str = "\u{E72C}";
const G_DOWN: &str = "\u{E70D}";
const G_OK: &str = "\u{E8FB}";
const G_CANCEL: &str = "\u{E711}";

fn list_height(n: usize) -> f32 {
    n.clamp(1, MAX_ROWS) as f32 * ROW - 4.0
}

/// 最下面那一排的顶边。
fn bottom(n: usize) -> f32 {
    ROWS_TOP + list_height(n) + 12.0
}

const MENU_Y: f32 = 150.0;
const MENU_W: f32 = 104.0;
const MENU_STEP: f32 = 32.0;

/// 下拉挂在按钮下方，和按钮左对齐。
fn menu_rect(m: Metrics) -> Rect {
    let x = (SETTINGS_W - PAD - 12.0 - m.every).min(SETTINGS_W - 4.0 - MENU_W);
    rect(x, MENU_Y, MENU_W, 8.0 + INTERVALS.len() as f32 * MENU_STEP)
}

/// 下拉开着时能点的地方：按钮本身（收起）和每一项。
pub fn menu_controls(m: Metrics) -> Vec<(Control, Rect)> {
    let menu = menu_rect(m);
    let mut v = vec![(Control::Every, rect(SETTINGS_W - PAD - 12.0 - m.every, 116.0, m.every, 32.0))];
    v.extend((0..INTERVALS.len()).map(|i| {
        (Control::Pick(i), rect(menu.x + 4.0, menu.y + 5.0 + i as f32 * MENU_STEP, menu.w - 8.0, MENU_STEP - 2.0))
    }));
    v
}

/// 设备少时整页装不下下拉，面板要跟着长高。
pub fn menu_height(m: Metrics) -> f32 {
    let r = menu_rect(m);
    r.y + r.h + 12.0
}

/// 从按钮下沿往下展开。
fn draw_menu(g: &Gfx, theme: &Theme, ptr: Pointer, m: Metrics, interval: u32, open: f32) {
    let r = menu_rect(m);
    let shown = rect(r.x, r.y, r.w, r.h * open);
    g.push_clip(shown);
    g.push_opacity(shown, (open * 2.0).min(1.0));
    g.fill_round(r.inset(0.5), 8.0, theme.solid);
    g.stroke_round(r.inset(0.5), 8.0, 1.0, theme.border);
    for ((id, item), (seconds, text)) in menu_controls(m).into_iter().skip(1).zip(INTERVALS) {
        if ptr.hover == Some(id) {
            g.fill_round(item, 4.0, theme.hover);
        }
        let color = if seconds == interval { theme.accent } else { theme.text };
        g.text(text, Font::Text(14), rect(item.x + 12.0, item.y, item.w - 12.0, item.h), Align::Left, color);
    }
    g.pop_opacity();
    g.pop_clip();
}

pub fn height(n: usize) -> f32 {
    bottom(n) + 32.0 + PAD
}

pub fn in_view(n: usize, y: f32) -> bool {
    y >= ROWS_TOP && y < ROWS_TOP + list_height(n)
}

pub fn in_list(c: Control) -> bool {
    matches!(
        c,
        Control::Icon(_) | Control::Edit(_) | Control::Delete(_) | Control::Save(_) | Control::Cancel(_) | Control::Confirm(_) | Control::Keep(_)
    )
}

/// 第 i 行卡片的位置。
fn row_rect(n: usize, i: usize, offset: f32) -> Rect {
    let w = SETTINGS_W - 2.0 * PAD - if n > MAX_ROWS { SCROLLBAR } else { 0.0 };
    rect(PAD, ROWS_TOP + i as f32 * ROW - offset, w, CARD_H)
}

fn row_shown(n: usize, r: Rect) -> bool {
    r.y + r.h > ROWS_TOP && r.y < ROWS_TOP + list_height(n)
}

/// 行里的按钮。
fn row_controls(m: Metrics, r: Rect, i: usize, mode: Mode) -> Vec<(Control, Rect)> {
    let right = r.x + r.w;
    let small = |from_right: f32| rect(right - from_right, r.y + 12.0, 32.0, 32.0);
    match mode {
        Mode::Info => vec![
            (Control::Icon(i), rect(r.x + 7.0, r.y + 10.0, 36.0, 36.0)),
            (Control::Edit(i), small(76.0)),
            (Control::Delete(i), small(40.0)),
        ],
        Mode::Rename => vec![(Control::Save(i), small(76.0)), (Control::Cancel(i), small(40.0))],
        Mode::Confirm => {
            let keep = rect(right - 8.0 - m.keep, r.y + 12.0, m.keep, 32.0);
            let delete = rect(keep.x - 4.0 - m.delete, keep.y, m.delete, 32.0);
            vec![(Control::Confirm(i), delete), (Control::Keep(i), keep)]
        }
    }
}

pub fn controls(m: Metrics, spot: Spot) -> Vec<(Control, Rect)> {
    let n = spot.n;
    let right = SETTINGS_W - PAD;
    let mut v = vec![
        (Control::Back, pages::back_rect()),
        (Control::Startup, rect(right - 52.0, 56.0 + 14.0, 40.0, 20.0)),
        (Control::Every, rect(right - 12.0 - m.every, 108.0 + 8.0, m.every, 32.0)),
    ];
    for i in 0..n {
        let r = row_rect(n, i, spot.list);
        if row_shown(n, r) {
            let mode = spot.editing.filter(|&(row, _)| row == i).map_or(Mode::Info, |(_, mode)| mode);
            v.extend(row_controls(m, r, i, mode));
        }
    }
    v.push((Control::Reload, rect(PAD, bottom(n), 32.0, 32.0)));
    v.push((Control::Quit, rect(right - m.quit, bottom(n), m.quit, 32.0)));
    v
}

/// 改名框：grow 从 0 到 1，由名字所在处展开到整行。
fn box_in(r: Rect, grow: f32) -> Rect {
    let x = 46.0 + (12.0 - 46.0) * grow;
    let w = 48.0 + (r.w - 96.0 - 48.0) * grow;
    rect(r.x + x, r.y + 12.0, w, 32.0)
}

/// 正在改名的行，展开放完、整个框都露着时返回框的位置；真正的输入框只在这时出现。
pub fn name_box(content: &Content, t: f64) -> Option<Rect> {
    let swap = content.rows.editing().filter(|s| s.expanded(t))?;
    let n = content.len();
    let r = row_rect(n, content.index_of(&swap.key)?, content.list_offset(t));
    let b = box_in(r, 1.0);
    (in_view(n, b.y) && in_view(n, b.y + b.h - 1.0)).then_some(b)
}

struct Row<'a> {
    i: usize,
    r: Rect,
    item: &'a Item,
    swap: Option<&'a Swap>,
}

fn row_view(g: &Gfx, theme: &Theme, t: f64, ptr: Pointer, m: Metrics, row: &Row, mode: Mode) {
    let Row { i, r, item, swap } = *row;
    match mode {
        Mode::Info => {
            let text_w = r.w - 138.0;
            g.text(&item.name, Font::Text(14), rect(r.x + 47.0, r.y + 8.0, text_w, 21.5), Align::Left, theme.text);
            g.text(&item.line, Font::Text(12), rect(r.x + 47.0, r.y + 29.5, text_w, 18.5), Align::Left, theme.text2);
        }
        Mode::Rename => {
            if let Some(swap) = swap {
                // 展开途中就显示成全选，和随后盖上来的输入框一致
                name_field(g, theme, box_in(r, swap.grow(t)), &swap.text, swap.to == Mode::Rename);
            }
        }
        Mode::Confirm => {
            let text_w = r.w - 16.0 - 8.0 - m.keep - 4.0 - m.delete - 4.0;
            let question = format!("删除 {}？", item.name);
            g.text(&question, Font::Text(14), rect(r.x + 16.0, r.y, text_w, r.h), Align::Left, theme.text);
        }
    }
    for (id, b) in row_controls(m, r, i, mode) {
        match id {
            Control::Icon(_) => button(g, theme, ptr, id, b, Style::Subtle, item.glyph, 18),
            Control::Edit(_) => button(g, theme, ptr, id, b, Style::Subtle, G_EDIT, 16),
            Control::Delete(_) => button(g, theme, ptr, id, b, Style::Subtle, G_DELETE, 16),
            Control::Save(_) => button(g, theme, ptr, id, b, Style::Subtle, G_OK, 16),
            Control::Cancel(_) => button(g, theme, ptr, id, b, Style::Subtle, G_CANCEL, 16),
            Control::Confirm(_) => push_button(g, theme, ptr, id, b, Style::Accent, "删除"),
            Control::Keep(_) => push_button(g, theme, ptr, id, b, Style::Standard, "取消"),
            _ => {}
        }
    }
}

/// 改名框的样子；真正的输入框出现后盖在文字那一块上。
fn name_field(g: &Gfx, theme: &Theme, b: Rect, text: &str, selected: bool) {
    let inner = b.inset(0.5);
    g.fill_round(inner, RADIUS, theme.control);
    g.stroke_round(inner, RADIUS, 1.0, theme.border);
    g.push_clip(rect(b.x, b.y + b.h - 2.0, b.w, 2.0));
    g.fill_round(b, RADIUS, theme.accent);
    g.pop_clip();
    let area = rect(b.x + 8.0, b.y, (b.w - 16.0).max(0.0), b.h);
    let mut ink = theme.text;
    if selected {
        // 和随后出现的输入框用同一种选中颜色，换上去时不跳色
        let w = g.measure(text, Font::Text(14)).min(area.w);
        g.fill_round(rect(area.x, b.y + 7.0, w, 18.0), 0.0, theme.highlight);
        ink = crate::theme::rgb(255, 255, 255);
    }
    g.text(text, Font::Text(14), area, Align::Left, ink);
}

pub fn draw(g: &Gfx, theme: &Theme, t: f64, ptr: Pointer, m: Metrics, content: &Content) {
    let model = &content.model;
    let n = content.len();
    let width = SETTINGS_W - 2.0 * PAD;
    for (label, y) in [("开机自启", 56.0), ("自动刷新", 108.0)] {
        pages::card(g, theme, rect(PAD, y, width, 48.0));
        g.text(label, Font::Text(14), rect(32.0, y, 200.0, 48.0), Align::Left, theme.text);
    }
    g.text("设备", Font::Bold(14), rect(PAD, 172.0, 200.0, 19.0), Align::Left, theme.text);
    g.text(&model.stamp, Font::Text(12), rect(52.0, bottom(n), 200.0, 32.0), Align::Left, theme.text2);
    if n == 0 {
        let line = rect(PAD, ROWS_TOP, width, 18.5);
        g.text("插入无线接收器后，会询问是否添加", Font::Text(12), line, Align::Left, theme.text2);
    }

    let offset = content.list_offset(t);
    let scrolls = n > MAX_ROWS;
    if scrolls {
        g.push_clip(rect(0.0, ROWS_TOP, SETTINGS_W, list_height(n)));
    }
    for (i, item) in model.items.iter().enumerate() {
        let r = row_rect(n, i, offset);
        if !row_shown(n, r) {
            continue;
        }
        pages::card(g, theme, r);
        let swap = content.rows.of(&item.key);
        let row = Row { i, r, item, swap };
        let Some(s) = swap else {
            row_view(g, theme, t, ptr, m, &row, Mode::Info);
            continue;
        };
        let (out, shown) = s.alphas(t);
        // 正在退场的内容不响应指针
        for (mode, a, ptr) in [(s.from, out, Pointer::default()), (s.to, shown, ptr)] {
            if a > 0.0 {
                g.push_opacity(r, a);
                row_view(g, theme, t, ptr, m, &row, mode);
                g.pop_opacity();
            }
        }
    }
    if scrolls {
        g.pop_clip();
        let area = list_height(n);
        let total = n as f32 * ROW - 4.0;
        let thumb = (area * area / total).max(24.0);
        let room = (n - MAX_ROWS) as f32 * ROW;
        let y = ROWS_TOP + (area - thumb) * offset / room;
        g.fill_round(rect(SETTINGS_W - PAD - SCROLLBAR / 2.0, y, SCROLLBAR, thumb), SCROLLBAR / 2.0, theme.text3);
    }

    for (id, r) in pages::controls(Kind::Settings, m, content.spot(t)) {
        match id {
            Control::Back => pages::header(g, theme, ptr, r, "设置"),
            Control::Startup => toggle(g, theme, ptr, r, model.startup, content.knob.at(t) as f32),
            Control::Every => {
                let ink = button_face(g, theme, ptr, id, r, Style::Standard);
                let text = rect(r.x + 11.0, r.y, r.w - 11.0, r.h);
                g.text(&model.every, Font::Text(14), text, Align::Left, ink);
                g.text(G_DOWN, Font::Icon(10), rect(r.x, r.y, r.w - 11.0, r.h), Align::Right, ink);
            }
            Control::Reload => button(g, theme, ptr, id, r, Style::Subtle, G_REFRESH, 16),
            Control::Quit => push_button(g, theme, ptr, id, r, Style::Standard, "退出"),
            _ => {}
        }
    }
    let open = content.menu.at(t) as f32;
    if open > 0.0 {
        draw_menu(g, theme, ptr, m, model.interval, open);
    }
}

/// Windows 11 开关；knob 从 0（关）到 1（开）。
fn toggle(g: &Gfx, theme: &Theme, ptr: Pointer, r: Rect, on: bool, knob: f32) {
    let inner = r.inset(0.5);
    let d = if ptr.hover == Some(Control::Startup) { 14.0 } else { 12.0 };
    let dot = if on {
        g.fill_round(inner, inner.h / 2.0, theme.accent);
        theme.on_accent
    } else {
        g.fill_round(inner, inner.h / 2.0, theme.press);
        g.stroke_round(inner, inner.h / 2.0, 1.0, theme.text3);
        theme.text2
    };
    g.fill_circle(r.x + 10.0 + 20.0 * knob, r.y + 10.0, d / 2.0, dot);
}
