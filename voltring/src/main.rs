//! 小电环：无线外设电量。正常启动读真实设备；--shots、--bench、--hold 用演示数据。
#![windows_subsystem = "windows"]

mod acrylic;
mod anim;
mod app;
mod config;
mod device;
mod dialogs;
mod editor;
mod hid;
mod kind;
mod protocol;
mod read;
mod rows;
mod settings;
mod startup;
mod tips;
mod flyout;
mod gfx;
#[cfg(test)]
mod golden;
mod pages;
mod shadow;
#[cfg(test)]
mod soak;
mod theme;
mod tray;
mod view;
#[cfg(test)]
mod variants;
mod live;

use std::{path::PathBuf, time::Instant};

use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        Graphics::{
            Dwm::DwmFlush,
            Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW},
        },
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE},
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
            SystemInformation::GetLocalTime,
            Threading::{CreateMutexW, GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources, Sleep},
        },
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            WindowsAndMessaging::*,
        },
    },
    core::{Result, w},
};

use flyout::{Action, Env, Event, Flyout, Look, Scene, State};
use gfx::{Canvas, Gfx};
use pages::{Kind, Metrics, Pointer};
use rows::Mode as RowMode;
use theme::{Theme, rgb};
use tray::Tray;
use view::Model;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // 没有自己的控制台窗口，从命令行带参数启动时借用父进程的
        if !args.is_empty() && GetStdHandle(STD_OUTPUT_HANDLE).unwrap_or_default().is_invalid() {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    let result = match args.first().map(String::as_str) {
        Some("--shots") => match args.get(1) {
            Some(dir) => shots(PathBuf::from(dir)),
            None => {
                eprintln!("用法: Voltring --shots <目录>");
                std::process::exit(2);
            }
        },
        Some("--once") => {
            live::print_once();
            Ok(())
        }
        Some("--list") => {
            live::list_devices();
            Ok(())
        }
        Some("--bench") => run(Mode::Bench),
        Some(startup::ARGUMENT) => run(Mode::Normal { booting: true }),
        Some("--hold") => match args.get(1).and_then(|s| s.parse::<f64>().ok()) {
            Some(seconds) => run(Mode::Hold(seconds)),
            None => {
                eprintln!("用法: Voltring --hold <秒>");
                std::process::exit(2);
            }
        },
        _ => run(Mode::Normal { booting: false }),
    };
    if let Err(e) = result {
        eprintln!("错误: {e}");
        std::process::exit(1);
    }
}

