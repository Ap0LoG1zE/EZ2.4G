"""给每种协议造一条“读得出电量”的回复。字节位置照 Python 版解析函数写。"""
import re

import golden_env as env
from golden_env import octans, vendors

try:
    from re import _parser as sre
except ImportError:  # pragma: no cover
    import sre_parse as sre


def sample(pattern):
    """造一个匹配正则的字符串。"""
    def walk(tokens):
        out = ""
        for op, arg in tokens:
            name = str(op)
            if name == "LITERAL":
                out += chr(arg)
            elif name == "ANY":
                out += "x"
            elif name == "SUBPATTERN":
                out += walk(arg[3])
            elif name == "BRANCH":
                out += walk(arg[1][0])
            elif name in ("MAX_REPEAT", "MIN_REPEAT"):
                out += walk(arg[2]) * arg[0]
            elif name == "IN":
                kind, value = arg[0]
                out += chr(value) if str(kind) == "LITERAL" else "1"
            elif name in ("AT", "ASSERT_NOT"):
                pass
            else:
                raise ValueError(f"正则里有没处理的部分 {name}")
        return out
    text = walk(sre.parse(pattern))
    assert re.search(pattern, text, re.I), (pattern, text)
    return text


def make(n, at=None, **_):
    r = bytearray(n)
    for i, v in (at or {}).items():
        r[i] = v & 0xFF
    return r


def put(n, head=(), at=None):
    r = make(max(n, len(head)), at)
    r[:len(head)] = bytes(head)
    return r


def cells(f):
    return [c.cell_contents for c in (f.__closure__ or ())]


def name_of(f):
    n = f.__name__
    if n == "<lambda>":
        return f"lambda{f.__code__.co_firstlineno}"
    return n


def nibble_encode(x):
    return next(b for b in range(256) if (octans._NIBBLE[b >> 4] << 4 | (b ^ 8) & 15) == x)


