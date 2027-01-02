//! 从 Octans 移植的读取流程。
//!
//! 协议格式和型号表来自 s0ng1v/Octans（https://github.com/s0ng1v/Octans，提交 46a5d5d）：
//!     Copyright (C) 2026 s0ng1v
//!     SPDX-License-Identifier: GPL-3.0-only
//! 2026-12 用 Python 重写，之后移植到 Rust；修改后的版本同样以 GPL-3.0-only 发布。

use super::{
    Asks, Got, Profile, Reader, Req, Status,
    parsers::{self, Parsed, Reply, cut, sum},
    readers::{Read, at, pad, poll_feature, send},
};
use crate::device::{Ctx, Device, Fail, Iface};

const CORSAIR_CABLE: [u16; 3] = [0x0A69, 0x0A3D, 0x0A62];
const IKF_ASK: [u8; 12] = [0x02, 0x55, 0x80, 0x00, 0x06, 0x00, 0xFF, 0x00, 0x02, 0xFA, 0x0C, 0xAA];

pub fn read(ctx: Ctx, d: &Iface, p: &Profile, dev: &mut dyn Device) -> Read {
    match p.reader {
        Reader::Ask => ask(ctx, d, p, dev),
        Reader::Listen => listen(ctx, d, p, dev),
        Reader::Feature => feature(ctx, d, p, dev),
        Reader::Rawm => rawm(ctx, d, p, dev),
        Reader::S9 => s9(ctx, d, p, dev),
        Reader::Glw => glw(ctx, d, dev),
        Reader::Holtek => holtek(ctx, d, p, dev),
        Reader::Rongyuan => rongyuan(ctx, d, dev),
        Reader::IkfV11 => ikf_v11_2(ctx, d, dev),
        Reader::Hub(blocks) => hub(ctx, d, p, dev, blocks),
        _ => Ok(None),
    }
}

/// 报文比预期短，就不是要找的回复。
fn tried<T>(result: Result<Option<T>, Fail>) -> Result<Option<T>, Fail> {
    match result {
        Err(Fail::Short) => Ok(None),
        other => other,
    }
}

/// 解析出电量（不含“设备不在”）。
fn level_of(reply: Option<Reply>, raw: impl FnOnce() -> Vec<u8>) -> Option<Got> {
    match reply {
        Some(Reply::Level(level, status)) => Some(Got { level, status, raw: raw() }),
        _ => None,
    }
}

#[derive(Clone, Copy, Default)]
struct Talk {
    shift: bool,
    via_feature: bool,
    set_report: bool,
}

impl Talk {
    fn of(p: &Profile) -> Talk {
        Talk { shift: p.shift, via_feature: p.via_feature, set_report: p.set_report }
    }
}

/// 发一条请求，在 ms 内等到第一条 parse 认得的回复。
fn talk<T>(
    ctx: Ctx,
    d: &Iface,
    dev: &mut dyn Device,
    how: Talk,
    request: &[u8],
    ms: u64,
    mut parse: impl FnMut(&[u8]) -> Result<Option<T>, Fail>,
) -> Result<Option<(T, Vec<u8>)>, Fail> {
    let shift = how.shift && (d.output_len == 33 || d.output_len == 65);
    let (req, sent) = if how.via_feature {
        let req = pad(request, d.feature_len);
        let sent = dev.set_feature(&req);
        (req, sent)
    } else {
        let mut body = if shift { vec![0] } else { Vec::new() };
        body.extend_from_slice(request);
        let req = pad(&body, d.output_len);
        let sent = send(dev, &req, how.set_report);
        (req, sent)
    };
    if !sent {
        return Ok(None);
    }
    let deadline = ctx.clock.after(ms);
    while ctx.clock.now_us() < deadline {
        let Some(mut rep) = dev.read_input(d.input_len, 100).filter(|r| r.len() >= 5) else { continue };
        let size = rep.len().min(req.len());
        if rep[..size] == req[..size] {
            continue; // 回显
        }
        if shift && rep[0] == 0 {
            rep.remove(0);
        }
        if let Some(got) = tried(parse(&rep))? {
            return Ok(Some((got, rep)));
        }
    }
    Ok(None)
}

