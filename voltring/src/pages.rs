//! 页面的公共部分（内容状态、尺寸、命中、按钮样式）和主页面。坐标是 96 DPI 下的逻辑像素。

use crate::{
    anim::{CELL_AT, CELL_GAP, CELL_MS, DECELERATE, SWEEP_MS, Track, progress},
    app::Pending,
    dialogs,
    gfx::{Align, Font, Gfx, Rect, rect},
    rows::{Mode, Rows},
    settings::{self, MAX_ROWS, ROW},
    theme::{Color, Theme, level_color},
    view::{Item, Model},
};

pub const PAD: f32 = 16.0;
const BAR: f32 = 64.0;
const CELL: f32 = 80.0;
const NAME_W: f32 = 70.0;
const RING: f32 = 32.0;
const STROKE: f32 = 3.5;
const ACTIONS: f32 = 44.0;
pub const RADIUS: f32 = 4.0;
pub const SETTINGS_W: f32 = 360.0;
/// 主页面最多并排几台，再多用滚轮
const MAX_CELLS: usize = 6;
const EMPTY_W: f32 = 176.0;
const SCROLL_MS: f64 = 250.0;
const MENU_MS: f64 = 150.0;
const MENU_OUT_MS: f64 = 100.0;
const KNOB_MS: f64 = 160.0;

const G_MORE: &str = "\u{E712}";
const G_BACK: &str = "\u{E72B}";
const G_BOLT: &str = "\u{E945}";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Main,
    Settings,
    /// 给一台设备选图标
    Icons,
    /// 询问要不要添加新设备
    Add,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    More,
    Back,
    Startup,
    Every,
    Icon(usize),
    Edit(usize),
    Delete(usize),
    Save(usize),
    Cancel(usize),
    /// 确认删除
    Confirm(usize),
    /// 不删了
    Keep(usize),
    Reload,
    Quit,
    /// 格子页的第几个
    Tile(usize),
    /// 刷新间隔下拉里的第几项
    Pick(usize),
    Yes,
    No,
}

/// 依赖字体测量的按钮宽度。
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub every: f32,
    pub quit: f32,
    pub delete: f32,
    pub keep: f32,
}

impl Default for Metrics {
    fn default() -> Self {
        Metrics { every: 82.0, quit: 52.0, delete: 52.0, keep: 52.0 }
    }
}

impl Metrics {
    pub fn measure(g: &Gfx, every: &str) -> Self {
        let text = |s: &str| g.measure(s, Font::Text(14));
        Metrics {
            every: (text(every) + 44.0).round(),
            quit: (text("退出") + 24.0).round(),
            delete: (text("删除") + 24.0).round(),
            keep: (text("取消") + 24.0).round(),
        }
    }
}

/// 决定哪些地方可点的那部分页面状态。
#[derive(Clone, Copy, Debug, Default)]
pub struct Spot {
    pub n: usize,
    /// 设置页列表滚动了多少
    pub list: f32,
    /// 正在编辑第几行
    pub editing: Option<(usize, Mode)>,
    /// 刷新间隔的下拉开着
    pub menu: bool,
}

/// 页面内容：数据加上正在进行的动画和滚动位置。
pub struct Content {
    pub model: Model,
    /// 每台设备圆环当前扫到的电量，和 model.items 一一对应
    levels: Vec<Track>,
    /// 主页面横向滚动
    scroll: Track,
    /// 设置页列表纵向滚动
    list: Track,
    /// 设置页的行内编辑
    pub rows: Rows,
    /// 开关旋钮的位置，0 关 1 开
    pub knob: Track,
    /// 选图标页在给哪台设备选
    pub icon_key: String,
    pub menu_open: bool,
    /// 下拉展开的程度
    pub menu: Track,
}

impl Content {
    pub fn new(model: Model) -> Self {
        let levels = model.items.iter().map(|d| Track::fixed(target(d))).collect();
        let knob = Track::fixed(f64::from(u8::from(model.startup)));
        let (scroll, list) = (Track::fixed(0.0), Track::fixed(0.0));
        let menu = Track::fixed(0.0);
        Content { model, levels, scroll, list, rows: Rows::default(), knob, icon_key: String::new(), menu_open: false, menu }
    }

    /// 打开浮层时回到开头，圆环直接用最新的电量。
    pub fn reset(&mut self) {
        *self = Content::new(self.model.clone());
    }