fn clock_text() -> (String, String) {
    let t = unsafe { GetLocalTime() };
    (format!("{:02}:{:02}", t.wHour, t.wMinute), format!("更新于 {:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond))
}

#[derive(Clone, Copy)]
enum Mode {
    /// booting：开机自启拉起来的
    Normal { booting: bool },
    Bench,
    /// 不抢焦点地依次停在主页面和设置页，各停这么多秒，看真实亚克力用
    Hold(f64),
}

fn run(mode: Mode) -> Result<()> {
    let bench = matches!(mode, Mode::Bench);
    let normal = matches!(mode, Mode::Normal { .. });
    let booting = matches!(mode, Mode::Normal { booting: true });
    if normal {
        unsafe {
            // 句柄留到进程结束
            CreateMutexW(None, false, w!("VoltringSingleInstance"))?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                tray::wake_other();
                return Ok(());
            }
        }
    }
    // 只有正常启动才读真实设备；测速和看效果用固定数据
    let mut live = normal.then(live::Live::prepare);
    let (short, stamp) = clock_text();
    let (model, icons) = match &live {
        Some(live) => (live.model(), live.tray()),
        None => {
            let model = Model::demo(stamp);
            let icons = view::demo_tray(&model, &short);
            (model, icons)
        }
    };
    let mut tray = Tray::new(icons)?;
    let mut fly = Flyout::new(model)?;
    if let Some(live) = &mut live {
        live.start(&tray);
    }
    let mut hold_ask = live::Hold::new(booting);
    if booting {
        tray.start_hold(live::HOLD_MS);
    }
    fly.passive = !normal;
    let start = Instant::now();
    let now = || start.elapsed().as_secs_f64() * 1000.0;
    let mut bench = bench.then(Bench::new);
    // (下一步的时刻, 步骤)
    let mut hold = match mode {
        Mode::Hold(seconds) => Some((500.0, 0, seconds * 1000.0)),
        _ => None,
    };
    let mut previous_frame = None;

    'main: loop {
        let wait = if fly.running || fly.dirty {
            0
        } else {
            let due = bench.as_ref().map(|b| b.due).or(hold.map(|h| h.0));
            due.map_or(u32::MAX, |d| (d - now()).max(0.0).ceil() as u32)
        };
        unsafe {
            if wait > 0 {
                MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'main;
                }
                if editor::intercept(&msg) {
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        for event in flyout::take_events() {
            match event {
                Event::TrayRight(uid) => {
                    fly.toggle(tray.icon_rect(uid), now());
                    // 打开时顺便读一次
                    if let Some(live) = &live
                        && fly.scene.state == State::Open
                    {
                        live.refresh();
                    }
                }
                Event::TrayLeft | Event::Timer => {
                    if let Some(live) = &live {
                        live.refresh();
                    }
                }
                Event::Hotplug => {
                    if let Some(live) = &live {
                        live.hotplug();
                    }
                }
                Event::Backend => {
                    if let Some(live) = &mut live {
                        live.receive(&mut tray, &mut fly, now());
                        if live.take_new_ask() && hold_ask.ready(now()) {
                            fly.show_ask(tray.icon_rect(1), now());
                        }
                    }
                }
                Event::HoldOver => {
                    hold_ask.over();
                    if live.as_ref().is_some_and(live::Live::asking) {
                        fly.show_ask(tray.icon_rect(1), now());
                    }
                }
                Event::Show => {
                    fly.reveal(tray.icon_rect(1), now());
                    if let Some(live) = &live {
                        live.refresh();
                    }
                }
                Event::Quit => break 'main,
                Event::ThemeChanged => {
                    tray.theme_changed();
                    fly.theme_changed(now());
                }
                Event::TaskbarCreated => tray.restore(),
                Event::TrayRetry => tray.sync(),
                e => match fly.handle(e, now()) {
                    Action::Quit => break 'main,
                    Action::Refresh => {
                        if let Some(live) = &live {
                            live.refresh();
                        }
                    }
                    Action::None => {}
                    Action::EnteredSettings => {
                        if let Some(live) = &mut live {
                            live.check_startup();
                            fly.show_startup(live.model(), now());
                        }
                    }
                    Action::ToggleStartup => {
                        if let Some(live) = &mut live {
                            live.toggle_startup();
                            fly.set_model(live.model(), now());
                        }
                    }
                    Action::Op(op) => {
                        if let Some(live) = &mut live {
                            let answered = match op {
                                app::Op::Answer { add, .. } => Some(add),
                                _ => None,
                            };
                            live.apply(op, &mut tray);
                            match answered {
                                Some(added) => fly.answered(live.model(), added, now()),
                                None => fly.set_model(live.model(), now()),
                            }
                        }
                    }
                },
            }
        }
        if let Some((due, stage, each)) = &mut hold
            && now() >= *due
        {
            match *stage {
                0 => fly.toggle(tray.icon_rect(1), now()),
                1 => fly.go(Kind::Settings, now()),
                2 => fly.dismiss(now(), false),
                _ => break,
            }
            *due = now() + if *stage < 2 { *each } else { 500.0 };
            *stage += 1;
        }
        if let Some(b) = &mut bench
            && !b.step(&mut fly, &tray, now())
        {
            break;
        }
        if fly.running {
            let t = now();
            fly.tick(t);
            if let (Some(b), Some(last)) = (&mut bench, previous_frame) {
                b.frames.push(t - last);
            }
            previous_frame = fly.running.then_some(t);
            if fly.running && unsafe { DwmFlush() }.is_err() {
                unsafe { Sleep(8) };
            }
        } else {
            previous_frame = None;
            if fly.dirty {
                fly.tick(now());
            }
        }
    }
    if let Some(b) = bench {
        b.report();
    }
    Ok(())
}

#[derive(Clone, Copy, Default)]
struct Memory {
    working: usize,
    private: usize,
}

fn memory() -> Memory {
    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    unsafe {
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), size);
    }
    Memory { working: c.WorkingSetSize, private: c.PrivateUsage }
}

impl std::fmt::Display for Memory {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mb = |v: usize| v as f64 / 1_048_576.0;
        write!(f, "工作集 {:6.2} MB  私有 {:6.2} MB", mb(self.working), mb(self.private))
    }
}

fn gdi_objects() -> u32 {
    unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) }
}

const CYCLES: usize = 10;

/// 自动循环“打开→设置→返回→关闭”。
struct Bench {
    due: f64,
    cycle: usize,
    stage: u8,
    first_open: f64,
    frames: Vec<f64>,
    idle: Memory,
    settings: Memory,
    closed: Memory,
    acrylic: Option<acrylic::Kind>,
    closed_each: Vec<Memory>,
    gdi_before: u32,
    gdi_each: Vec<u32>,
    gdi_after: u32,
}

