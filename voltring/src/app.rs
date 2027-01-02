//! 应用状态和后台线程。状态只归一个线程所有，主线程和它之间只传数据。

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
};

use serde_json::{Value, json};

use crate::{
    config::{self, Config, Device, Store, device_key, id_text},
    device::{Clock, Ctx, Host},
    kind::device_kind,
    read::{self, Reading},
};

/// 电量跳变到这个幅度且走有线接口，视为插线充电。
const CHARGE_JUMP: i64 = 20;

/// 要弹的通知：(设备键, 正文)。
pub type Notice = (String, String);

/// 插上了、还没添加、等着询问用户的设备。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pending {
    pub vid: u16,
    pub pid: u16,
    pub name: String,
    pub kind: String,
    /// None：暂时读不到
    pub level: Option<i64>,
}

/// 界面上改设备列表和设置的操作；内存和配置只有状态线程能改。
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Rename(String, String),
    Remove(String),
    /// 空串表示恢复自动识别
    SetKind(String, String),
    SetInterval(u32),
    /// 回答了“要不要添加”
    Answer { vid: u16, pid: u16, add: bool },
}

/// 发给主线程的状态快照。
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub readings: Vec<(String, Reading)>,
    pub refreshing: bool,
    pub devices: Vec<Device>,
    pub pending: Vec<Pending>,
}

pub struct Core {
    pub devices: Vec<Device>,
    pub readings: Vec<(String, Reading)>,
    pub pending: Vec<Pending>,
    charging: HashSet<String>,
    full: HashSet<String>,
    seen: HashSet<(u16, u16)>,
}

impl Core {
    /// 用上次电量填好初始状态，托盘不用等设备应答就能显示。
    pub fn prime(ctx: Ctx, store: &Store) -> Core {
        let cfg = store.load();
        let devices = config::saved_devices(&cfg);
        let seen: HashSet<(u16, u16)> = ctx.host.present_ids().into_iter().collect();
        let blank = devices
            .iter()
            .map(|d| {
                let here = read::wanted_ids(&cfg, std::slice::from_ref(d)).iter().any(|id| seen.contains(id));
                let r = Reading {
                    present: here,
                    name: if d.name.is_empty() { d.key() } else { d.name.clone() },
                    status: if here { "asleep" } else { "unplugged" }.into(),
                    detail: if here { "正在读取" } else { "未连接" }.into(),
                    vid: d.vid,
                    pid: d.pid,
                    kind: device_kind(ctx.host, d.vid, d.pid, &d.name, &[]).into(),
                    ..Reading::new(ctx)
                };
                (d.key(), r)
            })
            .collect();
        let mut readings = read::apply_last_known(ctx, store, blank, false);
        // 上次就是满电的设备，开机后不重复通知
        let full = cfg
            .get("last")
            .and_then(Value::as_object)
            .map(|last| {
                last.iter()
                    .filter(|(_, v)| v.get("level").and_then(Value::as_f64) == Some(100.0))
                    .map(|(k, _)| k.clone())
                    .collect()
            })
            .unwrap_or_default();
        for (key, r) in &mut readings {
            if let Some(kind) = chosen_kind(&devices, key) {
                r.kind = kind;
            }
        }
        Core { devices, readings, pending: Vec::new(), charging: HashSet::new(), full, seen }
    }

    /// 走有线接口且电量突然大幅跳变，视为插线充电。
    fn mark_charging(&mut self, key: &str, r: &mut Reading) {
        if !(r.ok && r.source.starts_with("有线别名")) {
            self.charging.remove(key);
            return;
        }
        if !self.charging.contains(key) {
            let old = self.readings.iter().find(|(k, _)| k == key).and_then(|(_, r)| r.level);
            if !matches!((old, r.level), (Some(a), Some(b)) if (b - a).abs() >= CHARGE_JUMP) {
                return;
            }
            self.charging.insert(key.into());
            self.full.remove(key);
        }
        r.status = "charging".into();
    }

