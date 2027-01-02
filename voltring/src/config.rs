//! 配置文件 %APPDATA%\Voltring\config.json。字段和 Python 版相同，不认识的字段原样保留。
//! 旧文件夹（BatteryTray）只读：第一次启动时复制一份过来，之后再也不碰。

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde_json::{Map, Value};

pub type Config = Map<String, Value>;

pub const KINDS: [&str; 5] = ["mouse", "keyboard", "headset", "gamepad", "other"];

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub vid: u16,
    pub pid: u16,
    pub name: String,
    /// 用户手动选过的类别
    pub kind: Option<String>,
}

impl Device {
    pub fn key(&self) -> String {
        device_key(self.vid, self.pid)
    }
}

pub fn device_key(vid: u16, pid: u16) -> String {
    format!("x{vid:04X}{pid:04X}")
}

pub fn id_text(vid: u16, pid: u16) -> String {
    format!("{vid:04X}:{pid:04X}")
}

/// Python 的 int(text, base)：容许两端空白、正负号和数字间的下划线。
fn py_parse(text: &str, base: u32) -> Option<i64> {
    let text = text.trim();
    let (sign, mut digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    if base == 16 && (digits.starts_with("0x") || digits.starts_with("0X")) {
        digits = digits[2..].strip_prefix('_').unwrap_or(&digits[2..]);
    }
    if digits.is_empty() || digits.starts_with(['_', '+', '-']) || digits.ends_with('_') || digits.contains("__") {
        return None;
    }
    i64::from_str_radix(&digits.replace('_', ""), base).ok().map(|v| sign * v)
}

/// Python 的 int(value)。
pub fn py_int(value: &Value) -> Option<i64> {
    match value {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f.trunc() as i64)),
        Value::String(s) => py_parse(s, 10),
        _ => None,
    }
}

/// Python 的 float(value)。
pub fn py_float(value: &Value) -> Option<f64> {
    match value {
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Python 的 str(value)。数组和对象在这里不会当名字用，给出 JSON 文本即可。
pub fn py_str(value: &Value) -> String {
    match value {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Python 的 bool(value)。
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// "VVVV:PPPP" → (vid, pid)。
pub fn id_pair(value: &Value) -> Option<(u16, u16)> {
    let text = py_str(value);
    let (a, b) = text.split_once(':')?;
    Some((u16::try_from(py_parse(a, 16)?).ok()?, u16::try_from(py_parse(b, 16)?).ok()?))
}

pub fn clamp_interval(value: Option<&Value>) -> u32 {
    value.map_or(Some(60), py_int).map_or(60, |v| v.clamp(30, 1800) as u32)
}

pub fn saved_devices(cfg: &Config) -> Vec<Device> {
    let Some(Value::Array(list)) = cfg.get("devices") else { return Vec::new() };
    list.iter()
        .filter_map(|d| {
            let id = |key| d.get(key).and_then(py_int).and_then(|v| u16::try_from(v).ok());
            Some(Device {
                vid: id("vid")?,
                pid: id("pid")?,
                name: d.get("name").map(py_str).unwrap_or_default(),
                kind: d.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k)).map(String::from),
            })
        })
        .collect()
}

pub fn protocols(cfg: &Config) -> Option<&Config> {
    cfg.get("protocols").and_then(Value::as_object)
}

/// 取 cfg[name] 这个对象，没有或类型不对就换成空对象。
pub fn section<'a>(cfg: &'a mut Config, name: &str) -> &'a mut Config {
    let slot = cfg.entry(name).or_insert(Value::Null);
    if !slot.is_object() {
        *slot = Value::Object(Map::new());
    }
    slot.as_object_mut().expect("刚刚设成了对象")
}

enum File {
    Good(Config),
    /// 读到了内容但解析不出来
    Broken,
    Missing,
}

fn read_file(path: &Path) -> File {
    let Ok(bytes) = fs::read(path) else { return File::Missing };
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    match serde_json::from_slice(text) {
        Ok(Value::Object(map)) => File::Good(map),
        _ => File::Broken,
    }
}

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn write_json(path: &Path, cfg: &Config) -> std::io::Result<()> {
    let mut f = fs::File::create(path)?;
    f.write_all(serde_json::to_string_pretty(cfg)?.as_bytes())?;
    f.sync_all()
}

pub struct Store {
    dir: PathBuf,
    lock: Mutex<()>,
}

impl Store {
    pub fn new(dir: PathBuf) -> Store {
        Store { dir, lock: Mutex::new(()) }
    }

    /// %APPDATA% 下的某个文件夹；没有 APPDATA 时用程序所在目录。
    pub fn base_dir(name: &str) -> PathBuf {
        let base = std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(PathBuf::from);
        let base = base.or_else(|| std::env::current_exe().ok()?.parent().map(Path::to_path_buf));
        base.unwrap_or_default().join(name)
    }

    pub fn file(&self) -> PathBuf {
        self.dir.join("config.json")
    }

    fn load_locked(&self) -> Config {
        let path = self.file();
        match read_file(&path) {
            File::Good(cfg) => return cfg,
            // 坏文件先改名留着，免得下次保存把它盖掉
            File::Broken => {
                let spare = (0..100)
                    .map(|n| beside(&path, &if n == 0 { ".broken".into() } else { format!(".broken{n}") }))
                    .find(|p| !p.exists());
                if let Some(spare) = spare {
                    let _ = fs::rename(&path, spare);
                }
            }
            File::Missing => {}
        }
        // 主文件缺失或损坏时，退回上一次保存成功的备份
        for suffix in [".bak", ".old"] {
            if let File::Good(cfg) = read_file(&beside(&path, suffix)) {
                return cfg;
            }
        }
        Config::new()
    }

    fn save_locked(&self, cfg: &Config) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let path = self.file();
        let tmp = beside(&path, ".tmp");
        write_json(&tmp, cfg)?;
        // 覆盖前先留一份当前可解析的旧配置
        if let File::Good(previous) = read_file(&path) {
            let _ = write_json(&beside(&path, ".bak"), &previous);
        }
        fs::rename(&tmp, &path)
    }

    pub fn load(&self) -> Config {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        self.load_locked()
    }

    /// 在同一把锁里读、改、写；change 返回 false 表示不用写。写失败时忽略，和 Python 版一样。
    pub fn update(&self, change: impl FnOnce(&mut Config) -> bool) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut cfg = self.load_locked();
        if change(&mut cfg) {
            let _ = self.save_locked(&cfg);
        }
    }

    /// 第一次启动且自己还没有任何配置时，从旧文件夹复制一份（只读旧文件）。
    pub fn import_from(&self, old: &Path) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mine = self.file();
        if ["", ".bak", ".old", ".broken"].iter().any(|s| beside(&mine, s).exists()) {
            return;
        }
        let source = old.join("config.json");
        for path in [source.clone(), beside(&source, ".bak"), beside(&source, ".old")] {
            if matches!(read_file(&path), File::Good(_)) {
                // 按字节复制，字段和格式原样保留
                if let Ok(bytes) = fs::read(&path)
                    && fs::create_dir_all(&self.dir).is_ok()
                {
                    let tmp = beside(&mine, ".tmp");
                    if fs::write(&tmp, bytes).is_ok() {
                        let _ = fs::rename(&tmp, &mine);
                    }
                }
                return;
            }
        }
    }
}