fn asks(kind: Asks, d: &Iface) -> Vec<Vec<u8>> {
    let pid = d.pid;
    match kind {
        Asks::Fixed(list) => list.iter().map(|a| a.to_vec()).collect(),
        Asks::Freq => {
            let forms: [&[u8]; 3] = [
                &[0x55, 0x30, 0x01, 0x0B, 0x2E, 0x01, 0x01, 0x01],
                &[0xF0, 0x30, 0xA5, 0x0B, 0x2E, 0x01, 0x01, 0x01],
                &[0x55, 0x30, 0xA5, 0x2E, 0x2E],
            ];
            if d.output_len == 64 {
                vec![forms[1].to_vec()]
            } else {
                forms.iter().map(|f| [&[0], *f].concat()).collect()
            }
        }
        Asks::Hecate => {
            let rid = parsers::hecate_report_id(pid);
            let count = if pid == 0xA00B { 1 } else { 2 };
            (0..count).map(|last| vec![rid, 0x35, 0xBB, 0x01, last]).collect()
        }
        Asks::Corsair => {
            let (first, second) = if CORSAIR_CABLE.contains(&pid) { (0x08, 0x09) } else { (0x09, 0x08) };
            if [0x2B07, 0x1B7F, 0x1BDC].contains(&pid) {
                return vec![vec![first, 0x02, 0x0F], vec![0x02, first, 0x02, 0x0F]];
            }
            let routes = if [0x0A3E, 0x0A3D, 0x0A64, 0x0A62].contains(&pid) { vec![first, second] } else { vec![first] };
            routes.into_iter().map(|route| vec![0x02, route, 0x02, 0x0F]).collect()
        }
        Asks::Chaos => vec![vec![0x02, 0x11, if pid & 0xFF == 0x1C { 0x01 } else { 0x02 }]],
        Asks::Iton => {
            let mut v = vec![vec![0xA0, 0x02], vec![0xA0, 0x50]];
            if [0x23, 0x24, 0x43, 0x44].contains(&pid) {
                v.reverse();
            }
            v
        }
        Asks::Ch5565 => {
            let mut v = vec![vec![0x55, 0x65, 0x01]];
            if d.output_len == 65 {
                v.push(vec![0x00, 0x55, 0x65, 0x01]);
            }
            v
        }
        Asks::Flydigi => {
            let ids = if pid == 0x2501 { [3, 0] } else { [0, 3] };
            ids.into_iter().map(|rid| vec![rid, 0x5A, 0xA5, 0x01, 0x02]).collect()
        }
    }
}

fn ask(ctx: Ctx, d: &Iface, p: &Profile, dev: &mut dyn Device) -> Read {
    dev.drain();
    let how = Talk::of(p);
    if let Some((_, wake)) = p.wake.iter().find(|w| w.0 == d.pid) {
        for req in *wake {
            talk(ctx, d, dev, how, req, 100, |_| Ok(Some(())))?;
        }
    }
    if let Some((req, link)) = p.link {
        let got = talk(ctx, d, dev, how, req, 600, |r| parsers::run(link, r, d))?;
        if !matches!(got, Some((Reply::Link(true), _))) {
            return Ok(None);
        }
    }
    let list = asks(p.asks, d);
    let parse = p.parse.ok_or(Fail::Bad)?;
    for req in list.iter().chain(&list) {
        let got = talk(ctx, d, dev, how, req, p.seconds_ms.unwrap_or(600), |r| parsers::run(parse, r, d))?;
        let Some((reply, rep)) = got else { continue };
        let Reply::Level(level, mut status) = reply else { return Ok(None) };
        if let Some((req, charge)) = p.charge
            && let Some((Reply::State(state), _)) = talk(ctx, d, dev, how, req, 400, |r| parsers::run(charge, r, d))?
        {
            status = state;
        }
        return Ok(Some(Got { level, status, raw: rep }));
    }
    Ok(None)
}

