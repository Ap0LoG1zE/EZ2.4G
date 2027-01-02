//! 离屏渲染几种真实数据下的布局到 target/variants/，肉眼检查用。默认不跑：
//!     cargo test --release variants -- --ignored

use std::path::Path;

use crate::{
    flyout::{self, Env, Look, Scene},
    gfx::{self, Canvas, Gfx},
    pages::{Kind, Metrics, Pointer},
    shadow,
    theme::{Theme, rgb},
    view::{Item, Model},
};

#[test]
#[ignore = "只出图"]
fn variants() {
    const W: usize = 880;
    const H: usize = 1040;
    let env = Env { scale: 2.0, left: 0, top: 0, right: W as i32, bottom: 960, cx: W as i32 / 2, on_top: false };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("variants");
    std::fs::create_dir_all(&dir).expect("建目录");

    let base = Model::demo("更新于 10:24:06".into());
    let item = base.items[0].clone();
    let empty = Model { items: Vec::new(), stamp: "没有设备应答".into(), startup: false, ..base.clone() };
    let mixed = Model {
        items: vec![
            Item { key: "a".into(), charging: true, name: "正在充电的鼠标名字很长".into(), ..item.clone() },
            Item { key: "b".into(), stale: true, line: "1111:0002 · 上次更新 09:00".into(), ..base.items[1].clone() },
            Item { key: "c".into(), level: None, name: "没读到".into(), line: "1111:0003 · 未连接".into(), ..base.items[2].clone() },
            Item { key: "d".into(), level: None, line: "1111:0004 · 协议未知".into(), name: "协议未知的设备".into(), ..item.clone() },
        ],
        startup: false,
        ..base.clone()
    };
    let many = Model { items: (0..8).map(|i| Item { key: i.to_string(), name: format!("设备 {}", i + 1), ..item.clone() }).collect(), ..mixed.clone() };

    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    let mut gfx = Gfx::new().expect("绘图");
    let theme = Theme::new(false, Theme::system().accent);
    let metrics = Metrics::measure(&gfx, &base.every);
    let mut canvas: Option<Canvas> = None;
    let mut shade = shadow::Cache::default();
    for (name, model) in [("empty", empty), ("mixed", mixed), ("many", many)] {
        for (page, scroll) in [(Kind::Main, 0), (Kind::Settings, 0), (Kind::Main, 2), (Kind::Settings, 2)] {
            if scroll > 0 && name != "many" {
                continue;
            }
            let mut scene = Scene::new(model.clone());
            scene.open(env, 0.0);
            if page == Kind::Settings {
                scene.go(Kind::Settings, 2000.0);
            }
            for _ in 0..scroll {
                scene.content.wheel(page, true, 3000.0);
            }
            scene.advance(5000.0);
            let mut out = vec![0xFF30_4668u32; W * H];
            let look = Look { theme: &theme, fill: rgb(41, 43, 58), pointer: Pointer::default(), metrics };
            let (pos, size) = flyout::paint(&mut gfx, &mut canvas, &mut shade, &scene, 5000.0, &look).expect("画");
            let c = canvas.as_ref().expect("画布");
            let stride = c.width;
            let pixels = canvas.as_mut().expect("画布").pixels();
            crate::composite(&mut out, (W, H), pixels, stride, pos, size);
            let page = if page == Kind::Main { "main" } else { "settings" };
            gfx::save_png(&dir.join(format!("{name}_{page}_{scroll}.png")), W as u32, H as u32, &out).expect("存图");
        }
    }
}
