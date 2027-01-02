//! vendors.py 的读取流程：通用的“请求 → 回复”和几个特殊厂商。只发送查询，不改设备设置。
//!
//! 协议主要来自 sdparklab/Voltide（MIT，见 THIRD_PARTY_NOTICES.md）；罗技的充电状态、
//! 雷蛇的电量换算按 Solaar 和 OpenRazer 公开的字段定义。

use super::{
    Check, Got, Profile, Status, place,
    parsers::{self, Reply, cut, round},
};
use crate::device::{Ctx, Device, Fail, Iface};

pub type Read = Result<Option<Got>, Fail>;

/// 不足的部分补 0；超出的不截断。
pub fn pad(data: &[u8], length: usize) -> Vec<u8> {
    let mut v = data.to_vec();
    v.resize(length.max(data.len()), 0);
    v
}

/// 发一帧输出报告：WriteFile 和 SET_REPORT 先试一种，失败换另一种。
pub fn send(dev: &mut dyn Device, req: &[u8], set_report: bool) -> bool {
    let write = |dev: &mut dyn Device| dev.write_output(req).is_ok_and(|n| n > 0);
    if set_report {
        if dev.set_output_report(req) {
            return true;
        }
        write(dev)
    } else {
        write(dev) || dev.set_output_report(req)
    }
}

pub fn at(r: &[u8], i: usize) -> Result<u8, Fail> {
    r.get(i).copied().ok_or(Fail::Short)
}

fn ok(level: impl Into<i64>, status: Status, raw: Vec<u8>) -> Read {
    Ok(Some(Got { level: Some(level.into()), status, raw }))
}

fn charging(raw: Vec<u8>) -> Read {
    Ok(Some(Got { level: None, status: Status::Charging, raw }))
}

fn charge_status(value: u8) -> Status {
    match value {
        0 => Status::Discharging,
        1 => Status::Charging,
        _ => Status::Unknown,
    }
}

/// 反复取 Feature 报告直到 accept 认可。
pub fn poll_feature(
    ctx: Ctx,
    dev: &mut dyn Device,
    report_id: u8,
    length: usize,
    ms: u64,
    pause_ms: u64,
    mut accept: impl FnMut(&[u8]) -> Result<bool, Fail>,
) -> Result<Option<Vec<u8>>, Fail> {
    let deadline = ctx.clock.after(ms);
    while ctx.clock.now_us() < deadline {
        if let Some(rep) = dev.get_feature(report_id, length)
            && !rep.is_empty()
            && accept(&rep)?
        {
            return Ok(Some(rep));
        }
        ctx.clock.sleep_ms(pause_ms);
    }
    Ok(None)
}

/// 认回复用的那几个字段。
#[derive(Clone, Copy)]
struct Expect<'a> {
    header: Option<&'a [u8]>,
    expect: &'a [(usize, u8)],
    check: Option<Check>,
}

impl Expect<'_> {
    /// 回复必须来自这次查询：长度、开头和固定字节都要对上。
    fn matches(&self, rep: &[u8], req: &[u8], frame: usize) -> Result<bool, Fail> {
        // 接收器先原样回显请求，不是电量
        if rep.len() < frame || (!req.is_empty() && cut(rep, 0, frame) == cut(req, 0, frame)) {
            return Ok(false);
        }
        let header = self.header.filter(|h| !h.is_empty()).unwrap_or_else(|| cut(req, 0, 2));
        if !rep.starts_with(header) {
            return Ok(false);
        }
        for &(i, v) in self.expect {
            if at(rep, i)? != v {
                return Ok(false);
            }
        }
        self.check.map_or(Ok(true), |c| parsers::check(c, rep))
    }
}

fn wait(
    ctx: Ctx,
    dev: &mut dyn Device,
    d: &Iface,
    req: &[u8],
    rule: Expect,
    frame: usize,
    ms: u64,
) -> Result<Option<Vec<u8>>, Fail> {
    let deadline = ctx.clock.after(ms);
    while ctx.clock.now_us() < deadline {
        if let Some(rep) = dev.read_input(d.input_len, 200)
            && !rep.is_empty()
            && rule.matches(&rep, req, frame)?
        {
            return Ok(Some(rep));
        }
    }
    Ok(None)
}