/// 只听设备主动上报。rid：先直接取一次最近的输入报告，取到就不用等。
fn listen(ctx: Ctx, d: &Iface, p: &Profile, dev: &mut dyn Device) -> Read {
    let parse = p.parse.ok_or(Fail::Bad)?;
    if p.rid != 0 && !parsers::rapoo_pushed(d.pid)
        && let Some(rep) = dev.get_input_report(p.rid, d.input_len).filter(|r| !r.is_empty())
        && let Some(got) = level_of(tried(parsers::run(parse, &rep, d))?, || rep.clone())
    {
        return Ok(Some(got));
    }
    let deadline = ctx.clock.after(p.seconds_ms.ok_or(Fail::Bad)?);
    while ctx.clock.now_us() < deadline {
        let Some(rep) = dev.read_input(d.input_len, 200).filter(|r| !r.is_empty()) else { continue };
        let reply = tried(parsers::run(parse, &rep, d))?;
        if reply == Some(Reply::Off) {
            return Ok(None);
        }
        if let Some(got) = level_of(reply, || rep.clone()) {
            return Ok(Some(got));
        }
    }
    Ok(None)
}

/// Feature 写请求，再读回复。鼠标刚醒时要多读几次。
fn feature(ctx: Ctx, d: &Iface, p: &Profile, dev: &mut dyn Device) -> Read {
    let parse = p.parse.ok_or(Fail::Bad)?;
    for _ in 0..3 {
        let request = match p.req {
            Req::Fixed(r) => r.to_vec(),
            Req::Oyrein => {
                let route = if [0x0085, 0x0054, 0x0032].contains(&d.pid) { 0 } else { 2 };
                vec![0, 0, 0, route, 0x02, 0, 0x83]
            }
            Req::Durgod => durgod_request(d),
        };
        if !dev.set_feature(&pad(&request, d.feature_len)) {
            return Ok(None);
        }
        ctx.clock.sleep_ms(50);
        let mut found = None;
        let rep = poll_feature(ctx, dev, p.rid, d.feature_len, 400, 20, |r| {
            if let Some(Reply::Level(level, status)) = tried(parsers::run(parse, r, d))? {
                found = Some((level, status));
            }
            Ok(found.is_some())
        })?;
        if let (Some(raw), Some((level, status))) = (rep, found) {
            return Ok(Some(Got { level, status, raw }));
        }
    }
    Ok(None)
}

fn durgod_request(d: &Iface) -> Vec<u8> {
    if d.feature_len >= 9 { vec![0, 0x82] } else { vec![0x82] }
}

