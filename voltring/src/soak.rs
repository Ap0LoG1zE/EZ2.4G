//! 长时间刷新后内存、句柄、GDI 对象有没有上涨。默认不跑：
//!     cargo test --release soak -- --ignored --nocapture --test-threads=1
//! real_devices 会向真机发和平时刷新一样的查询，配置写在 target 下的临时目录。

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use windows::Win32::System::{
    ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
    Threading::{GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources, GetProcessHandleCount},
};

use crate::{
    app::{App, Command, Core, System, Update},
    config::{Store, saved_devices},
    device::{Clock, Device, Fail, Host, Iface, Pad},
    golden::World,
    hid,
    tray::Tray,
    view,
};

#[derive(Debug)]
#[allow(dead_code, reason = "只打印")]
struct Use {
    private_kb: usize,
    handles: u32,
    gdi: u32,
    user: u32,
}

fn usage() -> Use {
    let mut mem = PROCESS_MEMORY_COUNTERS_EX::default();
    let mut handles = 0;
    // SAFETY: 结构大小和传入的一致
    unsafe {
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut mem).cast::<PROCESS_MEMORY_COUNTERS>(), size);
        let _ = GetProcessHandleCount(GetCurrentProcess(), &mut handles);
        Use {
            private_kb: mem.PrivateUsage / 1024,
            handles,
            gdi: GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS),
            user: GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS),
        }
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("soak").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("建临时目录");
    dir
}

/// 走完整的后台线程和托盘更新刷新 rounds 次，前 warmup 次不计。
fn refresh(sys: System, rounds: usize, warmup: usize) {
    let sys = Arc::new(sys);
    let core = Core::prime(sys.ctx(), &sys.store);
    let mut tray = Tray::new(view::live_tray(&core.readings)).expect("托盘");
    let (woke, wakes) = mpsc::channel();
    let app = App::start(Arc::clone(&sys), core, move || {
        let _ = woke.send(());
    });
    // 等这一轮结束，返回最后一次快照里读到电量的台数
    let round = |tray: &mut Tray| loop {
        wakes.recv_timeout(Duration::from_secs(60)).expect("后台没有结果");
        for update in app.updates() {
            let Update::Snapshot(s) = update else { continue };
            tray.set(view::live_tray(&s.readings));
            if !s.refreshing {
                return s.readings.iter().filter(|(_, r)| r.ok && !r.stale).count();
            }
        }
    };
    round(&mut tray);
    let mut before = usage();
    let mut start = Instant::now();
    for i in 0..rounds + warmup {
        app.send(Command::Refresh);
        let answered = round(&mut tray);
        if i + 1 == warmup {
            before = usage();
            start = Instant::now();
        }
        if i == 0 || (i + 1) % 100 == 0 {
            println!("第 {} 轮：读到 {answered} 台  {:?}", i + 1, usage());
        }
    }
    println!("预热后: {before:?}\n结束时: {:?}\n{rounds} 轮用时 {:?}", usage(), start.elapsed());
}

impl Host for Arc<World> {
    fn open(&self, path: &str, write: bool) -> Result<Box<dyn Device + '_>, Fail> {
        (**self).open(path, write)
    }

    fn enumerate(&self, only: Option<&[(u16, u16)]>) -> Vec<Iface> {
        (**self).enumerate(only)
    }

    fn present_ids(&self) -> Vec<(u16, u16)> {
        (**self).present_ids()
    }

    fn audio_ids(&self) -> Vec<(u16, u16)> {
        (**self).audio_ids()
    }

    fn xinput_pads(&self) -> Option<Vec<Pad>> {
        (**self).xinput_pads()
    }

    fn xinput_battery(&self, slot: u32) -> Option<[u8; 2]> {
        (**self).xinput_battery(slot)
    }

    fn report_ids(&self, path: &str) -> [Vec<u8>; 3] {
        (**self).report_ids(path)
    }
}

impl Clock for Arc<World> {
    fn now_us(&self) -> u64 {
        (**self).now_us()
    }

    fn sleep_ms(&self, ms: u64) {
        (**self).sleep_ms(ms)
    }

    fn unix_time(&self) -> f64 {
        (**self).unix_time()
    }
}

#[test]
#[ignore = "长时间测试"]
fn fake_device_500_refreshes() {
    let rounds = std::env::var("SOAK_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(500);
    // 两台有固定回复的设备（电量交替变化，托盘图标跟着重画）和一台一直没应答的
    // 只取三条就把整份数据扔掉，免得几百 MB 的占用盖住要看的变化
    let cases: Vec<Value> = {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden.json")).expect("对照数据");
        let data: Value = serde_json::from_str(&text).expect("对照数据");
        data["table"].as_array().expect("对照数据").iter().take(3).cloned().collect()
    };
    let mut merged = json!({"ifaces": [], "script": {}, "audio": [], "pads": null, "battery": {}});
    let mut devices = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        devices.push(case["device"].clone());
        merged["ifaces"].as_array_mut().expect("数组").extend(case["ifaces"].as_array().expect("数组").clone());
        if i == 2 {
            continue;
        }
        for (path, entry) in case["script"].as_object().expect("脚本") {
            merged["script"][path] = entry.clone();
        }
    }
    let dir = scratch("fake");
    std::fs::write(dir.join("config.json"), json!({ "devices": devices }).to_string()).expect("写配置");
    let mut world = World::new(&merged);
    world.endless = true;
    // 读设备超时和时钟要走同一个假时间
    let world = Arc::new(world);
    let sys = System { host: Box::new(Arc::clone(&world)), clock: Box::new(world), hidpp: Mutex::default(), store: Store::new(dir) };
    refresh(sys, rounds, 20);
}