/// 按协议的字段从回复里取电量和状态。
pub fn parse(rep: Vec<u8>, p: &Profile, d: &Iface) -> Read {
    let (level, status) = if let Some(kind) = p.parse {
        match parsers::run(kind, &rep, d)? {
            Some(Reply::Level(level, status)) => (level, status),
            _ => return Ok(None),
        }
    } else {
        let level = at(&rep, p.offset)?;
        let mut status = Status::Unknown;
        if let Some(i) = p.state_index {
            let value = at(&rep, i)?;
            match p.states.iter().find(|s| s.0 == value) {
                Some(s) => status = s.1,
                None if p.strict => return Ok(None),
                None => {}
            }
        }
        (Some(i64::from(level)), status)
    };
    if level.is_some_and(|l| l > 100) {
        return Ok(None);
    }
    Ok(Some(Got { level, status, raw: rep }))
}

/// 通用读取。
pub fn query(ctx: Ctx, d: &Iface, p: &Profile, dev: &mut dyn Device) -> Read {
    let frame = p.frame.first().copied().ok_or(Fail::Bad)?;
    let rule = Expect { header: p.header, expect: p.expect, check: p.check };
    if p.listen {
        return match wait(ctx, dev, d, &[], rule, frame, p.wait_ms)? {
            Some(rep) => parse(rep, p, d),
            None => Ok(None),
        };
    }
    dev.drain();
    if let Some(pre) = p.precheck {
        let req = pad(pre.request, d.output_len);
        let rule = Expect { header: pre.header, expect: pre.expect, check: pre.check };
        if !send(dev, &req, p.set_report) || wait(ctx, dev, d, &req, rule, frame, 900)?.is_none() {
            return Ok(None);
        }
    }
    let req = pad(p.request, d.output_len);
    for attempt in 0..3 {
        if attempt > 0 {
            ctx.clock.sleep_ms(120);
        }
        if !send(dev, &req, p.set_report) {
            return Ok(None);
        }
        let ms = if attempt > 0 { 700 } else { p.wait_ms };
        let Some(rep) = wait(ctx, dev, d, &req, rule, frame, ms)? else { continue };
        for &(i, v) in p.offline {
            if at(&rep, i)? == v {
                return Ok(None);
            }
        }
        let mut got = parse(rep, p, d)?;
        if let (Some(got), Some(extra)) = (got.as_mut(), p.follow) {
            let req = pad(extra.request, d.output_len);
            let rule = Expect { header: extra.header, expect: extra.expect, check: extra.check };
            if send(dev, &req, p.set_report)
                && let Some(state) = wait(ctx, dev, d, &req, rule, frame, 600)?
            {
                got.status = charge_status(at(&state, extra.index)?);
            }
        }
        return Ok(got);
    }
    Ok(None)
}

/// HID++ 2.0：先找设备槽位，再问电量功能的编号，最后读电量。
///
/// 0x1000 功能 0 和 0x1004 功能 1 都返回电量百分比，充电状态在回复 [6]。
/// 0x1004 功能 0 不能用：它返回的不是电量，还会让 G HUB 显示错误。
pub fn logitech(ctx: Ctx, d: &Iface, dev: &mut dyn Device) -> Read {
    let call = |dev: &mut dyn Device, index: u8, feature: u8, function: u8, args: &[u8], ms: u64| -> Option<Vec<u8>> {
        let mut body = vec![0x11, index, feature, function << 4 | 0x0E];
        body.extend_from_slice(args);
        let req = pad(&body, 20);
        if !send(dev, &req, false) {
            return None;
        }
        let deadline = ctx.clock.after(ms);
        while ctx.clock.now_us() < deadline {
            if let Some(rep) = dev.read_input(d.input_len, 60)
                && rep.len() >= 7
                && rep[..4] == req[..4]
                && rep != req
            {
                return Some(rep);
            }
        }
        None
    };

    dev.drain();
    let known = ctx.hidpp.lock().ok().and_then(|m| m.get(&d.path).copied());
    let index = match known {
        Some(index) => index,
        None => {
            // 休眠的鼠标要一秒多才醒，多数接收器只用前两个槽位；0xFF 是有线直连
            let slots = [(1, 1100), (2, 1100), (0xFF, 300), (3, 500), (4, 500)];
            let found = slots.into_iter().find(|&(i, ms)| call(dev, i, 0x00, 1, &[0, 0, 0x5A], ms).is_some());
            let Some((index, _)) = found else { return Ok(None) };
            if let Ok(mut m) = ctx.hidpp.lock() {
                m.insert(d.path.clone(), index);
            }
            index
        }
    };
    for (feature, function) in [(0x1000u16, 0u8), (0x1004, 1)] {
        let args = feature.to_be_bytes();
        // 刚醒来的鼠标常漏掉第一次请求
        let found = call(dev, index, 0x00, 0, &args, 600).or_else(|| call(dev, index, 0x00, 0, &args, 600));
        let Some(found) = found else { return Ok(None) };
        if found[4] == 0 {
            continue;
        }
        let Some(rep) = call(dev, index, found[4], function, &[], 600) else { return Ok(None) };
        if !(1..=100).contains(&rep[4]) {
            return Ok(None);
        }
        let status = match rep[6] {
            0 => Status::Discharging,
            1 | 2 | 4 => Status::Charging,
            3 => Status::Full,
            _ => Status::Unknown,
        };
        return ok(rep[4], status, rep);
    }
    Err(Fail::NoBattery("这台设备不上报电量百分比"))
}