/// 回复是分段的 JSON。先问接收器，再问无线那一头（多一个 C0 前缀）。
fn rawm(ctx: Ctx, d: &Iface, p: &Profile, dev: &mut dyn Device) -> Read {
    let now = (ctx.clock.unix_time() as u64).to_le_bytes();
    let zero: &[u8] = if d.output_len >= 65 { &[0] } else { &[] };
    let cable = p.cable.contains(&d.pid);
    let prefixes: &[&[u8]] = if cable { &[&[]] } else { &[&[], &[0xC0]] };
    for &prefix in prefixes {
        dev.drain();
        let hello = [zero, prefix, &[0x8D, 0x01, 0x0D, 0x03, 0x00, 0x00], &now].concat();
        if !send(dev, &pad(&hello, d.output_len), false) {
            continue;
        }
        let far = !prefix.is_empty();
        let (mut text, mut left) = (Vec::new(), if far || cable { 30 } else { 8 });
        let deadline = ctx.clock.after(4000);
        while left > 0 && ctx.clock.now_us() < deadline {
            left -= 1;
            let more = [zero, prefix, &[0x84, 0x0E, 0x04]].concat();
            if !send(dev, &pad(&more, d.output_len), false) {
                break;
            }
            let Some(rep) = dev.read_input(d.input_len, 45).filter(|r| !r.is_empty()) else { continue };
            let part = if rep.len() >= 65 && rep[0] == 0 { &rep[1..] } else { &rep[..] };
            if (part.first() == Some(&0xC0)) != far {
                continue;
            }
            let part = &part[prefix.len().min(part.len())..];
            let head = at(part, 0)?;
            let size = usize::from(head & 0x3F);
            if head & 0xC0 != 0x80 || size == 0 || size >= part.len() {
                continue;
            }
            text.extend_from_slice(&part[1..1 + size]);
            if far {
                left = left.max(30);
            }
            let Some(start) = text.iter().position(|&b| b == b'{') else { continue };
            // 按 latin-1 解码，取开头的一个完整 JSON
            let latin: String = text[start..].iter().map(|&b| char::from(b)).collect();
            let Some(Ok(info)) = serde_json::Deserializer::from_str(&latin).into_iter::<serde_json::Value>().next() else {
                continue; // 还没收全
            };
            let level = match info.get("battery") {
                Some(serde_json::Value::Bool(b)) => Some(i64::from(*b)),
                v => v.and_then(serde_json::Value::as_i64),
            };
            if let Some(level) = level.filter(|l| (0..=100).contains(l)) {
                let charge = match info.get("chr") {
                    None => Some(0.0),
                    Some(serde_json::Value::Bool(b)) => Some(f64::from(u8::from(*b))),
                    Some(v) => v.as_f64(),
                };
                let status = match charge {
                    Some(0.0) => Status::Discharging,
                    Some(2.0) => Status::Full,
                    _ => Status::Charging,
                };
                return Ok(Some(Got { level: Some(level), status, raw: rep }));
            }
            text.clear(); // 是接收器自己的信息，接着等
        }
    }
    Ok(None)
}

/// 先问鼠标在不在，再读电量。充电时的电量按充电电压算，不可信，只报充电。
fn s9(ctx: Ctx, d: &Iface, p: &Profile, dev: &mut dyn Device) -> Read {
    let mut ask = |page: u8| -> Result<Option<Vec<u8>>, Fail> {
        let body = if page != 0 { [0x50, 0x00, 0x02, 0x4F, page] } else { [0x50, 0x00, 0x01, 0x47, 0x00] };
        let mut req = vec![0x03, sum(&body) as u8];
        req.extend(body);
        if !dev.set_feature(&pad(&req, 64)) {
            return Ok(None);
        }
        poll_feature(ctx, dev, 0x03, 64, 250, 50, |r| {
            Ok(at(r, 0)? == 0x03
                && at(r, 2)? == 0
                && at(r, 4)? == body[2]
                && if page != 0 { at(r, 6)? & 0x7F <= 100 } else { at(r, 6)? <= 1 })
        })
    };
    if !p.cable.contains(&d.pid) {
        let Some(rep) = ask(0)? else { return Ok(None) };
        if at(&rep, 6)? == 0 {
            return Ok(None);
        }
        ctx.clock.sleep_ms(30);
    }
    let Some(rep) = ask(0x81)? else { return Ok(None) };
    let level = at(&rep, 6)?;
    let (level, status) = if level & 0x80 != 0 {
        (None, Status::Charging)
    } else {
        (Some(i64::from(level)), Status::Discharging)
    };
    Ok(Some(Got { level, status, raw: rep }))
}

