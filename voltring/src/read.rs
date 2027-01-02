//! 读一台设备的电量，顺序同 Python 版 read_saved_device：
//! 有线别名 → 标准 HID → 内置厂商协议 → XInput → 用户学过的协议。

use serde_json::{Value, json};

use crate::{
    config::{self, Config, Device, Store, device_key, id_text, py_float, py_int, py_str},
    device::{Ctx, Fail, Iface},
    kind::device_kind,
    protocol::{self, Got, Status, learned, parsers::round},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub ok: bool,
    pub level: Option<i64>,
    /// discharging / charging / full / asleep / unplugged / unknown_proto / unknown
    pub status: String,
    pub source: String,
    pub detail: String,
    pub name: String,
    pub raw: Vec<u8>,
    pub ts: f64,
    /// 设备接口是否存在（false = 真的没插）
    pub present: bool,
    /// 本次没读到，用的是上次成功值
    pub stale: bool,
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub hid_known: bool,
    /// 界面图标用；空串表示认不出
    pub kind: String,
}

impl Reading {
    pub fn new(ctx: Ctx) -> Reading {
        Reading { status: "unknown".into(), present: true, ts: ctx.clock.unix_time(), ..Reading::default() }
    }

    pub fn charging(&self) -> bool {
        self.ok && !self.stale && self.status == "charging"
    }
}

/// 有线直连的设备 → 已保存的无线设备；内置的加上配置里的。
pub fn aliases(cfg: &Config) -> Vec<((u16, u16), (u16, u16))> {
    let mut out = protocol::wired_aliases();
    if let Some(Value::Object(raw)) = cfg.get("aliases") {
        for (src, dst) in raw {
            let (Some(a), Some(b)) = (config::id_pair(&Value::from(src.as_str())), config::id_pair(dst)) else { continue };
            match out.iter_mut().find(|(k, _)| *k == a) {
                Some(entry) => entry.1 = b,
                None => out.push((a, b)),
            }
        }
    }
    out
}

/// 已添加的设备，加上指向它们的有线别名。
pub fn wanted_ids(cfg: &Config, devices: &[Device]) -> Vec<(u16, u16)> {
    let mut ids: Vec<(u16, u16)> = devices.iter().map(|d| (d.vid, d.pid)).collect();
    for (src, dst) in aliases(cfg) {
        if ids.contains(&dst) && !ids.contains(&src) {
            ids.push(src);
        }
    }
    ids
}

/// 内置厂商协议，或保存过协议（标准 HID / 抓包）。
fn has_protocol(cfg: &Config, vid: u16, pid: u16) -> bool {
    protocol::supported(vid, pid, None) || config::protocols(cfg).is_some_and(|p| p.contains_key(&id_text(vid, pid)))
}

/// 记下这台设备能读：standard = 标准 HID / XInput，vendor = 整厂通配协议。
fn save_standard_protocol(store: &Store, vid: u16, pid: u16, kind: &str) {
    let key = id_text(vid, pid);
    store.update(|cfg| {
        let protos = config::section(cfg, "protocols");
        if protos.contains_key(&key) {
            return false;
        }
        protos.insert(key, json!({ "kind": kind }));
        true
    });
}

/// 标准 HID 电量字段。
fn standard_battery(ctx: Ctx, d: &Iface) -> Option<Reading> {
    if d.feature_len == 0 {
        return None;
    }
    let mut dev = ctx.host.open(&d.path, false).ok()?;
    for cap in dev.value_caps() {
        let field = (cap.usage_page, cap.usage);
        if ![(0x0006, 0x0020), (0x000D, 0x003B), (0x0085, 0x0065)].contains(&field) {
            continue;
        }
        let Some(rep) = dev.get_feature(cap.report_id, d.feature_len) else { continue };
        let Some(val) = dev.usage_value(&rep, &cap) else { continue };
        let (lo, hi) = (i64::from(cap.logical_min), i64::from(cap.logical_max));
        // 通用设备页的电池强度按逻辑范围换算成百分比；其余字段本身就是百分比
        let level = if field == (0x0006, 0x0020) && hi > lo {
            round((i64::from(val) - lo) as f64 * 100.0 / (hi - lo) as f64)
        } else {
            i64::from(val)
        };
        return Some(Reading {
            ok: true,
            level: Some(level.clamp(0, 100)),
            source: "标准 HID 电量字段".into(),
            detail: format!("UsagePage=0x{:04X} Usage=0x{:04X} 原={val}", cap.usage_page, cap.usage),
            raw: rep,
            ..Reading::new(ctx)
        });
    }
    None
}