/// 91 字节 Feature：命令 07 80 读电量（0–255），07 84 读充电状态。
///
/// 不同型号认的事务编号不同，逐个试；鼠标休眠时要多发几次才醒。
pub fn razer(ctx: Ctx, dev: &mut dyn Device) -> Read {
    let ask = |dev: &mut dyn Device, command: u8, tx: u8| -> Result<Option<Vec<u8>>, Fail> {
        let mut req = [0u8; 91];
        (req[2], req[6], req[7], req[8]) = (tx, 2, 0x07, command);
        req[89] = req[3..89].iter().fold(0, |x, &b| x ^ b);
        if !dev.set_feature(&req) {
            return Ok(None);
        }
        poll_feature(ctx, dev, 0, 91, 250, 10, |r| {
            Ok((2..=5).contains(&at(r, 1)?) && at(r, 2)? == tx && cut(r, 7, 9) == &req[7..9])
        })
    };
    let mut refused = 0;
    for tx in [0x1F, 0x3F, 0xFF, 0x20, 0x1F, 0x3F, 0xFF, 0x20] {
        let rep = ask(dev, 0x80, tx)?;
        if let Some(rep) = &rep
            && at(rep, 1)? == 2
            && at(rep, 10)? != 0
        // 0 = 鼠标没醒，还没有读数
        {
            let mut status = Status::Unknown;
            if let Some(charge) = ask(dev, 0x84, tx)?
                && at(&charge, 1)? == 2
            {
                status = charge_status(at(&charge, 10)?);
            }
            return ok(round(f64::from(at(rep, 10)?) * 100.0 / 255.0), status, rep.clone());
        }
        if let Some(rep) = &rep {
            refused += u32::from(at(rep, 1)? == 5);
        }
        if refused >= 4 {
            return Err(Fail::NoBattery("这台设备不支持电量查询"));
        }
        ctx.clock.sleep_ms(50);
    }
    Ok(None)
}

/// 迈丛 A5 V3 / A7 Ultra：65 字节 Feature，内容按位取反。
///
/// 先发 03 唤醒，再发 06 查询。A5 准备好后会发一条 E5 06 通知，A7 没有，等一下就行。
pub fn mchose_ost(ctx: Ctx, d: &Iface, p: &Profile, dev: &mut dyn Device) -> Read {
    let ask = |dev: &mut dyn Device, command: u8| {
        let mut req = [0xFF; 65];
        (req[0], req[1]) = (0x11, command ^ 0xFF);
        dev.set_feature(&req)
    };
    dev.drain();
    ask(dev, 0x03);
    ctx.clock.sleep_ms(120);
    dev.drain();
    let vid = d.vid.to_le_bytes();
    for attempt in 0..3 {
        if attempt > 0 {
            ctx.clock.sleep_ms(200);
        }
        if !ask(dev, 0x06) {
            continue;
        }
        if p.notify {
            let deadline = ctx.clock.after(1000);
            let mut noticed = false;
            while !noticed && ctx.clock.now_us() < deadline {
                let rep = dev.read_input(d.input_len, 120);
                noticed = rep.is_some_and(|r| cut(&r, 1, 3) == [0x1A, 0xF9]); // E5 06 取反
            }
            if !noticed {
                continue;
            }
        } else {
            ctx.clock.sleep_ms(80);
        }
        for _ in 0..4 {
            let Some(mut rep) = dev.get_feature(0x11, 65).filter(|r| !r.is_empty()) else { continue };
            if at(&rep, 1)? == 0xF9 {
                rep[1..].iter_mut().for_each(|b| *b ^= 0xFF);
            }
            if at(&rep, 1)? == 0x06 {
                if cut(&rep, 2, 4) == vid && (1..=100).contains(&at(&rep, 11)?) {
                    let status = if at(&rep, 12)? != 0 { Status::Charging } else { Status::Discharging };
                    return ok(rep[11], status, rep);
                }
                break;
            }
        }
    }
    Ok(None)
}

