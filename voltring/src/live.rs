//! 把真实的设备、配置和后台线程接到命令行和界面上。

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use crate::{
    app::{App, Command, Core, Op, Snapshot, System, Update},
    config::{self, Store},
    device::Host,
    flyout::Flyout,
    hid,
    read::{self, Reading},
    startup,
    tray::Tray,
    view::{self, Model, TrayItem},
};

/// 开机启动后先安静这么久，别和刚登录的一堆东西抢着弹窗。
pub const HOLD_MS: u32 = 60_000;

/// 安静期里发现的新设备先攒着。时间是主循环的毫秒时钟。
pub struct Hold {
    until: f64,
}

impl Hold {
    pub fn new(booting: bool) -> Hold {
        Hold { until: if booting { f64::from(HOLD_MS) } else { 0.0 } }
    }

    pub fn ready(&self, t: f64) -> bool {
        t >= self.until
    }

    /// 定时器到点了。它可能比时钟早几毫秒，以定时器为准。
    pub fn over(&mut self) {
        self.until = 0.0;
    }
}

/// 自己的配置放在 %APPDATA%\Voltring；第一次启动时从旧文件夹只读复制一份。
fn system() -> System {
    let store = Store::new(Store::base_dir("Voltring"));
    store.import_from(&Store::base_dir("BatteryTray"));
    System {
        host: Box::new(hid::System::default()),
        clock: Box::new(hid::SystemClock::default()),
        hidpp: Mutex::default(),
        store,
    }
}

/// --once：读一次电量并打印。
pub fn print_once() {
    let sys = system();
    let devices = config::saved_devices(&sys.store.load());
    if devices.is_empty() {
        println!("还没有添加设备：请先运行托盘程序，插入接收器后按提示添加");
        return;
    }
    // 不写回上次电量，避免和正在运行的托盘程序抢同一个配置文件
    let ctx = sys.ctx();
    let results = read::read_all(ctx, &sys.store, &devices, &|_, _| {});
    for (_, r) in read::apply_last_known(ctx, &sys.store, results, false) {
        println!("{}", once_line(&r));
    }
}

fn once_line(r: &Reading) -> String {
    let (true, Some(level)) = (r.ok, r.level) else {
        return format!("{}：{}", r.name, if r.detail.is_empty() { "未连接" } else { &r.detail });
    };
    let charging = if r.status == "charging" { "，充电中" } else { "" };
    let note = if r.stale { &r.detail } else { &r.source };
    format!("{}：{level}%{charging}（{note}）", r.name)
}

/// --list：列出 HID 接口。
pub fn list_devices() {
    for d in hid::System::default().enumerate(None) {
        println!("{} | {} | {} | {}", d.label(), d.manufacturer, d.product, d.instance);
    }
}

enum Stage {
    /// 托盘和浮层建好之前
    Primed(Box<Core>),
    Running(App),
}

/// 主线程这一侧：最近一次快照。
pub struct Live {
    sys: Arc<System>,
    stage: Option<Stage>,
    shown: Snapshot,
    interval: u32,
    /// “启动”文件夹和本程序的路径；测试时换成临时目录
    startup_at: Option<(PathBuf, PathBuf)>,
    startup: bool,
    /// 设置页左下角要临时显示的出错原因
    error: Option<String>,
    /// 已经知道在等回答的设备，只有新出现的才弹窗
    known: HashSet<(u16, u16)>,
    new_ask: bool,
}

impl Live {
    /// 读配置，用上次电量填好初始状态。
    pub fn prepare() -> Live {
        let sys = Arc::new(system());
        let interval = config::clamp_interval(sys.store.load().get("interval"));
        let core = Core::prime(sys.ctx(), &sys.store);
        let shown = Snapshot { readings: core.readings.clone(), devices: core.devices.clone(), ..Snapshot::default() };
        Live {
            sys,
            stage: Some(Stage::Primed(Box::new(core))),
            shown,
            interval,
            startup_at: startup::folder().zip(std::env::current_exe().ok()),
            startup: false,
            error: None,
            known: HashSet::new(),
            new_ask: false,
        }
    }

    /// 开始后台读取和定时刷新。
    pub fn start(&mut self, tray: &Tray) {
        if let Some(Stage::Primed(core)) = self.stage.take() {
            self.stage = Some(Stage::Running(App::start(Arc::clone(&self.sys), *core, tray.waker())));
            tray.start_timer(self.interval);
        }
    }

    pub fn model(&self) -> Model {
        let mut model = Model::live(&self.shown, self.interval);
        model.startup = self.startup;
        if let Some(e) = &self.error {
            model.stamp.clone_from(e);
        }
        model
    }

