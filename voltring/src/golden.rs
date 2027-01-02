//! 对照测试：tests/golden.json 由 tools/golden.py 用 Python 版生成，这里逐条重放。
//! 假设备按同样的规则应答并记下每一步请求，结果和请求序列都要完全一致。

use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
};

use serde_json::{Value, json};

use crate::{
    app::{self, Core, Op, Pending},
    config::{self, Store},
    device::{Clock, Ctx, Device, Fail, Host, Iface, Pad, ValueCap},
    kind::device_kind,
    protocol::{self, PROFILES, Profile, parsers},
    read::{self, Reading},
};

const START_US: u64 = 12_345_678;
const UNIX: f64 = 1_800_000_000.5;

fn data() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden.json");
        serde_json::from_str(&std::fs::read_to_string(path).expect("先运行 tools/golden.py")).expect("golden.json 损坏")
    })
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn num(v: &Value) -> u64 {
    v.as_u64().expect("应为非负整数")
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("十六进制")).collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn iface(v: &Value) -> Iface {
    Iface {
        path: text(v, "path").into(),
        vid: num(&v["vid"]) as u16,
        pid: num(&v["pid"]) as u16,
        usage_page: num(&v["usage_page"]) as u16,
        usage: num(&v["usage"]) as u16,
        input_len: num(&v["input_len"]) as usize,
        output_len: num(&v["output_len"]) as usize,
        feature_len: num(&v["feature_len"]) as usize,
        product: text(v, "product").into(),
        manufacturer: text(v, "manufacturer").into(),
        instance: String::new(),
    }
}

fn ifaces(v: &Value) -> Vec<Iface> {
    v.as_array().map_or(Vec::new(), |a| a.iter().map(iface).collect())
}

#[derive(Default)]
struct PathScript {
    queues: HashMap<&'static str, VecDeque<Option<Vec<u8>>>>,
    flags: HashSet<String>,
    caps: Vec<(ValueCap, Option<u32>)>,
    ids: [Vec<u8>; 3],
}

#[derive(Default)]
pub(crate) struct World {
    ifaces: Vec<Iface>,
    script: Mutex<HashMap<String, PathScript>>,
    audio: Vec<(u16, u16)>,
    pads: Option<Vec<Pad>>,
    battery: HashMap<u32, [u8; 2]>,
    now: AtomicU64,
    log: Mutex<Vec<String>>,
    /// 长时间刷新用：回复循环使用，不记请求
    pub(crate) endless: bool,
}