/// Xbox 兼容手柄：系统只给四档电量，取每档的大致值。
fn xinput(ctx: Ctx, vid: u16, pid: u16) -> Option<Got> {
    let pads = ctx.host.xinput_pads()?;
    let mut mine: Vec<u32> = pads.iter().filter(|p| (p.vid, p.pid) == (vid, pid)).map(|p| p.slot).collect();
    if mine.is_empty() && vid == 0x045E && pads.len() == 1 {
        mine = vec![pads[0].slot]; // Xbox 手柄的 HID 接口用的是虚拟 PID
    }
    let [slot] = mine[..] else { return None }; // 两只同型号手柄分不清是哪只
    let info = ctx.host.xinput_battery(slot)?;
    let [kind, level] = info;
    if !(2..=3).contains(&kind) || level > 3 {
        return None; // 1 = 有线，不给电量
    }
    Some(Got { level: Some([5, 20, 50, 100][usize::from(level)]), status: Status::Unknown, raw: info.to_vec() })
}

pub fn hex_spaced(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
}

fn vendor_reading(ctx: Ctx, got: Got, name: &str) -> Reading {
    let source = format!("厂商协议 · {name}");
    let status = got.status.name().into();
    let Some(level) = got.level else {
        // 充电时报不出可信的电量
        return Reading { status, source, detail: "充电中，拔掉线后更新".into(), raw: got.raw, ..Reading::new(ctx) };
    };
    let detail = format!("回复 {}", hex_spaced(&got.raw[..got.raw.len().min(10)]));
    Reading { ok: true, level: Some(level), status, source, detail, raw: got.raw, ..Reading::new(ctx) }
}

/// 配置里保存的协议条目；值是 null 时当没有。
fn saved_protocol(store: &Store, key: &str) -> Option<Value> {
    config::protocols(&store.load()).and_then(|p| p.get(key)).filter(|v| !v.is_null()).cloned()
}

fn protocol_kind(proto: &Value) -> Result<Option<&Value>, Fail> {
    Ok(proto.as_object().ok_or(Fail::Bad)?.get("kind"))
}