    /// 收下一台设备的读数；充到 100% 时返回要弹的通知。
    pub fn publish(&mut self, ctx: Ctx, store: &Store, key: &str, mut r: Reading) -> Option<Notice> {
        self.mark_charging(key, &mut r);
        let mut r = read::apply_last_known(ctx, store, vec![(key.into(), r)], true).pop()?.1;
        // 读取途中删掉的设备到这里为止；刚添加的设备还没有位置，接在最后
        let device = self.devices.iter().find(|d| d.key() == key)?;
        // 这一轮开始之后改过名的，不能被读数里的旧名字盖回去
        if !device.name.is_empty() {
            r.name.clone_from(&device.name);
        }
        let old = self.readings.iter().position(|(k, _)| k == key);
        if let Some(kind) = device.kind.clone() {
            r.kind = kind;
        } else if r.kind.is_empty()
            && let Some(i) = old
        {
            r.kind.clone_from(&self.readings[i].1.kind);
        }
        match old {
            Some(i) => self.readings[i].1 = r,
            None => self.readings.push((key.into(), r)),
        }
        self.check_full(key)
    }

    /// 充到 100% 通知一次，掉到 97% 以下后重新计。
    fn check_full(&mut self, key: &str) -> Option<Notice> {
        let (_, r) = self.readings.iter().find(|(k, _)| k == key)?;
        let level = r.level.filter(|_| r.ok && !r.stale)?;
        if level >= 100 {
            if !self.full.contains(key) {
                return Some((key.into(), format!("{} 已经充满电啦", r.name)));
            }
        } else if level < 97 {
            self.full.remove(key);
        }
        None
    }

    /// 通知发出去了。
    pub fn notified(&mut self, key: &str) {
        self.full.insert(key.into());
    }

    /// 插拔之后。返回 (已添加的设备有变化、需要刷新, 要读一下再询问的新设备)。
    pub fn hotplug(&mut self, present: Vec<(u16, u16)>, store: &Store) -> (bool, Vec<(u16, u16)>) {
        let present: HashSet<(u16, u16)> = present.into_iter().collect();
        let cfg = store.load();
        let wanted = read::wanted_ids(&cfg, &self.devices);
        let changed = present.symmetric_difference(&self.seen).any(|id| wanted.contains(id));
        let ignored = ignored_ids(&cfg);
        let mut new: Vec<(u16, u16)> =
            present.difference(&self.seen).filter(|id| !wanted.contains(id) && !ignored.contains(id)).copied().collect();
        new.sort_unstable();
        // 拔掉了就不用问了
        self.pending.retain(|p| present.contains(&(p.vid, p.pid)));
        self.seen = present;
        (changed, new)
    }

    /// 新设备读完了。读的时候可能又拔掉了，或者已经问过同一个。
    pub fn found(&mut self, p: Pending) {
        let id = (p.vid, p.pid);
        if self.seen.contains(&id)
            && !self.devices.iter().any(|d| (d.vid, d.pid) == id)
            && !self.pending.iter().any(|q| (q.vid, q.pid) == id)
        {
            self.pending.push(p);
        }
    }

    /// 执行界面上的操作，返回是否需要读一轮。
    pub fn apply(&mut self, ctx: Ctx, store: &Store, op: Op) -> bool {
        match op {
            Op::Rename(key, name) => self.rename(store, &key, name.trim()),
            Op::Remove(key) => self.remove(store, &key),
            Op::SetKind(key, kind) => self.set_kind(ctx, store, &key, &kind),
            Op::SetInterval(seconds) => {
                let seconds = config::clamp_interval(Some(&Value::from(seconds)));
                store.update(|cfg| {
                    cfg.insert("interval".into(), seconds.into());
                    true
                });
            }
            Op::Answer { vid, pid, add } => {
                let Some(i) = self.pending.iter().position(|p| (p.vid, p.pid) == (vid, pid)) else { return false };
                let p = self.pending.remove(i);
                return add && self.add(store, p);
            }
        }
        false
    }

    fn save_devices(&self, store: &Store) {
        store.update(|cfg| {
            cfg.insert("devices".into(), devices_value(&self.devices));
            true
        });
    }

