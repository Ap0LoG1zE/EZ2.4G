//! 设置页里一行的改名、删除确认：状态和切换动画的时间线。只有数据，不画图，方便单独测试。
//! 状态按设备 key 记，后台刷新换了数据、行号变了都不受影响。

use crate::anim::{DECELERATE, SOFT, STANDARD, progress};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Info,
    Rename,
    Confirm,
}

/// 旧内容淡出
const OUT_MS: f64 = 200.0;
/// 新内容晚一点开始淡入
const IN_AT: f64 = 150.0;
const IN_MS: f64 = 260.0;
/// 改名框展开
const GROW_MS: f64 = 520.0;

#[derive(Clone, Debug)]
pub struct Swap {
    pub key: String,
    pub from: Mode,
    pub to: Mode,
    t0: f64,
    /// 切换那一刻改名框展开到了多少
    v0: f64,
    /// 改名框里的文字；真正的输入框不在时由 D2D 画它
    pub text: String,
}

impl Swap {
    /// (旧内容, 新内容) 的不透明度。
    pub fn alphas(&self, t: f64) -> (f32, f32) {
        let out = 1.0 - progress(t, self.t0, OUT_MS, STANDARD);
        let shown = progress(t, self.t0 + IN_AT, IN_MS, DECELERATE);
        (out as f32, shown as f32)
    }

    /// 改名框从名字所在处（0）到占满整行（1）。
    pub fn grow(&self, t: f64) -> f32 {
        let v = match self.to {
            Mode::Rename => progress(t, self.t0 + IN_AT, GROW_MS, SOFT),
            _ => self.v0 * (1.0 - progress(t, self.t0, OUT_MS, STANDARD)),
        };
        v as f32
    }

    /// 展开动画放完了，可以换上真正的输入框。
    pub fn expanded(&self, t: f64) -> bool {
        self.to == Mode::Rename && t >= self.t0 + IN_AT + GROW_MS
    }

    fn done(&self, t: f64) -> bool {
        match self.to {
            Mode::Rename => self.expanded(t),
            _ => t >= self.t0 + IN_AT + IN_MS,
        }
    }
}

/// 正在编辑的行，加上正在变回普通样子的行。
#[derive(Default)]
pub struct Rows {
    swaps: Vec<Swap>,
}

impl Rows {
    pub fn of(&self, key: &str) -> Option<&Swap> {
        self.swaps.iter().find(|s| s.key == key)
    }

    /// 正在改名或确认删除的那一行；同一时间只有一行。
    pub fn editing(&self) -> Option<&Swap> {
        self.swaps.iter().find(|s| s.to != Mode::Info)
    }

    /// 开始编辑一行，别的行先变回去。name 是改名框里一开始的文字。
    pub fn begin(&mut self, key: &str, mode: Mode, name: &str, t: f64) {
        self.cancel(t);
        self.swaps.retain(|s| s.key != key);
        self.swaps.push(Swap { key: key.into(), from: Mode::Info, to: mode, t0: t, v0: 0.0, text: name.into() });
    }

    /// 放弃编辑，从当前画面接着变回去。
    pub fn cancel(&mut self, t: f64) {
        for s in self.swaps.iter_mut().filter(|s| s.to != Mode::Info) {
            let v0 = if s.to == Mode::Rename { f64::from(s.grow(t)) } else { 0.0 };
            (s.from, s.to, s.t0, s.v0) = (s.to, Mode::Info, t, v0);
        }
    }

    pub fn set_text(&mut self, text: String) {
        if let Some(s) = self.swaps.iter_mut().find(|s| s.to == Mode::Rename) {
            s.text = text;
        }
    }

    /// 设备没了，它的编辑也没了。
    pub fn retain(&mut self, alive: impl Fn(&str) -> bool) {
        self.swaps.retain(|s| alive(&s.key));
    }

    pub fn clear(&mut self) {
        self.swaps.clear();
    }

    pub fn settled(&self, t: f64) -> bool {
        self.swaps.iter().all(|s| s.done(t))
    }

    /// 变回去的行放完动画就不用再记着了。
    pub fn prune(&mut self, t: f64) {
        self.swaps.retain(|s| s.to != Mode::Info || !s.done(t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_row_edits_at_a_time() {
        let mut rows = Rows::default();
        rows.begin("a", Mode::Rename, "甲", 0.0);
        assert!(!rows.editing().unwrap().expanded(600.0));
        assert!(rows.editing().unwrap().expanded(670.0));
        rows.begin("b", Mode::Confirm, "乙", 1000.0);
        let e = rows.editing().unwrap();
        assert_eq!((e.key.as_str(), e.to), ("b", Mode::Confirm));
        let a = rows.of("a").unwrap();
        assert_eq!((a.from, a.to, a.grow(1000.0)), (Mode::Rename, Mode::Info, 1.0));
        rows.prune(2000.0);
        assert!(rows.of("a").is_none());
        assert!(rows.of("b").is_some());
    }

    #[test]
    fn cancel_midway_shrinks_from_where_it_was() {
        let mut rows = Rows::default();
        rows.begin("a", Mode::Rename, "甲", 0.0);
        let before = rows.of("a").unwrap().grow(300.0);
        assert!(before > 0.0 && before < 1.0);
        rows.cancel(300.0);
        let s = rows.of("a").unwrap();
        assert_eq!(s.grow(300.0), before);
        assert_eq!(s.grow(500.0), 0.0);
        assert!(rows.editing().is_none());
        assert!(!rows.settled(500.0));
        assert!(rows.settled(710.0));
    }

    #[test]
    fn a_vanished_device_ends_its_edit_and_other_rows_stay() {
        let mut rows = Rows::default();
        rows.begin("a", Mode::Rename, "甲", 0.0);
        rows.set_text("打了一半".into());
        rows.retain(|k| k != "b");
        assert_eq!(rows.editing().unwrap().text, "打了一半");
        rows.retain(|k| k != "a");
        assert!(rows.editing().is_none());
        assert!(rows.settled(0.0));
    }
}