pub fn read_saved(ctx: Ctx, store: &Store, dev: &Device, ifaces: &[Iface]) -> Result<Reading, Fail> {
    let (vid, pid) = (dev.vid, dev.pid);
    let mut name = dev.name.clone();
    let key = id_text(vid, pid);
    let of = |id: (u16, u16)| ifaces.iter().filter(move |d| (d.vid, d.pid) == id).cloned().collect::<Vec<_>>();
    let exact = of((vid, pid));
    let cfg = store.load();
    let alias = aliases(&cfg)
        .into_iter()
        .filter(|&(_, dst)| dst == (vid, pid))
        .map(|(src, _)| of(src))
        .find(|c| !c.is_empty());
    // 有线别名优先，插线充电时直接读有线接口
    let alias_used = alias.is_some();
    let cand = alias.unwrap_or_else(|| exact.clone());
    if cand.is_empty() {
        let status = if has_protocol(&cfg, vid, pid) { "unplugged" } else { "unknown_proto" };
        let kind = device_kind(ctx.host, vid, pid, &name, &[]).into();
        let name = if name.is_empty() { key } else { name };
        return Ok(Reading { present: false, name, status: status.into(), vid, pid, detail: "未连接".into(), kind, ..Reading::new(ctx) });
    }
    if name.is_empty() {
        name = cand.iter().map(|d| d.product.clone()).find(|p| !p.is_empty()).unwrap_or_else(|| key.clone());
    }
    // 不在表里的设备不做厂商协议试探；整厂通配只用于厂商自己的 VID 和专用接口
    let mut result = cand.iter().find_map(|d| standard_battery(ctx, d));
    let mut refused = "";
    let mut proto = saved_protocol(store, &key);
    if result.is_some() {
        if proto.is_none() {
            // 标准 HID 能直接读：保存成协议，之后休眠也算“有协议”
            save_standard_protocol(store, vid, pid, "standard");
        }
    } else {
        // 走有线别名时，接口的 VID:PID 与保存的设备不同，按实际接口查表
        let table = protocol::lookup(cand[0].vid, cand[0].pid, Some(&cand));
        for prof in &table {
            match protocol::read(ctx, &cand, prof) {
                Ok(Some(got)) => {
                    result = Some(vendor_reading(ctx, got, prof.name));
                    if prof.guess && proto.is_none() {
                        save_standard_protocol(store, vid, pid, "vendor");
                        proto = Some(json!({ "kind": "vendor" }));
                    }
                    break;
                }
                Err(Fail::NoBattery(why)) => refused = why,
                Ok(None) | Err(_) => {}
            }
        }
        if result.is_none()
            && table.iter().all(|p| p.guess)
            && cand.iter().any(|d| d.path.to_lowercase().contains("&ig_"))
            && let Some(got) = xinput(ctx, cand[0].vid, cand[0].pid)
        {
            result = Some(vendor_reading(ctx, got, "XInput 四档"));
            if proto.is_none() {
                save_standard_protocol(store, vid, pid, "standard");
            }
        }
        if result.is_none()
            && let Some(p) = &proto
            && !matches!(protocol_kind(p)?.map(Value::as_str), Some(Some("standard" | "vendor")))
            && let Ok(Some((level, rep))) = learned::read(ctx, &cand, p)
        {
            result = Some(Reading {
                ok: true,
                level: Some(level),
                source: "抓包协议".into(),
                detail: format!("回复 {}", hex_spaced(&rep[..rep.len().min(8)])),
                raw: rep,
                ..Reading::new(ctx)
            });
        }
    }
    // 厂商通用协议要看接口合不合；明确回复不支持的，也当作未知设备
    let supported = config::protocols(&store.load()).is_some_and(|p| p.contains_key(&key))
        || (refused.is_empty() && protocol::supported(cand[0].vid, cand[0].pid, Some(&cand)));
    let mut r = match result {
        None => {
            let status = if supported { "asleep" } else { "unknown_proto" };
            let detail = if supported {
                "设备休眠"
            } else if refused.is_empty() {
                "协议未知，无法读取电量"
            } else {
                refused
            };
            Reading { status: status.into(), detail: detail.into(), ..Reading::new(ctx) }
        }
        Some(mut r) => {
            if !r.ok && supported && r.status != "charging" {
                r.status = "asleep".into();
                let kind = match &proto {
                    Some(p) => protocol_kind(p)?.and_then(Value::as_str),
                    None => None,
                };
                r.source = match kind {
                    Some("standard") => "标准 HID 电量",
                    Some("vendor") => "厂商协议",
                    _ => "抓包协议",
                }
                .into();
                r.detail = "设备休眠".into();
            }
            r
        }
    };
    if alias_used && r.ok && !r.source.is_empty() {
        r.source = format!("有线别名 · {}", r.source);
    }
    r.present = true;
    let meta = cand.iter().find(|d| d.usage_page >= 0xFF00).unwrap_or(&cand[0]);
    (r.vid, r.pid, r.usage_page, r.hid_known) = (vid, pid, meta.usage_page, true);
    r.kind = device_kind(ctx.host, vid, pid, &name, if exact.is_empty() { &cand } else { &exact }).into();
    r.name = name;
    Ok(r)
}