impl World {
    pub(crate) fn new(case: &Value) -> World {
        let mut script = HashMap::new();
        for (path, entry) in case["script"].as_object().into_iter().flatten() {
            let mut s = PathScript::default();
            for name in ["read", "feature", "getin", "stale"] {
                let queue = list(entry, name).iter().map(|x| x.as_str().map(unhex)).collect();
                s.queues.insert(name, queue);
            }
            for (key, value) in entry.as_object().into_iter().flatten() {
                if value == &Value::Bool(true) {
                    s.flags.insert(key.clone());
                }
            }
            for c in list(entry, "caps") {
                let cap = ValueCap {
                    usage_page: num(&c[0]) as u16,
                    usage: num(&c[1]) as u16,
                    report_id: num(&c[2]) as u8,
                    link_collection: 0,
                    logical_min: c[3].as_i64().unwrap_or(0) as i32,
                    logical_max: c[4].as_i64().unwrap_or(0) as i32,
                };
                s.caps.push((cap, c[5].as_u64().map(|v| v as u32)));
            }
            for (i, ids) in list(entry, "ids").iter().enumerate() {
                s.ids[i] = ids.as_array().into_iter().flatten().map(|v| num(v) as u8).collect();
            }
            script.insert(path.clone(), s);
        }
        let pads = case["pads"].as_array().map(|pads| {
            pads.iter()
                .map(|p| Pad { slot: num(&p[0]) as u32, vid: num(&p[1]) as u16, pid: num(&p[2]) as u16 })
                .collect()
        });
        let battery = case["battery"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.parse().expect("槽位"), [num(&v[0]) as u8, num(&v[1]) as u8]))
            .collect();
        World {
            ifaces: ifaces(&case["ifaces"]),
            script: Mutex::new(script),
            audio: list(case, "audio").iter().map(|a| (num(&a[0]) as u16, num(&a[1]) as u16)).collect(),
            pads,
            battery,
            now: AtomicU64::new(START_US),
            log: Mutex::default(),
            endless: false,
        }
    }

    fn note(&self, item: String) {
        if !self.endless {
            self.log.lock().unwrap().push(item);
        }
    }

    fn pop(&self, path: &str, queue: &str) -> Option<Vec<u8>> {
        let mut script = self.script.lock().unwrap();
        let items = script.get_mut(path)?.queues.get_mut(queue)?;
        let item = items.pop_front()?;
        if self.endless {
            items.push_back(item.clone());
        }
        item
    }

    fn flag(&self, path: &str, name: &str) -> bool {
        self.script.lock().unwrap().get(path).is_some_and(|s| s.flags.contains(name))
    }

    /// 连续重复的步骤合并成 步骤*次数。
    fn ops(&self) -> String {
        let mut out: Vec<(String, usize)> = Vec::new();
        for item in self.log.lock().unwrap().iter() {
            match out.last_mut() {
                Some((last, n)) if last == item => *n += 1,
                _ => out.push((item.clone(), 1)),
            }
        }
        out.into_iter().map(|(k, n)| if n == 1 { k } else { format!("{k}*{n}") }).collect::<Vec<_>>().join(" ")
    }
}

fn blob(data: &[u8]) -> String {
    let end = data.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    format!("{}/{}", hex(&data[..end]), data.len())
}

struct FakeDevice<'a> {
    world: &'a World,
    path: String,
    n: usize,
}

impl Device for FakeDevice<'_> {
    fn write_output(&mut self, data: &[u8]) -> Result<usize, Fail> {
        self.world.note(format!("W{}:{}", self.n, blob(data)));
        if self.world.flag(&self.path, "nowrite") {
            return Err(Fail::Io("写入失败".into()));
        }
        Ok(data.len())
    }

    fn set_output_report(&mut self, data: &[u8]) -> bool {
        self.world.note(format!("O{}:{}", self.n, blob(data)));
        !self.world.flag(&self.path, "nooutput")
    }

    fn set_feature(&mut self, data: &[u8]) -> bool {
        self.world.note(format!("S{}:{}", self.n, blob(data)));
        !self.world.flag(&self.path, "nofeature")
    }

    fn read_input(&mut self, len: usize, timeout_ms: u32) -> Option<Vec<u8>> {
        self.world.note(format!("R{}:{len}:{timeout_ms}", self.n));
        let queue = if timeout_ms == 5 || timeout_ms == 15 { "stale" } else { "read" };
        let Some(mut got) = self.world.pop(&self.path, queue) else {
            self.world.now.fetch_add(u64::from(timeout_ms) * 1000, Ordering::Relaxed);
            return None;
        };
        self.world.now.fetch_add(1000, Ordering::Relaxed);
        got.truncate(len);
        Some(got)
    }

    fn get_feature(&mut self, report_id: u8, len: usize) -> Option<Vec<u8>> {
        self.world.note(format!("F{}:{report_id}:{len}", self.n));
        let mut got = self.world.pop(&self.path, "feature")?;
        got.truncate(len);
        Some(got)
    }

    fn get_input_report(&mut self, report_id: u8, len: usize) -> Option<Vec<u8>> {
        self.world.note(format!("G{}:{report_id}:{len}", self.n));
        let mut got = self.world.pop(&self.path, "getin")?;
        got.truncate(len);
        Some(got)
    }

    fn value_caps(&mut self) -> Vec<ValueCap> {
        let script = self.world.script.lock().unwrap();
        script.get(&self.path).map_or(Vec::new(), |s| s.caps.iter().map(|c| c.0).collect())
    }

    fn usage_value(&mut self, _report: &[u8], cap: &ValueCap) -> Option<u32> {
        let script = self.world.script.lock().unwrap();
        let caps = &script.get(&self.path)?.caps;
        let same = |c: &ValueCap| (c.usage_page, c.usage, c.report_id) == (cap.usage_page, cap.usage, cap.report_id);
        caps.iter().find(|c| same(&c.0))?.1
    }
}