    pub fn tray(&self) -> Vec<TrayItem> {
        view::live_tray(&self.shown.readings)
    }

    /// 快捷方式可能被别人删了改了，打开设置页时看一眼实际情况。
    pub fn check_startup(&mut self) {
        self.startup = self.startup_at.as_ref().is_some_and(|(dir, exe)| startup::enabled(dir, exe));
    }

    pub fn toggle_startup(&mut self) {
        let done = match &self.startup_at {
            Some((dir, exe)) => startup::set(dir, exe, !self.startup).map_err(|e| e.to_string()),
            None => Err("找不到“启动”文件夹".into()),
        };
        self.error = done.err().map(|e| format!("设置失败：{e}"));
        self.check_startup();
    }

    /// 界面上的修改：先改自己手里的快照让画面立刻跟上，再交给状态线程落实。
    pub fn apply(&mut self, op: Op, tray: &mut Tray) {
        let s = &mut self.shown;
        match &op {
            Op::Rename(key, name) => {
                for (_, r) in s.readings.iter_mut().filter(|(k, _)| k == key) {
                    r.name.clone_from(name);
                }
            }
            Op::Remove(key) => {
                s.readings.retain(|(k, _)| k != key);
                s.devices.retain(|d| d.key() != *key);
                tray.set(view::live_tray(&s.readings));
            }
            Op::SetKind(key, kind) => {
                for d in s.devices.iter_mut().filter(|d| d.key() == *key) {
                    d.kind = (!kind.is_empty()).then(|| kind.clone());
                }
                for (_, r) in s.readings.iter_mut().filter(|(k, _)| k == key && !kind.is_empty()) {
                    r.kind.clone_from(kind);
                }
            }
            Op::SetInterval(seconds) => {
                self.interval = *seconds;
                tray.start_timer(*seconds);
            }
            Op::Answer { vid, pid, .. } => s.pending.retain(|p| (p.vid, p.pid) != (*vid, *pid)),
        }
        self.send(Command::Op(op));
    }

    /// 有没有刚冒出来、还没问过的新设备。
    pub fn take_new_ask(&mut self) -> bool {
        std::mem::take(&mut self.new_ask)
    }

    pub fn asking(&self) -> bool {
        !self.shown.pending.is_empty()
    }

    fn send(&self, command: Command) {
        if let Some(Stage::Running(app)) = &self.stage {
            app.send(command);
        }
    }

    pub fn refresh(&self) {
        self.send(Command::Refresh);
    }

    pub fn hotplug(&self) {
        self.send(Command::Hotplug);
    }

    /// 取走后台送来的结果，更新托盘和浮层。
    pub fn receive(&mut self, tray: &mut Tray, fly: &mut Flyout, t: f64) {
        let Some(Stage::Running(app)) = &self.stage else { return };
        let updates: Vec<Update> = app.updates().collect();
        for update in updates {
            match update {
                Update::Snapshot(s) => {
                    let ids: HashSet<(u16, u16)> = s.pending.iter().map(|p| (p.vid, p.pid)).collect();
                    self.new_ask |= ids.difference(&self.known).next().is_some();
                    self.known = ids;
                    self.shown = s;
                    self.error = None;
                    tray.set(self.tray());
                    fly.set_model(self.model(), t);
                }
                Update::Notice((key, text)) => {
                    if tray.notify(&text) {
                        self.send(Command::Notified(key));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_holds_questions_for_a_minute() {
        let mut hold = Hold::new(true);
        assert!(!hold.ready(0.0));
        assert!(!hold.ready(59_999.0));
        assert!(hold.ready(60_000.0));
        hold.over();
        assert!(hold.ready(59_990.0));
        assert!(Hold::new(false).ready(0.0));
    }

    #[test]
    fn once_output_matches_the_original_format() {
        let mut r = Reading { name: "鼠标".into(), ok: true, level: Some(80), source: "厂商协议 · X".into(), ..Reading::default() };
        assert_eq!(once_line(&r), "鼠标：80%（厂商协议 · X）");
        r.status = "charging".into();
        assert_eq!(once_line(&r), "鼠标：80%，充电中（厂商协议 · X）");
        r.stale = true;
        r.detail = "上次更新 10:00 · 设备休眠".into();
        r.status = "unknown".into();
        assert_eq!(once_line(&r), "鼠标：80%（上次更新 10:00 · 设备休眠）");
        r.ok = false;
        assert_eq!(once_line(&r), "鼠标：上次更新 10:00 · 设备休眠");
    }
}