    /// 换上新数据；电量变了的圆环从当前位置扫过去。
    pub fn set(&mut self, model: Model, t: f64) {
        self.levels = model
            .items
            .iter()
            .map(|d| {
                let to = target(d);
                match self.model.items.iter().position(|old| old.key == d.key) {
                    Some(i) if self.levels[i].b != to => Track::new(self.levels[i].at(t), to, t, SWEEP_MS, DECELERATE),
                    Some(i) => self.levels[i],
                    None => Track::fixed(to),
                }
            })
            .collect();
        if model.startup != self.model.startup {
            self.knob = Track::new(self.knob.at(t), f64::from(u8::from(model.startup)), t, KNOB_MS, DECELERATE);
        }
        self.model = model;
        let items = &self.model.items;
        self.rows.retain(|key| items.iter().any(|d| d.key == key));
        // 设备少了就别停在滚出去的位置
        for (track, room) in [(&mut self.scroll, room_x(self.model.items.len())), (&mut self.list, room_y(self.model.items.len()))] {
            if track.b > room {
                *track = Track::fixed(room);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.model.items.len()
    }

    pub fn index_of(&self, key: &str) -> Option<usize> {
        self.model.items.iter().position(|d| d.key == key)
    }

    pub fn spot(&self, t: f64) -> Spot {
        let editing = self.rows.editing().and_then(|s| Some((self.index_of(&s.key)?, s.to)));
        Spot { n: self.len(), list: self.list_offset(t), editing, menu: self.menu_open }
    }

    pub fn set_menu(&mut self, open: bool, t: f64) {
        if open != self.menu_open {
            self.menu_open = open;
            let (to, ms) = if open { (1.0, MENU_MS) } else { (0.0, MENU_OUT_MS) };
            self.menu = Track::new(self.menu.at(t), to, t, ms, DECELERATE);
        }
    }

    /// 滚轮：down 表示向下滚。返回是否动了。
    pub fn wheel(&mut self, kind: Kind, down: bool, t: f64) -> bool {
        if self.menu_open {
            return false;
        }
        let n = self.len();
        let (track, step, room) = match kind {
            Kind::Main => (&mut self.scroll, f64::from(CELL), room_x(n)),
            Kind::Settings => (&mut self.list, f64::from(ROW), room_y(n)),
            _ => return false,
        };
        let to = (track.b + if down { step } else { -step }).clamp(0.0, room);
        if to == track.b {
            return false;
        }
        *track = Track::new(track.at(t), to, t, SCROLL_MS, DECELERATE);
        true
    }

    pub fn list_offset(&self, t: f64) -> f32 {
        self.list.at(t) as f32
    }

    fn settled(&self, t: f64) -> bool {
        let tracks = self.levels.iter().chain([&self.scroll, &self.list, &self.knob, &self.menu]);
        self.rows.settled(t) && tracks.into_iter().all(|k| k.done(t))
    }
}

fn target(d: &Item) -> f64 {
    f64::from(d.level.unwrap_or(0))
}

fn room_x(n: usize) -> f64 {
    n.saturating_sub(MAX_CELLS) as f64 * f64::from(CELL)
}

fn room_y(n: usize) -> f64 {
    n.saturating_sub(MAX_ROWS) as f64 * f64::from(ROW)
}

fn cells_width(n: usize) -> f32 {
    if n == 0 { EMPTY_W } else { n.min(MAX_CELLS) as f32 * CELL }
}

pub fn size(kind: Kind, n: usize) -> (f32, f32) {
    match kind {
        Kind::Main => (12.0 + cells_width(n) + ACTIONS, BAR),
        Kind::Settings => (SETTINGS_W, settings::height(n)),
        Kind::Icons | Kind::Add => dialogs::size(kind),
    }
}

/// 可点的区域。列表滚动时只返回露出来的部分。
pub fn controls(kind: Kind, m: Metrics, spot: Spot) -> Vec<(Control, Rect)> {
    match kind {
        Kind::Main => {
            let x = size(kind, spot.n).0 - ACTIONS + (ACTIONS - 32.0) / 2.0;
            vec![(Control::More, rect(x, (BAR - 32.0) / 2.0, 32.0, 32.0))]
        }
        Kind::Settings => settings::controls(m, spot),
        Kind::Icons | Kind::Add => dialogs::controls(kind),
    }
}

pub fn hit(kind: Kind, m: Metrics, spot: Spot, x: f32, y: f32) -> Option<Control> {
    // 下拉开着时，它下面的东西点不到
    if kind == Kind::Settings && spot.menu {
        return settings::menu_controls(m).into_iter().find(|(_, r)| r.contains(x, y)).map(|(c, _)| c);
    }
    let shown = kind != Kind::Settings || settings::in_view(spot.n, y);
    controls(kind, m, spot).into_iter().find(|&(c, r)| r.contains(x, y) && (shown || !settings::in_list(c))).map(|(c, _)| c)
}

/// 主页面上第 i 台设备露出来的那一块，悬停提示用。
pub fn cell_rect(content: &Content, i: usize, t: f64) -> Option<Rect> {
    let width = cells_width(content.len());
    let x = 12.0 + i as f32 * CELL - content.scroll.at(t) as f32;
    let (left, right) = (x.max(12.0), (x + CELL).min(12.0 + width));
    (right > left).then_some(rect(left, 0.0, right - left, BAR))
}

#[derive(Clone, Debug)]
pub struct Page {
    pub kind: Kind,
    /// 入场动画起点
    pub t0: f64,
    /// 询问页在问哪一台；换下一台时旧页面还要照着原来的画
    pub ask: Option<Pending>,
}

/// 绘制时的指针状态。
#[derive(Clone, Copy, Default)]
pub struct Pointer {
    pub hover: Option<Control>,
    pub down: Option<Control>,
}

impl Page {
    pub fn settled(&self, t: f64, content: &Content) -> bool {
        let shown = content.len().min(MAX_CELLS);
        let entered = self.kind != Kind::Main || t > self.t0 + CELL_AT + (shown + 1) as f64 * CELL_GAP + SWEEP_MS;
        entered && content.settled(t)
    }

    pub fn draw(&self, g: &Gfx, theme: &Theme, t: f64, ptr: Pointer, m: Metrics, content: &Content) {
        match self.kind {
            Kind::Main => self.draw_main(g, theme, t, ptr, m, content),
            Kind::Settings => settings::draw(g, theme, t, ptr, m, content),
            Kind::Icons => dialogs::draw_icons(g, theme, ptr, content),
            Kind::Add => dialogs::draw_add(g, theme, ptr, self.ask.as_ref()),
        }
    }

    fn draw_main(&self, g: &Gfx, theme: &Theme, t: f64, ptr: Pointer, m: Metrics, content: &Content) {
        let n = content.len();
        let width = cells_width(n);
        if n == 0 {
            let a = progress(t, self.t0 + CELL_AT, CELL_MS, DECELERATE) as f32;
            if a > 0.0 {
                let area = rect(12.0, 0.0, width - 12.0, BAR);
                g.text("插入无线接收器来添加设备", Font::Text(12), area, Align::Left, faded(theme.text2, a));
            }
        }
        let scrolls = n > MAX_CELLS;
        if scrolls {
            g.push_clip(rect(12.0, 0.0, width, BAR));
        }
        let offset = content.scroll.at(t) as f32;
        for (i, d) in content.model.items.iter().enumerate() {
            let x = 12.0 + i as f32 * CELL - offset;
            if x <= -CELL || x >= 12.0 + width {
                continue;
            }
            let at = self.t0 + CELL_AT + i.min(MAX_CELLS) as f64 * CELL_GAP;
            let a = progress(t, at, CELL_MS, DECELERATE) as f32;
            if a > 0.0 {
                let sweep = content.levels[i].at(t) as f32 * progress(t, at + 60.0, SWEEP_MS, DECELERATE) as f32;
                cell(g, theme, d, x, a, sweep);
            }
        }
        if scrolls {
            g.pop_clip();
        }

        let a = progress(t, self.t0 + CELL_AT + n.min(MAX_CELLS) as f64 * CELL_GAP, CELL_MS, DECELERATE) as f32;
        if a <= 0.0 {
            return;
        }
        let x = size(self.kind, n).0 - ACTIONS - 0.5;
        let h = (BAR - 24.0) * a;
        g.line((x, BAR / 2.0 - h / 2.0), (x, BAR / 2.0 + h / 2.0), 1.0, faded(theme.divider, a));
        let (id, r) = controls(self.kind, m, content.spot(t))[0];
        g.push_opacity(r, a);
        button(g, theme, ptr, id, r, Style::Subtle, G_MORE, 16);
        g.pop_opacity();
    }
}

pub fn faded(c: Color, a: f32) -> Color {
    c.alpha(f32::from(c.a) / 255.0 * a)
}

/// 一台设备：圆环包住图标，下面是名字。a 是入场透明度。
fn cell(g: &Gfx, theme: &Theme, d: &Item, x: f32, a: f32, sweep: f32) {
    let fade = |c| faded(c, a);
    let dy = (1.0 - a) * 12.0;
    let (cx, cy, r) = (x + CELL / 2.0, 8.0 + RING / 2.0 + dy, (RING - STROKE) / 2.0);
    g.stroke_circle(cx, cy, r, STROKE, fade(theme.track));
    let color = level_color(d.level.unwrap_or(0), theme.light);
    if d.level.is_some() && sweep > 0.0 {
        let arc = if d.stale { color.alpha(0.5) } else { color };
        g.arc(cx, cy, r, sweep / 100.0, STROKE, fade(arc));
    }
    let icon = if d.live() { theme.text2 } else { theme.text3 };
    g.text(d.glyph, Font::Icon(14), rect(cx - r, cy - r, 2.0 * r, 2.0 * r), Align::Center, fade(icon));

    // 正在充电时名字前加闪电
    let bolt = if d.charging { 12.0 } else { 0.0 };
    let width = g.measure(&d.name, Font::Text(11)).min(NAME_W - bolt);
    let left = cx - (width + bolt) / 2.0;
    let top = 8.0 + RING + 2.0 + dy;
    if d.charging {
        g.text(G_BOLT, Font::Icon(10), rect(left, top, bolt, 16.0), Align::Left, fade(color));
    }
    let ink = if d.live() {
        theme.text
    } else {
        theme.text3
    };
    g.text(&d.name, Font::Text(11), rect(left + bolt, top, width + 0.5, 16.0), Align::Left, fade(ink));
}

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Subtle,
    Standard,
    Accent,
}

/// Fluent 按钮的底色和边框，返回文字颜色。
pub fn button_face(g: &Gfx, theme: &Theme, ptr: Pointer, id: Control, r: Rect, style: Style) -> Color {
    let down = ptr.down == Some(id);
    // 按下后移出去，恢复普通样子
    let down = down && ptr.hover == Some(id);
    let hot = ptr.hover == Some(id);
    let inner = r.inset(0.5);
    let fill = if down { Some(theme.press) } else if hot { Some(theme.hover) } else { None };
    match style {
        Style::Subtle => {
            if let Some(c) = fill {
                g.fill_round(inner, RADIUS, c);
            }
        }
        Style::Standard => {
            g.fill_round(inner, RADIUS, fill.unwrap_or(theme.control));
            g.stroke_round(inner, RADIUS, 1.0, theme.border);
        }
        Style::Accent => {
            let a = if down { 0.8 } else if hot { 0.9 } else { 1.0 };
            g.fill_round(inner, RADIUS, theme.accent.alpha(a));
            return theme.on_accent;
        }
    }
    if down { theme.text2 } else { theme.text }
}

#[allow(clippy::too_many_arguments)]
pub fn button(g: &Gfx, theme: &Theme, ptr: Pointer, id: Control, r: Rect, style: Style, glyph: &str, px: u8) {
    let ink = button_face(g, theme, ptr, id, r, style);
    g.text(glyph, Font::Icon(px), r, Align::Center, ink);
}

/// 文字按钮。
pub fn push_button(g: &Gfx, theme: &Theme, ptr: Pointer, id: Control, r: Rect, style: Style, label: &str) {
    let ink = button_face(g, theme, ptr, id, r, style);
    g.text(label, Font::Text(14), r, Align::Center, ink);
}

pub fn card(g: &Gfx, theme: &Theme, r: Rect) {
    let inner = r.inset(0.5);
    g.fill_round(inner, RADIUS, theme.card);
    g.stroke_round(inner, RADIUS, 1.0, theme.border);
}

/// 二级页的返回按钮和标题。
pub fn header(g: &Gfx, theme: &Theme, ptr: Pointer, back: Rect, title: &str) {
    button(g, theme, ptr, Control::Back, back, Style::Subtle, G_BACK, 16);
    g.text(title, Font::Bold(14), rect(56.0, 12.0, 200.0, 32.0), Align::Left, theme.text);
}

pub fn back_rect() -> Rect {
    rect(PAD, 12.0, 32.0, 32.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_test() {
        let m = Metrics::default();
        let three = Spot { n: 3, ..Spot::default() };
        assert_eq!(hit(Kind::Main, m, three, 274.0, 32.0), Some(Control::More));
        assert_eq!(hit(Kind::Main, m, three, 40.0, 32.0), None);
        assert_eq!(hit(Kind::Settings, m, three, 32.0, 28.0), Some(Control::Back));
        assert_eq!(hit(Kind::Settings, m, three, 320.0, 403.0), Some(Control::Quit));
        assert_eq!(hit(Kind::Settings, m, three, 284.0, 287.0), Some(Control::Edit(1)));
        assert_eq!(hit(Kind::Settings, m, three, 180.0, 90.0), None);
    }

    #[test]
    fn editing_row_swaps_its_buttons() {
        let m = Metrics::default();
        let spot = |mode| Spot { n: 3, list: 0.0, editing: Some((1, mode)), menu: false };
        // 改名：对勾和叉占原来改名、删除两个按钮的位置
        assert_eq!(hit(Kind::Settings, m, spot(Mode::Rename), 284.0, 287.0), Some(Control::Save(1)));
        assert_eq!(hit(Kind::Settings, m, spot(Mode::Rename), 320.0, 287.0), Some(Control::Cancel(1)));
        assert_eq!(hit(Kind::Settings, m, spot(Mode::Rename), 40.0, 287.0), None);
        // 确认删除：和 Python 版量出来的位置一致
        let found = controls(Kind::Settings, m, spot(Mode::Confirm));
        let of = |c| found.iter().find(|(k, _)| *k == c).map(|(_, r)| *r).unwrap();
        assert_eq!(of(Control::Confirm(1)), rect(228.0, 271.0, 52.0, 32.0));
        assert_eq!(of(Control::Keep(1)), rect(284.0, 271.0, 52.0, 32.0));
        // 别的行不受影响
        assert_eq!(hit(Kind::Settings, m, spot(Mode::Confirm), 284.0, 227.0), Some(Control::Edit(0)));
    }

    #[test]
    fn new_pages_match_the_original_layout() {
        let m = Metrics::default();
        let none = Spot::default();
        assert_eq!(size(Kind::Icons, 3), (360.0, 283.0));
        assert_eq!(size(Kind::Add, 3), (320.0, 131.0));
        assert_eq!(hit(Kind::Icons, m, none, 300.0, 220.0), Some(Control::Tile(5)));
        assert_eq!(hit(Kind::Icons, m, none, 30.0, 110.0), Some(Control::Tile(0)));
        assert_eq!(hit(Kind::Icons, m, none, 30.0, 20.0), Some(Control::Back));
        assert_eq!(hit(Kind::Add, m, none, 20.0, 90.0), Some(Control::Yes));
        assert_eq!(hit(Kind::Add, m, none, 300.0, 110.0), Some(Control::No));
        assert_eq!(hit(Kind::Add, m, none, 160.0, 90.0), None);
    }

    #[test]
    fn interval_menu_hides_what_is_under_it() {
        let m = Metrics::default();
        let open = Spot { n: 3, menu: true, ..Spot::default() };
        assert_eq!(hit(Kind::Settings, m, open, 300.0, 132.0), Some(Control::Every));
        for i in 0..6 {
            let y = 170.0 + i as f32 * 32.0;
            assert_eq!(hit(Kind::Settings, m, open, 300.0, y), Some(Control::Pick(i)));
        }
        // 菜单旁边的行和菜单外的退出按钮都点不到
        assert_eq!(hit(Kind::Settings, m, open, 40.0, 227.0), None);
        assert_eq!(hit(Kind::Settings, m, open, 320.0, 403.0), None);
        assert!(settings::menu_height(m) > size(Kind::Settings, 1).1);
        assert!(settings::menu_height(m) < size(Kind::Settings, 3).1);
    }

    #[test]
    fn page_sizes_match_original() {
        assert_eq!(size(Kind::Main, 3), (296.0, 64.0));
        assert_eq!(size(Kind::Settings, 3), (360.0, 435.0));
    }

    #[test]
    fn size_follows_device_count() {
        assert_eq!(size(Kind::Main, 0), (232.0, 64.0));
        assert_eq!(size(Kind::Main, 1).0, 136.0);
        assert_eq!(size(Kind::Main, 6), size(Kind::Main, 20));
        assert_eq!(size(Kind::Settings, 0), size(Kind::Settings, 1));
        assert_eq!(size(Kind::Settings, 4), size(Kind::Settings, 20));
    }

    #[test]
    fn wheel_stops_at_both_ends() {
        let mut model = Model::demo(String::new());
        model.items = (0..8).map(|i| Item { key: i.to_string(), ..model.items[0].clone() }).collect();
        let mut content = Content::new(model);
        assert!(!content.wheel(Kind::Main, false, 0.0));
        assert!(content.wheel(Kind::Main, true, 0.0));
        assert!(content.wheel(Kind::Main, true, 1000.0));
        assert!(!content.wheel(Kind::Main, true, 2000.0));
        // 滚出去的行点不到
        let m = Metrics::default();
        let scrolled = Spot { n: 8, list: 60.0, editing: None, menu: false };
        assert_eq!(hit(Kind::Settings, m, scrolled, 30.0, 190.0), None);
        assert_eq!(hit(Kind::Settings, m, scrolled, 30.0, 220.0), Some(Control::Icon(1)));
    }
}
