//! 用户学过（抓包得到）的协议：新旧两种格式。只执行，不学习。
//!
//! steps 是要发送的报告，reply 说明从哪里取回复、怎么认、电量在第几字节。
//! 配置里缺字段或类型不对时按 Python 版的时机放弃：出错之前该发的照样发。

use serde_json::Value;

use super::readers::send;
use crate::{
    config::{py_int, py_str, truthy},
    device::{Ctx, Fail, Iface},
    kind::interface_order,
};

/// (电量, 原始回复)
pub type Learned = Result<Option<(i64, Vec<u8>)>, Fail>;

fn field<'a>(v: &'a Value, key: &str) -> Result<&'a Value, Fail> {
    v.get(key).ok_or(Fail::Bad)
}

fn report_len(d: &Iface, kind: usize) -> usize {
    [d.input_len, d.output_len, d.feature_len][kind]
}

/// d 在这个方向上的报告编号；None 表示用了编号，但描述符没写明是几号。
///
/// HID 规定同一接口要么都用编号，要么都不用，所以可以从别的集合推断。
fn known_ids(ctx: Ctx, ifaces: &[Iface], d: &Iface, kind: usize) -> Option<Vec<u8>> {
    let ids = ctx.host.report_ids(&d.path)[kind].clone();
    if !ids.is_empty() {
        return Some(ids);
    }
    let mi = interface_order(d).0;
    let numbered = ifaces
        .iter()
        .any(|x| interface_order(x).0 == mi && ctx.host.report_ids(&x.path).iter().flatten().any(|&i| i != 0));
    if numbered { None } else { Some(vec![0]) }
}

fn collection<'a>(ctx: Ctx, ifaces: &'a [Iface], kind: usize, mi: &Value, rid: &Value) -> Option<&'a Iface> {
    let (mut known, mut guess) = (Vec::new(), Vec::new());
    let (mi, rid) = (mi.as_f64(), rid.as_f64());
    for d in ifaces.iter().filter(|d| report_len(d, kind) != 0) {
        match known_ids(ctx, ifaces, d, kind) {
            None => guess.push(d),
            Some(ids) if ids.iter().any(|&i| rid == Some(f64::from(i))) => known.push(d),
            Some(_) => {}
        }
    }
    known.extend(guess);
    let same = known.iter().find(|d| mi == Some(f64::from(interface_order(d).0)));
    same.or(known.first()).copied()
}

/// bytes.fromhex：两位一组，组间允许空白。
fn from_hex(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c.is_ascii_whitespace() || c == '\x0b' {
            continue;
        }
        let high = c.to_digit(16)?;
        let low = chars.next()?.to_digit(16)?;
        out.push((high * 16 + low) as u8);
    }
    Some(out)
}

fn trimmed(data: &[u8]) -> &[u8] {
    &data[..data.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1)]
}

/// Python 的下标：负数从末尾数。
fn index(rep: &[u8], i: i64) -> Result<u8, Fail> {
    let i = if i < 0 { i + rep.len() as i64 } else { i };
    usize::try_from(i).ok().and_then(|i| rep.get(i)).copied().ok_or(Fail::Short)
}