impl Host for World {
    fn open(&self, path: &str, write: bool) -> Result<Box<dyn Device + '_>, Fail> {
        let n = self.ifaces.iter().position(|d| d.path == path).expect("打开了不存在的接口");
        self.note(format!("o{n}{}", if write { 'w' } else { 'r' }));
        if self.flag(path, "openfail") {
            return Err(Fail::Io("打开接口失败".into()));
        }
        Ok(Box::new(FakeDevice { world: self, path: path.into(), n }))
    }

    fn enumerate(&self, only: Option<&[(u16, u16)]>) -> Vec<Iface> {
        self.ifaces.iter().filter(|d| only.is_none_or(|o| o.contains(&(d.vid, d.pid)))).cloned().collect()
    }

    fn present_ids(&self) -> Vec<(u16, u16)> {
        self.ifaces.iter().map(|d| (d.vid, d.pid)).collect()
    }

    fn audio_ids(&self) -> Vec<(u16, u16)> {
        self.audio.clone()
    }

    fn xinput_pads(&self) -> Option<Vec<Pad>> {
        self.pads.clone()
    }

    fn xinput_battery(&self, slot: u32) -> Option<[u8; 2]> {
        self.battery.get(&slot).copied()
    }

    fn report_ids(&self, path: &str) -> [Vec<u8>; 3] {
        self.script.lock().unwrap().get(path).map_or_else(Default::default, |s| s.ids.clone())
    }
}

impl Clock for World {
    fn now_us(&self) -> u64 {
        self.now.load(Ordering::Relaxed)
    }

    fn sleep_ms(&self, ms: u64) {
        self.note(format!("s{ms}"));
        self.now.fetch_add(ms * 1000, Ordering::Relaxed);
    }

    fn unix_time(&self) -> f64 {
        UNIX
    }
}

fn with_ctx<T>(world: &World, run: impl FnOnce(Ctx) -> T) -> T {
    let hidpp = Mutex::default();
    run(Ctx { host: world, clock: world, hidpp: &hidpp })
}

