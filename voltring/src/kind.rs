//! 猜设备类别，界面图标用。认不出时返回空串，不硬猜。

use crate::{
    device::{Host, Iface},
    protocol,
};

const WORDS: [(&str, &[&str]); 4] = [
    ("headset", &["耳机", "耳麦", "headset", "headphone", "earphone", "earbud"]),
    ("keyboard", &["键盘", "keyboard"]),
    ("mouse", &["鼠标", "mouse"]),
    (
        "gamepad",
        &["手柄", "摇杆", "gamepad", "joystick", "game controller", "wireless controller", "xbox", "dualsense", "dualshock"],
    ),
];

/// 名字里只提到一类设备才算数；“键鼠接收器”这类名字不下结论。
fn from_name(name: &str) -> Option<&'static str> {
    let low = name.to_lowercase();
    let mut hits = WORDS.iter().filter(|(_, words)| words.iter().any(|w| low.contains(w))).map(|(k, _)| *k);
    let first = hits.next()?;
    hits.next().is_none().then_some(first)
}

fn usage_kind(d: &Iface) -> Option<&'static str> {
    match (d.usage_page, d.usage) {
        (0x01, 0x02) => Some("mouse"),
        (0x01, 0x06) => Some("keyboard"),
        (0x01, 0x04 | 0x05) => Some("gamepad"),
        _ => None,
    }
}

/// (接口号, 集合号)。
pub fn interface_order(d: &Iface) -> (u8, u8) {
    let (mut mi, mut col) = (0, 0);
    for (tag, value) in protocol::path_tags(&d.path, false) {
        *if tag == "mi" { &mut mi } else { &mut col } = value;
    }
    (mi, col)
}

/// 依次看：内置表、名字、产品名、USB 声卡或电话用途（耳机）、HID 用途。
/// 鼠标接收器常附带键盘接口，反过来也一样，所以同时有几种用途时取排在最前面的接口。
pub fn device_kind(host: &dyn Host, vid: u16, pid: u16, name: &str, ifaces: &[Iface]) -> &'static str {
    let profs = protocol::lookup(vid, pid, (!ifaces.is_empty()).then_some(ifaces));
    let guess = profs.iter().any(|p| p.guess);
    if profs.first().is_some_and(|p| !p.pids.is_empty()) {
        if let Some(kind) = profs[0].kind {
            return kind;
        }
    } else if (!ifaces.is_empty() || !guess) && !profs.is_empty() {
        // 整厂通配：几条说法一致才信，而且名字优先
        let all = std::iter::once(name).chain(ifaces.iter().map(|d| d.product.as_str()));
        let named = guess && from_name(&all.collect::<Vec<_>>().join(" ")).is_some();
        if !named
            && let Some(kind) = profs[0].kind
            && profs.iter().all(|p| p.kind == Some(kind))
        {
            return kind;
        }
    }
    if let Some(kind) = std::iter::once(name).chain(ifaces.iter().map(|d| d.product.as_str())).find_map(from_name) {
        return kind;
    }
    let mut sorted: Vec<&Iface> = ifaces.iter().collect();
    sorted.sort_by_key(|d| interface_order(d));
    let found: Vec<&str> = sorted.into_iter().filter_map(usage_kind).collect();
    // 有些手柄也带耳机孔和声卡，所以先排除手柄
    if !ifaces.is_empty() && !found.contains(&"gamepad") {
        let audio = || {
            let cards = host.audio_ids();
            ifaces.iter().any(|d| cards.contains(&(d.vid, d.pid)))
        };
        if ifaces.iter().any(|d| d.usage_page == 0x0B) || audio() {
            return "headset";
        }
    }
    found.first().copied().unwrap_or("")
}