/// 先读当前配置槽，再读那个槽的状态块。
fn glw(ctx: Ctx, d: &Iface, dev: &mut dyn Device) -> Read {
    let ask = |dev: &mut dyn Device, command: u8, offset: u16| -> Result<Option<Vec<u8>>, Fail> {
        let [low, high] = offset.to_le_bytes();
        let check = 56u8.wrapping_add(low).wrapping_add(high);
        let req = [0x55, command, 0x00, check, 56, low, high];
        let how = Talk { shift: true, ..Talk::default() };
        let got = talk(ctx, d, dev, how, &req, 600, |r| {
            let r = if at(r, 0)? == 0 { &r[1..] } else { r };
            let size = usize::from(at(r, 4)?);
            if at(r, 0)? != 0xAA
                || at(r, 1)? != command
                || 8 + size > r.len()
                || sum(cut(r, 4, 8 + size)) & 0xFF != u32::from(at(r, 3)?)
            {
                return Ok(None);
            }
            Ok(Some(r[8..8 + size].to_vec()))
        })?;
        Ok(got.map(|g| g.0))
    };
    dev.drain();
    let mut slot = 0u16;
    if let Some(slots) = ask(dev, 0x04, 0)?
        && slots.len() >= 6
        && slots[0] <= 3
    {
        let order = &slots[2..6];
        let mut sorted = order.to_vec();
        sorted.sort_unstable();
        slot = u16::from(if sorted == [0, 1, 2, 3] { order[usize::from(slots[0])] } else { slots[0] });
    }
    // 槽位号来自设备，乘出界就按原样截断（Python 版会在组帧时报错）
    let offset = slot.checked_mul(64).ok_or(Fail::Bad)?;
    let offsets = if offset == 0 { vec![0] } else { vec![offset, 0] };
    for offset in offsets {
        if let Some(data) = ask(dev, 0x05, offset)?
            && data.len() >= 33
            && (1..=100).contains(&(data[32] & 0x7F))
        {
            let status = if data[32] & 0x80 != 0 { Status::Charging } else { Status::Discharging };
            return Ok(Some(Got { level: Some(i64::from(data[32] & 0x7F)), status, raw: data }));
        }
    }
    Ok(None)
}

/// 回复可能走输入报告，也可能要用 Feature 取。
fn holtek(ctx: Ctx, d: &Iface, p: &Profile, dev: &mut dyn Device) -> Read {
    let parse = |r: &[u8]| -> Parsed {
        let r = if at(r, 0)? == 0 { &r[1..] } else { r };
        if at(r, 0)? != 0x82 {
            return Ok(None);
        }
        if at(r, 9)? == 0 && !p.cable.contains(&d.pid) {
            return Ok(Some(Reply::Off));
        }
        let v = at(r, 8)?;
        if !(1..=100).contains(&(v & 0x7F)) {
            return Ok(None);
        }
        let status = if v & 0x80 != 0 { Status::Charging } else { Status::Discharging };
        Ok(Some(Reply::Level(Some(i64::from(v & 0x7F)), status)))
    };
    let req = durgod_request(d);
    let mut got = None;
    if d.input_len != 0 {
        dev.drain();
        let how = Talk { via_feature: true, ..Talk::default() };
        got = talk(ctx, d, dev, how, &req, 1000, parse)?;
    } else if !dev.set_feature(&pad(&req, d.feature_len)) {
        return Ok(None);
    }
    if got.is_none()
        && let Some(rep) = dev.get_feature(0, d.feature_len).filter(|r| !r.is_empty())
        && let Some(reply) = tried(parse(&rep))?
    {
        got = Some((reply, rep));
    }
    Ok(got.and_then(|(reply, rep)| level_of(Some(reply), || rep)))
}