fn reply_matches(rep: &[u8], reply: &Value) -> Result<bool, Fail> {
    if rep.is_empty() {
        return Ok(false);
    }
    let offset = field(reply, "offset")?.as_i64().ok_or(Fail::Bad)?;
    if rep.len() as i64 <= offset || field(reply, "rid")?.as_f64() != Some(f64::from(rep[0])) {
        return Ok(false);
    }
    for (at, want) in field(reply, "match")?.as_object().ok_or(Fail::Bad)? {
        let at = at.trim().parse().map_err(|_| Fail::Bad)?;
        if want.as_f64() != Some(f64::from(index(rep, at)?)) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// 依次发送 steps，返回第一条符合 reply 的回复；没有应答返回 None。
fn exchange(ctx: Ctx, ifaces: &[Iface], steps: &Value, reply: &Value, ms: u64) -> Result<Option<Vec<u8>>, Fail> {
    let via = field(reply, "via")?.as_str().ok_or(Fail::Bad)?;
    let kind = match via {
        "input" | "get_input" => 0,
        "feature" => 2,
        _ => return Err(Fail::Bad),
    };
    let Some(source) = collection(ctx, ifaces, kind, field(reply, "mi")?, field(reply, "rid")?) else {
        return Ok(None);
    };
    let run = || -> Result<Option<Vec<u8>>, Fail> {
        // 请求和回复常常分属不同的集合，要分别打开；先打开读取端，免得漏掉回复
        let mut reader = ctx.host.open(&source.path, via != "input")?;
        let mut writers = Vec::new();
        let mut sent: Vec<Vec<u8>> = Vec::new();
        let steps = match steps {
            Value::Array(list) => list.as_slice(),
            other if !truthy(other) => &[],
            _ => return Err(Fail::Bad),
        };
        for (i, step) in steps.iter().enumerate() {
            let how = field(step, "via")?.as_str();
            let kind = if how == Some("set_feature") { 2 } else { 1 };
            let mut data = field(step, "data")?.as_str().and_then(from_hex).ok_or(Fail::Bad)?;
            let mi = field(step, "mi")?;
            let first = Value::from(*data.first().ok_or(Fail::Short)?);
            let Some(target) = collection(ctx, ifaces, kind, mi, &first) else { return Ok(None) };
            data.resize(report_len(target, kind).max(data.len()), 0);
            if i > 0 {
                ctx.clock.sleep_ms(30);
            }
            if via == "input" && i == steps.len() - 1 {
                // 清掉之前积压的报告
                for _ in 0..64 {
                    if reader.read_input(source.input_len, 5).is_none_or(|r| r.is_empty()) {
                        break;
                    }
                }
            }
            let mut dev = ctx.host.open(&target.path, true)?;
            let ok = if kind == 2 { dev.set_feature(&data) } else { send(dev.as_mut(), &data, how == Some("set_output")) };
            writers.push(dev);
            if !ok {
                return Ok(None);
            }
            sent.push(trimmed(&data).to_vec());
        }
        let deadline = ctx.clock.after(ms);
        while ctx.clock.now_us() < deadline {
            let rep = if via == "input" {
                reader.read_input(source.input_len, 200)
            } else {
                ctx.clock.sleep_ms(30);
                let rid = py_int(field(reply, "rid")?).ok_or(Fail::Bad)?;
                if via == "feature" {
                    reader.get_feature((rid & 0xFF) as u8, source.feature_len)
                } else {
                    let rid = u8::try_from(rid).map_err(|_| Fail::Bad)?;
                    reader.get_input_report(rid, source.input_len)
                }
            };
            // 有些设备会先把请求原样回显一次
            if let Some(rep) = rep
                && reply_matches(&rep, reply)?
                && !sent.iter().any(|s| s == trimmed(&rep))
            {
                return Ok(Some(rep));
            }
        }
        Ok(None)
    };
    match run() {
        Err(Fail::Io(_)) => Ok(None),
        other => other,
    }
}

pub fn read(ctx: Ctx, ifaces: &[Iface], proto: &Value) -> Learned {
    if proto.get("v").and_then(Value::as_f64) != Some(2.0) {
        return read_old(ctx, ifaces, proto);
    }
    let reply = field(proto, "reply")?;
    for _ in 0..2 {
        let steps = field(proto, "steps")?;
        let ms = if truthy(steps) { 1000 } else { 2000 };
        let Some(rep) = exchange(ctx, ifaces, steps, reply, ms)? else { continue };
        let raw = i64::from(index(&rep, field(reply, "offset")?.as_i64().ok_or(Fail::Bad)?)?);
        if raw <= 100 {
            let level = if proto.get("invert").is_some_and(truthy) { 100 - raw } else { raw };
            return Ok(Some((level, rep)));
        }
    }
    Ok(None)
}

/// 旧版保存的抓包协议（逐个尝试候选请求帧）。
fn read_old(ctx: Ctx, ifaces: &[Iface], proto: &Value) -> Learned {
    let off = proto.get("offset").map_or(Some(2), py_int).ok_or(Fail::Bad)?;
    if off < 1 {
        return Ok(None);
    }
    let off = usize::try_from(off).map_err(|_| Fail::Bad)?;
    let single = [proto.get("request").cloned().unwrap_or_else(|| Value::from(""))];
    let raw = proto.get("requests").and_then(Value::as_array).map_or(&single[..], Vec::as_slice);
    let requests: Vec<Vec<u8>> =
        raw.iter().filter_map(|s| from_hex(&py_str(s).replace(' ', ""))).filter(|b| b.len() >= 2).collect();
    for req in &requests {
        for d in ifaces.iter().filter(|d| d.output_len >= req.len() && d.input_len > off) {
            let Ok(mut dev) = ctx.host.open(&d.path, true) else { continue };
            let mut buf = req.clone();
            buf.resize(d.output_len, 0);
            dev.drain();
            if dev.write_output(&buf).is_err() {
                continue;
            }
            let deadline = ctx.clock.after(1200);
            while ctx.clock.now_us() < deadline {
                let Some(rep) = dev.read_input(d.input_len.max(64), 250) else { continue };
                if rep.len() > off && rep[off] <= 100 {
                    let mut level = i64::from(rep[off]);
                    if proto.get("invert").is_some_and(truthy) {
                        level = 100 - level;
                    }
                    return Ok(Some((level, rep)));
                }
            }
        }
    }
    Ok(None)
}