def parser_reply(f, p, d, level, state, n):
    """state: 0 放电、1 充电、2 充满。返回 bytes；认不出的函数返回 None。"""
    c = int(state == 1)
    name = name_of(f)
    q = f.__qualname__
    if q.startswith("_hyperx.<locals>"):
        alive, pos, head = cells(f)
        r = put(max(n, pos + 1), head, {pos: level})
        for i in alive or ():
            if i != pos:
                r[i] = 1
        return r
    if q.startswith("_hyperx_charge"):
        pos, head = cells(f)
        return put(max(n, pos + 1), head, {pos: state})
    if q.startswith("_kingston"):
        cmd = cells(f)[0]
        return put(n, [0x0B, 0, 0xBB, cmd], {4: state} if cmd == 3 else {7: level})
    if q.startswith("_razer_audio"):
        value = cells(f)[0]
        cmd = cells(value)[0]
        return put(n, [0x02], {12: cmd, 13: 1, 15: c if name == "charge" else level})
    if q.startswith("_cmd20"):
        return put(n, [0x20, 0x01, 0x00, level])
    if name == "_compx":
        r = put(17, [0x08, 0x04], {6: level, 7: c, 8: 1})
        r[16] = (0x55 - sum(r[:16])) & 0xFF
        return r
    if name == "_compx_link":
        return put(17, [0x08, 0x03], {5: 1, 6: 1})
    if name == "_scyrox":
        wired = d.pid & 1
        mine = d.pid if wired else d.pid - 1
        r = put(64, [0x08, 0x2E], {4: level, 5: c, 6: 1, 12: d.vid, 13: d.vid >> 8,
                                   14: mine, 15: mine >> 8})
        r[63] = sum(r[:63]) & 0xFF
        return r
    if name == "_phantom_level":
        return put(17, [0x08, 0x72], {5: 0x07, 6: 1, 7: level})
    if name == "_phantom_charge":
        return put(17, [0x08, 0x72], {5: 0x0F, 6: 1, 7: c})
    if name == "_chaos":
        if c and d.pid & 0xFF == 0x1C:
            return put(n, [0x02, 0x02, 1])
        return put(n, [0x02, 0x03, level])
    if name == "_rapoo":
        model = octans._rapoo_model(d.pid)
        return put(19, [0x07], {7: state + 1, 8: level, 13: model, 14: model >> 8, 3: 1})
    if name == "_delux" or name == "_cherry":
        return put(n, [0x04, 0, 0, 0x1A], {8: level, 9: c})
    if name == "_hecate_mouse":
        return put(n, [0x04, 0, 0, 0x1A], {8: level, 9: state})
    if name == "_evision":
        return put(n, [0x04, 0, 0, 0x1A], {8: level, 9: {0: 0, 1: 1, 2: 3}[state]})
    if name == "_freq":
        return put(n, [0xAA, 0x30], {8: level, 9: c})
    if name == "_sino":
        return put(n, [0x00, 0xA1, 0, 0, 0x02, 0x00, 0x83, c, level])
    if name == "_oyrein":
        wired = d.pid in (0x0085, 0x0054, 0x0032)
        return put(n, [0xA1, 0, 0 if wired else 2, 2, 0, 0x83, c, level])
    if name == "_ldms":
        return put(n, [0x02, 0x25, level])
    if name == "_ldms_charge":
        return put(n, [0x02, 0xB4, c])
    if name == "_iton":
        return put(n, [0xA1, 0x02, 0x25, 0xBC if c else level])
    if name == "_crociris":
        return put(max(n, 12), [0x55, 0x12, 5, 0, c, level, int(state == 2), 1, 1])
    if name == "_rival":
        return put(n, [0xAA, level, 0, c])
    if name == "_hyperx_51":
        return put(n, [0x51, 0x02, level, state], {6: (0x80 * c) if d.pid == 0x08BE else 1, 7: 1})
    if name == "_corsair":
        v = level * 10
        return put(n, [0x01, 0x02, 0x00, v & 0xFF, v >> 8])
    if name == "_bytech":
        r = put(20, [0x13, 0x4A, 0x01], {4: 2, 5: level, 6: c << 4})
        r[19] = sum(r[:19]) & 0xFF
        return r
    if name == "_qhw":
        body = bytearray([0x01, 0x01, 2, 0x04, 0x09, 0, 0, state, level])
        check = 0
        for b in body[1:]:
            check ^= b
        return put(max(n, 17), bytes([0x4D]) + body + bytes([check]))
    if name == "_hfd":
        return put(n, [0x02, 0, 0, level, c])
    if name == "_rog_keyboard":
        return put(n, [0x12, 0x01, 0, 0, 0, level, 0, 0, c, 0, level])
    if name == "_apex":
        return put(n, [0xD2, level | c << 7])
    if name == "lambda1441":
        return put(n, [0xBC, 0x01])
    if name == "_ch5565" or name == "_k03s_71" or name == "_a7pro":
        code = {"_ch5565": (2, 3, 4), "_k03s_71": (2, 0, 2), "_a7pro": (2, 0, 2)}[name][state]
        return put(n, [0x55, 0x65, level, code])
    if name == "_mc_audio":
        return put(n, [0xAA, 0x01, 0, 2, 0, 1, 0x0B, 1, level | c << 7])
    if name == "_nova5":
        return put(n, [0xB0, 0x03, 0, level, c])
    if name == "_arctis7_plus":
        return put(n, [0xB0, 0x00, level // 25, c])
    if name == "_arctis1":
        return put(n, [0x06, 0x12, 0, level])
    if name == "_arctis7":
        return put(n, [0x06, 0x18, level])
    if name == "lambda1472":
        return put(n, [0x06, 0x14, 0x03])
    if name == "_arctis9":
        return put(n, [0xAA, 0x01, 0, 0x64 + level * 0x36 // 100, c])
    if name == "_pro_wireless":
        return put(n, [level // 25])
    if name == "lambda1481":
        return put(n, [0x04])
    if name == "_gamebuds":
        return put(n, [0xB0, 0, 0, 3, 3, level, level])
    if name == "_nova_elite":
        return put(n, [0x01, 0xB0], {6: level, 15: 2 * c})
    if name == "_cloud3s":
        return put(n, [0x0C], {5: 0x06, 6: level})
    if name == "lambda1503":
        return put(n, [0x0C], {5: 0x48, 6: c})
    if name == "lambda1530":
        return put(n, [0x01, 0x02, 0x00, 1 if c else 2])
    if name == "_cloud_flight":
        mv = 0x1020 if c else (0x0F00 | level)
        return put(20, [0x21, 0, 0, mv >> 8, mv & 0xFF])
    if name == "_kp40a":
        return put(n, [0x02, 0xAD, nibble_encode(level), 0, nibble_encode(c)])
    if name == "_kp40d":
        return put(n, [0x02, 0x15, level, 0, 0x50 | c])
    if name == "_gamesir":
        return put(max(n, 37), [0x12, 1], {35: state, 36: level})
    if name == "_dualshock":
        return put(64, [0x01], {30: level // 10 | 0x10 * c})
    if name == "_hecate":
        rid = 0xE0 if octans._HECATE[d.pid][2] else 0xD0
        if d.pid == 0xA00B:
            return put(n, [rid, 0x35, 0xBB, 2, 0, 1, level | c << 7])
        return put(n, [rid, 0x35, 0xBB, 4, 0, 1, level, state])
    if name == "_redsquare":
        return put(n, [0x07, 0x05, 0xA1], {6: 0x8B, 9: level})
    if name == "_neos75":
        return put(n, [0x00, 0x51, 0x16, 0x00], {6: 2, 9: level, 10: c})
    if name == "_retro87":
        return put(n, [0x02, 0x04, 0x03, 0x0A], {10: level})
    if name == "_retro87_link":
        return put(n, [0x02, 0x04, 0x03, 0x0B], {10: 1})
    if name == "_made90":
        return put(n, [0, 8, 8, 0x13, 0, 1, 0, 0, 0, 1, 0x0A, level])
    if name == "_sc900":
        return put(n, [0x09, level | c << 7, 0])
    if name == "_incott":
        return put(n, [0x09, 0x89, level | c << 7], {8: 0x5A})
    if name == "_beken":
        if d.pid == 0x212C:
            return put(n, [0x03, 0x0E, 0x40, 3 if c else 1, level])
        return put(n, [0x03, 0x55, 0x40, 3 if c else 1, level])
    if name == "_l7mix":
        cable = d.pid == 0xFF4E
        return put(n, [0x51, 0x06, 0, 0, 0x8A, 0x24, 0x4E, 0xFF], {10: 0 if cable else 9,
                                                                  11: level, 12: c})
    if name == "_m6x_pro":
        return put(max(n, 22), [0x0C], {18: level, 19: state, 21: 1})
    if name == "_hp_e1":
        return put(n, [0xB5, 0x05, 0x20, 0x04, level, 0, c])
    if name == "lambda1708":
        return put(n, [0xB5, 0x01, 0x01, 0x38, 0])
    if name == "_pro_x2":
        return put(max(n, 13), [0x51, 0x0B, 0, 3, 0x10, 0, 6, 0, 4, 0, level], {12: c})
    if name == "_dareu_a3":
        return put(n, [0x02, 0x12, 0x01, 0x00, 0xBC if c else level])
    if name == "_zg4":
        return put(max(n, 14), [0xCE, 0xEA, 0x80, 0, 8, 0, 0xFF, 1, 4, 7, level | c << 7], {13: 0xAA})
    if name == "_rose":
        r = put(64, [0xDD, 1, 4, 0x0C, level, level, 0])
        r[7] = sum(r[:7]) & 0xFF
        r[8] = 0xAA
        return r
    if name == "_k03s":
        return put(max(n, 15), [0x55, 0x10, 0x01, 0, 1], {7: level})
    if name == "_ikf":
        body = [0xFF, 0x00, 5, 0x0C, level, level, 0, c, 0xAA]
        return put(max(n, 16), [0x03, 0x55, 0, 0, len(body), 0, *body])
    if name == "_inzone":
        r = put(max(n, 16), [0x02, 0, 0x04, 0xFF, 11, 0, 0x96, 0xC3, 0x14, 0x04, 0x10], {14: level})
        r[15] = sum(r[5:15]) & 0xFF
        return r
    if name == "_mouse_info":
        return put(max(n, 20), [0x13], {16: c, 17: level, 19: 1})
    if name == "_bloody":
        return put(n, [0x06, 0x56, level, c])
    if name == "_vaxee":
        return put(n, [0x0E, 0xA5, 0x0B, 0, 0, level // 5])
    if name == "_valkyrie":
        return put(n, [0x03, 0, 0, 0, 0x02, 0, level | c << 7])
    if name == "_rog_mouse":
        return put(n, [0x12, 0x07, 0, 0, level, 0, 0, 0xA0, 0x0F, c])
    if name == "_nova7":
        return put(n, [0xB0, 0x03, level, 1 if c else 3])
    if name == "_airoha":
        return put(n, [0x05, 0x5B, 0, 0, 0xCF, 0x30, 0, c, level])
    if name == "_void_elite":
        return put(n, [0x64, 0, level, 0xB1, 4 if c else 1])
    if name == "_durgod":
        return put(n, [0x00, 0x82, level, state])
    if name == "_flydigi_v2":
        top = 10 if d.pid == 0x2502 else 5
        return put(max(n, 16), [0x5A, 0xA5, 0x01, 0, 1, 0], {10: state << 4 | level * top // 100})
    if name == "_flydigi_v1":
        return put(max(n, 16), [0x04, 0, 0, 1], {11: state << 4 | min(level // 20, 5), 15: 0xEC})
    # ---- vendors.py 里的解析 ----
    if name == "lambda134":
        return put(20, [], {5: level, 6: c << 4})
    if name == "_fa09_event":
        return put(20, [], {6: level, 7: c << 4})
    if name in ("lambda204", "lambda269"):
        return put(n, [], {13: c, 14: level})
    if name == "_x87":
        return put(n, [], {26: level, 27: state})
    if name == "_nova":
        return put(n, [], {6: level * 8 // 100, 15: 2 if c else 8})
    if name == "_dualsense":
        return put(max(n, 54), [], {53: level // 10 | state << 4})
    if name == "_flydigi":
        return put(n, [], {12: 0x10 if c else level * 6 // 100})
    if name == "_leadjoy":
        body = b"\xa1c\x0e\xa1e\x00\xa2mb" + bytes([level]) + b"\xa2cs" + bytes([c])
        r = bytearray([0, 0xA5, 4 + len(body), 0xCC]) + body
        r.append(sum(r[1:]) & 0xFF)
        return put(max(n, len(r)), r)
    return None


def fix_check(r, check):
    if check is None:
        return r
    name = check.__qualname__
    if name == "_sum4d":
        r[16] = (0x4D - sum(r[1:16])) & 0xFF
    elif name.startswith("_sum_last"):
        first, length = sorted(cells(check))
        r[length - 1] = sum(r[first:length - 1]) & 0xFF
    elif name == "_xor_v2":
        end = 8 + r[3]
        if end < len(r):
            x = 0
            for b in r[2:end]:
                x ^= b
            r[end] = x
    elif name == "_inzone_ok":
        end = r[1]
        if 14 <= end < len(r) - 1:
            r[end + 1] = sum(r[5:end + 1]) & 0xFF
    else:
        raise ValueError(f"没处理的校验 {name}")
    return r


def rule_reply(r, rule, request):
    """把规则要求的开头、固定字节和校验写进回复。"""
    head = bytes(rule.get("header") or request[:2])
    r[:len(head)] = head
    for i, v in rule.get("expect", {}).items():
        r[i] = v
    return fix_check(r, rule.get("check"))


def query_reply(p, d, level, state):
    frame = p["frame"][0] if isinstance(p["frame"], tuple) else p["frame"]
    n = max(frame, d.input_len)
    if "parse" in p:
        r = parser_reply(p["parse"], p, d, level, state, n)
        if len(r) < n:
            r += bytes(n - len(r))
    else:
        r = bytearray(n)
        r[p["offset"]] = level
        if "state_index" in p:
            keys = list(p["states"])
            want = {0: "discharging", 1: "charging", 2: "full"}[state]
            r[p["state_index"]] = next((k for k in keys if p["states"][k] == want), keys[0])
    for i, v in p.get("offline", {}).items():
        if r[i] == v:
            r[i] = (v + 1) & 0xFF
    if p.get("check") is not None and p["check"].__qualname__ == "_inzone_ok":
        r[1] = max(14, 15)
    if p.get("check") is not None and p["check"].__qualname__ == "_xor_v2":
        r[3] = 16
    return rule_reply(r, p, p.get("request", []))


# ===========================================================================
# 接口和整套脚本
# ===========================================================================
PAGES = (0xFF00, 0xFF60, 0xFF67, 0xFF68, 0xFF80, 0xFF01, 0xFF02, 0x000C, 0x0001, 0xFFFF)


def lengths(p, key, extra):
    out = []
    for v in (p.get(key), p.get("frame"), *extra):
        for x in v if isinstance(v, tuple) else (v,):
            if x is not None and x not in out:
                out.append(x)
    return out


def iface_for(p, pid):
    """造一个符合这条协议的接口。"""
    product = sample(p["product"]) if "product" in p else ""
    maker = sample(p["maker"]) if "maker" in p else ""
    pages = [p["page"]] if p.get("page") is not None else [
        x for x in PAGES if x >= p.get("min_page", 0)]
    usage = p["usage"] if p.get("usage") is not None else 1
    mi = p["mi"] if p.get("mi") is not None else 1
    inputs = lengths(p, "frame", (64, 65, 32, 33, 20, 16, 17, 9, 0))
    outputs = lengths(p, "out", (p.get("min_out"), 64, 65, 33, 32, 0))
    feats = [p["feature"]] if p.get("feature") is not None else [65, 64, 520, 91, 33, 21, 12, 9, 8, 0]
    for page in pages:
        for inp in inputs:
            for out in outputs:
                for feat in feats:
                    d = env.iface(p["vid"], pid, page, usage, inp, out, feat, product, mi,
                                  p.get("col"), maker=maker)
                    if vendors._fits(env.obj(d), p):
                        return d
    raise ValueError(f"造不出接口: {p['name']} {p['vid']:04X}:{pid:04X}")


def reader_name(p):
    if "reader" not in p:
        return "_query"
    q = p["reader"].__qualname__
    return "_hub" if q.startswith("_hub.") else q


def hexes(items):
    return [None if x is None else bytes(x).hex() for x in items]


def scenario(p, pid, level, state):
    """返回 (接口列表, 脚本)。"""
    name = reader_name(p)
    c = int(state == 1)
    if name == "_zowie":
        out = env.iface(p["vid"], pid, 0xFF03, 1, 0, 16, 0, mi=1, col=1)
        back = env.iface(p["vid"], pid, 0xFF04, 1, 16, 0, 0, mi=1, col=2)
        version = put(16, [0x09, 1, 2, 0xC8])
        volts = put(16, [0x09, 0x01, 0x90, 0, 0xC8])
        return [out, back], {back["path"]: {"read": hexes([version, volts, version])}}
    if name == "_rog_omni":
        a = env.iface(p["vid"], pid, 0xFF02, 1, 64, 64, 0, mi=1)
        b = env.iface(p["vid"], pid, 0xFF00, 1, 64, 64, 0, mi=2)
        pairs = put(64, [0x01, 0xA0, 0x00, 1], {5: 1, 7: 2})
        rep = put(64, [0x02, 0x12, 0x01], {6: level, 9: c})
        return [a, b], {a["path"]: {"read": hexes([pairs])}, b["path"]: {"read": hexes([rep])}}
    d = iface_for(p, pid)
    o = env.obj(d)
    n = d["input_len"]
    q = {"read": [], "feature": []}
    if name == "_query":
        if p.get("precheck"):
            pre = p["precheck"]
            q["read"].append(rule_reply(make(max(n, 64))[:max(n, 1)], pre, pre["request"]))
        q["read"].append(query_reply(p, o, level, state))
        if p.get("charge"):
            extra = p["charge"]
            r = make(n)
            r[extra["index"]] = c
            q["read"].append(rule_reply(r, extra, extra["request"]))
    elif name in ("_ask", "_listen"):
        # 唤醒请求不关心回复，但会吃掉一条
        q["read"] += [put(n, [0xEE]) for _ in p.get("wake", {}).get(pid, ())]
        if p.get("link"):
            q["read"].append(parser_reply(p["link"][1], p, o, level, state, n))
        q["read"].append(parser_reply(p["parse"], p, o, level, state, n))
        if p.get("charge"):
            q["read"].append(parser_reply(p["charge"][1], p, o, level, state, n))
    elif name == "_feature":
        q["feature"].append(parser_reply(p["parse"], p, o, level, state, max(d["feature_len"], 8)))
    elif name == "_logitech":
        q["read"] = [put(20, [0x11, 1, 0x00, 0x1E, 4, 2, 0x5A]), put(20, [0x11, 1, 0x00, 0x0E, 6]),
                     put(20, [0x11, 1, 0x06, 0x0E, level, 0, state])]
    elif name == "_razer":
        q["feature"] = [put(91, [], {1: 2, 2: 0x1F, 7: 7, 8: 0x80, 10: round(level * 255 / 100)}),
                        put(91, [], {1: 2, 2: 0x1F, 7: 7, 8: 0x84, 10: c})]
    elif name == "_mchose_ost":
        if p.get("notify"):
            q["read"] = [put(max(n, 3), [0, 0x1A, 0xF9])]
        q["feature"] = [put(65, [0x11, 0x06, p["vid"] & 0xFF, p["vid"] >> 8], {11: level, 12: c})]
    elif name == "_eweadn_s9":
        q["feature"] = [put(64, [0x03, 0x50, 0, 0x0B], {6: level | c << 7, 13: 0xA5, 14: 0x5A})]
    elif name == "_eweadn_a5":
        seq = env.START_US // 100_000 & 0xFF
        q["feature"] = [put(520, [0x09, 0, 0x09, 0x01, 0x01, seq, 0x01, 0x00, 0xFF if c else level])]
    elif name == "_keychron":
        q["feature"] = [put(21, [0x51, 0x06, 0, 0, 0x34, 0x34, 0x3F, 0xD0, 0, 0, 8, level, c])]
    elif name == "_aula":
        r = put(33, [0x0C, 0, 0x20, 0x00], {15: 0x25, 18: level, 19: state, 21: 1})
        r[8:12] = b"M057"
        q["feature"] = [r]
    elif name == "_s9":
        if pid not in p["cable"]:
            q["feature"].append(put(64, [0x03, 0, 0, 0, 0x01, 0, 1]))
        q["feature"].append(put(64, [0x03, 0, 0, 0, 0x02, 0, level | c << 7]))
    elif name == "_glw":
        def block(command, data):
            r = put(max(n, 8 + len(data)), [0xAA, command, 0, 0, len(data)])
            r[8:8 + len(data)] = bytes(data)
            r[3] = sum(r[4:8 + len(data)]) & 0xFF
            return r
        data = bytearray(33)
        data[32] = level | c << 7
        q["read"] = [block(4, [0, 0, 0, 1, 2, 3]), block(5, data)]
    elif name == "_hub":
        blocks = cells(p["reader"])[0]
        group = blocks[0] if d["output_len"] <= 33 else blocks[1]
        first = put(max(n, 32), [0x55, 0x10, 0x18], {25: level, 26: c})
        q["read"] = [first] + [put(max(n, 32), [0x55, 0x10]) for _ in group[1:]]
    elif name == "_holtek":
        r = put(max(n, 10), [0x82], {8: level | c << 7, 9: 1})
        q["read" if d["input_len"] else "feature"] = [r]
    elif name == "_rongyuan":
        if pid == 0x504E:
            r = put(65, [0, 0, level, 0, 0, 1, 0, 1, 0, 0, 1])
        else:
            r = put(65, [0, 0, level, 0, c, 1, 0, 1])
        q["feature"] = [r]
    elif name == "_ikf_v11_2":
        q["feature"] = [parser_reply(octans._ikf, p, o, level, state, max(d["feature_len"], 16))]
    elif name == "_rawm":
        far = pid not in p["cable"]
        json_text = b'{"battery":%d,"chr":%d}' % (level, state)
        prefix = [0xC0] if far else []
        chunks = [json_text[i:i + 12] for i in range(0, len(json_text), 12)]
        zero = [0] if n >= 65 else []
        parts = [put(n, zero + prefix + [0x80 | len(x)] + list(x)) for x in chunks]
        if far:     # 第一轮只有接收器自己的信息，第二轮才轮到无线那头
            own = b'{"name":"rx"}'
            q["read"] = [put(n, zero + [0x80 | len(own)] + list(own))] + [None] * 7 + parts
        else:
            q["read"] = parts
    else:
        raise ValueError(f"没有这个读取函数的样本: {name}")
    return [d], {d["path"]: {k: hexes(v) for k, v in q.items() if v}}