/// 充电时电量按充电电压算，很快涨到 100，不可信，所以只报充电。
pub fn eweadn_s9(ctx: Ctx, dev: &mut dyn Device) -> Read {
    let req = pad(&[0x03, 0x20, 0x50, 0x00, 0x00, 0x4F, 0x81], 64);
    for attempt in 0..4 {
        if attempt > 0 {
            ctx.clock.sleep_ms(140);
        }
        if !dev.set_feature(&req) {
            continue;
        }
        ctx.clock.sleep_ms(60);
        let rep = poll_feature(ctx, dev, 0x03, 64, 150, 20, |r| {
            Ok(at(r, 1)? == 0x50 && at(r, 3)? == 0x0B && cut(r, 13, 15) == [0xA5, 0x5A])
        })?;
        let Some(rep) = rep else { continue };
        let level = at(&rep, 6)?;
        if level & 0x80 != 0 {
            return charging(rep);
        }
        if level <= 100 {
            return ok(level, Status::Discharging, rep);
        }
    }
    Ok(None)
}

/// [1] 是后面所有字节之和，[5] 是序号；充电时电量为 0xFF。
pub fn eweadn_a5(ctx: Ctx, dev: &mut dyn Device) -> Read {
    let seq = (ctx.clock.now_us() / 100_000) as u8;
    let req = pad(&[0x09, seq.wrapping_add(12), 0x09, 0x01, 0x01, seq, 0x01], 520);
    if !dev.set_feature(&req) {
        return Ok(None);
    }
    ctx.clock.sleep_ms(100);
    let want = [0x09, 0x01, 0x01, seq, 0x01, 0x00];
    let Some(mut rep) = poll_feature(ctx, dev, 0x09, 520, 300, 20, |r| Ok(cut(r, 2, 8) == want))? else {
        return Ok(None);
    };
    let level = at(&rep, 8)?;
    rep.truncate(16);
    match level {
        0xFF => charging(rep),
        0..=100 => ok(level, Status::Discharging, rep),
        _ => Ok(None),
    }
}

/// 接收器由多款鼠标共用，回复里的 VID:PID 对上 M6 才算。
pub fn keychron(ctx: Ctx, d: &Iface, dev: &mut dyn Device) -> Read {
    ctx.clock.sleep_ms(200); // 接收器处理上一条命令需要时间
    if !dev.set_feature(&pad(&[0x51, 0x06], 21)) {
        return Ok(None);
    }
    ctx.clock.sleep_ms(200);
    let Some(rep) = poll_feature(ctx, dev, 0x51, 21, 1000, 50, |r| Ok(at(r, 1)? == 0x06))? else { return Ok(None) };
    if d.pid != 0xD03F && at(&rep, 10)? & 0x08 == 0 {
        return Ok(None);
    }
    if cut(&rep, 4, 8) != [0x34, 0x34, 0x3F, 0xD0] {
        return Err(Fail::NoBattery("接收器上的鼠标不是 M6"));
    }
    let level = at(&rep, 11)?;
    if level > 100 {
        return Ok(None);
    }
    let status = if at(&rep, 12)? != 0 { Status::Charging } else { Status::Discharging };
    ok(level, status, rep)
}

pub fn aula(ctx: Ctx, d: &Iface, dev: &mut dyn Device) -> Read {
    const LAYOUT: Profile = Profile {
        offset: 18,
        state_index: Some(19),
        states: &[(0, Status::Discharging), (1, Status::Charging), (2, Status::Full)],
        strict: true,
        ..Profile::BASE
    };
    for seq in 1..4 {
        if dev.set_feature(&pad(&[0x0C, 0x01, 0x20, 0x00, seq], 33)) {
            let rep = poll_feature(ctx, dev, 0x0C, 33, 100, 20, |r| {
                Ok(cut(r, 2, 4) == [0x20, 0x00] && cut(r, 8, 12) == b"M057" && at(r, 15)? == 0x25)
            })?;
            if let Some(rep) = rep {
                let awake = at(&rep, 21)?; // [21] 为 0：鼠标没醒
                let got = parse(rep, &LAYOUT, d)?;
                return Ok(if awake != 0 { got } else { None });
            }
        }
        ctx.clock.sleep_ms(30);
    }
    Ok(None)
}

/// 鼠标只报电压，按它自己指示灯的分档折算，是估计值。
fn zowie_percent(mv: u32) -> i64 {
    let points = [(4200, 100), (4000, 75), (3890, 50), (3760, 25), (3680, 10), (3500, 0)];
    if mv >= points[0].0 {
        return 100;
    }
    for pair in points.windows(2) {
        let ((hi, a), (lo, b)) = (pair[0], pair[1]);
        if mv >= lo {
            return round(f64::from(b) + f64::from(a - b) * f64::from(mv - lo) / f64::from(hi - lo));
        }
    }
    0
}