impl Bench {
    fn new() -> Self {
        Bench {
            due: 2000.0,
            cycle: 0,
            stage: 0,
            first_open: 0.0,
            frames: Vec::new(),
            idle: Memory::default(),
            settings: Memory::default(),
            closed: Memory::default(),
            acrylic: None,
            closed_each: Vec::new(),
            gdi_before: 0,
            gdi_each: Vec::new(),
            gdi_after: 0,
        }
    }

    /// 返回 false 表示做完了。
    fn step(&mut self, fly: &mut Flyout, tray: &Tray, t: f64) -> bool {
        if t < self.due {
            return true;
        }
        match self.stage {
            0 => {
                if self.cycle == 0 {
                    self.idle = memory();
                    self.gdi_before = gdi_objects();
                }
                let begin = Instant::now();
                fly.toggle(tray.icon_rect(1), t);
                if self.cycle == 0 {
                    self.first_open = begin.elapsed().as_secs_f64() * 1000.0;
                }
                self.due = t + 1400.0;
            }
            1 => {
                fly.go(Kind::Settings, t);
                self.due = t + 800.0;
            }
            2 => {
                if self.cycle == CYCLES - 1 {
                    self.settings = memory();
                    self.acrylic = fly.acrylic();
                }
                fly.go(Kind::Main, t);
                self.due = t + 1200.0;
            }
            3 => {
                fly.dismiss(t, false);
                self.due = t + 500.0;
            }
            4 => {
                self.closed_each.push(memory());
                self.gdi_each.push(gdi_objects());
                self.cycle += 1;
                if self.cycle < CYCLES {
                    self.stage = 0;
                    return true;
                }
                // 最后一次关闭后满 3 秒再量
                self.due = t + 2500.0;
            }
            _ => {
                assert!(fly.scene.state == State::Hidden);
                self.closed = memory();
                self.gdi_after = gdi_objects();
                return false;
            }
        }
        self.stage += 1;
        true
    }

