//! 回复解析：vendors.py 和 octans.py 里的解析函数和校验函数。
//!
//! 协议来源：sdparklab/Voltide（MIT，见 THIRD_PARTY_NOTICES.md）；Solaar、OpenRazer 公开的字段定义；
//! s0ng1v/Octans（Copyright (C) 2026 s0ng1v，GPL-3.0-only）。
//!
//! 下标一律检查：取不到返回 Fail::Short（对应 Python 的 IndexError），不会 panic。
//! Python 里不会越界的切片在这里用 cut，越界时同样只是变短。

use super::{Check, Parse, Status, table};
use crate::device::{Fail, Iface};

/// 解析结果。
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// 接收器在，设备不在或睡着了
    Off,
    Level(Option<i64>, Status),
    /// 设备在不在
    Link(bool),
    /// 只有充电状态
    State(Status),
}

pub type Parsed = Result<Option<Reply>, Fail>;

#[derive(Clone, Copy)]
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn at(self, i: usize) -> Result<u8, Fail> {
        self.0.get(i).copied().ok_or(Fail::Short)
    }

    fn len(self) -> usize {
        self.0.len()
    }

    /// Python 的 r[a:b]。
    fn cut(self, a: usize, b: usize) -> &'a [u8] {
        cut(self.0, a, b)
    }

    fn from(self, a: usize) -> Bytes<'a> {
        Bytes(&self.0[a.min(self.0.len())..])
    }

    fn starts(self, head: &[u8]) -> bool {
        self.0.starts_with(head)
    }

    /// 没有报告编号的设备，Windows 会在最前面补一个 0。
    fn bare(self) -> Result<Bytes<'a>, Fail> {
        Ok(if self.at(0)? == 0 { self.from(1) } else { self })
    }

    /// 开头是 id 就原样用，否则去掉第一个字节。
    fn skip_unless(self, id: u8) -> Result<Bytes<'a>, Fail> {
        Ok(if self.at(0)? == id { self } else { self.from(1) })
    }
}

pub fn cut(r: &[u8], a: usize, b: usize) -> &[u8] {
    let a = a.min(r.len());
    &r[a..b.clamp(a, r.len())]
}

pub fn sum(r: &[u8]) -> u32 {
    r.iter().map(|&b| u32::from(b)).sum()
}