/// 用完即删的配置目录。
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!("{}_{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("golden_tmp").join(name);
        std::fs::create_dir_all(&dir).expect("建临时目录");
        TempDir(dir)
    }

    fn store(&self, config: &Value) -> Store {
        std::fs::write(self.0.join("config.json"), config.to_string()).expect("写配置");
        Store::new(self.0.clone())
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 收集不一致的用例，最后一起报告。
#[derive(Default)]
struct Report {
    total: usize,
    failed: usize,
    first: Vec<String>,
}

impl Report {
    fn check(&mut self, got: &Value, want: &Value, what: impl FnOnce() -> String) {
        self.total += 1;
        if got != want {
            self.failed += 1;
            if self.first.len() < 8 {
                self.first.push(format!("{}\n    得到 {got}\n    应为 {want}", what()));
            }
        }
    }

    fn finish(self, name: &str) {
        println!("golden {name}: {} 项比较，{} 项不一致", self.total, self.failed);
        assert!(self.total > 0, "{name}: 没有用例");
        assert!(self.failed == 0, "{name}: {}/{} 不一致\n{}", self.failed, self.total, self.first.join("\n"));
    }
}

fn index_of(p: &Profile) -> usize {
    PROFILES.iter().position(|q| std::ptr::eq(p, q)).expect("条目在表里")
}

fn got_value(result: Result<Option<protocol::Got>, Fail>) -> Value {
    match result {
        Ok(None) => Value::Null,
        Ok(Some(g)) => json!([g.level, g.status.name(), hex(&g.raw)]),
        Err(Fail::NoBattery(why)) => json!({ "nobattery": why }),
        Err(Fail::Short) => json!("short"),
        Err(Fail::Io(_)) => json!("io"),
        Err(Fail::Bad) => json!("bad"),
    }
}

fn run_reads(name: &str) {
    assert_eq!(num(&data()["stats"]["profiles"]) as usize, PROFILES.len(), "协议条目数不同");
    let mut report = Report::default();
    let mut levels = HashSet::new();
    for case in list(data(), name) {
        let index = num(&case["p"]) as usize;
        let world = World::new(case);
        let got = with_ctx(&world, |ctx| protocol::read(ctx, &world.ifaces, &PROFILES[index]));
        if let Ok(Some(g)) = &got
            && (g.level.is_some() || g.status == protocol::Status::Charging)
        {
            levels.insert(index);
        }
        let got = json!([got_value(got), world.ops()]);
        let want = json!([case["want"], case["ops"]]);
        report.check(&got, &want, || {
            format!("{} #{index} {} script={}", case["ifaces"][0]["path"], PROFILES[index].name, case["script"])
        });
    }
    if name == "reads" {
        let missing: Vec<usize> = (0..PROFILES.len()).filter(|i| !levels.contains(i)).collect();
        assert!(report.failed > 0 || missing.is_empty(), "这些条目没读出过电量: {missing:?}");
    }
    report.finish(name);
}

#[test]
fn every_table_entry_reads_the_same() {
    run_reads("reads");
}

#[test]
fn random_replies_read_the_same() {
    run_reads("random_reads");
}

#[test]
fn parsers_match() {
    let devices = ifaces(&data()["parser_ifaces"]);
    let mut report = Report::default();
    for group in list(data(), "parsers") {
        let p = &PROFILES[num(&group["p"]) as usize];
        let parse = match text(group, "which") {
            "parse" => p.parse,
            "link" => p.link.map(|l| l.1),
            _ => p.charge.map(|c| c.1),
        }
        .unwrap_or_else(|| panic!("{} 缺解析函数 {}", p.name, group["name"]));
        for case in list(group, "cases") {
            let d = &devices[num(&case[0]) as usize];
            let reply = unhex(case[1].as_str().unwrap_or_default());
            let got = match parsers::run(parse, &reply, d) {
                Ok(None) => Value::Null,
                Ok(Some(parsers::Reply::Off)) => json!("off"),
                Ok(Some(parsers::Reply::Level(level, status))) => json!([level, status.name()]),
                Ok(Some(parsers::Reply::Link(up))) => json!({ "link": up }),
                Ok(Some(parsers::Reply::State(s))) => json!({ "state": s.name() }),
                Err(Fail::Short) => json!("short"),
                Err(_) => json!("bad"),
            };
            report.check(&got, &case[2], || format!("{} pid={:04X} {}", group["name"], d.pid, case[1]));
        }
    }
    report.finish("parsers");
}

#[test]
fn lookup_matches() {
    let lookup = &data()["lookup"];
    let mut report = Report::default();
    let found = |vid: u16, pid: u16, ifs: Option<&[Iface]>| {
        let rows: Vec<usize> = protocol::lookup(vid, pid, ifs).into_iter().map(index_of).collect();
        (json!(rows), json!(protocol::supported(vid, pid, ifs)))
    };
    for case in list(lookup, "plain") {
        let (vid, pid) = (num(&case[0]) as u16, num(&case[1]) as u16);
        let (rows, supported) = found(vid, pid, None);
        report.check(&json!([rows, supported]), &json!([case[2], case[3]]), || format!("{vid:04X}:{pid:04X}"));
    }
    for case in list(lookup, "ifaces") {
        let ifs = ifaces(&case[0]);
        let (rows, supported) = found(ifs[0].vid, ifs[0].pid, Some(&ifs));
        report.check(&json!([rows, supported]), &json!([case[1], case[2]]), || format!("{:?}", ifs[0]));
    }
    let aliases: BTreeMap<String, String> = protocol::wired_aliases()
        .into_iter()
        .map(|((a, b), (c, d))| (config::id_text(a, b), config::id_text(c, d)))
        .collect();
    let want: BTreeMap<String, String> = list(lookup, "aliases")
        .iter()
        .map(|a| (a[0].as_str().unwrap_or_default().into(), a[1].as_str().unwrap_or_default().into()))
        .collect();
    report.check(&json!(aliases), &json!(want), || "有线别名".into());
    report.finish("lookup");
}

#[test]
fn product_patterns_match() {
    let mut report = Report::default();
    for case in list(data(), "patterns") {
        let pattern = case[0].as_str().expect("正则");
        for (texts, want) in [(&case[1], true), (&case[2], false)] {
            for t in texts.as_array().into_iter().flatten() {
                let got = protocol::pattern::search(pattern, t.as_str().unwrap_or_default());
                report.check(&json!(got), &json!(want), || format!("{pattern} 对 {t}"));
            }
        }
    }
    report.finish("patterns");
}

fn reading_value(r: &Reading) -> Value {
    json!({
        "ok": r.ok, "level": r.level, "status": r.status, "source": r.source, "detail": r.detail,
        "name": r.name, "raw": hex(&r.raw), "present": r.present, "stale": r.stale, "vid": r.vid,
        "pid": r.pid, "usage_page": r.usage_page, "hid_known": r.hid_known, "kind": r.kind,
    })
}

fn run_chain(name: &str) {
    let dir = TempDir::new();
    let mut report = Report::default();
    for case in list(data(), name) {
        let world = World::new(case);
        let store = dir.store(&case["config"]);
        let device = config::Device {
            vid: num(&case["device"]["vid"]) as u16,
            pid: num(&case["device"]["pid"]) as u16,
            name: text(&case["device"], "name").into(),
            kind: None,
        };
        let got = with_ctx(&world, |ctx| read::read_saved(ctx, &store, &device, &world.ifaces));
        let got = got.map_or_else(|_| json!("exc"), |r| reading_value(&r));
        let after = Value::Object(store.load());
        let got = json!([got, world.ops(), after]);
        let want = json!([case["want"], case["ops"], case["config_after"]]);
        report.check(&got, &want, || {
            format!("{} config={} script={}", case["device"], case["config"], case["script"])
        });
    }
    report.finish(name);
}

#[test]
fn whole_device_table() {
    run_chain("table");
}

#[test]
fn sleeping_and_refusing_devices() {
    run_chain("sleeping");
}

#[test]
fn standard_hid_battery() {
    run_chain("standard");
}

#[test]
fn wired_aliases() {
    run_chain("alias");
}

#[test]
fn xinput_pads() {
    run_chain("xinput");
}

#[test]
fn learned_protocols() {
    run_chain("learned");
}

#[test]
fn device_kinds() {
    let mut report = Report::default();
    for case in list(data(), "kind") {
        let world = World::new(case);
        let (vid, pid) = (num(&case["vid"]) as u16, num(&case["pid"]) as u16);
        let got = device_kind(&world, vid, pid, text(case, "name"), &world.ifaces);
        report.check(&json!(got), &case["want"], || case.to_string());
    }
    report.finish("kind");
}

#[test]
fn config_files() {
    let mut report = Report::default();
    for case in list(data(), "config") {
        let dir = TempDir::new();
        for (name, body) in case["files"].as_object().into_iter().flatten() {
            std::fs::write(dir.0.join(name), body.as_str().unwrap_or_default()).expect("写配置");
        }
        let cfg = Store::new(dir.0.clone()).load();
        let devices: Vec<Value> = config::saved_devices(&cfg)
            .into_iter()
            .map(|d| {
                let mut item = json!({"vid": d.vid, "pid": d.pid, "name": d.name});
                if let Some(kind) = d.kind {
                    item["kind"] = json!(kind);
                }
                item
            })
            .collect();
        let interval = config::clamp_interval(cfg.get("interval"));
        let got = json!({"config": cfg, "devices": devices, "interval": interval});
        report.check(&got, &case["want"], || case["files"].to_string());
    }
    report.finish("config");
}

/// 旧文件夹只读：导入时原样复制，之后不再导入，旧文件一个字节都不变。
#[test]
fn import_copies_old_config_without_touching_it() {
    for case in list(data(), "config") {
        let (old, new) = (TempDir::new(), TempDir::new());
        let files: Vec<(&String, &str)> = case["files"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| (k, v.as_str().unwrap_or_default()))
            .collect();
        for (name, body) in &files {
            std::fs::write(old.0.join(name), body).expect("写旧配置");
        }
        let store = Store::new(new.0.join("Voltring"));
        store.import_from(&old.0);
        assert_eq!(Value::Object(store.load()), case["want"]["config"], "{}", case["files"]);
        assert_eq!(std::fs::read_dir(&old.0).expect("旧目录").count(), files.len(), "旧目录里多了文件");
        for (name, body) in &files {
            assert_eq!(std::fs::read_to_string(old.0.join(name)).expect("旧文件"), *body);
        }
        // 已有自己的配置就不再导入
        if store.file().exists() {
            std::fs::write(old.0.join("config.json"), r#"{"devices":[],"later":1}"#).expect("写旧配置");
            store.import_from(&old.0);
            assert_eq!(Value::Object(store.load()), case["want"]["config"]);
        }
    }
}

fn reading_of(v: &Value) -> Reading {
    Reading {
        ok: v["ok"] == true,
        level: v["level"].as_i64(),
        status: text(v, "status").into(),
        source: text(v, "source").into(),
        detail: text(v, "detail").into(),
        name: text(v, "name").into(),
        raw: unhex(text(v, "raw")),
        ts: v["ts"].as_f64().unwrap_or(0.0),
        present: v["present"] == true,
        stale: v["stale"] == true,
        vid: num(&v["vid"]) as u16,
        pid: num(&v["pid"]) as u16,
        usage_page: num(&v["usage_page"]) as u16,
        hid_known: v["hid_known"] == true,
        kind: text(v, "kind").into(),
    }
}

/// 没读到过电量的条目时间是生成时的真实时刻，不比较。
fn snapshot(readings: &[(String, Reading)], want: &Value) -> (Value, Value) {
    let mut got = serde_json::Map::new();
    for (key, r) in readings {
        let mut v = reading_value(r);
        v["ts"] = json!(r.ts);
        got.insert(key.clone(), v);
    }
    let mut got = Value::Object(got);
    let mut want = want.clone();
    for side in [&mut got, &mut want] {
        for v in side.as_object_mut().into_iter().flat_map(|m| m.values_mut()) {
            if v["ok"] != true {
                v["ts"] = Value::Null;
            }
        }
    }
    (got, want)
}

fn pending_value(p: &Pending) -> Value {
    json!({ "vid": p.vid, "pid": p.pid, "name": p.name, "kind": p.kind, "level": p.level })
}

/// 改名、删除、换图标、改间隔、插拔和回答询问的随机序列，对照 Python 版的 App。
#[test]
fn device_list_edits() {
    let dir = TempDir::new();
    let mut report = Report::default();
    let (mut asked, mut added) = (0, 0);
    for (number, case) in list(data(), "edits").iter().enumerate() {
        let store = dir.store(&case["config"]);
        let mut world = World::new(case);
        let mut core = with_ctx(&world, |ctx| Core::prime(ctx, &store));
        let (got, want) = snapshot(&core.readings, &case["start"]["readings"]);
        report.check(&got, &want, || format!("第 {number} 组开始"));
        for (i, step) in list(case, "steps").iter().enumerate() {
            if step["op"] == "hotplug" {
                world.ifaces = ifaces(&step["ifaces"]);
            }
            let key = text(step, "key").to_string();
            let (refresh, notices) = with_ctx(&world, |ctx| {
                let mut notices = Vec::new();
                let refresh = match text(step, "op") {
                    "hotplug" => {
                        let (changed, new) = core.hotplug(world.present_ids(), &store);
                        for p in app::probe(ctx, &store, &new) {
                            asked += 1;
                            core.found(p);
                        }
                        changed
                    }
                    "answer" => {
                        let op = Op::Answer {
                            vid: num(&step["vid"]) as u16,
                            pid: num(&step["pid"]) as u16,
                            add: step["add"] == true,
                        };
                        let refresh = core.apply(ctx, &store, op);
                        added += usize::from(refresh);
                        refresh
                    }
                    "rename" => core.apply(ctx, &store, Op::Rename(key.clone(), text(step, "name").into())),
                    "kind" => core.apply(ctx, &store, Op::SetKind(key.clone(), text(step, "kind").into())),
                    "remove" => core.apply(ctx, &store, Op::Remove(key.clone())),
                    "interval" => core.apply(ctx, &store, Op::SetInterval(num(&step["seconds"]) as u32)),
                    "publish" => {
                        notices.extend(core.publish(ctx, &store, &key, reading_of(&step["in"])));
                        if step["notified"] == true
                            && let Some((k, _)) = notices.first()
                        {
                            core.notified(k);
                        }
                        false
                    }
                    other => panic!("不认识的操作 {other}"),
                };
                (refresh, notices)
            });
            let (readings, expected) = snapshot(&core.readings, &step["readings"]);
            let pending: Vec<Value> = core.pending.iter().map(pending_value).collect();
            let got = json!([refresh, notices, readings, pending, Value::Object(store.load())]);
            let want = json!([step["refresh"], step["notices"], expected, step["pending"], step["config"]]);
            report.check(&got, &want, || format!("第 {number} 组第 {i} 步 {}", step["op"]));
        }
    }
    println!("询问 {asked} 次，添加 {added} 台");
    assert!(asked > 100 && added > 30, "随机序列没走到添加流程");
    report.finish("edits");
}

#[test]
fn state_changes() {
    let dir = TempDir::new();
    let mut report = Report::default();
    for (number, case) in list(data(), "state").iter().enumerate() {
        let store = dir.store(&case["config"]);
        let mut world = World::default();
        let steps = list(case, "steps");
        let present = |v: &Value| -> Vec<(u16, u16)> {
            v.as_array().into_iter().flatten().map(|p| (num(&p[0]) as u16, num(&p[1]) as u16)).collect()
        };
        world.ifaces = present(&steps[0]["present"])
            .into_iter()
            .map(|(vid, pid)| Iface { vid, pid, ..Iface::default() })
            .collect();
        with_ctx(&world, |ctx| {
            let mut core = Core::prime(ctx, &store);
            for (i, step) in steps.iter().enumerate() {
                let (got, want) = match text(step, "op") {
                    "publish" => {
                        let key = text(step, "key");
                        let notice = core.publish(ctx, &store, key, reading_of(&step["in"]));
                        (json!(notice.into_iter().collect::<Vec<_>>()), step["notices"].clone())
                    }
                    "notified" => {
                        core.notified(text(step, "key"));
                        (Value::Null, Value::Null)
                    }
                    "hotplug" => (json!(core.hotplug(present(&step["present"]), &store).0), step["refresh"].clone()),
                    _ => (Value::Null, Value::Null),
                };
                let (readings, expected) = snapshot(&core.readings, &step["readings"]);
                report.check(&json!([got, readings]), &json!([want, expected]), || {
                    format!("第 {number} 组第 {i} 步 {step}")
                });
            }
        });
        report.check(&Value::Object(store.load()), &case["config_after"], || format!("第 {number} 组配置"));
    }
    report.finish("state");
}
