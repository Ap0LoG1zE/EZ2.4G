"""把 Python 版的协议表导出成 src/protocol/table.rs。

用法（在项目目录下）：
    <python版>/.venv/Scripts/python.exe -B tools/gen_table.py

遇到不认识的字段或函数会直接报错，不会悄悄漏掉。
"""
import os
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# 仓库里 Python 版就在上一级；单独开发时放在旁边的 python 文件夹
REFERENCE = os.path.dirname(ROOT)
if not os.path.isdir(os.path.join(REFERENCE, "ez24")):
    REFERENCE = os.path.join(REFERENCE, "python")
TMP = os.path.join(ROOT, "target", "golden_tmp")
os.makedirs(TMP, exist_ok=True)
os.environ["APPDATA"] = tempfile.mkdtemp(dir=TMP)
sys.path.insert(0, REFERENCE)
from ez24 import vendors  # noqa: E402  （必须先于 octans）
from ez24 import octans  # noqa: E402


def hexs(data):
    return "&[" + ", ".join(f"0x{b:02X}" for b in data) + "]"


def seq(items):
    return "&[" + ", ".join(items) + "]"


def text(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def pairs(d):
    return seq(f"({k}, 0x{v:02X})" for k, v in d.items())


def ms(seconds):
    return str(round(seconds * 1000))


def closure(fn):
    return dict(zip(fn.__code__.co_freevars, (c.cell_contents for c in fn.__closure__ or ())))


# 匿名函数只能按在源文件里的位置认；源码行号变了这里会报错
LAMBDAS = {
    ("asks", 1343): "Asks::Chaos",
    ("asks", 1384): "Asks::Iton",
    ("asks", 1454): "Asks::Ch5565",
    ("asks", 1758): "Asks::Flydigi",
    ("request", 1369): "Req::Fixed(&[0, 0, 0, 0x02, 0x02, 0, 0x83])",
    ("request", 1372): "Req::Oyrein",
    ("request", 1595): "Req::Fixed(&[0x09, 0x89])",
    ("request", 1698): "Req::Fixed(&[0x51, 0x06])",
    ("request", 1702): "Req::Fixed(&[0x0C, 0x01, 0x20])",
    ("request", 1704): "Req::Fixed(&[0x0C, 0x01, 0x20])",
    ("request", 1746): "Req::Fixed(&[0, 0, 0, 0x02, 0x02, 0, 0x83])",
    ("request", 1751): "Req::Fixed(&[0x03, 0x22, 0x50, 0x00, 0x02, 0x4F, 0x81])",
    ("request", 1753): "Req::Durgod",
    ("request", 1804): "Req::Fixed(&[0x0E, 0xA5, 0x0B, 0x01, 0x01])",
    ("link", 1441): "Parse::ApexLink",
    ("link", 1472): "Parse::Arctis7Link",
    ("link", 1481): "Parse::ProWirelessLink",
    ("link", 1708): "Parse::HpLink",
    ("charge", 1503): "Parse::Cloud3sCharge",
    ("charge", 1530): "Parse::CorsairCharge",
    ("when", 1607): "When::UsagePageIn(&[0xFF60, 0xFF67, 0xFF68, 0xFF80])",
    ("when", 1630): "When::Lt95",
    ("when", 1701): "When::FeatureOnly",
    ("when", 1756): "When::Flydigi2",
    ("when", 1879): "When::Flydigi1",
    ("when", 1846): "When::UsagePageIn(&[0xFF60, 0xFF67, 0xFF68])",
    ("pushed", 1306): "",
}

NAMED = {
    "_rapoo": "Rapoo", "_compx": "Compx", "_compx_link": "CompxLink", "_scyrox": "Scyrox",
    "_phantom_level": "PhantomLevel", "_phantom_charge": "PhantomCharge", "_chaos": "Chaos",
    "_delux": "Delux", "_hecate_mouse": "HecateMouse", "_freq": "Freq", "_sino": "Sino",
    "_oyrein": "Oyrein", "_ldms": "Ldms", "_ldms_charge": "LdmsCharge", "_iton": "Iton",
    "_crociris": "Crociris", "_bytech": "Bytech", "_qhw": "Qhw", "_cherry": "Cherry",
    "_evision": "Evision", "_hfd": "Hfd", "_rog_keyboard": "RogKeyboard", "_hecate": "Hecate",
    "_ch5565": "Ch5565", "_mc_audio": "McAudio", "_nova5": "Nova5",
    "_arctis7_plus": "Arctis7Plus", "_arctis1": "Arctis1", "_arctis7": "Arctis7",
    "_arctis9": "Arctis9", "_pro_wireless": "ProWireless", "_gamebuds": "Gamebuds",
    "_nova_elite": "NovaElite", "_rival": "Rival", "_apex": "Apex", "_hyperx_51": "Hyperx51",
    "_cloud3s": "Cloud3s", "_cloud_flight": "CloudFlight", "_corsair": "Corsair",
    "_kp40a": "Kp40a", "_kp40d": "Kp40d", "_gamesir": "Gamesir", "_dualshock": "Dualshock",
    "_mouse_info": "MouseInfo", "_vaxee": "Vaxee", "_bloody": "Bloody", "_valkyrie": "Valkyrie",
    "_durgod": "Durgod", "_redsquare": "Redsquare", "_neos75": "Neos75", "_retro87": "Retro87",
    "_retro87_link": "Retro87Link", "_made90": "Made90", "_sc900": "Sc900", "_incott": "Incott",
    "_beken": "Beken", "_l7mix": "L7mix", "_m6x_pro": "M6xPro", "_hp_e1": "HpE1",
    "_rog_mouse": "RogMouse", "_nova7": "Nova7", "_airoha": "Airoha",
    "_void_elite": "VoidElite", "_inzone": "Inzone", "_ikf": "Ikf", "_pro_x2": "ProX2",
    "_dareu_a3": "DareuA3", "_zg4": "Zg4", "_rose": "Rose", "_k03s": "K03s",
    "_k03s_71": "K03s71", "_a7pro": "A7pro", "_flydigi_v1": "FlydigiV1",
    "_flydigi_v2": "FlydigiV2",
    # vendors.py
    "_x87": "X87", "_dualsense": "Dualsense", "_nova": "Nova", "_flydigi": "FlydigiVader",
    "_fa09_event": "Fa09Event", "_leadjoy": "Leadjoy",
}

HUB_PARSE = {"_hub_level": "HubLevel", "_smart875": "Smart875", "_gs3075": "Gs3075"}


def parser(fn, slot):
    """回复解析函数 → Parse 的一个取值。"""
    name, qual, line = fn.__name__, fn.__qualname__, fn.__code__.co_firstlineno
    free = closure(fn)
    if name == "<lambda>" and (slot, line) in LAMBDAS:
        return LAMBDAS[slot, line]
    if qual == "_hyperx.<locals>.parse":
        alive = seq(str(i) for i in free["alive"] or ())
        return f"Parse::Hyperx {{ head: {hexs(free['head'])}, at: {free['at']}, alive: {alive} }}"
    if qual == "_hyperx_charge.<locals>.<lambda>":
        return f"Parse::HyperxCharge {{ head: {hexs(free['head'])}, at: {free['at']} }}"
    if qual == "_kingston.<locals>.parse":
        return f"Parse::Kingston(0x{free['command']:02X})"
    if qual == "_razer_audio.<locals>.level":
        return "Parse::RazerAudioLevel"
    if qual == "_razer_audio.<locals>.charge":
        return "Parse::RazerAudioCharge"
    if qual == "_cmd20.<locals>.parse":
        return f"Parse::Cmd20 {{ clamp: {str(free['clamp']).lower()} }}"
    if fn.__code__.co_filename.endswith("vendors.py") and name == "<lambda>":
        consts = {134: "Parse::MchoseKeys", 204: "Parse::ValkyrieM3", 269: "Parse::InzoneH5"}
        return consts[line]
    if name in HUB_PARSE:
        return "Parse::" + HUB_PARSE[name]
    if qual == "<lambda>" and line == HUB_T87_LINE:
        return "Parse::HubT87"
    return "Parse::" + NAMED[name]


HUB_T87_LINE = closure(octans._INFO_T87)["parse"].__code__.co_firstlineno

CHECKS = {"_sum4d": "Check::Sum4d", "_xor_v2": "Check::XorV2", "_inzone_ok": "Check::Inzone"}


def check(fn):
    if fn.__qualname__ == "_sum_last.<locals>.<lambda>":
        free = closure(fn)
        return f"Check::SumLast({free['first']}, {free['length']})"
    return CHECKS[fn.__name__]


def status_map(states):
    return seq(f"({k}, Status::{v.capitalize()})" for k, v in states.items())


def rule(d):
    """precheck / 充电状态追问。"""
    fields = [f"request: {hexs(d['request'])}"]
    for k, v in d.items():
        if k == "header":
            fields.append(f"header: Some({hexs(v)})")
        elif k == "expect":
            fields.append(f"expect: {pairs(v)}")
        elif k == "index":
            fields.append(f"index: {v}")
        elif k != "request":
            raise SystemExit(f"不认识的子规则字段 {k}")
    return "Some(&Rule { " + ", ".join(fields) + ", ..Rule::NONE })"


SIZE_KEYS = ("input", "output", "feature")


def whens(fn):
    name, line = fn.__qualname__, fn.__code__.co_firstlineno
    free = closure(fn)
    if name == "_brand.<locals>.<lambda>":
        return ["When::Guessable"] + (whens(free["more"]) if free["more"] else [])
    if name == "_size.<locals>.<lambda>":
        least = free["least"]
        assert set(least) <= set(SIZE_KEYS)
        return [f"When::Size {{ input: {least.get('input', 0)}, output: {least.get('output', 0)}, "
                f"feature: {least.get('feature', 0)} }}"]
    return [LAMBDAS["when", line]]


READERS = {
    "_ask": "Reader::Ask", "_listen": "Reader::Listen", "_feature": "Reader::Feature",
    "_rawm": "Reader::Rawm", "_s9": "Reader::S9", "_glw": "Reader::Glw",
    "_holtek": "Reader::Holtek", "_rongyuan": "Reader::Rongyuan", "_ikf_v11_2": "Reader::IkfV11",
    "_logitech": "Reader::Logitech", "_razer": "Reader::Razer", "_mchose_ost": "Reader::MchoseOst",
    "_eweadn_s9": "Reader::EweadnS9", "_eweadn_a5": "Reader::EweadnA5",
    "_keychron": "Reader::Keychron", "_aula": "Reader::Aula", "_zowie": "Reader::Zowie",
    "_rog_omni": "Reader::RogOmni",
}


def blocks(b):
    return seq(seq(f"({s}, {o}, {l})" for s, o, l in group) for group in b)


def asks(value):
    if callable(value):
        name = value.__name__
        if name == "<lambda>":
            return LAMBDAS["asks", value.__code__.co_firstlineno]
        return {"_freq_asks": "Asks::Freq", "_hecate_asks": "Asks::Hecate",
                "_corsair_asks": "Asks::Corsair"}[name]
    return "Asks::Fixed(" + seq(hexs(a) for a in value) + ")"


def fields(p):
    """一条协议 → (行字段, 公共字段)。"""
    row, spec = {}, {}
    for key, v in p.items():
        if key in ("name", "vid", "pids", "wired"):
            continue
        if key == "kind":
            spec[key] = f"Some({text(v)})"
        elif key in ("page", "usage", "feature", "mi", "col", "out"):
            if v is not None:
                spec[key] = f"Some(0x{v:X})" if key in ("page", "usage") else f"Some({v})"
        elif key in ("min_page", "min_out"):
            spec[key] = f"0x{v:X}" if key == "min_page" else str(v)
        elif key == "frame":
            spec[key] = seq(str(n) for n in (v if isinstance(v, tuple) else (v,)))
        elif key in ("min_frame", "guess", "group", "listen", "set_report", "strict", "shift", "notify"):
            spec[key] = str(bool(v)).lower()
        elif key in ("product", "maker"):
            spec[key] = f"Some({text(v)})"
        elif key == "when":
            spec[key] = seq(whens(v))
        elif key == "reader":
            if v.__qualname__ == "_hub.<locals>.reader":
                free = closure(v)
                spec[key] = f"Reader::Hub({blocks(free['blocks'])})"
                spec["parse"] = f"Some({parser(free['parse'], 'parse')})"
            else:
                spec[key] = READERS[v.__name__]
        elif key == "request":
            if callable(v):
                spec["req"] = LAMBDAS["request", v.__code__.co_firstlineno]
            else:
                spec[key] = hexs(v)
        elif key == "header":
            spec[key] = f"Some({hexs(v)})"
        elif key in ("expect", "offline"):
            spec[key] = pairs(v)
        elif key == "check":
            if v is not None:
                spec[key] = f"Some({check(v)})"
        elif key == "offset":
            spec[key] = str(v)
        elif key == "state_index":
            spec[key] = f"Some({v})"
        elif key == "states":
            spec[key] = status_map(v)
        elif key == "precheck":
            spec[key] = rule(v)
        elif key == "charge":
            if isinstance(v, dict):
                spec["follow"] = rule(v)
            else:
                req, fn = v
                spec[key] = f"Some(({hexs(req)}, {parser(fn, 'charge')}))"
        elif key == "link":
            req, fn = v
            spec[key] = f"Some(({hexs(req)}, {parser(fn, 'link')}))"
        elif key == "parse":
            spec[key] = f"Some({parser(v, 'parse')})"
        elif key in ("wait", "seconds"):
            spec[key + "_ms"] = f"Some({ms(v)})" if key == "seconds" else ms(v)
        elif key == "rid":
            spec[key] = f"0x{v:02X}"
        elif key == "cable":
            if v:
                spec[key] = seq(f"0x{n:04X}" for n in sorted(v))
        elif key == "asks":
            spec[key] = asks(v)
        elif key == "wake":
            spec[key] = seq(f"(0x{pid:04X}, {seq(hexs(r) for r in reqs)})"
                            for pid, reqs in v.items())
        elif key == "via":
            assert v == "feature"
            spec["via_feature"] = "true"
        elif key in ("pushed", "source"):
            pass        # pushed 对所有雷柏型号是同一个函数
        else:
            raise SystemExit(f"不认识的字段 {key}（{p['name']}）")
    row["name"] = text(p["name"])
    row["vid"] = f"0x{p['vid']:04X}"
    if p["pids"]:
        row["pids"] = seq(f"0x{n:04X}" for n in p["pids"])
    if p.get("wired"):
        row["wired"] = seq(f"(0x{a:04X}, 0x{b:04X})" for a, b in p["wired"].items())
    return row, spec


def array(name, kind, values, per_line=8, fmt="0x{:04X}"):
    values = list(values)
    lines = [f"pub const {name}: &[{kind}] = &["]
    for i in range(0, len(values), per_line):
        lines.append("    " + " ".join(fmt.format(v) + "," for v in values[i:i + per_line]))
    lines.append("];")
    return lines


def main():
    specs, rows = {}, []
    for p in vendors.PROFILES:
        row, spec = fields(p)
        body = tuple(spec.items())
        index = specs.setdefault(body, len(specs))
        inner = ", ".join(f"{k}: {v}" for k, v in row.items())
        rows.append(f"    Profile {{ {inner}, ..S{index} }},")

    out = [
        "// 由 tools/gen_table.py 从 Python 版的 vendors.py、octans.py 生成，不要手改。",
        "//",
        "// 来源与许可证：",
        "//   vendors.py 的协议主要来自 sdparklab/Voltide（MIT，全文见 THIRD_PARTY_NOTICES.md）；",
        "//   罗技的充电状态、雷蛇的电量换算按 Solaar 和 OpenRazer 公开的字段定义。",
        "//   octans.py 部分的协议格式和型号表来自 s0ng1v/Octans（https://github.com/s0ng1v/Octans，提交 46a5d5d）：",
        "//   Copyright (C) 2026 s0ng1v，SPDX-License-Identifier: GPL-3.0-only。",
        "",
        "use super::{Asks, Check, Parse, Profile, Reader, Req, Rule, Status, When};",
        "",
    ]
    for body, index in specs.items():
        out.append(f"const S{index}: Profile = Profile {{")
        out.extend(f"    {k}: {v}," for k, v in body)
        out.append("    ..Profile::BASE")
        out.append("};")
    out += ["", "#[rustfmt::skip]", "pub static PROFILES: &[Profile] = &["] + rows + ["];", ""]

    out.append("/// 漫步者耳机接收器和有线 PID：(PID, 是有线那一头)。")
    out.append("pub const HECATE: &[(u16, bool)] = &[")
    out.extend(f"    (0x{pid:04X}, {str(v[2]).lower()})," for pid, v in octans._HECATE.items())
    out.append("];")
    out.append("/// 报文里带着鼠标自己 PID 的雷柏型号。")
    out += array("RAPOO_TAGGED", "u16", sorted(octans._RAPOO_TAGGED))
    out.append("/// 只能等主动上报的雷柏型号。")
    out += array("RAPOO_PUSHED", "u16", sorted(octans._RAPOO_PUSHED))
    out.append("/// 整厂通配不去试探的 (VID, PID)。")
    out.append("pub const NO_GUESS: &[(u16, u16)] = &[")
    ng = sorted(octans._NO_GUESS)
    for i in range(0, len(ng), 6):
        out.append("    " + " ".join(f"(0x{v:04X}, 0x{p:04X})," for v, p in ng[i:i + 6]))
    out.append("];")
    out += array("BEKEN_MODELS", "u8", sorted(octans._BEKEN), 12, "0x{:02X}")
    out += array("KP40_NIBBLE", "u8", octans._NIBBLE, 16, "{}")
    for name, table in (("FLIGHT_HIGH", octans._FLIGHT_HIGH), ("FLIGHT_LOW", octans._FLIGHT_LOW)):
        out.append(f"pub const {name}: &[(u16, i64)] = &[")
        out.append("    " + " ".join(f"({a}, {b})," for a, b in table))
        out.append("];")
    path = os.path.join(ROOT, "src", "protocol", "table.rs")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(out) + "\n")
    print(f"{len(rows)} 条协议，{len(specs)} 组公共字段 → {path}")


if __name__ == "__main__":
    main()