/// 荣源接收器的状态（F7）：键盘和鼠标的电量、在不在线都在里面。
fn rongyuan(ctx: Ctx, d: &Iface, dev: &mut dyn Device) -> Read {
    let old = d.pid == 0x504E;
    let parse = |r: &[u8]| -> Result<Option<(u8, Status)>, Fail> {
        let r = if r.len() >= 65 || at(r, 0)? == 0x03 { cut(r, 1, r.len()) } else { r };
        let plain = |level| Ok(Some((level, Status::Discharging)));
        if old {
            // 键盘关机后仍留着旧电量，[3] 才是在不在线
            let ok = at(r, 0)? <= 1
                && at(r, 2)? == 0
                && at(r, 3)? <= 1
                && at(r, 4)? == 1
                && at(r, 5)? <= 1
                && at(r, 6)? == 1
                && cut(r, 7, 9).iter().all(|&b| b == 0)
                && at(r, 9)? == 1;
            return if ok && r[3] == 0 && (1..=100).contains(&at(r, 1)?) { plain(r[1]) } else { Ok(None) };
        }
        let linked = at(r, 0)? <= 1 && at(r, 5)? == 1;
        if at(r, 4)? == 1 && at(r, 6)? == 1 && !(d.pid == 0x4011 && linked) {
            let ok = at(r, 1)? <= 100 && at(r, 3)? <= 1 && (r[1] != 0 || r[3] != 0);
            let status = || if r[3] != 0 { Status::Charging } else { Status::Discharging };
            return Ok(ok.then(|| (r[1], status())));
        }
        if !linked || !(1..=3).contains(&at(r, 6)?) {
            return Ok(None);
        }
        let mouse = r[6] == 2 || (r[6] == 3 && at(r, 4)? == 0 && (1..=100).contains(&at(r, 2)?));
        let (level, away) = if mouse { (at(r, 2)?, at(r, 4)?) } else { (at(r, 1)?, at(r, 3)?) };
        if away == 0 && (1..=100).contains(&level) { plain(level) } else { Ok(None) }
    };
    let ids: &[u8] = if old { &[0] } else { &[0, 3] };
    for &rid in ids {
        let mut body = vec![0xF7];
        if !old {
            body.extend([0, 0, 0, 0, 0, 0, 0x08]);
        }
        let framed = if d.feature_len >= 65 { [&[rid][..], &body].concat() } else { body };
        if !dev.set_feature(&pad(&framed, d.feature_len)) {
            continue;
        }
        ctx.clock.sleep_ms(30);
        let mut found = None;
        let rep = poll_feature(ctx, dev, rid, d.feature_len, 250, 20, |r| {
            found = tried(parse(r))?;
            Ok(found.is_some())
        })?;
        if let (Some(raw), Some((level, status))) = (rep, found) {
            return Ok(Some(Got { level: Some(i64::from(level)), status, raw }));
        }
    }
    Ok(None)
}

/// AA 10 读设备信息，长的要分几段要完，电量在第一段里。
fn hub(ctx: Ctx, d: &Iface, p: &Profile, dev: &mut dyn Device, blocks: &[&[(u8, u8, u8)]]) -> Read {
    let mut first: Option<Vec<u8>> = None;
    dev.drain();
    let group = blocks.get(usize::from(d.output_len > 33)).ok_or(Fail::Bad)?;
    for &(size, offset, last) in *group {
        let req = [0xAA, 0x10, size, offset, 0, 0, last];
        let how = Talk { shift: true, ..Talk::default() };
        let got = talk(ctx, d, dev, how, &req, 700, |r| {
            let r = if at(r, 0)? == 0 { &r[1..] } else { r };
            Ok((cut(r, 0, 2) == [0x55, 0x10]).then(|| r.to_vec()))
        })?;
        let Some((block, _)) = got else { return Ok(None) };
        first.get_or_insert(block);
    }
    let first = first.ok_or(Fail::Bad)?;
    let parse = p.parse.ok_or(Fail::Bad)?;
    Ok(level_of(tried(parsers::run(parse, &first, d))?, || first.clone()))
}

/// 用输出报告问，回复在 3 号 Feature 里。
fn ikf_v11_2(ctx: Ctx, d: &Iface, dev: &mut dyn Device) -> Read {
    if !send(dev, &pad(&IKF_ASK, d.output_len), false) {
        return Ok(None);
    }
    let mut found = None;
    let rep = poll_feature(ctx, dev, 0x03, d.feature_len, 300, 20, |r| {
        found = tried(parsers::run(super::Parse::Ikf, r, d))?;
        Ok(found.is_some())
    })?;
    Ok(rep.and_then(|raw| level_of(found, || raw)))
}