fn xor(r: &[u8]) -> u8 {
    r.iter().fold(0, |x, &b| x ^ b)
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// 常见写法：0 放电，1 充电，2 充满。
fn state(value: u8) -> Status {
    match value {
        0 => Status::Discharging,
        1 => Status::Charging,
        2 => Status::Full,
        _ => Status::Unknown,
    }
}

fn plug(charging: bool) -> Status {
    if charging { Status::Charging } else { Status::Discharging }
}

/// 插着电又到了 100%，就是充满了。
fn full(level: u8, charging: bool) -> Status {
    if charging && level == 100 { Status::Full } else { plug(charging) }
}

fn charge01(value: u8) -> Status {
    match value {
        0 => Status::Discharging,
        1 => Status::Charging,
        _ => Status::Unknown,
    }
}

fn charge012(value: u8) -> Status {
    state(value)
}

fn got(level: impl Into<i64>, status: Status) -> Parsed {
    Ok(Some(Reply::Level(Some(level.into()), status)))
}

fn charging_only() -> Parsed {
    Ok(Some(Reply::Level(None, Status::Charging)))
}

const OFF: Parsed = Ok(Some(Reply::Off));
const NONE: Parsed = Ok(None);

/// Python 的 round()：逢五取偶。
pub fn round(v: f64) -> i64 {
    v.round_ties_even() as i64
}

pub fn check(kind: Check, r: &[u8]) -> Result<bool, Fail> {
    let r = Bytes(r);
    Ok(match kind {
        Check::Sum4d => sum(r.cut(1, 17)) & 0xFF == 0x4D,
        Check::SumLast(first, length) => sum(r.cut(first, length - 1)) & 0xFF == u32::from(r.at(length - 1)?),
        Check::XorV2 => {
            let end = 8 + usize::from(r.at(3)?);
            end < r.len() && xor(r.cut(2, end)) == r.at(end)?
        }
        Check::Inzone => {
            let end = usize::from(r.at(1)?);
            14 <= end && end + 1 < r.len() && sum(r.cut(5, end + 1)) & 0xFF == u32::from(r.at(end + 1)?)
        }
    })
}

/// 接收器 PID → 同款鼠标的有线 PID。
fn rapoo_model(pid: u16) -> u32 {
    let pid = u32::from(pid);
    if pid >= 0x4000 { pid } else { pid + if pid >= 0x1B00 { 0x3000 } else { 0x3200 } }
}

/// 这些雷柏型号只能等它主动上报，直接取会取到旧数据。
pub fn rapoo_pushed(pid: u16) -> bool {
    u16::try_from(rapoo_model(pid)).is_ok_and(|m| table::RAPOO_PUSHED.contains(&m))
}

/// 漫步者耳机：是否有线那一头。
fn hecate_wired(pid: u16) -> bool {
    table::HECATE.iter().any(|&(p, wired)| p == pid && wired)
}

pub fn hecate_report_id(pid: u16) -> u8 {
    if hecate_wired(pid) { 0xE0 } else { 0xD0 }
}

fn corsair_value(r: Bytes) -> Result<Option<u16>, Fail> {
    let r = r.bare()?;
    if r.at(0)? != 0x01 {
        return Ok(None);
    }
    if r.cut(1, 3) == [0x02, 0x00] {
        return Ok(Some(u16::from_le_bytes([r.at(3)?, r.at(4)?])));
    }
    if r.cut(2, 4) == [0x02, 0x00] {
        return Ok(Some(u16::from_le_bytes([r.at(4)?, r.at(5)?])));
    }
    Ok(None)
}

fn razer_value(r: Bytes, command: u8) -> Result<Option<u8>, Fail> {
    for at in [12, 11] {
        if r.at(0)? == 0x02 && r.at(at)? == command && r.at(at + 1)? == 0x01 {
            return Ok(Some(r.at(at + 3)?));
        }
    }
    Ok(None)
}

/// 跑一个解析函数。d 是收到回复的接口。
pub fn run(parse: Parse, reply: &[u8], d: &Iface) -> Parsed {
    let r = Bytes(reply);
    let pid = d.pid;
    match parse {
        Parse::X87 => {
            let s = r.at(27)?;
            let level = r.at(26)?;
            got(level, if s & 0x80 != 0 { Status::Charging } else { charge012(s) })
        }
        Parse::Dualsense => {
            // 低 4 位是电量档（每档 10%），高 4 位是充电状态
            let v = r.at(53)?;
            got((u32::from(v & 0x0F) * 10).min(100), charge012(v >> 4))
        }
        Parse::Nova => {
            // 电量只有 0–8 档
            if r.at(6)? > 8 {
                return NONE;
            }
            let status = match r.at(15)? {
                2 => Status::Charging,
                8 => Status::Discharging,
                _ => Status::Unknown,
            };
            got(round(f64::from(r.at(6)?) * 12.5), status)
        }
        Parse::FlydigiVader => {
            // 电量只有 0–6 档；充电时不报档位
            let v = r.at(12)?;
            if v >> 4 == 1 {
                return charging_only();
            }
            let level = v & 0x0F;
            if level > 6 {
                return NONE;
            }
            got(round(f64::from(level) * 100.0 / 6.0), Status::Discharging)
        }
        Parse::Fa09Event => {
            if r.at(6)? == 0 {
                return NONE;
            }
            let status = charge01(r.at(7)? >> 4);
            got(r.at(6)?, status)
        }
        Parse::Leadjoy => {
            // A5 长度 CC + MessagePack + 校验和；mb 是主电池，cs 是充电状态
            let end = 1 + usize::from(r.at(2)?);
            if !(6..=r.len()).contains(&end) || sum(r.cut(1, end - 1)) & 0xFF != u32::from(r.at(end - 1)?) {
                return NONE;
            }
            let body = Bytes(r.cut(4, end - 1));
            let (level, state) = (find(body.0, b"\xa2mb"), find(body.0, b"\xa2cs"));
            let Some(level) = level else { return NONE };
            if find(body.0, b"\xa1c\x0e").is_none() || find(body.0, b"\xa1e\x00").is_none() {
                return NONE;
            }
            let value = body.at(level + 3)?;
            let status = match state {
                Some(at) => charge01(body.at(at + 3)?),
                None => Status::Unknown,
            };
            got(value, status)
        }
        Parse::MchoseKeys => {
            let level = r.at(5)?;
            got(level, charge01(r.at(6)? >> 4))
        }
        Parse::ValkyrieM3 | Parse::InzoneH5 => {
            let level = r.at(14)?;
            got(level, plug(r.at(13)? != 0))
        }
        Parse::Rapoo => {
            if r.at(0)? != 0x07 || r.len() < 10 {
                return NONE;
            }
            let model = rapoo_model(pid);
            let tagged = u16::try_from(model).is_ok_and(|m| table::RAPOO_TAGGED.contains(&m));
            if tagged
                && (r.len() != 19 || r.at(1)? == 0xB0 || (u32::from(r.at(13)?) | u32::from(r.at(14)?) << 8) != model)
            {
                return NONE;
            }
            let p = r.from(if r.at(1)? == 0xB0 { 2 } else { 1 });
            if !(1..=3).contains(&p.at(6)?)
                || p.at(7)? > 100
                || (p.at(6)? == 1 && p.at(7)? == 0 && p.cut(2, 6).iter().all(|&b| b == 0))
            {
                return NONE;
            }
            got(p.at(7)?, state(p.at(6)? - 1))
        }
        Parse::Compx => {
            if r.len() < 17 || ![0x08, 0x09].contains(&r.at(0)?) || r.at(1)? != 0x04 || r.at(2)? != 0 {
                return NONE;
            }
            // 三种校验：按原帧、按 08 开头、不算第一个字节
            let total = 0x55 - sum(r.cut(0, 16)) as i64;
            let first = i64::from(r.at(0)?);
            let want = i64::from(r.at(16)?);
            if ![0, first - 8, first].iter().any(|n| (total + n).rem_euclid(256) == want) {
                return NONE;
            }
            if r.at(6)? == 0 && r.cut(8, 10).iter().all(|&b| b == 0) {
                return OFF;
            }
            got(r.at(6)?, plug(r.at(7)? != 0))
        }
        Parse::CompxLink => {
            if r.at(0)? != 0x08 || r.at(1)? != 0x03 || r.at(2)? != 0 || r.at(5)? == 0 || r.at(6)? > 1 {
                return NONE;
            }
            Ok(Some(Reply::Link(r.at(6)? == 1)))
        }
        Parse::Scyrox => {
            // 末字节是校验和；[6] 在线，[12..15] 是配对鼠标的 VID:PID
            if r.len() != 64 || r.cut(0, 2) != [0x08, 0x2E] || sum(r.cut(0, 63)) & 0xFF != u32::from(r.at(63)?) || r.at(6)? > 1 {
                return NONE;
            }
            let wired = pid & 1 != 0;
            let mouse = (i32::from(d.vid), i32::from(pid) - i32::from(!wired));
            let paired = (
                i32::from(u16::from_le_bytes([r.at(12)?, r.at(13)?])),
                i32::from(u16::from_le_bytes([r.at(14)?, r.at(15)?])),
            );
            if ![0x0004, 0x000A, 0x000E].contains(&pid)
                && paired != mouse
                && (wired || r.at(6)? != 0 || paired != (0, 0))
            {
                return NONE;
            }
            if !wired && r.at(6)? == 0 {
                return OFF;
            }
            if !(1..=100).contains(&r.at(4)?) || r.at(5)? > 1 {
                return NONE;
            }
            got(r.at(4)?, plug(r.at(5)? != 0))
        }
        Parse::PhantomLevel => {
            let Some(level) = phantom(r, 0x07)? else { return NONE };
            // 8K L1 接收器在鼠标插线时回 0
            if level > 100 || (level == 0 && pid == 0x1155) {
                return NONE;
            }
            // L1 由多款鼠标共用，充电状态的含义不确定，不问
            got(level, if pid == 0x1155 { Status::Unknown } else { Status::Discharging })
        }
        Parse::PhantomCharge => Ok(phantom(r, 0x0F)?.map(|v| Reply::State(plug(v != 0)))),
        Parse::Chaos => {
            if r.cut(0, 2) == [0x02, 0x03] && (1..=100).contains(&r.at(2)?) {
                return got(r.at(2)?, Status::Discharging);
            }
            if r.cut(0, 2) == [0x02, 0x02] && r.cut(2, 4).iter().any(|&b| b != 0) && pid & 0xFF == 0x1C {
                return charging_only(); // 有线连接不报电量
            }
            NONE
        }
        Parse::Delux => {
            if r.at(0)? != 0x04 {
                return NONE;
            }
            if pid == 0x2260 && r.cut(1, 5) == [0x00, 0x00, 0x50, 0x06] {
                return OFF;
            }
            if r.at(3)? != 0x1A {
                return NONE;
            }
            if r.at(8)? == 0 {
                return OFF;
            }
            got(r.at(8)?.min(100), plug(r.at(9)? != 0))
        }
        Parse::HecateMouse => {
            if r.at(0)? != 0x04 || r.at(3)? != 0x1A || [0xFE, 0xFF].contains(&r.at(7)?) {
                return NONE;
            }
            if !(1..=100).contains(&r.at(8)?) || r.at(9)? > 2 {
                return NONE;
            }
            got(r.at(8)?, state(r.at(9)?))
        }
        Parse::Freq => {
            let r = r.bare()?;
            if ![0xAA, 0x55, 0xF0].contains(&r.at(0)?) || r.at(1)? != 0x30 {
                return NONE;
            }
            if !(1..=100).contains(&r.at(8)?) || r.at(9)? > 2 {
                return NONE;
            }
            got(r.at(8)?, plug(r.at(9)? != 0))
        }
        Parse::Sino => {
            // 回复里找 A1/A2 ?? ?? 02 00 83，后面是充电状态和电量
            let found = reply.windows(8).find(|w| matches!(w[0], 0xA1 | 0xA2) && w[3..6] == [0x02, 0x00, 0x83]);
            let Some(w) = found else { return NONE };
            let (charge, level) = (w[6], w[7]);
            if level > 100 || (level == 0 && charge == 0) {
                return NONE;
            }
            got(level, plug(charge != 0))
        }
        Parse::Oyrein => {
            let r = r.bare()?;
            let wired = [0x0085, 0x0054, 0x0032].contains(&pid);
            if r.at(0)? != 0xA1
                || r.at(1)? != 0
                || r.at(2)? != (if wired { 0 } else { 2 })
                || r.cut(3, 6) != [0x02, 0x00, 0x83]
                || r.at(6)? > 1
                || !(1..=100).contains(&r.at(7)?)
            {
                return NONE;
            }
            got(r.at(7)?, plug(r.at(6)? != 0))
        }
        Parse::Ldms => {
            let r = if matches!(r.at(0)?, 0xA0 | 0xA1) { r.from(1) } else { r };
            if r.at(0)? == 0x50 && r.cut(1, 3).iter().all(|&b| b == 0) {
                return OFF;
            }
            if r.cut(0, 2) != [0x02, 0x25] || !(1..=100).contains(&r.at(2)?) {
                return NONE;
            }
            got(r.at(2)?, Status::Discharging)
        }
        Parse::LdmsCharge => {
            let r = if matches!(r.at(0)?, 0xA0 | 0xA1) { r.from(1) } else { r };
            if r.cut(0, 2) != [0x02, 0xB4] || r.at(2)? > 1 {
                return NONE;
            }
            Ok(Some(Reply::State(plug(r.at(2)? != 0))))
        }
        Parse::Iton => {
            // A1 02 25 电量，或 A1 50 连接方式 03 长度 …25 电量…；BC = 充电中，不报电量
            let p = if r.at(0)? == 0xA1 { r.from(1) } else { r };
            let mut wired = false;
            // \x02\x25 后面那个字节
            let tagged = |body: &[u8]| body.windows(3).find(|w| w[..2] == [0x02, 0x25]).map(|w| w[2]);
            let level = if p.at(0)? == 0x50 {
                if p.at(1)? == 0 {
                    return OFF;
                }
                wired = p.at(1)? == 0x02;
                let body = if p.at(2)? == 0x03 { p.cut(4, 4 + usize::from(p.at(3)?)) } else { &[] };
                match body {
                    [0x02, 0x04, 0x25, level, ..] => Some(*level),
                    _ => tagged(body),
                }
            } else if p.at(0)? == 0x02 {
                tagged(p.0)
            } else {
                return NONE;
            };
            let level = level.unwrap_or(0);
            if level == 0xBC || (wired && level == 0) {
                return charging_only();
            }
            if !(1..=100).contains(&level) {
                return NONE;
            }
            got(level, plug(wired))
        }
        Parse::Crociris => {
            if r.cut(0, 2) != [0x55, 0x12] || !(5..=r.len() as i64 - 4).contains(&i64::from(r.at(2)?)) || r.at(3)? != 0 {
                return NONE;
            }
            let link = r.at(7)? & 0x0F; // 0 有线，1 无线
            if link > 1 || (link != 0 && r.at(8)? != 1) || r.at(5)? == 0 {
                return OFF;
            }
            if r.at(5)? > 100 {
                return NONE;
            }
            got(r.at(5)?, if r.at(6)? == 1 { Status::Full } else { plug(r.at(4)? == 1) })
        }
        Parse::Bytech => {
            if r.len() != 20
                || r.cut(0, 3) != [0x13, 0x4A, 0x01]
                || !(2..=14).contains(&(r.at(4)? & 0x0F))
                || sum(r.cut(0, 19)) & 0xFF != u32::from(r.at(19)?)
                || !(1..=100).contains(&r.at(5)?)
            {
                return NONE;
            }
            got(r.at(5)?, plug(r.at(6)? >> 4 == 1))
        }
        Parse::Qhw => {
            let p = if r.at(0)? == 0x4D { r.from(1) } else { r };
            let size = usize::from(p.at(2)?);
            if p.at(0)? != 0x01 || ![1, 3].contains(&p.at(1)?) || size == 0 || size + 8 > p.len() || p.at(5)? != 0 {
                return NONE;
            }
            let command = u16::from_le_bytes([p.at(3)?, p.at(4)?]);
            if xor(p.cut(1, 7 + size)) != p.at(7 + size)? || ![0x0904, 0x0900].contains(&command) {
                return NONE;
            }
            let (charge, level) = if command == 0x0900 {
                if size < 13 {
                    return NONE;
                }
                if p.at(17)? == 0 {
                    return OFF;
                }
                let [charge, level] = p.cut(18, 20) else { return Err(Fail::Bad) };
                (*charge, *level)
            } else {
                let [charge, level] = p.cut(7, 9) else { return Err(Fail::Bad) };
                (*charge, *level)
            };
            if charge > 2 || !(1..=100).contains(&level) {
                return NONE;
            }
            got(level, state(charge))
        }
        Parse::Cherry => {
            if r.at(0)? != 0x04 || r.at(3)? != 0x1A || r.at(8)? > 100 {
                return NONE;
            }
            if r.at(8)? == 0 {
                return OFF;
            }
            got(r.at(8)?, plug(r.at(9)? == 1))
        }
        Parse::Evision => {
            if r.at(0)? != 0x04
                || r.at(3)? != 0x1A
                || r.cut(5, 7).iter().any(|&b| b != 0)
                || r.at(8)? > 100
                || r.cut(8, 10).iter().all(|&b| b == 0)
            {
                return NONE;
            }
            let level = r.at(8)?;
            let status = match r.at(9)? {
                1 | 2 => Status::Charging,
                3 => Status::Full,
                _ => Status::Discharging,
            };
            got(level, status)
        }
        Parse::Hfd => {
            if r.at(0)? != 0x02 || !(1..=100).contains(&r.at(3)?) {
                return NONE;
            }
            got(r.at(3)?, plug(r.at(4)? != 0))
        }
        Parse::RogKeyboard => {
            let p = if r.cut(0, 2) == [0x12, 0x01] { r } else { r.from(1) };
            if p.cut(0, 2) == [0xFF, 0xAA] {
                return OFF;
            }
            if p.cut(0, 2) != [0x12, 0x01] {
                return NONE;
            }
            let (mut level, charge) = (u32::from(p.at(5)?), p.at(8)?);
            // Falchion：[5] 是 0–10 档，[10] 是百分比
            if [0x193C, 0x193E, 0x1B04].contains(&pid) {
                if p.at(10)? <= 100 && (p.at(10)? != 0 || charge == 1) {
                    level = u32::from(p.at(10)?);
                } else if (1..=10).contains(&level) {
                    level *= 10;
                }
            }
            if level > 100 || (level == 0 && charge == 0) {
                return NONE;
            }
            got(level, plug(charge == 1))
        }
        Parse::Hecate => {
            let rid = hecate_report_id(pid);
            if r.cut(0, 3) != [rid, 0x35, 0xBB] {
                return NONE;
            }
            if pid == 0xA00B {
                // G5 MAX：[5] 是连接方式，充电状态在电量的最高位
                let link = r.at(5)? & 3;
                if r.at(3)? < 2 || r.at(4)? != 0 {
                    return NONE;
                }
                if link == 0 {
                    return OFF;
                }
                let value = r.at(if link & 1 != 0 { 6 } else { 7 })?;
                if value & 0x7F > 100 {
                    return NONE;
                }
                return got(value & 0x7F, plug(value & 0x80 != 0));
            }
            if r.at(3)? < 3 || r.at(4)? > 1 {
                return NONE;
            }
            let (level, charge) = if r.at(4)? != 0 {
                let [level, charge] = r.cut(5, 7) else { return Err(Fail::Bad) };
                (*level, *charge)
            } else {
                if rid == 0xD0 && r.at(5)? != 1 {
                    return OFF;
                }
                let level = r.at(6)?;
                (level, if r.at(3)? >= 4 { r.at(7)? } else { 0 })
            };
            if level > 100 {
                return NONE;
            }
            got(level, state(charge))
        }
        Parse::Ch5565 => {
            let r = r.bare()?;
            if r.cut(0, 2) != [0x55, 0x65] {
                return NONE;
            }
            if r.at(3)? == 26 {
                return OFF;
            }
            if !(1..=100).contains(&r.at(2)?) {
                return NONE;
            }
            let status = match r.at(3)? {
                3 => Status::Charging,
                4 => Status::Full,
                _ => Status::Discharging,
            };
            got(r.at(2)?, status)
        }
        Parse::McAudio => {
            let r = r.bare()?;
            let r = if r.at(0)? == 0x55 { r.from(1) } else { r };
            if r.cut(0, 2) != [0xAA, 0x01] || ![1, 4].contains(&r.at(5)?) || ![0x0B, 0x22].contains(&r.at(6)?) || r.at(3)? < 2 {
                return NONE;
            }
            if r.at(7)? == 0 {
                return OFF;
            }
            let v = r.at(8)?;
            if !(1..=100).contains(&(v & 0x7F)) {
                return NONE;
            }
            got(v & 0x7F, plug(v & 0x80 != 0))
        }
        Parse::Nova5 => {
            let r = r.bare()?;
            if r.at(0)? != 0xB0 {
                return NONE;
            }
            if r.at(1)? == 0x02 {
                return OFF;
            }
            if r.at(3)? > 100 {
                return NONE;
            }
            got(r.at(3)?, plug(r.at(4)? == 1))
        }
        Parse::Arctis7Plus => {
            let r = r.bare()?;
            if r.at(0)? != 0xB0 {
                return NONE;
            }
            if r.at(1)? == 0x01 {
                return OFF;
            }
            if r.at(2)? > 4 {
                return NONE;
            }
            got(r.at(2)? * 25, plug(r.at(3)? == 1))
        }
        Parse::Arctis1 => {
            if r.cut(0, 2) != [0x06, 0x12] {
                return NONE;
            }
            if r.at(2)? == 0x01 {
                return OFF;
            }
            if r.at(3)? > 100 {
                return NONE;
            }
            got(r.at(3)?, Status::Unknown)
        }
        Parse::Arctis7 => {
            if r.cut(0, 2) != [0x06, 0x18] || r.at(2)? == 0 {
                return NONE;
            }
            got(r.at(2)?.min(100), Status::Unknown)
        }
        Parse::Arctis9 => {
            let r = r.bare()?;
            if r.cut(0, 2) != [0xAA, 0x01] {
                return NONE;
            }
            let raw = u32::from(r.at(3)?).clamp(0x64, 0x9A);
            got((raw - 0x64) * 100 / (0x9A - 0x64), plug(r.at(4)? == 1))
        }
        Parse::ProWireless => {
            if r.at(0)? > 4 {
                return NONE;
            }
            got(r.at(0)? * 25, Status::Unknown)
        }
        Parse::Gamebuds => {
            // 两只耳机取低的那个
            let r = r.bare()?;
            if r.at(0)? != 0xB0 {
                return NONE;
            }
            let mut low: Option<u8> = None;
            for i in 0..2 {
                if r.at(3 + i)? == 0x03 && r.at(5 + i)? <= 100 {
                    let v = r.at(5 + i)?;
                    low = Some(low.map_or(v, |l| l.min(v)));
                }
            }
            match low {
                Some(v) => got(v, Status::Unknown),
                None => OFF,
            }
        }
        Parse::NovaElite => {
            if r.cut(0, 2) != [0x01, 0xB0] || r.at(6)? > 100 {
                return NONE;
            }
            if r.at(14)? == 0x01 {
                return OFF;
            }
            got(r.at(6)?, plug(r.at(15)? == 2))
        }
        Parse::Rival => {
            let r = r.bare()?;
            if r.at(0)? != 0xAA || r.at(1)? > 100 {
                return NONE;
            }
            got(r.at(1)?, plug(r.at(3)? != 0))
        }
        Parse::Apex => {
            // 1–21 是 5% 一档，更大的直接是百分比
            let r = r.bare()?;
            let v = r.at(1)?;
            let level = u32::from(v & 0x7F);
            if r.at(0)? != 0xD2 || level > 100 {
                return NONE;
            }
            got(if (1..=21).contains(&level) { (level - 1) * 5 } else { level }, plug(v & 0x80 != 0))
        }
        Parse::ApexLink => {
            let r = r.bare()?;
            if r.at(0)? != 0xBC {
                return NONE;
            }
            Ok(Some(Reply::Link(r.at(1)? == 1)))
        }
        Parse::Arctis7Link => {
            if r.cut(0, 2) != [0x06, 0x14] {
                return NONE;
            }
            Ok(Some(Reply::Link(r.at(2)? == 3)))
        }
        Parse::ProWirelessLink => {
            if ![2, 4].contains(&r.at(0)?) {
                return NONE;
            }
            Ok(Some(Reply::Link(r.at(0)? == 4)))
        }
        Parse::Hyperx { head, at, alive } => {
            // 开头对上就取第 at 字节；alive 里的字节全是 0 表示耳机没连上
            if !r.starts(head) {
                return NONE;
            }
            if !alive.is_empty() {
                let mut any = false;
                for &i in alive {
                    if r.at(i)? != 0 {
                        any = true;
                        break;
                    }
                }
                if !any {
                    return OFF;
                }
            }
            if r.at(at)? > 100 {
                return NONE;
            }
            got(r.at(at)?, Status::Unknown)
        }
        Parse::HyperxCharge { head, at } => {
            if !r.starts(head) || r.at(at)? > 2 {
                return NONE;
            }
            Ok(Some(Reply::State(state(r.at(at)?))))
        }
        Parse::Hyperx51 => {
            if r.cut(0, 2) != [0x51, 0x02] || r.at(2)? > 100 {
                return NONE;
            }
            if pid == 0x08BE {
                // Cloud Alpha 2
                return got(r.at(2)?, plug(r.at(6)? & 0x80 != 0));
            }
            if r.cut(6, 8).iter().all(|&b| b == 0) {
                return OFF; // 没有电压：设备不在
            }
            got(r.at(2)?, state(r.at(3)?))
        }
        Parse::Cloud3s => {
            if r.at(0)? != 0x0C || r.at(5)? != 0x06 {
                return NONE;
            }
            if r.at(6)? > 100 {
                return OFF;
            }
            got(r.at(6)?, Status::Unknown)
        }
        Parse::Cloud3sCharge => {
            if r.at(0)? != 0x0C || r.at(5)? != 0x48 {
                return NONE;
            }
            Ok(Some(Reply::State(plug(r.at(6)? != 0))))
        }
        Parse::Kingston(command) => {
            if r.at(0)? != 0x0B || r.at(2)? != 0xBB || r.at(3)? != command {
                return NONE;
            }
            if command == 0x03 {
                if r.at(4)? > 2 {
                    return NONE;
                }
                return Ok(Some(Reply::State(state(r.at(4)?))));
            }
            if r.at(7)? > 100 {
                return NONE;
            }
            got(r.at(7)?, Status::Unknown)
        }
        Parse::CloudFlight => {
            // 只报电压，按官方软件的分档换算，是估计值
            if r.at(0)? != 0x21 || ![15, 20].contains(&r.len()) {
                return NONE;
            }
            let (high, low) = (r.at(3)?, r.at(4)?);
            let mv = u16::from_be_bytes([high, low]);
            if mv == 0 || mv > 4700 {
                return NONE;
            }
            if mv >= 0x1014 {
                return charging_only();
            }
            if mv >= 0x1000 {
                return got(100, Status::Full);
            }
            if high == 0x0E || high == 0x0F {
                let steps = if high == 0x0F { table::FLIGHT_HIGH } else { table::FLIGHT_LOW };
                let level = steps.iter().find(|(limit, _)| u16::from(low) < *limit).map_or(0, |s| s.1);
                return got(level, Status::Discharging);
            }
            got(round((f64::from(mv) - 3300.0) * 5.0 / 348.0).max(0), Status::Discharging)
        }
        Parse::Corsair => match corsair_value(r)? {
            // 1、2 是充电状态的取值，不会是电量
            Some(v) if v > 2 && v <= 1000 => got(round(f64::from(v) / 10.0), Status::Unknown),
            _ => NONE,
        },
        Parse::CorsairCharge => Ok(match corsair_value(r)? {
            Some(1) => Some(Reply::State(Status::Charging)),
            Some(2) => Some(Reply::State(Status::Discharging)),
            _ => None,
        }),
        Parse::RazerAudioLevel => match razer_value(r, 0x21)? {
            Some(v) if v <= 100 => got(v, Status::Discharging),
            _ => NONE,
        },
        Parse::RazerAudioCharge => Ok(razer_value(r, 0x2A)?.map(|v| Reply::State(plug(v != 0)))),
        Parse::Kp40a => {
            // 回复经过混淆：高 4 位查表，低 4 位翻转一位
            if r.cut(0, 2) != [0x02, 0xAD] {
                return NONE;
            }
            let decode = |b: u8| table::KP40_NIBBLE[usize::from(b >> 4)] << 4 | ((b ^ 8) & 15);
            let (level, charge) = (decode(r.at(2)?), decode(r.at(4)?));
            if !(1..=100).contains(&level) || charge > 1 {
                return NONE;
            }
            got(level, plug(charge != 0))
        }
        Parse::Kp40d => {
            if r.cut(0, 2) != [0x02, 0x15] || r.at(2)? > 100 || ![0x50, 0x51].contains(&r.at(4)?) {
                return NONE;
            }
            got(r.at(2)?, plug(r.at(4)? & 1 != 0))
        }
        Parse::Gamesir => {
            if r.len() < 37 || r.at(0)? != 0x12 || r.cut(1, 5).iter().all(|&b| b == 0) {
                return NONE;
            }
            if pid == 0x10C8 || pid == 0x6701 {
                if r.at(36)? > 100 {
                    return NONE;
                }
                return got(r.at(36)?, state(r.at(35)?));
            }
            let s = r.at(35)?;
            got(r.at(36)?.min(100), state(if s == 0 || s == 2 { s } else { 1 }))
        }
        Parse::Dualshock => {
            // 低 4 位是电量档（每档 10%），0x10 表示插着线
            if r.len() != 64 || r.at(0)? != 0x01 {
                return NONE;
            }
            if pid == 0x0BA0 && r.at(31)? & 0x04 != 0 {
                return OFF; // 适配器在，手柄没连上
            }
            let (level, cable) = (u32::from(r.at(30)? & 0x0F), r.at(30)? & 0x10 != 0);
            if level > (if cable { 11 } else { 10 }) {
                return NONE;
            }
            if level == 11 {
                return got(100, Status::Full);
            }
            got((level * 10 + 5).min(100), plug(cable))
        }
        Parse::MouseInfo => {
            let r = r.skip_unless(0x13)?;
            if r.len() < 20 || r.at(0)? != 0x13 || r.at(2)? != 0 || r.at(17)? > 100 {
                return NONE;
            }
            if r.at(17)? == 0 && r.at(19)? == 0 {
                return OFF;
            }
            got(r.at(17)?, if r.at(18)? == 1 { Status::Full } else { plug(r.at(16)? == 1) })
        }
        Parse::Vaxee => {
            if r.cut(0, 3) != [0x0E, 0xA5, 0x0B] || !(1..=20).contains(&r.at(5)?) {
                return NONE;
            }
            got(r.at(5)? * 5, Status::Unknown)
        }
        Parse::Bloody => {
            if r.cut(0, 2) != [0x06, 0x56] {
                return NONE;
            }
            if r.at(2)? == 0xFF {
                return OFF;
            }
            if r.at(2)? > 100 {
                return NONE;
            }
            got(r.at(2)?, plug(r.at(3)? == 1))
        }
        Parse::Valkyrie => {
            let v = r.at(6)?;
            if r.at(0)? != 0x03 || r.at(2)? != 0 || r.at(4)? != 0x02 || !(1..=100).contains(&(v & 0x7F)) {
                return NONE;
            }
            got(v & 0x7F, plug(v & 0x80 != 0))
        }
        Parse::Durgod => {
            let r = r.bare()?;
            if r.at(0)? != 0x82 || !(1..=100).contains(&r.at(1)?) || r.at(2)? > 2 {
                return NONE;
            }
            got(r.at(1)?, state(r.at(2)?))
        }
        Parse::HubLevel => {
            if !(1..=100).contains(&r.at(25)?) {
                return NONE;
            }
            got(r.at(25)?, plug(r.at(26)? != 0))
        }
        Parse::HubT87 => {
            if r.cut(3, 5).iter().any(|&b| b != 0) || !(1..=100).contains(&r.at(25)?) {
                return NONE;
            }
            got(r.at(25)?, Status::Unknown)
        }
        Parse::Smart875 => {
            if r.at(2)? != 0x18
                || r.cut(3, 6).iter().any(|&b| b != 0)
                || r.at(6)? > 1
                || r.at(7)? != 0
                || r.at(24)? > 2
                || !(1..=100).contains(&r.at(25)?)
            {
                return NONE;
            }
            got(r.at(25)?, full(r.at(25)?, r.at(26)? != 0))
        }
        Parse::Gs3075 => {
            if r.at(2)? != 0x18 || !(1..=100).contains(&r.at(25)?) {
                return NONE;
            }
            let level = r.at(25)?;
            let status = match r.at(26)? {
                1 => Status::Full,
                2 => Status::Charging,
                _ => Status::Discharging,
            };
            got(level, status)
        }
        Parse::Cmd20 { clamp } => {
            let r = r.bare()?;
            if r.cut(0, 3) != [0x20, 0x01, 0x00] || r.at(3)? == 0 || (r.at(3)? > 100 && !clamp) {
                return NONE;
            }
            got(r.at(3)?.min(100), Status::Discharging)
        }
        Parse::Redsquare => {
            if r.cut(0, 3) != [0x07, 0x05, 0xA1] || r.at(6)? != 0x8B || !(1..=100).contains(&r.at(9)?) {
                return NONE;
            }
            got(r.at(9)?, Status::Discharging)
        }
        Parse::Neos75 => {
            if r.cut(0, 4) != [0x00, 0x51, 0x16, 0x00] || !(2..=24).contains(&r.at(6)?) || r.at(9)? > 100 || r.at(10)? > 2 {
                return NONE;
            }
            got(r.at(9)?, full(r.at(9)?, r.at(10)? != 0))
        }
        Parse::Retro87 => {
            if r.cut(0, 2) != [0x02, 0x04] {
                return NONE;
            }
            if r.at(2)? == 0xC0 {
                return OFF;
            }
            if r.cut(2, 4) != [0x03, 0x0A] || r.at(10)? > 100 {
                return NONE;
            }
            got(r.at(10)?, full(r.at(10)?, pid == 0x2028))
        }
        Parse::Retro87Link => {
            if r.cut(0, 3) == [0x02, 0x04, 0xC0] {
                return Ok(Some(Reply::Link(false)));
            }
            if r.cut(0, 4) != [0x02, 0x04, 0x03, 0x0B] {
                return NONE;
            }
            Ok(Some(Reply::Link(r.at(10)? != 0)))
        }
        Parse::Made90 => {
            let ok = r.cut(0, 7) == [0x00, 0x08, 0x08, 0x13, 0x00, 0x01, 0x00] && r.cut(9, 11) == [0x01, 0x0A];
            if !ok || r.at(11)? > 100 {
                return NONE;
            }
            got(r.at(11)?, Status::Unknown)
        }
        Parse::Sc900 => {
            let v = r.at(1)?;
            if r.at(0)? != 0x09 || r.at(2)? >> 4 >= 6 || r.at(2)? & 0x0F > 6 || !(1..=100).contains(&(v & 0x7F)) {
                return NONE;
            }
            got(v & 0x7F, plug(v & 0x80 != 0))
        }
        Parse::Incott => {
            let v = r.at(2)?;
            if r.cut(0, 2) != [0x09, 0x89] || r.at(8)? != 0x5A || !(1..=100).contains(&(v & 0x7F)) {
                return NONE;
            }
            got(v & 0x7F, plug(v & 0x80 != 0))
        }
        Parse::Beken => beken(r, d),
        Parse::L7mix => {
            let cable = pid == 0xFF4E;
            if r.cut(0, 2) != [0x51, 0x06] || r.cut(4, 8) != [0x8A, 0x24, 0x4E, 0xFF] || r.at(10)? & 7 != u8::from(!cable) {
                return NONE;
            }
            if !cable && r.at(10)? & 8 == 0 {
                return OFF;
            }
            if r.at(11)? > 100 || r.at(12)? > 1 {
                return NONE;
            }
            got(r.at(11)?, plug(r.at(12)? != 0))
        }
        Parse::M6xPro => {
            if r.at(0)? != 0x0C {
                return NONE;
            }
            if r.at(21)? == 0 {
                return OFF;
            }
            if r.at(18)? > 100 || r.at(19)? > 2 {
                return NONE;
            }
            got(r.at(18)?, state(r.at(19)?))
        }
        Parse::HpE1 => {
            if r.cut(0, 4) != [0xB5, 0x05, 0x20, 0x04] || r.at(4)? > 100 || r.at(6)? > 1 {
                return NONE;
            }
            got(r.at(4)?, full(r.at(4)?, r.at(6)? != 0))
        }
        Parse::HpLink => {
            if r.cut(0, 4) != [0xB5, 0x01, 0x01, 0x38] || ![0, 0x1F].contains(&r.at(4)?) {
                return NONE;
            }
            Ok(Some(Reply::Link(r.at(4)? == 0)))
        }
        Parse::RogMouse => {
            let p = if r.cut(0, 2) == [0x12, 0x07] { r } else { r.from(1) };
            if p.cut(0, 2) == [0xFF, 0xAA] {
                return OFF;
            }
            if p.cut(0, 2) != [0x12, 0x07] || p.at(4)? > 100 {
                return NONE;
            }
            let (mut level, charge) = (u32::from(p.at(4)?), p.at(9)?);
            let volts = match p.cut(7, 9) {
                [a, b] => [u16::from_le_bytes([*a, *b]), u16::from_be_bytes([*a, *b])],
                [a] => [u16::from(*a); 2],
                _ => [0; 2],
            };
            if level == 0 && charge == 0 {
                return OFF;
            }
            if level <= 4 && charge == 0 && !volts.iter().any(|v| (2500..=5000).contains(v)) {
                level *= 25; // 老型号只有 0–4 档
            }
            got(level, plug(charge != 0))
        }
        Parse::Nova7 => {
            let r = r.bare()?;
            if r.at(0)? != 0xB0 {
                return NONE;
            }
            if r.at(1)? != 0x03 || r.at(3)? == 0 {
                return OFF; // 耳机关了，留着的是旧电量
            }
            let v = u32::from(r.at(2)?);
            got((if v <= 4 { v * 25 } else { v }).min(100), plug([1, 2].contains(&r.at(3)?)))
        }
        Parse::Airoha => {
            let r = r.skip_unless(0x05)?;
            if r.at(0)? != 0x05 || r.at(6)? != 0 || r.at(8)? > 100 {
                return NONE;
            }
            match (r.at(1)?, r.at(4)?, r.at(5)?) {
                (0x5B, 0xCF, 0x30) => got(r.at(8)?, plug(r.at(7)? != 0)),
                (0x5D, 0xD6, 0x0C) => got(r.at(8)?, Status::Discharging),
                _ => NONE,
            }
        }
        Parse::VoidElite => {
            let r = r.bare()?;
            if r.at(0)? != 0x64 || r.at(3)? != 0xB1 {
                return NONE;
            }
            if r.at(4)? == 0 {
                return OFF;
            }
            let level = r.at(2)? & 0x7F;
            if level > 100 {
                return NONE;
            }
            got(level, plug([4, 5].contains(&r.at(4)?)))
        }
        Parse::Inzone => {
            // 头戴式报 [状态, 电量]；真无线报左、右、充电盒三组，取两只里低的
            if r.at(0)? != 0x02
                || r.cut(2, 4) != [0x04, 0xFF]
                || r.cut(6, 10) != [0x96, 0xC3, 0x14, 0x04]
                || ![0x10, 0x20].contains(&r.at(10)?)
                || r.at(4)? < 11
            {
                return NONE;
            }
            let size = usize::from(r.at(4)?);
            let end = 4 + size;
            if sum(r.cut(5, end)) & 0xFF != u32::from(r.at(end)?) {
                return NONE;
            }
            if size - 9 < 6 {
                let v = r.at(14)?;
                if v == 0xFF {
                    return OFF;
                }
                return if v <= 100 { got(v, Status::Discharging) } else { NONE };
            }
            match [r.at(14)?, r.at(16)?].into_iter().filter(|&v| v <= 100).min() {
                Some(v) => got(v, Status::Discharging),
                None => OFF,
            }
        }
        Parse::Ikf => ikf(r, d),
        Parse::ProX2 => {
            if r.cut(0, 9) != [0x51, 0x0B, 0x00, 0x03, 0x10, 0x00, 0x06, 0x00, 0x04]
                || ![0, 1, 0x0B].contains(&r.at(9)?)
                || r.at(10)? > 100
                || r.at(12)? > 3
            {
                return NONE;
            }
            let level = r.at(10)?;
            let status = match r.at(12)? {
                0 => Status::Discharging,
                3 => Status::Full,
                _ => Status::Charging,
            };
            got(level, status)
        }
        Parse::DareuA3 => {
            if r.cut(0, 4) != [0x02, 0x12, 0x01, 0x00] {
                return NONE;
            }
            if r.at(4)? == 0xBC {
                return charging_only();
            }
            if !(1..=100).contains(&r.at(4)?) {
                return NONE;
            }
            got(r.at(4)?, Status::Discharging)
        }
        Parse::Zg4 => {
            if r.cut(0, 8) != [0xCE, 0xEA, 0x80, 0x00, 0x08, 0x00, 0xFF, 0x01]
                || r.cut(8, 10) != [0x04, 0x07]
                || r.at(13)? != 0xAA
                || r.at(10)? & 0x7F > 100
            {
                return NONE;
            }
            got(r.at(10)? & 0x7F, plug(r.at(10)? & 0x80 != 0))
        }
        Parse::Rose => rose(r),
        Parse::K03s => {
            if r.cut(0, 2) != [0x55, 0x10] {
                return NONE;
            }
            let level = if r.at(2)? == 0x09 && pid == 0xF016 {
                r.at(4)? & 0x7F
            } else if r.at(2)? == 0x01 && r.at(4)? <= 2 && r.at(13)? <= 1 && r.at(14)? <= 0x10 {
                if r.at(4)? == 0 {
                    return OFF;
                }
                r.at(7)? & 0x7F
            } else {
                return NONE;
            };
            if level > 100 {
                return NONE;
            }
            got(level, Status::Unknown)
        }
        Parse::K03s71 => {
            if r.cut(0, 2) != [0x55, 0x65] || r.at(2)? > 100 {
                return NONE;
            }
            if r.at(3)? == 0x02 {
                return got(r.at(2)?, Status::Discharging);
            }
            if r.at(3)? == 0 && r.at(2)? > 1 { charging_only() } else { NONE }
        }
        Parse::A7pro => {
            if r.cut(0, 2) != [0x55, 0x65] || r.at(2)? > 100 || ![0, 2].contains(&r.at(3)?) {
                return NONE;
            }
            // 状态 0、电量 1 和自己发出的请求分不开
            if r.at(3)? == 0 && r.at(2)? <= 1 {
                return NONE;
            }
            got(r.at(2)?, full(r.at(2)?, r.at(3)? == 0))
        }
        Parse::FlydigiV1 => {
            if r.at(0)? != 0x04 || r.at(1)? == 0xFE || r.at(15)? != 0xEC || r.at(3)? == 0 {
                return NONE;
            }
            let raw = r.at(11)?;
            if r.at(3)? == 0x19 && r.at(12)? == 2 && raw == 0 {
                return OFF; // 初代黑武士不报电量
            }
            let (s, step) = (raw >> 4, raw & 0x0F);
            if s <= 2 && step <= 5 {
                if s == 1 && step == 0 {
                    return charging_only();
                }
                return got(if s == 2 { 100 } else { step * 20 }, state(s));
            }
            if !(98..=114).contains(&raw) {
                return NONE;
            }
            got((u32::from(raw) - 98) * 100 / 16, Status::Discharging)
        }
        Parse::FlydigiV2 => {
            let p = r.skip_unless(0x5A)?;
            if p.cut(0, 3) != [0x5A, 0xA5, 0x01] {
                return NONE;
            }
            let at = if p.at(5)? == 0 && p.at(4)? != 0 { 4 } else { 5 };
            let (model, v) = (p.at(at)?, p.at(at + 6)?);
            let (s, step) = (v >> 4, u32::from(v & 0x0F));
            let top: u32 = if pid == 0x2502 || [149, 150, 152].contains(&model) { 10 } else { 5 };
            if model == 0 || s > 2 || step > top {
                return NONE;
            }
            got(if s == 2 { 100 } else { step * 100 / top }, state(s))
        }
    }
}

/// 08 72 00 开头、指定命令的一个数值。
fn phantom(r: Bytes, command: u8) -> Result<Option<u8>, Fail> {
    let r = r.bare()?;
    let ok = r.cut(0, 3) == [0x08, 0x72, 0x00]
        && r.at(5)? == command
        && (1..=r.len() as i64 - 7).contains(&i64::from(r.at(6)?));
    Ok(if ok { Some(r.at(7)?) } else { None })
}

// 第 1 字节是型号；不认识的型号电量格式不确定，不猜
fn beken(r: Bytes, d: &Iface) -> Parsed {
    let pid = d.pid;
    if r.at(0)? != 0x03 || ![0x40, 0x41].contains(&r.at(2)?) {
        return NONE;
    }
    let (model, s, value) = (r.at(1)?, r.at(3)?, u32::from(r.at(4)?));
    if pid == 0x212C || (model == 0x0E && pid == 0xFA60) {
        // G3 Pro
        if model != 0x0E || ![1, 2, 3].contains(&s) {
            return NONE;
        }
        if s == 2 {
            return got(100, Status::Full);
        }
        if s == 3 && pid == 0x212C {
            return charging_only(); // 插线充电时电量不更新
        }
        if !(1..=100).contains(&value) {
            return NONE;
        }
        return got(value, plug(s == 3));
    }
    let named = || {
        let pattern = if model != 0 { r"^GM3324D Pro$" } else { r"^GM332(3D|4D Pro)$" };
        super::pattern::search(pattern, &d.product)
    };
    let tens = [0x10, 0x85].contains(&model) || (pid == 0xFA60 && model <= 1 && named());
    if !table::BEKEN_MODELS.contains(&model) && !tens {
        return NONE;
    }
    if s == 2 && ![0x10, 0x4E].contains(&model) && !(model == 0x85 && (1..=10).contains(&value)) {
        return got(100, Status::Full);
    }
    if !(1..=if model == 0x10 { 10 } else { 100 }).contains(&value) {
        return NONE;
    }
    let charging = model != 0x10 && ([0x02, 0x03, 0x80].contains(&s) || (r.len() >= 8 && r.cut(5, 8).iter().any(|&b| b != 0)));
    got(if tens && value <= 10 { value * 10 } else { value }, plug(charging))
}

fn ikf(r: Bytes, d: &Iface) -> Parsed {
    let p = r.skip_unless(0x55)?;
    if p.at(0)? != 0x55 {
        return NONE;
    }
    let size = usize::from(u16::from_le_bytes([p.at(3)?, p.at(4)?]));
    let s = p.cut(5, 5 + size);
    // FF ? 长度，后面是（可选的 FA）0C 开头的一段
    let found = (0..s.len().saturating_sub(3)).find_map(|i| {
        if s[i] != 0xFF {
            return None;
        }
        let tail = &s[i + 3..];
        let skip = usize::from(tail.first() == Some(&0xFA));
        (tail.get(skip) == Some(&0x0C) && tail.len() > skip + 1).then(|| (usize::from(s[i + 2]), tail))
    });
    let Some((length, tail)) = found else { return NONE };
    if Bytes(tail).at(length)? != 0xAA {
        return NONE;
    }
    let body = &tail[..length];
    let body = Bytes(body.strip_prefix(&[0xFA]).unwrap_or(body));
    if d.pid == 0x3419 {
        if !(1..=100).contains(&body.at(1)?) {
            return NONE;
        }
        return got(body.at(1)?, Status::Unknown);
    }
    let Some(low) = body.cut(1, 3).iter().copied().filter(|v| (1..=100).contains(v)).min() else { return NONE };
    got(low, plug(body.len() > 4 && body.at(4)? != 0))
}

/// DD 序号 + 若干“长度 类型 数据” + 校验和 + AA；类型 0C 是左、右、盒（头戴式用第三个）。
fn rose(r: Bytes) -> Parsed {
    if r.len() != 64 || r.at(0)? != 0xDD {
        return NONE;
    }
    let (mut at, mut found) = (2usize, None);
    loop {
        if !(at < 62 && r.at(at)? >= 2 && at + 1 + usize::from(r.at(at)?) <= 62) {
            return NONE;
        }
        if r.at(at)? == 4 && r.at(at + 1)? == 0x0C {
            found = Some(r.cut(at + 2, at + 5));
        }
        at += 1 + usize::from(r.at(at)?);
        if r.at(at + 1)? == 0xAA {
            let check = u32::from(r.at(at)?);
            if check == sum(r.cut(0, at)) & 0xFF || check == sum(r.cut(2, at)) & 0xFF {
                break;
            }
        }
    }
    let Some(found) = found else { return NONE };
    let ears = found.iter().take(2).copied().filter(|v| (1..=100).contains(&(v & 0x7F)));
    if let Some(low) = ears.min_by_key(|v| v & 0x7F) {
        return got(low & 0x7F, if low & 0x80 != 0 { Status::Unknown } else { Status::Discharging });
    }
    let v = Bytes(found).at(2)?;
    if !(1..=100).contains(&(v & 0x7F)) {
        return NONE;
    }
    got(v & 0x7F, plug(v & 0x80 != 0))
}