    fn rename(&mut self, store: &Store, key: &str, name: &str) {
        if name.is_empty() {
            return;
        }
        for d in self.devices.iter_mut().filter(|d| d.key() == key) {
            d.name = name.into();
        }
        if let Some((_, r)) = self.readings.iter_mut().find(|(k, _)| k == key) {
            r.name = name.into();
        }
        self.save_devices(store);
        store.update(|cfg| {
            config::section(cfg, "names").insert(key.into(), name.into());
            true
        });
    }

    fn set_kind(&mut self, ctx: Ctx, store: &Store, key: &str, kind: &str) {
        let Some(d) = self.devices.iter_mut().find(|d| d.key() == key) else { return };
        d.kind = (!kind.is_empty()).then(|| kind.into());
        let shown = if kind.is_empty() { guess_kind(ctx, store, d) } else { kind.into() };
        if let Some((_, r)) = self.readings.iter_mut().find(|(k, _)| k == key) {
            r.kind = shown;
        }
        self.save_devices(store);
    }

    fn add(&mut self, store: &Store, p: Pending) -> bool {
        if self.devices.iter().any(|d| (d.vid, d.pid) == (p.vid, p.pid)) {
            return false;
        }
        self.devices.push(Device { vid: p.vid, pid: p.pid, name: p.name, kind: None });
        self.save_devices(store);
        true
    }

    fn remove(&mut self, store: &Store, key: &str) {
        let ids: Vec<String> = self.devices.iter().filter(|d| d.key() == key).map(|d| id_text(d.vid, d.pid)).collect();
        self.devices.retain(|d| d.key() != key);
        self.readings.retain(|(k, _)| k != key);
        store.update(|cfg| {
            cfg.insert("devices".into(), devices_value(&self.devices));
            let keys = [key.to_string()];
            let sections: [(&str, &[String]); 4] =
                [("protocols", &ids), ("learning", &ids), ("last", &keys), ("names", &keys)];
            for (section, gone) in sections {
                // retain 不打乱其余字段的顺序
                if let Some(Value::Object(map)) = cfg.get_mut(section) {
                    map.retain(|k, _| !gone.contains(k));
                }
            }
            true
        });
    }
}

fn devices_value(devices: &[Device]) -> Value {
    let item = |d: &Device| {
        let mut v = json!({ "vid": d.vid, "pid": d.pid, "name": d.name });
        if let Some(kind) = &d.kind {
            v["kind"] = json!(kind);
        }
        v
    };
    devices.iter().map(item).collect::<Vec<_>>().into()
}

fn ignored_ids(cfg: &Config) -> Vec<(u16, u16)> {
    let list = cfg.get("ignored").and_then(Value::as_array);
    list.map_or_else(Vec::new, |a| a.iter().filter_map(config::id_pair).collect())
}

/// 恢复自动识别时重新认一次；没插着就沿用上次识别的结果。
fn guess_kind(ctx: Ctx, store: &Store, d: &Device) -> String {
    let ifaces = ctx.host.enumerate(Some(&[(d.vid, d.pid)]));
    let kind = device_kind(ctx.host, d.vid, d.pid, &d.name, &ifaces);
    if !kind.is_empty() {
        return kind.into();
    }
    let cfg = store.load();
    let last = cfg.get("last").and_then(|l| l.get(device_key(d.vid, d.pid))).and_then(|v| v.get("kind"));
    last.map(config::py_str).unwrap_or_default()
}

/// 读一下插上的新设备，供询问时显示。
pub fn probe(ctx: Ctx, store: &Store, ids: &[(u16, u16)]) -> Vec<Pending> {
    ids.iter()
        .filter_map(|&(vid, pid)| {
            let dev = Device { vid, pid, name: String::new(), kind: None };
            let r = read::read_saved(ctx, store, &dev, &ctx.host.enumerate(Some(&[(vid, pid)]))).ok()?;
            let level = r.level.filter(|_| r.ok);
            r.present.then_some(Pending { vid, pid, name: r.name, kind: r.kind, level })
        })
        .collect()
}