    fn report(mut self) {
        let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let hz = unsafe { EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool();
        let hz = if hz { mode.dmDisplayFrequency } else { 0 };
        self.frames.sort_by(f64::total_cmp);
        let n = self.frames.len();
        let pick = |q: f64| self.frames.get(((n as f64 - 1.0) * q).round() as usize).copied().unwrap_or(0.0);
        let name = match self.acrylic {
            Some(acrylic::Kind::Layered) => "两层配方",
            Some(acrylic::Kind::Plain) => "仅 HostBackdrop",
            None => "纯色底",
        };
        println!("亚克力: {name}");
        println!("首次打开耗时: {:.1} ms", self.first_open);
        println!(
            "帧间隔 (共 {n} 个): 中位 {:.2} ms  p95 {:.2} ms  最大 {:.2} ms  (主屏 {hz} Hz = {:.2} ms)",
            pick(0.5),
            pick(0.95),
            pick(1.0),
            1000.0 / f64::from(hz.max(1))
        );
        println!("只有托盘:     {}", self.idle);
        println!("设置页打开:   {}", self.settings);
        println!("关闭 3 秒后:  {}", self.closed);
        println!("每轮关闭后私有内存 (MB): {}", join(self.closed_each.iter().map(|m| format!("{:.2}", m.private as f64 / 1_048_576.0))));
        println!("GDI 对象: 打开前 {}  全部关闭后 {}  每轮: {}", self.gdi_before, self.gdi_after, join(self.gdi_each.iter().map(u32::to_string)));
    }
}

fn join(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(" ")
}

/// 虚拟时钟离屏渲染，每个时刻存一张 PNG。
fn shots(dir: PathBuf) -> Result<()> {
    std::fs::create_dir_all(&dir).map_err(|e| windows::core::Error::new(windows::core::HRESULT(-1), e.to_string()))?;
    const W: usize = 880;
    const H: usize = 1040;
    // 下面留一条假任务栏，挡住藏在它后面的部分
    const WORK: usize = 960;
    let env = Env { scale: 2.0, left: 0, top: 0, right: W as i32, bottom: WORK as i32, cx: W as i32 / 2, on_top: false };
    let mut gfx = Gfx::new()?;
    let model = Model::demo("更新于 10:24:06".into());
    let metrics = Metrics::measure(&gfx, &model.every);
    let accent = Theme::system().accent;
    let mut canvas: Option<Canvas> = None;
    let mut shade = shadow::Cache::default();

    // 离屏画不出真实亚克力，垫一块纯色代替：实机面板的平均颜色（深色、浅色），
    // 量的时候背后是参考截图周围的颜色 (34,37,68)
    const PANEL: [theme::Color; 2] = [rgb(41, 43, 58), rgb(218, 219, 226)];

    for light in [false, true] {
        let theme = Theme::new(light, if light { rgb(0x00, 0x67, 0xC0) } else { accent });
        let mut snap = |scene: &mut Scene, t: f64, name: String| -> Result<()> {
            scene.advance(t);
            let mut out = vec![0xFF30_4668u32; W * H];
            out[WORK * W..].fill(0xFF1F_2229);
            if scene.state != State::Hidden {
                let look = Look { theme: &theme, fill: PANEL[usize::from(light)], pointer: Pointer::default(), metrics };
                let (pos, size) = flyout::paint(&mut gfx, &mut canvas, &mut shade, scene, t, &look)?;
                if let Some(c) = &mut canvas {
                    let stride = c.width;
                    composite(&mut out, (W, WORK), c.pixels(), stride, pos, size);
                }
            }
            let suffix = if light { "light" } else { "dark" };
            gfx::save_png(&dir.join(format!("{suffix}_{name}.png")), W as u32, H as u32, &out)
        };
        // 设置相关的几页：深浅色各一套静止画面，改名框另外拍几个展开时刻
        let mut extra = Scene::new(model.clone());
        extra.content.model.items[0].chosen = "mouse".into();
        extra.content.model.ask = Some(app::Pending {
            vid: 0x1111,
            pid: 0x0004,
            name: "无线手柄接收器".into(),
            kind: "gamepad".into(),
            level: Some(64),
        });
        extra.open(env, 0.0);
        extra.go(Kind::Settings, 2000.0);
        let [first, second] = [0, 1].map(|i| extra.content.model.items[i].clone());
        extra.content.rows.begin(&first.key, RowMode::Rename, &first.name, 3000.0);
        if !light {
            for t in [100, 250, 400] {
                snap(&mut extra, 3000.0 + f64::from(t), format!("rename_{t:04}"))?;
            }
        }
        snap(&mut extra, 4000.0, "rename".into())?;
        extra.content.rows.begin(&second.key, RowMode::Confirm, &second.name, 5000.0);
        snap(&mut extra, 6000.0, "delete".into())?;
        extra.content.icon_key = first.key;
        extra.go(Kind::Icons, 7000.0);
        snap(&mut extra, 8000.0, "icons".into())?;
        extra.go(Kind::Settings, 9000.0);
        extra.set_menu(true, 10000.0);
        if !light {
            snap(&mut extra, 10060.0, "menu_0060".into())?;
        }
        snap(&mut extra, 11000.0, "menu".into())?;
        // 只有一台设备时面板要长高才装得下下拉
        let asked = extra.content.model.clone();
        let mut short = asked.clone();
        short.items.truncate(1);
        extra.set_menu(false, 11100.0);
        extra.set_model(short, 11200.0);
        extra.set_menu(true, 11600.0);
        snap(&mut extra, 12000.0 - 10.0, "menu_short".into())?;
        extra.set_menu(false, 11995.0);
        extra.set_model(asked, 11996.0);
        extra.go(Kind::Add, 12000.0);
        snap(&mut extra, 13000.0, "add".into())?;

        let mut scene = Scene::new(model.clone());
        scene.open(env, 0.0);
        if light {
            snap(&mut scene, 1200.0, "main".into())?;
            scene.go(Kind::Settings, 2000.0);
            snap(&mut scene, 2600.0, "settings".into())?;
            continue;
        }
        for t in [0, 60, 120, 180, 240, 320, 460, 1200] {
            snap(&mut scene, f64::from(t), format!("open_{t:04}"))?;
        }
        scene.go(Kind::Settings, 2000.0);
        for t in [0, 80, 160, 240, 320, 600] {
            snap(&mut scene, 2000.0 + f64::from(t), format!("settings_{t:04}"))?;
        }
        scene.dismiss(3000.0, false);
        for t in [0, 75, 150] {
            // 150 ms 时刚好完全藏起来
            snap(&mut scene, 3000.0 + f64::from(t), format!("close_{t:04}"))?;
        }
    }
    println!("已写入 {}", dir.display());
    Ok(())
}

/// 预乘 BGRA 叠到不透明背景上。
fn composite(out: &mut [u32], (width, height): (usize, usize), src: &[u32], stride: usize, pos: (i32, i32), size: (i32, i32)) {
    for y in 0..size.1 {
        for x in 0..size.0 {
            let (dx, dy) = (pos.0 + x, pos.1 + y);
            if dx < 0 || dy < 0 || dx as usize >= width || dy as usize >= height {
                continue;
            }
            let d = &mut out[dy as usize * width + dx as usize];
            *d = gfx::over(src[y as usize * stride + x as usize], *d);
        }
    }
}
