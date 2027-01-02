//! 界面要显示什么：从读数（或演示数据）整理出来的纯数据。

use crate::{
    app::{Pending, Snapshot},
    hid::local_time,
    read::Reading,
};

const G_MOUSE: &str = "\u{E962}";
const G_KEYBOARD: &str = "\u{E92E}";
const G_HEADSET: &str = "\u{E7F6}";
const G_GAMEPAD: &str = "\u{E7FC}";
pub const G_DEVICE: &str = "\u{E88E}";
/// 托盘最多放几个图标
const TRAY_ICONS: usize = 4;
const EMPTY_TIP: &str = "Voltring · 没有已连接的设备";

/// 自动刷新的可选项（秒）。
pub const INTERVALS: [(u32, &str); 6] =
    [(30, "30 秒"), (60, "1 分钟"), (120, "2 分钟"), (300, "5 分钟"), (600, "10 分钟"), (1800, "30 分钟")];

pub fn glyph(kind: &str) -> &'static str {
    match kind {
        "mouse" => G_MOUSE,
        "keyboard" => G_KEYBOARD,
        "headset" => G_HEADSET,
        "gamepad" => G_GAMEPAD,
        _ => G_DEVICE,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub key: String,
    pub name: String,
    pub glyph: &'static str,
    /// None：没有可显示的电量
    pub level: Option<u8>,
    /// 显示的是上次的电量
    pub stale: bool,
    pub charging: bool,
    /// 设置页第二行
    pub line: String,
    /// 主页面的悬停提示
    pub tip: String,
    /// 用户手动选的类别；空串表示自动识别
    pub chosen: String,
}

impl Item {
    /// 本次读到了值
    pub fn live(&self) -> bool {
        self.level.is_some() && !self.stale
    }

    fn of(key: &str, r: &Reading) -> Item {
        let unknown = r.status == "unknown_proto" && r.present;
        let state = if unknown && r.detail.starts_with("协议未知") {
            "协议未知"
        } else if r.stale || !r.ok {
            r.detail.split(" · ").next().unwrap_or_default()
        } else if r.status == "charging" {
            "充电中"
        } else {
            &r.source
        };
        Item {
            key: key.into(),
            name: r.name.clone(),
            glyph: glyph(&r.kind),
            level: r.level.filter(|_| r.ok).map(|l| l.clamp(0, 100) as u8),
            stale: r.stale,
            charging: r.charging(),
            line: format!("{:04X}:{:04X} · {state}", r.vid, r.pid),
            tip: tip(r, unknown),
            chosen: String::new(),
        }
    }
}

fn tip(r: &Reading, unknown: bool) -> String {
    let second = if r.stale {
        r.detail.clone()
    } else if let (true, Some(level)) = (r.ok, r.level) {
        let state = match r.status.as_str() {
            "charging" => "充电中 · ",
            "full" => "已充满 · ",
            _ => "",
        };
        let (h, m, _) = local_time(r.ts);
        format!("{level}% · {state}更新于 {h:02}:{m:02}")
    } else if unknown {
        "还不认识它的电量协议".into()
    } else {
        r.detail.clone()
    };
    format!("{}\n{second}", r.name)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub items: Vec<Item>,
    /// 设置页左下角
    pub stamp: String,
    /// 开机自启开关
    pub startup: bool,
    /// 自动刷新间隔
    pub every: String,
    pub interval: u32,
    /// 正在问要不要添加的设备
    pub ask: Option<Pending>,
}

impl Model {
    /// 截图、测速用的固定数据。
    pub fn demo(stamp: String) -> Model {
        let item = |name: &str, level, glyph, id: &str| Item {
            key: id.into(),
            name: name.into(),
            glyph,
            level: Some(level),
            stale: false,
            charging: false,
            line: format!("{id} · 内置协议"),
            tip: format!("{name}\n{level}% · 更新于 10:24"),
            chosen: String::new(),
        };
        Model {
            items: vec![
                item("无线鼠标", 82, G_MOUSE, "1111:0001"),
                item("无线键盘", 46, G_KEYBOARD, "1111:0002"),
                item("游戏耳机", 24, G_HEADSET, "1111:0003"),
            ],
            stamp,
            startup: true,
            every: interval_text(60),
            interval: 60,
            ask: None,
        }
    }