/// 命令和回复在两个集合上。只发三条查询，别的命令会让接收器重启并丢失配对。
///
/// 鼠标关机后接收器仍回旧电压，所以前后各问一次鼠标固件版本，0000 就是不在。
pub fn zowie(ctx: Ctx, ifaces: &[Iface]) -> Read {
    let Some(out) = ifaces.iter().find(|d| d.usage_page == 0xFF03 && d.output_len == 16) else { return Ok(None) };
    let mi = place(&out.path).0;
    let back = ifaces.iter().find(|d| d.usage_page == 0xFF04 && d.input_len == 16 && place(&d.path).0 == mi);
    let Some(back) = back else { return Ok(None) };
    let mut tx = ctx.host.open(&out.path, true)?;
    let mut rx = ctx.host.open(&back.path, false)?;
    rx.drain();

    let mut ask = |command: u8, mark: usize| -> Result<Option<Vec<u8>>, Fail> {
        for _ in 0..2 {
            if tx.write_output(&pad(&[0x08, 0xB4, command], 16)).is_err() {
                return Ok(None);
            }
            let expect = [(mark, 0xC8)];
            let rule = Expect { header: Some(&[0x09]), expect: &expect, check: None };
            if let Some(rep) = wait(ctx, rx.as_mut(), back, &[], rule, 16, 800)? {
                return Ok(Some(rep));
            }
        }
        Ok(None)
    };

    let Some(before) = ask(0x25, 3)? else { return Ok(None) };
    if before[1..3] == [0, 0] {
        return Ok(None);
    }
    let Some(volts) = ask(0x15, 4)? else { return Ok(None) };
    let Some(after) = ask(0x25, 3)? else { return Ok(None) };
    if after[1..3] != before[1..3] {
        return Ok(None);
    }
    let mv = u32::from(u16::from_be_bytes([volts[1], volts[2]])) * 10;
    if !(3000..=5000).contains(&mv) {
        return Ok(None);
    }
    ok(zowie_percent(mv), Status::Unknown, volts)
}

/// 一个接收器可以配一把键盘和一只鼠标。两台都有时读键盘。
pub fn rog_omni(ctx: Ctx, ifaces: &[Iface]) -> Read {
    let ask = |page: u16, request: &[u8], size: usize| -> Result<Option<Vec<u8>>, Fail> {
        let found = ifaces.iter().find(|d| d.usage_page == page && d.input_len >= 64 && d.output_len >= 64);
        let Some(d) = found else { return Ok(None) };
        let mut dev = ctx.host.open(&d.path, true)?;
        dev.drain();
        let req = pad(request, d.output_len);
        if !send(dev.as_mut(), &req, false) {
            return Ok(None);
        }
        let rule = Expect { header: Some(request), expect: &[], check: None };
        wait(ctx, dev.as_mut(), d, &req, rule, size, 900)
    };

    let (mut keyboard, mut mouse) = (true, false);
    if let Some(pairs) = ask(0xFF02, &[0x01, 0xA0, 0x00], 13)? {
        let slots = [5, 9];
        let paired: Vec<u8> = slots
            .into_iter()
            .take(usize::from(pairs[3]))
            .filter(|&i| cut(&pairs, i, i + 2).iter().any(|&b| b != 0))
            .map(|i| pairs[i + 2])
            .collect();
        (keyboard, mouse) = (paired.contains(&2), paired.contains(&3));
    }
    let (rep, level, charge, volts) = if keyboard {
        (ask(0xFF00, &[0x02, 0x12, 0x01], 14)?, 6, 9, 12)
    } else if mouse {
        (ask(0xFF01, &[0x03, 0x12, 0x07], 11)?, 5, 10, 8)
    } else {
        return Ok(None);
    };
    let Some(rep) = rep else { return Ok(None) };
    if at(&rep, level)? > 100 {
        return Ok(None);
    }
    let on_power = if level == 6 { at(&rep, charge)? == 1 } else { at(&rep, charge)? > 0 };
    // 待机时接收器回一个全 0 的状态
    if rep[level] == 0 && !on_power && cut(&rep, volts, volts + 2).iter().all(|&b| b == 0) {
        return Ok(None);
    }
    let status = if on_power { Status::Charging } else { Status::Discharging };
    ok(rep[level], status, rep)
}