fn chosen_kind(devices: &[Device], key: &str) -> Option<String> {
    devices.iter().find(|d| d.key() == key).and_then(|d| d.kind.clone())
}

pub enum Command {
    Refresh,
    Hotplug,
    Op(Op),
    Found(Box<Pending>),
    Notified(String),
    Result(String, Box<Reading>),
    Done,
}

pub enum Update {
    Snapshot(Snapshot),
    Notice(Notice),
}

/// 后台线程要用的系统能力。
pub struct System {
    pub host: Box<dyn Host + Send>,
    pub clock: Box<dyn Clock + Send>,
    pub hidpp: Mutex<HashMap<String, u8>>,
    pub store: Store,
}

impl System {
    pub fn ctx(&self) -> Ctx<'_> {
        Ctx { host: &*self.host, clock: &*self.clock, hidpp: &self.hidpp }
    }
}

/// 在后台读一轮，结果经命令通道送回。
fn spawn_round(sys: &Arc<System>, devices: Vec<Device>, tx: Sender<Command>) {
    let sys = Arc::clone(sys);
    std::thread::spawn(move || {
        let results = tx.clone();
        let results = Mutex::new(results);
        read::read_all(sys.ctx(), &sys.store, &devices, &|key, r| {
            if let Ok(tx) = results.lock() {
                let _ = tx.send(Command::Result(key.into(), Box::new(r.clone())));
            }
        });
        let _ = tx.send(Command::Done);
    });
}

/// 读新设备要等超时，放到单独的线程里，不卡状态线程。
fn spawn_probe(sys: &Arc<System>, ids: Vec<(u16, u16)>, tx: Sender<Command>) {
    let sys = Arc::clone(sys);
    std::thread::spawn(move || {
        for p in probe(sys.ctx(), &sys.store, &ids) {
            let _ = tx.send(Command::Found(Box::new(p)));
        }
    });
}

/// 主线程手里的遥控器。
pub struct App {
    commands: Sender<Command>,
    updates: Receiver<Update>,
}

impl App {
    /// core 移交给后台线程，随即开始第一轮读取。wake 用来叫醒主线程。
    pub fn start(sys: Arc<System>, mut core: Core, wake: impl Fn() + Send + 'static) -> App {
        let (commands, inbox) = channel();
        let (outbox, updates) = channel();
        let again_tx = commands.clone();
        std::thread::spawn(move || {
            let (mut refreshing, mut again) = (false, false);
            let send = |u: Update| {
                let _ = outbox.send(u);
                wake();
            };
            for command in inbox {
                let mut notice = None;
                let mut wanted = false;
                match command {
                    Command::Refresh => wanted = true,
                    Command::Hotplug => {
                        let (changed, new) = core.hotplug(sys.host.present_ids(), &sys.store);
                        if !new.is_empty() {
                            spawn_probe(&sys, new, again_tx.clone());
                        }
                        wanted = changed;
                    }
                    Command::Op(op) => wanted = core.apply(sys.ctx(), &sys.store, op),
                    Command::Found(p) => core.found(*p),
                    Command::Result(key, r) => notice = core.publish(sys.ctx(), &sys.store, &key, *r),
                    Command::Done => {
                        if std::mem::take(&mut again) {
                            spawn_round(&sys, core.devices.clone(), again_tx.clone());
                        } else {
                            refreshing = false;
                        }
                    }
                    Command::Notified(key) => {
                        core.notified(&key);
                        continue;
                    }
                }
                if wanted {
                    if refreshing {
                        again = true; // 刷新途中又有新请求，结束后补一次
                    } else {
                        refreshing = true;
                        spawn_round(&sys, core.devices.clone(), again_tx.clone());
                    }
                }
                send(Update::Snapshot(Snapshot {
                    readings: core.readings.clone(),
                    refreshing,
                    devices: core.devices.clone(),
                    pending: core.pending.clone(),
                }));
                if let Some(n) = notice {
                    send(Update::Notice(n));
                }
            }
        });
        let _ = commands.send(Command::Refresh);
        App { commands, updates }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn updates(&self) -> impl Iterator<Item = Update> + '_ {
        self.updates.try_iter()
    }
}