    /// 开机自启开关由调用方填。
    pub fn live(snapshot: &Snapshot, interval: u32) -> Model {
        let Snapshot { readings, refreshing, devices, pending } = snapshot;
        let latest = readings.iter().filter(|(_, r)| r.ok && !r.stale).map(|(_, r)| r.ts).max_by(f64::total_cmp);
        let stamp = match latest {
            _ if *refreshing => "正在刷新…".into(),
            Some(ts) => {
                let (h, m, s) = local_time(ts);
                format!("更新于 {h:02}:{m:02}:{s:02}")
            }
            None => "没有设备应答".into(),
        };
        Model {
            items: readings
                .iter()
                .map(|(k, r)| {
                    let chosen = devices.iter().find(|d| d.key() == *k).and_then(|d| d.kind.clone());
                    Item { chosen: chosen.unwrap_or_default(), ..Item::of(k, r) }
                })
                .collect(),
            stamp,
            startup: false,
            every: interval_text(interval),
            interval,
            ask: pending.first().cloned(),
        }
    }
}

pub fn interval_text(seconds: u32) -> String {
    if seconds.is_multiple_of(60) { format!("{} 分钟", seconds / 60) } else { format!("{seconds} 秒") }
}

/// 一个托盘图标。
#[derive(Clone, Debug, PartialEq)]
pub struct TrayItem {
    pub level: Option<u8>,
    pub tip: String,
}

pub fn demo_tray(model: &Model, time: &str) -> Vec<TrayItem> {
    model
        .items
        .iter()
        .map(|d| TrayItem { level: d.level, tip: format!("{}：{}%（{time}）", d.name, d.level.unwrap_or(0)) })
        .collect()
}

/// 读到电量的设备各一个图标；一台都没有时留一个灰环，保证有入口。
pub fn live_tray(readings: &[(String, Reading)]) -> Vec<TrayItem> {
    let mut out: Vec<TrayItem> = readings
        .iter()
        .filter(|(_, r)| r.present && r.ok)
        .filter_map(|(_, r)| {
            let level = r.level?;
            let (h, m, _) = local_time(r.ts);
            let state = if r.status == "charging" { " · 充电中" } else { "" };
            let tip = format!("{}：{level}%{state}（{h:02}:{m:02}）", r.name);
            Some(TrayItem { level: Some(level.clamp(0, 100) as u8), tip })
        })
        .take(TRAY_ICONS)
        .collect();
    if out.is_empty() {
        out.push(TrayItem { level: None, tip: EMPTY_TIP.into() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(name: &str, level: Option<i64>) -> (String, Reading) {
        let r = Reading { name: name.into(), ok: level.is_some(), level, present: true, ..Reading::default() };
        (name.into(), r)
    }

    #[test]
    fn tray_keeps_one_grey_icon_when_nothing_answers() {
        for readings in [vec![], vec![reading("a", None)]] {
            let tray = live_tray(&readings);
            assert_eq!(tray, vec![TrayItem { level: None, tip: EMPTY_TIP.into() }]);
        }
        let six: Vec<_> = (0..6).map(|i| reading(&i.to_string(), Some(50))).collect();
        assert_eq!(live_tray(&six).len(), TRAY_ICONS);
    }

    #[test]
    fn unknown_protocol_reads_like_any_silent_device() {
        let r = Reading {
            name: "新设备".into(),
            present: true,
            status: "unknown_proto".into(),
            detail: "协议未知，无法读取电量".into(),
            vid: 1,
            pid: 2,
            ..Reading::default()
        };
        let item = Item::of("x", &r);
        assert_eq!(item.line, "0001:0002 · 协议未知");
        assert_eq!(item.tip, "新设备\n还不认识它的电量协议");
        assert_eq!(item.level, None);
        for (seconds, text) in INTERVALS {
            assert_eq!(interval_text(seconds), text);
        }
    }

    #[test]
    fn intervals_read_like_the_original() {
        assert_eq!(interval_text(30), "30 秒");
        assert_eq!(interval_text(60), "1 分钟");
        assert_eq!(interval_text(90), "90 秒");
        assert_eq!(interval_text(1800), "30 分钟");
    }
}