#[test]
#[ignore = "会读真实设备"]
fn real_devices_20_refreshes() {
    let dir = scratch("real");
    let store = Store::new(dir);
    store.import_from(&Store::base_dir("BatteryTray"));
    println!("设备数: {}", saved_devices(&store.load()).len());
    let sys = System {
        host: Box::new(hid::System::default()),
        clock: Box::new(hid::SystemClock::default()),
        hidpp: Mutex::default(),
        store,
    };
    refresh(sys, 20, 3);
}

mod window {
    use windows::{
        Win32::{
            Foundation::{LPARAM, WPARAM},
            System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            UI::{
                HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
                Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN},
                WindowsAndMessaging::*,
            },
        },
        core::{HSTRING, w},
    };

    use super::usage;
    use crate::{
        app::{Op, Pending},
        editor,
        flyout::{self, Action, Event, Flyout, State},
        pages::{self, Control, Kind, Metrics},
        settings,
        view::Model,
    };

    struct Driver {
        fly: Flyout,
        t: f64,
        actions: Vec<Action>,
    }

    impl Driver {
        fn pump(&mut self) {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if !editor::intercept(&msg) {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
            // 用户的真实鼠标可能碰到这个窗口，只认脚本发的点击
            let real = |e: &Event| {
                matches!(e, Event::MouseMove(..) | Event::MouseLeave | Event::MouseDown(..) | Event::MouseUp(..) | Event::Wheel(_))
            };
            for e in flyout::take_events().into_iter().filter(|e| !real(e)) {
                let a = self.fly.handle(e, self.t);
                if a != Action::None {
                    self.actions.push(a);
                }
            }
        }

        /// 虚拟时钟一步跳过全部动画。
        fn settle(&mut self) {
            for _ in 0..2 {
                self.t += 2000.0;
                self.fly.tick(self.t);
                self.pump();
            }
        }

        fn click(&mut self, c: Control) {
            let kind = self.fly.scene.page.kind;
            let spot = self.fly.scene.content.spot(self.t);
            let m = Metrics::default();
            let shown = if spot.menu { settings::menu_controls(m) } else { pages::controls(kind, m, spot) };
            let found = shown.into_iter().find(|(k, _)| *k == c);
            let (_, r) = found.unwrap_or_else(|| panic!("{kind:?} 页上没有 {c:?}"));
            let s = self.fly.scene.env.scale as f32;
            let px = |v: f32| ((28.0 * s).round() + v * s).round() as i32;
            let (x, y) = (px(r.x + r.w / 2.0), px(r.y + r.h / 2.0));
            for e in [Event::MouseDown(x, y), Event::MouseUp(x, y)] {
                let a = self.fly.handle(e, self.t);
                if a != Action::None {
                    self.actions.push(a);
                }
            }
            self.settle();
        }

        /// 给输入框发一个按键，和用户按下时走同一条路。
        fn key(&mut self, vk: u16) {
            let (edit, _) = self.fly.editor().expect("输入框应该在");
            unsafe {
                let _ = PostMessageW(edit, WM_KEYDOWN, WPARAM(usize::from(vk)), LPARAM(0));
            }
            self.pump();
            self.settle();
        }

        fn edit_text(&self) -> String {
            let (edit, _) = self.fly.editor().expect("输入框应该在");
            let mut buf = [0u16; 128];
            let n = unsafe { GetWindowTextW(edit, &mut buf) } as usize;
            String::from_utf16_lossy(&buf[..n])
        }
    }

    fn windows_of(class: &str) -> bool {
        unsafe { FindWindowW(&HSTRING::from(class), None) }.is_ok()
    }

    /// 弹出真实窗口：cargo test --release flyout_cycles -- --ignored --nocapture
    #[test]
    #[ignore = "会弹出真实窗口"]
    fn flyout_cycles() {
        if windows_of("VoltringTray") {
            println!("已有小电环在运行，跳过");
            return;
        }
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let mut model = Model::demo("更新于 10:24:06".into());
        let ask = Pending { vid: 0x1111, pid: 4, name: "无线手柄接收器".into(), kind: "gamepad".into(), level: Some(64) };
        let mut d = Driver { fly: Flyout::new(model.clone()).expect("浮层"), t: 0.0, actions: Vec::new() };

        // 固定开在屏幕左侧，免得正好盖在鼠标指针下面，指针碰到会冒出提示气泡影响计数
        let corner = Some(windows::Win32::Foundation::RECT { left: 100, top: 1000, right: 132, bottom: 1032 });

        // 询问弹出时不能抢焦点；点到别处、按在阴影上都不关
        model.ask = Some(ask.clone());
        d.fly.set_model(model.clone(), d.t);
        d.fly.show_ask(corner, d.t);
        d.settle();
        let ours = unsafe { FindWindowW(w!("VoltringFlyout"), None) }.expect("浮层窗口");
        assert_ne!(unsafe { GetForegroundWindow() }, ours, "询问弹窗抢了焦点");
        let fg = unsafe { GetForegroundWindow() }.0 as isize;
        d.fly.handle(Event::Foreground(fg + 1), d.t + 5000.0);
        d.fly.handle(Event::MouseDown(1, 1), d.t);
        assert_eq!(d.fly.scene.state, State::Open);
        d.fly.dismiss(d.t, false);
        d.settle();
        d.fly.passive = true;

        const WARMUP: usize = 5;
        let rounds: usize = std::env::var("SOAK_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(50);
        let mut before = None;
        for round in 0..WARMUP + rounds {
            model.ask = None;
            d.fly.set_model(model.clone(), d.t);
            d.fly.toggle(corner, d.t);
            d.settle();
            d.click(Control::More);
            assert_eq!(d.actions.pop(), Some(Action::EnteredSettings));

            // 改名：Esc 只取消编辑
            d.click(Control::Edit(0));
            assert_eq!(d.edit_text(), model.items[0].name);
            d.key(VK_ESCAPE.0);
            assert!(d.fly.editor().is_none());
            assert_eq!(d.fly.scene.page.kind, Kind::Settings);

            // 打到一半来了新数据、换到另一行，都不出错
            d.click(Control::Edit(1));
            let (edit, at) = d.fly.editor().expect("输入框");
            unsafe { SetWindowTextW(edit, w!("  新名字  ")) }.expect("写入");
            model.stamp = format!("第 {round} 轮");
            d.fly.set_model(model.clone(), d.t);
            d.settle();
            assert_eq!(d.edit_text(), "  新名字  ", "刷新打断了编辑");
            assert_eq!(d.fly.editor().expect("输入框").1, at);
            d.key(VK_RETURN.0);
            let key = model.items[1].key.clone();
            assert_eq!(d.actions.pop(), Some(Action::Op(Op::Rename(key, "新名字".into()))));

            d.click(Control::Edit(0));
            d.click(Control::Delete(2));
            assert!(d.fly.editor().is_none(), "切到另一行时输入框还在");
            d.click(Control::Keep(2));

            d.click(Control::Icon(0));
            assert_eq!(d.fly.scene.page.kind, Kind::Icons);
            d.click(Control::Tile(1));
            assert_eq!(d.actions.pop(), Some(Action::Op(Op::SetKind(model.items[0].key.clone(), "keyboard".into()))));
            // 下拉：Esc 和点别处都只收起下拉
            d.click(Control::Every);
            d.fly.handle(Event::Escape, d.t);
            d.settle();
            assert!(!d.fly.scene.content.menu_open);
            d.click(Control::Every);
            let s = d.fly.scene.env.scale as f32;
            let at = |v: f32| ((28.0 * s).round() + v * s).round() as i32;
            for e in [Event::MouseDown(at(40.0), at(227.0)), Event::MouseUp(at(40.0), at(227.0))] {
                assert_eq!(d.fly.handle(e, d.t), Action::None);
            }
            d.settle();
            assert!(!d.fly.scene.content.menu_open);
            assert_eq!((d.fly.scene.page.kind, d.fly.scene.state), (Kind::Settings, State::Open));
            d.click(Control::Every);
            d.click(Control::Pick(3));
            assert_eq!(d.actions.pop(), Some(Action::Op(Op::SetInterval(300))));

            // 改名中直接关掉浮层：不能留下孤儿窗口
            d.click(Control::Edit(0));
            d.fly.dismiss(d.t, false);
            assert!(d.fly.editor().is_none());
            d.settle();
            assert_eq!(d.fly.scene.state, State::Hidden);
            assert!(!windows_of("VoltringEdit"));

            // 询问途中接收器被拔掉就收起
            model.ask = Some(ask.clone());
            d.fly.set_model(model.clone(), d.t);
            d.fly.show_ask(corner, d.t);
            d.settle();
            d.click(Control::No);
            assert_eq!(d.actions.pop(), Some(Action::Op(Op::Answer { vid: 0x1111, pid: 4, add: false })));
            model.ask = None;
            d.fly.set_model(model.clone(), d.t);
            d.settle();
            assert_eq!(d.fly.scene.state, State::Hidden);

            if round + 1 == WARMUP {
                before = Some(usage());
            }
            if round % (rounds / 10).max(1) == 0 {
                println!("第 {} 轮 {:?}", round + 1, usage());
            }
        }
        println!("预热后: {:?}\n{rounds} 轮后: {:?}", before.expect("预热"), usage());
    }
}