/// 同时读取所有设备；on_result 在每台读完时立即回调。休眠的设备要等几秒才超时，并行后不会拖住别人。
pub fn read_all(ctx: Ctx, store: &Store, devices: &[Device], on_result: &(dyn Fn(&str, &Reading) + Sync)) -> Vec<(String, Reading)> {
    let ifaces = ctx.host.enumerate(Some(&wanted_ids(&store.load(), devices)));
    let one = |d: &Device| {
        let key = d.key();
        let r = read_saved(ctx, store, d, &ifaces).unwrap_or_else(|e| Reading {
            name: if d.name.is_empty() { key.clone() } else { d.name.clone() },
            status: "asleep".into(),
            vid: d.vid,
            pid: d.pid,
            detail: format!("读取失败：{e:?}"),
            ..Reading::new(ctx)
        });
        on_result(&key, &r);
        (key, r)
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = devices.iter().map(|d| (d, s.spawn(move || one(d)))).collect();
        // release 是 panic=abort，这里拿不到的只有调试构建里的测试失败
        threads.into_iter().filter_map(|(_, t)| t.join().ok()).collect()
    })
}

fn clock_text(ts: f64) -> String {
    let (h, m, _) = crate::hid::local_time(ts);
    format!("{h:02}:{m:02}")
}

/// 读不到时沿用上次成功的电量（界面里变淡显示）；save 时把这次读到的记下来。
pub fn apply_last_known(ctx: Ctx, store: &Store, readings: Vec<(String, Reading)>, save: bool) -> Vec<(String, Reading)> {
    let cfg = store.load();
    let empty = Config::new();
    let last = cfg.get("last").and_then(Value::as_object).unwrap_or(&empty);
    let mut fresh = Vec::new();
    let mut out = Vec::new();
    for (key, mut r) in readings {
        let item = last.get(&key).and_then(Value::as_object);
        if r.kind.is_empty()
            && let Some(item) = item
        {
            r.kind = item.get("kind").map(py_str).unwrap_or_default(); // 没插着时沿用上次的识别结果
        }
        if let (true, Some(level)) = (r.ok, r.level) {
            fresh.push((
                key.clone(),
                json!({"level": level, "ts": r.ts, "name": r.name, "source": r.source, "status": r.status,
                       "vid": r.vid, "pid": r.pid, "usage_page": r.usage_page,
                       "hid_known": r.hid_known, "kind": r.kind}),
            ));
        } else if !r.ok
            && !matches!(r.status.as_str(), "unknown_proto" | "unplugged")
            && let Some(item) = item
            && let Some(level) = item.get("level").and_then(py_int)
        {
            let ts = item.get("ts").and_then(py_float).unwrap_or_else(|| ctx.clock.unix_time());
            let text = |name| item.get(name).map(py_str).unwrap_or_default();
            let int = |name| item.get(name).and_then(py_int).and_then(|v| u16::try_from(v).ok()).unwrap_or(0);
            // 充电状态只对当时有效，沿用旧电量时不再显示“充电中”
            let status = item.get("status").map_or_else(|| "unknown".into(), py_str);
            r = Reading {
                ok: true,
                level: Some(level),
                status: if status == "charging" { "unknown".into() } else { status },
                source: text("source"),
                name: if r.name.is_empty() { text("name") } else { r.name },
                ts,
                stale: true,
                detail: format!("上次更新 {} · {}", clock_text(ts), r.detail),
                kind: r.kind,
                present: true,
                vid: int("vid"),
                pid: int("pid"),
                usage_page: int("usage_page"),
                hid_known: item.get("hid_known").is_some_and(config::truthy),
                raw: Vec::new(),
            };
        }
        out.push((key, r));
    }
    if save && !fresh.is_empty() {
        store.update(|cfg| {
            // 只写入仍在设备列表里的条目：刷新途中删掉的设备不会再冒出来
            let alive: Vec<String> = config::saved_devices(cfg).iter().map(|d| device_key(d.vid, d.pid)).collect();
            let last = config::section(cfg, "last");
            for (key, item) in fresh.into_iter().filter(|(k, _)| alive.contains(k)) {
                last.insert(key, item);
            }
            true
        });
    }
    out
}
