"""从 Octans 移植的厂商电量协议。

协议格式和型号表来自 s0ng1v/Octans（https://github.com/s0ng1v/Octans，提交 46a5d5d）：
    Copyright (C) 2026 s0ng1v
    SPDX-License-Identifier: GPL-3.0-only
2026-12 用 Python 重写并改成这里的结构，修改后的版本同样以 GPL-3.0-only 发布。

型号分三种：
    PID 明确的，直接按表读；
    几家共用一个 PID 的，还要产品名对得上，否则不发请求；
    整厂通配的（_brand），只收厂商自己的 VID 加专用接口，或者产品名对得上的。
没有移植的：会重置设备的命令、回复没有特征可认的协议、容易发错接口的通配条目。

这个模块由 vendors.py 在末尾导入，不要单独导入。
"""
from __future__ import annotations

import json
import re
import struct
import time

from .vendors import _pad, _place, _poll_feature, send

OFF = object()      # 接收器在，设备不在或睡着了


def _state(value: int) -> str:
    """常见写法：0 放电，1 充电，2 充满。"""
    return {0: "discharging", 1: "charging", 2: "full"}.get(value, "unknown")


def _plug(value) -> str:
    return "charging" if value else "discharging"


def _bare(r: bytes) -> bytes:
    """没有报告编号的设备，Windows 会在最前面补一个 0。"""
    return r[1:] if r[0] == 0 else r


# ===========================================================================
# 读取流程
#
#   asks        依次尝试的请求；shift=True 时，33 / 65 字节的报告前面补一个 0
#   parse       认回复：返回 (电量, 状态)；OFF = 设备不在；None = 不是要找的回复
#   wake        先发出去、不关心回复的请求
#   link        (请求, 函数)：函数返回 True / False 表示设备在不在，None = 不是要找的回复
#   charge      (请求, 函数)：充电状态要另外问，函数返回状态或 None
#   seconds     每条请求等多久
#   via         "feature" = 请求用 Feature 报告发，回复仍从输入报告读
# ===========================================================================
def _try(parse, rep, d):
    """报文比预期短，就不是要找的回复。"""
    try:
        return parse(rep, d)
    except IndexError:
        return None


def _talk(d, dev, prof, req, parse, seconds):
    shift = prof.get("shift") and d.output_len in (33, 65)
    if prof.get("via") == "feature":
        req = _pad(req, d.feature_len)
        sent = dev.set_feature(req)
    else:
        req = _pad([0, *req] if shift else req, d.output_len)
        sent = send(dev, req, bool(prof.get("set_report")))
    if not sent:
        return None
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        rep = dev.read_input(d.input_len, 100)
        if not rep or len(rep) < 5:
            continue
        size = min(len(rep), len(req))
        if rep[:size] == req[:size]:
            continue        # 回显
        if shift and rep[0] == 0:
            rep = rep[1:]
        got = _try(parse, rep, d)
        if got is not None:
            return got, rep
    return None


def _ask(d, prof, dev):
    dev.drain()
    for req in prof.get("wake", {}).get(d.pid, ()):
        _talk(d, dev, prof, req, lambda r, d: True, 0.1)
    if prof.get("link"):
        got = _talk(d, dev, prof, *prof["link"], 0.6)
        if not got or not got[0]:
            return None
    asks = prof["asks"]
    for req in (asks(d) if callable(asks) else asks) * 2:
        got = _talk(d, dev, prof, req, prof["parse"], prof.get("seconds", 0.6))
        if not got:
            continue
        if got[0] is OFF:
            return None
        (level, status), rep = got
        if prof.get("charge"):
            extra = _talk(d, dev, prof, *prof["charge"], 0.4)
            status = extra[0] if extra else status
        return level, status, rep
    return None


def _listen(d, prof, dev):
    """只听设备主动上报。rid：先直接取一次最近的输入报告，取到就不用等。"""
    if prof.get("rid") and not prof["pushed"](d.pid):
        rep = dev.get_input_report(prof["rid"], d.input_len)
        got = _try(prof["parse"], rep, d) if rep else None
        if got and got is not OFF:
            return (*got, rep)
    deadline = time.monotonic() + prof["seconds"]
    while time.monotonic() < deadline:
        rep = dev.read_input(d.input_len, 200)
        got = _try(prof["parse"], rep, d) if rep else None
        if got is OFF:
            return None
        if got:
            return (*got, rep)
    return None


def _feature(d, prof, dev):
    """Feature 写请求，再读回复。鼠标刚醒时要多读几次。"""
    for _ in range(3):
        if not dev.set_feature(_pad(prof["request"](d), d.feature_len)):
            return None
        time.sleep(0.05)
        found = []

        def ok(rep):
            got = _try(prof["parse"], rep, d)
            if got is not None and got is not OFF:
                found.append(got)
            return bool(found)

        rep = _poll_feature(dev, prof.get("rid", 0), d.feature_len, 0.4, ok)
        if rep:
            return (*found[0], rep)
    return None


# ===========================================================================
# 鼠标
# ===========================================================================
def _rapoo_model(pid: int) -> int:
    """接收器 PID → 同款鼠标的有线 PID。"""
    return pid if pid >= 0x4000 else pid + (0x3000 if pid >= 0x1B00 else 0x3200)


# 这些型号的报文里带着鼠标自己的 PID，对不上的是别的鼠标
_RAPOO_TAGGED = {int(x, 16) for x in """
    4611 4613 4614 4615 4621 4622 4623 4644 464B 4651 4652 4653 4659 465D 4664 4666
    4668 466A 466C 466E 4671 4674 4675 4676 4677 4678 46A2 46A4 46A6 46A9 46AA 4B01
    4B03 4B04 4B09 4B0A 4B0B 4B0C 4B0D 4B10 4B11 4B12 4B14 4B15 4B20""".split()}
# 这些只能等它主动上报，直接取会取到旧数据
_RAPOO_PUSHED = _RAPOO_TAGGED | {0x465B, 0x4B0F, 0x4B13}


def _rapoo(r, d):
    if r[0] != 0x07 or len(r) < 10:
        return None
    model = _rapoo_model(d.pid)
    if model in _RAPOO_TAGGED and (
            len(r) != 19 or r[1] == 0xB0 or r[13] | r[14] << 8 != model):
        return None
    p = r[2:] if r[1] == 0xB0 else r[1:]
    if p[6] not in (1, 2, 3) or p[7] > 100 or (
            p[6] == 1 and not p[7] and not any(p[2:6])):
        return None
    return p[7], _state(p[6] - 1)


def _compx(r, d):
    if len(r) < 17 or r[0] not in (0x08, 0x09) or r[1] != 0x04 or r[2]:
        return None
    # 三种校验：按原帧、按 08 开头、不算第一个字节
    total = 0x55 - sum(r[:16])
    if r[16] not in {(total + n) & 0xFF for n in (0, r[0] - 8, r[0])}:
        return None
    if not r[6] and not any(r[8:10]):
        return OFF
    return r[6], _plug(r[7])


def _compx_link(r, d):
    if r[0] != 0x08 or r[1] != 0x03 or r[2] or not r[5] or r[6] > 1:
        return None
    return r[6] == 1


def _scyrox(r, d):
    """末字节是校验和；[6] 在线，[12..15] 是配对鼠标的 VID:PID。"""
    if len(r) != 64 or r[:2] != b"\x08\x2e" or sum(r[:63]) & 0xFF != r[63] or r[6] > 1:
        return None
    wired = d.pid & 1
    mouse = d.vid, d.pid if wired else d.pid - 1
    paired = struct.unpack_from("<HH", r, 12)
    if d.pid not in (0x0004, 0x000A, 0x000E) and paired != mouse and (
            wired or r[6] or any(paired)):
        return None
    if not wired and not r[6]:
        return OFF
    return (r[4], _plug(r[5])) if 1 <= r[4] <= 100 and r[5] <= 1 else None


def _phantom_ask(command: int, wired: bool = False) -> list:
    body = [0x72, 0x02, 0x00, 0x00 if wired else 0x01, command, 0x01]
    return [0x08, sum(body) & 0xFF, *body]


def _phantom(command: int):
    def value(r):
        r = _bare(r)
        ok = r[:3] == b"\x08\x72\x00" and r[5] == command and 1 <= r[6] <= len(r) - 7
        return r[7] if ok else None
    return value


def _phantom_level(r, d):
    level = _phantom(0x07)(r)
    if level is None or level > 100 or (not level and d.pid == 0x1155):
        return None         # 8K L1 接收器在鼠标插线时回 0
    # L1 由多款鼠标共用，充电状态的含义不确定，不问
    return level, "unknown" if d.pid == 0x1155 else "discharging"


def _phantom_charge(r, d):
    value = _phantom(0x0F)(r)
    return None if value is None else _plug(value)


def _chaos(r, d):
    if r[:2] == b"\x02\x03" and 1 <= r[2] <= 100:
        return r[2], "discharging"
    if r[:2] == b"\x02\x02" and any(r[2:4]) and d.pid & 0xFF == 0x1C:
        return None, "charging"     # 有线连接不报电量
    return None


def _rawm(d, prof, dev):
    """回复是分段的 JSON。先问接收器，再问无线那一头（多一个 C0 前缀）。"""
    now = struct.pack("<Q", int(time.time()))
    zero = b"\x00" if d.output_len >= 65 else b""
    for prefix in (b"",) if d.pid in prof["cable"] else (b"", b"\xc0"):
        dev.drain()
        hello = zero + prefix + b"\x8d\x01\x0d\x03\x00\x00" + now
        if not send(dev, _pad(hello, d.output_len)):
            continue
        text, left = b"", 30 if prefix or d.pid in prof["cable"] else 8
        deadline = time.monotonic() + 4
        while left > 0 and time.monotonic() < deadline:
            left -= 1
            if not send(dev, _pad(zero + prefix + b"\x84\x0e\x04", d.output_len)):
                break
            rep = dev.read_input(d.input_len, 45)
            if not rep:
                continue
            p = rep[1:] if len(rep) >= 65 and rep[0] == 0 else rep
            if (p[:1] == b"\xc0") != bool(prefix):
                continue
            p = p[len(prefix):]
            size = p[0] & 0x3F
            if p[0] & 0xC0 != 0x80 or not 0 < size < len(p):
                continue
            text += p[1:1 + size]
            left = max(left, 30) if prefix else left
            start = text.find(b"{")
            if start < 0:
                continue
            try:
                info, _ = json.JSONDecoder().raw_decode(text[start:].decode("latin-1"))
            except ValueError:
                continue        # 还没收全
            level = info.get("battery")
            if isinstance(level, int) and 0 <= level <= 100:
                charge = info.get("chr", 0)
                return level, _state(charge if charge in (0, 2) else 1), rep
            text = b""          # 是接收器自己的信息，接着等
    return None


def _delux(r, d):
    if r[0] != 0x04:
        return None
    if d.pid == 0x2260 and r[1:5] == b"\x00\x00\x50\x06":
        return OFF
    if r[3] != 0x1A:
        return None
    return (min(r[8], 100), _plug(r[9])) if r[8] else OFF


def _hecate_mouse(r, d):
    if r[0] != 0x04 or r[3] != 0x1A or r[7] in (0xFE, 0xFF):
        return None
    return (r[8], _state(r[9])) if 1 <= r[8] <= 100 and r[9] <= 2 else None


def _freq_asks(d):
    forms = ([0x55, 0x30, 0x01, 0x0B, 0x2E, 0x01, 0x01, 0x01],
             [0xF0, 0x30, 0xA5, 0x0B, 0x2E, 0x01, 0x01, 0x01],
             [0x55, 0x30, 0xA5, 0x2E, 0x2E])
    return [forms[1]] if d.output_len == 64 else [[0, *f] for f in forms]


def _freq(r, d):
    r = _bare(r)
    if r[0] not in (0xAA, 0x55, 0xF0) or r[1] != 0x30:
        return None
    return (r[8], _plug(r[9])) if 1 <= r[8] <= 100 and r[9] <= 2 else None


def _sino(r, d):
    """回复里找 A1/A2 ?? ?? 02 00 83，后面是充电状态和电量。"""
    m = re.search(rb"[\xa1\xa2]..\x02\x00\x83(.)(.)", r, re.S)
    if not m or m[2][0] > 100 or not (m[2][0] or m[1][0]):
        return None
    return m[2][0], _plug(m[1][0])


def _oyrein(r, d):
    r = _bare(r)
    wired = d.pid in (0x0085, 0x0054, 0x0032)
    if r[0] != 0xA1 or r[1] or r[2] != (0 if wired else 2) or (
            r[3:6] != b"\x02\x00\x83") or r[6] > 1 or not 1 <= r[7] <= 100:
        return None
    return r[7], _plug(r[6])


def _ldms(r, d):
    if r[0] in (0xA0, 0xA1):
        r = r[1:]
    if r[0] == 0x50 and not any(r[1:3]):
        return OFF
    return (r[2], "discharging") if r[:2] == b"\x02\x25" and 1 <= r[2] <= 100 else None


def _ldms_charge(r, d):
    if r[0] in (0xA0, 0xA1):
        r = r[1:]
    return _plug(r[2]) if r[:2] == b"\x02\xb4" and r[2] <= 1 else None


def _iton(r, d):
    """A1 02 25 电量，或 A1 50 连接方式 03 长度 …25 电量…；BC = 充电中，不报电量。"""
    p = r[1:] if r[0] == 0xA1 else r
    wired = False
    if p[0] == 0x50:
        if not p[1]:
            return OFF
        wired = p[1] == 0x02
        body = p[4:4 + p[3]] if p[2] == 0x03 else b""
        m = (re.match(rb"\x02\x04\x25(.)", body, re.S)
             or re.search(rb"\x02\x25(.)", body, re.S))
    elif p[0] == 0x02:
        m = re.search(rb"\x02\x25(.)", p, re.S)
    else:
        return None
    level = m[1][0] if m else 0
    if level == 0xBC or (wired and not level):
        return None, "charging"
    return (level, _plug(wired)) if 1 <= level <= 100 else None


def _crociris(r, d):
    if r[:2] != b"\x55\x12" or not 5 <= r[2] <= len(r) - 4 or r[3]:
        return None
    link = r[7] & 0x0F      # 0 有线，1 无线
    if link > 1 or (link and r[8] != 1) or not r[5]:
        return OFF
    return (r[5], "full" if r[6] == 1 else _plug(r[4] == 1)) if r[5] <= 100 else None


def _s9(d, prof, dev):
    """先问鼠标在不在，再读电量。充电时的电量按充电电压算，不可信，只报充电。"""
    def ask(page):
        body = [0x50, 0x00, 0x02, 0x4F, page] if page else [0x50, 0x00, 0x01, 0x47, 0x00]
        if not dev.set_feature(_pad([0x03, sum(body) & 0xFF, *body], 64)):
            return None
        return _poll_feature(dev, 0x03, 64, 0.25, lambda r: (
            r[0] == 0x03 and not r[2] and r[4] == body[2]
            and (r[6] & 0x7F <= 100 if page else r[6] <= 1)), pause=0.05)

    if d.pid not in prof["cable"]:
        rep = ask(0)
        if not rep or not rep[6]:
            return None
        time.sleep(0.03)
    rep = ask(0x81)
    if not rep:
        return None
    if rep[6] & 0x80:
        return None, "charging", rep
    return rep[6], "discharging", rep


# ===========================================================================
# 键盘
# ===========================================================================
def _bytech(r, d):
    if len(r) != 20 or r[:3] != b"\x13\x4a\x01" or not 2 <= r[4] & 0x0F <= 14 or (
            sum(r[:19]) & 0xFF != r[19]) or not 1 <= r[5] <= 100:
        return None
    return r[5], _plug(r[6] >> 4 == 1)


def _qhw_ask(command: int, seq: int) -> list:
    body = [0x03, 0x00, command & 0xFF, command >> 8, 0x00, seq]
    check = 0
    for b in body:
        check ^= b
    return [0x4D, 0x01, *body, check]


def _qhw(r, d):
    p = r[1:] if r[0] == 0x4D else r
    size = p[2]
    if p[0] != 0x01 or p[1] not in (1, 3) or not size or size + 8 > len(p) or p[5]:
        return None
    check = 0
    for b in p[1:7 + size]:
        check ^= b
    command = p[3] | p[4] << 8
    if check != p[7 + size] or command not in (0x0904, 0x0900):
        return None
    if command == 0x0900:
        if size < 13:
            return None
        if not p[17]:
            return OFF
        charge, level = p[18:20]
    else:
        charge, level = p[7:9]
    return (level, _state(charge)) if charge <= 2 and 1 <= level <= 100 else None


def _glw(d, prof, dev):
    """先读当前配置槽，再读那个槽的状态块。"""
    def ask(command, offset):
        low, high = offset & 0xFF, offset >> 8
        req = [0x55, command, 0x00, (56 + low + high) & 0xFF, 56, low, high]

        def block(r, d):
            r = _bare(r)
            size = r[4]
            if r[0] != 0xAA or r[1] != command or 8 + size > len(r) or (
                    sum(r[4:8 + size]) & 0xFF != r[3]):
                return None
            return r[8:8 + size]
        got = _talk(d, dev, {"shift": True}, req, block, 0.6)
        return got and got[0]

    dev.drain()
    slots = ask(0x04, 0)
    slot = 0
    if slots and len(slots) >= 6 and slots[0] <= 3:
        order = slots[2:6]
        slot = order[slots[0]] if sorted(order) == [0, 1, 2, 3] else slots[0]
    for offset in dict.fromkeys((slot * 64, 0)):
        data = ask(0x05, offset)
        if data and len(data) >= 33 and 1 <= data[32] & 0x7F <= 100:
            return data[32] & 0x7F, _plug(data[32] & 0x80), data
    return None


def _cherry(r, d):
    if r[0] != 0x04 or r[3] != 0x1A or r[8] > 100:
        return None
    return (r[8], _plug(r[9] == 1)) if r[8] else OFF


def _evision(r, d):
    if r[0] != 0x04 or r[3] != 0x1A or any(r[5:7]) or r[8] > 100 or not any(r[8:10]):
        return None
    return r[8], {1: "charging", 2: "charging", 3: "full"}.get(r[9], "discharging")


def _hfd(r, d):
    return (r[3], _plug(r[4])) if r[0] == 0x02 and 1 <= r[3] <= 100 else None


def _rog_keyboard(r, d):
    p = r if r[:2] == b"\x12\x01" else r[1:]
    if p[:2] == b"\xff\xaa":
        return OFF
    if p[:2] != b"\x12\x01":
        return None
    level, charge = p[5], p[8]
    if d.pid in (0x193C, 0x193E, 0x1B04):       # Falchion：[5] 是 0–10 档，[10] 是百分比
        if p[10] <= 100 and (p[10] or charge == 1):
            level = p[10]
        elif 1 <= level <= 10:
            level *= 10
    return (level, _plug(charge == 1)) if level <= 100 and (level or charge) else None


# ===========================================================================
# 耳机
# ===========================================================================
def _hecate_asks(d):
    rid = 0xE0 if _HECATE[d.pid][2] else 0xD0
    forms = [[rid, 0x35, 0xBB, 0x01, 0x00], [rid, 0x35, 0xBB, 0x01, 0x01]]
    return forms[:1] if d.pid == 0xA00B else forms


def _hecate(r, d):
    rid = 0xE0 if _HECATE[d.pid][2] else 0xD0
    if r[:3] != bytes([rid, 0x35, 0xBB]):
        return None
    if d.pid == 0xA00B:     # G5 MAX：[5] 是连接方式，充电状态在电量的最高位
        link = r[5] & 3
        if r[3] < 2 or r[4]:
            return None
        if not link:
            return OFF
        value = r[6 if link & 1 else 7]
        return (value & 0x7F, _plug(value & 0x80)) if value & 0x7F <= 100 else None
    if r[3] < 3 or r[4] > 1:
        return None
    if r[4]:
        level, charge = r[5:7]
    else:
        if rid == 0xD0 and r[5] != 1:
            return OFF
        level, charge = r[6], r[7] if r[3] >= 4 else 0
    return (level, _state(charge)) if level <= 100 else None


def _ch5565(r, d):
    r = _bare(r)
    if r[:2] != b"\x55\x65":
        return None
    if r[3] == 26:
        return OFF
    if not 1 <= r[2] <= 100:
        return None
    return r[2], {3: "charging", 4: "full"}.get(r[3], "discharging")


def _mc_audio(r, d):
    r = _bare(r)
    r = r[1:] if r[0] == 0x55 else r
    if r[:2] != b"\xaa\x01" or r[5] not in (1, 4) or r[6] not in (0x0B, 0x22) or r[3] < 2:
        return None
    if not r[7]:
        return OFF
    level = r[8] & 0x7F
    return (level, _plug(r[8] & 0x80)) if 1 <= level <= 100 else None


def _nova5(r, d):
    r = _bare(r)
    if r[0] != 0xB0:
        return None
    if r[1] == 0x02:
        return OFF
    return (r[3], _plug(r[4] == 1)) if r[3] <= 100 else None


def _arctis7_plus(r, d):
    r = _bare(r)
    if r[0] != 0xB0:
        return None
    if r[1] == 0x01:
        return OFF
    return (r[2] * 25, _plug(r[3] == 1)) if r[2] <= 4 else None


def _arctis1(r, d):
    if r[:2] != b"\x06\x12":
        return None
    if r[2] == 0x01:
        return OFF
    return (r[3], "unknown") if r[3] <= 100 else None


def _arctis7(r, d):
    return (min(r[2], 100), "unknown") if r[:2] == b"\x06\x18" and r[2] else None


def _arctis9(r, d):
    r = _bare(r)
    if r[:2] != b"\xaa\x01":
        return None
    raw = min(max(r[3], 0x64), 0x9A)
    return (raw - 0x64) * 100 // (0x9A - 0x64), _plug(r[4] == 1)


def _pro_wireless(r, d):
    return (r[0] * 25, "unknown") if r[0] <= 4 else None


def _gamebuds(r, d):
    """两只耳机取低的那个。"""
    r = _bare(r)
    if r[0] != 0xB0:
        return None
    levels = [r[5 + i] for i in (0, 1) if r[3 + i] == 0x03 and r[5 + i] <= 100]
    return (min(levels), "unknown") if levels else OFF


def _nova_elite(r, d):
    if r[:2] != b"\x01\xb0" or r[6] > 100:
        return None
    return OFF if r[14] == 0x01 else (r[6], _plug(r[15] == 2))


def _rival(r, d):
    r = _bare(r)
    return (r[1], _plug(r[3])) if r[0] == 0xAA and r[1] <= 100 else None


def _apex(r, d):
    """1–21 是 5% 一档，更大的直接是百分比。"""
    r = _bare(r)
    level = r[1] & 0x7F
    if r[0] != 0xD2 or level > 100:
        return None
    return (level - 1) * 5 if 1 <= level <= 21 else level, _plug(r[1] & 0x80)


def _hyperx(head: bytes, at: int, alive=None):
    """开头对上就取第 at 字节；alive 里的字节全是 0 表示耳机没连上。"""
    def parse(r, d):
        if r[:len(head)] != head:
            return None
        if alive and not any(r[i] for i in alive):
            return OFF
        return (r[at], "unknown") if r[at] <= 100 else None
    return parse


def _hyperx_charge(head: bytes, at: int):
    return lambda r, d: _state(r[at]) if r[:len(head)] == head and r[at] <= 2 else None


def _hyperx_51(r, d):
    if r[:2] != b"\x51\x02" or r[2] > 100:
        return None
    if d.pid == 0x08BE:                     # Cloud Alpha 2
        return r[2], _plug(r[6] & 0x80)
    if not any(r[6:8]):                     # 没有电压：设备不在
        return OFF
    return r[2], _state(r[3])


def _cloud3s(r, d):
    if r[0] != 0x0C or r[5] != 0x06:
        return None
    return (r[6], "unknown") if r[6] <= 100 else OFF


def _kingston(command: int):
    def parse(r, d):
        if r[0] != 0x0B or r[2] != 0xBB or r[3] != command:
            return None
        if command == 0x03:
            return _state(r[4]) if r[4] <= 2 else None
        return (r[7], "unknown") if r[7] <= 100 else None
    return parse


_FLIGHT_HIGH = ((20, 70), (50, 75), (70, 80), (100, 85), (120, 90), (130, 95), (256, 100))
_FLIGHT_LOW = ((90, 10), (120, 15), (149, 20), (160, 25), (170, 30), (180, 35), (190, 40),
               (200, 45), (210, 50), (220, 55), (240, 60), (256, 65))


def _cloud_flight(r, d):
    """只报电压，按官方软件的分档换算，是估计值。"""
    if r[0] != 0x21 or len(r) not in (15, 20):
        return None
    mv = r[3] << 8 | r[4]
    if not 0 < mv <= 4700:
        return None
    if mv >= 0x1014:
        return None, "charging"
    if mv >= 0x1000:
        return 100, "full"
    if r[3] in (0x0E, 0x0F):
        steps = _FLIGHT_HIGH if r[3] == 0x0F else _FLIGHT_LOW
        return next(level for limit, level in steps if r[4] < limit), "discharging"
    return max(0, round((mv - 3300) * 5 / 348)), "discharging"


_CORSAIR_CABLE = (0x0A69, 0x0A3D, 0x0A62)


def _corsair_value(r):
    r = _bare(r)
    if r[0] != 0x01:
        return None
    if r[1:3] == b"\x02\x00":
        return r[3] | r[4] << 8
    return r[4] | r[5] << 8 if r[2:4] == b"\x02\x00" else None


def _corsair(r, d):
    value = _corsair_value(r)
    # 1、2 是充电状态的取值，不会是电量
    return (round(value / 10), "unknown") if value and 2 < value <= 1000 else None


def _corsair_asks(d):
    first, second = (0x08, 0x09) if d.pid in _CORSAIR_CABLE else (0x09, 0x08)
    if d.pid in (0x2B07, 0x1B7F, 0x1BDC):
        return [[first, 0x02, 0x0F], [0x02, first, 0x02, 0x0F]]
    routes = (first, second) if d.pid in (0x0A3E, 0x0A3D, 0x0A64, 0x0A62) else (first,)
    return [[0x02, route, 0x02, 0x0F] for route in routes]


_CORSAIR_WAKE = ([0x02, 0x08, 0x02, 0x13], [0x02, 0x08, 0x02, 0x12],
                 [0x02, 0x09, 0x02, 0x12])


def _razer_audio(command: int):
    def value(r):
        for at in (12, 11):
            if r[0] == 0x02 and r[at] == command and r[at + 1] == 0x01:
                return r[at + 3]
        return None

    def level(r, d):
        got = value(r)
        return (got, "discharging") if got is not None and got <= 100 else None

    def charge(r, d):
        got = value(r)
        return None if got is None else _plug(got)
    return charge if command == 0x2A else level


def _razer_ask(command: int) -> list:
    return [0x02, 0x80, 0x08, 0x00, 0x00, 0x50, 0x41, 0x08, 0x00, 0x03, command]


_RAZER_WAKE = ([0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01],)


# ===========================================================================
# 手柄
# ===========================================================================
_NIBBLE = (0, 4, 6, 9, 12, 14, 2, 10, 15, 7, 1, 13, 5, 11, 8, 3)


def _kp40a(r, d):
    """回复经过混淆：高 4 位查表，低 4 位翻转一位。"""
    if r[:2] != b"\x02\xad":
        return None
    level, charge = (_NIBBLE[b >> 4] << 4 | (b ^ 8) & 15 for b in (r[2], r[4]))
    return (level, _plug(charge)) if 1 <= level <= 100 and charge <= 1 else None


def _kp40d(r, d):
    if r[:2] != b"\x02\x15" or r[2] > 100 or r[4] not in (0x50, 0x51):
        return None
    return r[2], _plug(r[4] & 1)


def _gamesir(r, d):
    if len(r) < 37 or r[0] != 0x12 or not any(r[1:5]):
        return None
    if d.pid in (0x10C8, 0x6701):
        return (r[36], _state(r[35])) if r[36] <= 100 else None
    return min(r[36], 100), _state(r[35] if r[35] in (0, 2) else 1)


def _dualshock(r, d):
    """低 4 位是电量档（每档 10%），0x10 表示插着线。"""
    if len(r) != 64 or r[0] != 0x01:
        return None
    if d.pid == 0x0BA0 and r[31] & 0x04:
        return OFF          # 适配器在，手柄没连上
    level, cable = r[30] & 0x0F, r[30] & 0x10
    if level > (11 if cable else 10):
        return None
    if level == 11:
        return 100, "full"
    return min(level * 10 + 5, 100), _plug(cable)


# ===========================================================================
# 共用 ID 和整厂通配的型号
# ===========================================================================
def _full(level: int, charging) -> str:
    """插着电又到了 100%，就是充满了。"""
    return "full" if charging and level == 100 else _plug(charging)


def _mouse_info(r, d):
    r = r if r[0] == 0x13 else r[1:]
    if len(r) < 20 or r[0] != 0x13 or r[2] or r[17] > 100:
        return None
    if not r[17] and not r[19]:
        return OFF
    return r[17], "full" if r[18] == 1 else _plug(r[16] == 1)


def _holtek(d, prof, dev):
    """回复可能走输入报告，也可能要用 Feature 取。"""
    def parse(r, d):
        r = _bare(r)
        if r[0] != 0x82:
            return None
        if not r[9] and d.pid not in prof["cable"]:
            return OFF
        level = r[8] & 0x7F
        return (level, _plug(r[8] & 0x80)) if 1 <= level <= 100 else None

    req = [0, 0x82] if d.feature_len >= 9 else [0x82]
    got = None
    if d.input_len:
        dev.drain()
        got = _talk(d, dev, {"via": "feature"}, req, parse, 1.0)
    elif not dev.set_feature(_pad(req, d.feature_len)):
        return None
    if not got:
        rep = dev.get_feature_report(0, d.feature_len)
        level = _try(parse, rep, d) if rep else None
        got = level and (level, rep)
    return (*got[0], got[1]) if got and got[0] is not OFF else None


def _vaxee(r, d):
    return (r[5] * 5, "unknown") if r[:3] == b"\x0e\xa5\x0b" and 1 <= r[5] <= 20 else None


def _bloody(r, d):
    if r[:2] != b"\x06\x56":
        return None
    if r[2] == 0xFF:
        return OFF
    return (r[2], _plug(r[3] == 1)) if r[2] <= 100 else None


def _valkyrie(r, d):
    level = r[6] & 0x7F
    if r[0] != 0x03 or r[2] or r[4] != 0x02 or not 1 <= level <= 100:
        return None
    return level, _plug(r[6] & 0x80)


def _rongyuan(d, prof, dev):
    """荣源接收器的状态（F7）：键盘和鼠标的电量、在不在线都在里面。"""
    def parse(r):
        if len(r) >= 65 or r[0] == 0x03:
            r = r[1:]
        if d.pid == 0x504E:         # 键盘关机后仍留着旧电量，[3] 才是在不在线
            ok = (r[0] <= 1 and not r[2] and r[3] <= 1 and r[4] == 1 and r[5] <= 1
                  and r[6] == 1 and not any(r[7:9]) and r[9] == 1)
            return (r[1], "discharging") if ok and not r[3] and 1 <= r[1] <= 100 else None
        linked = r[0] <= 1 and r[5] == 1
        if r[4] == 1 and r[6] == 1 and not (d.pid == 0x4011 and linked):
            ok = r[1] <= 100 and r[3] <= 1 and (r[1] or r[3])
            return (r[1], _plug(r[3])) if ok else None
        if not linked or r[6] not in (1, 2, 3):
            return None
        mouse = r[6] == 2 or (r[6] == 3 and not r[4] and 1 <= r[2] <= 100)
        level, away = (r[2], r[4]) if mouse else (r[1], r[3])
        return (level, "discharging") if not away and 1 <= level <= 100 else None

    for rid in (0,) if d.pid == 0x504E else (0, 3):
        body = [0xF7] + ([] if d.pid == 0x504E else [0] * 6 + [0x08])
        found = []

        def ok(rep):
            got = _try(lambda r, d: parse(r), rep, d)
            found[:] = [got] if got else []
            return bool(got)

        if dev.set_feature(_pad([rid, *body] if d.feature_len >= 65 else body,
                                d.feature_len)):
            time.sleep(0.03)
            rep = _poll_feature(dev, rid, d.feature_len, 0.25, ok)
            if rep:
                return (*found[0], rep)
    return None


def _durgod(r, d):
    r = _bare(r)
    return (r[1], _state(r[2])) if r[0] == 0x82 and 1 <= r[1] <= 100 and r[2] <= 2 else None


def _hub(blocks, parse):
    """AA 10 读设备信息，长的要分几段要完，电量在第一段里。"""
    def reader(d, prof, dev):
        small = d.output_len <= 33
        first = None
        dev.drain()
        for size, offset, last in blocks[0] if small else blocks[1]:
            got = _talk(d, dev, {"shift": True}, [0xAA, 0x10, size, offset, 0, 0, last],
                        lambda r, d: _bare(r) if _bare(r)[:2] == b"\x55\x10" else None, 0.7)
            if not got:
                return None
            first = first or got[0]
        got = _try(parse, first, d)
        return (*got, first) if got else None
    return reader


def _hub_level(r, d):
    return (r[25], _plug(r[26])) if 1 <= r[25] <= 100 else None


def _smart875(r, d):
    if r[2] != 0x18 or any(r[3:6]) or r[6] > 1 or r[7] or r[24] > 2 or not 1 <= r[25] <= 100:
        return None
    return r[25], _full(r[25], r[26])


def _gs3075(r, d):
    if r[2] != 0x18 or not 1 <= r[25] <= 100:
        return None
    return r[25], {1: "full", 2: "charging"}.get(r[26], "discharging")


_INFO = _hub(([(0x18, 0, 1)], [(0x30, 0, 1)]), _hub_level)
_INFO_F87 = _hub(([(24, 0, 0), (24, 24, 0), (8, 48, 1)], [(0x30, 0, 1)]), _hub_level)
_INFO_T87 = _hub(([(24, 0, 0), (8, 24, 1)], [(0x38, 0, 1)]),
                 lambda r, d: (r[25], "unknown") if not any(r[3:5]) and 1 <= r[25] <= 100
                 else None)
_INFO_S875 = _hub(([(0x18, 0, 0)], [(0x18, 0, 0)]), _smart875)
_INFO_GS3075 = _hub(([(0x18, 0, 0)], [(0x18, 0, 0)]), _gs3075)


def _cmd20(clamp: bool):
    def parse(r, d):
        r = _bare(r)
        if r[:3] != b"\x20\x01\x00" or not r[3] or (r[3] > 100 and not clamp):
            return None
        return min(r[3], 100), "discharging"
    return parse


_ASK20 = [0x20, 0x01] + [0x00] * 29 + [0x21]
_OPEN20 = [0x02] + [0x00] * 30 + [0x02]


def _redsquare(r, d):
    ok = r[:3] == b"\x07\x05\xa1" and r[6] == 0x8B and 1 <= r[9] <= 100
    return (r[9], "discharging") if ok else None


def _neos75(r, d):
    if r[:4] != b"\x00\x51\x16\x00" or not 2 <= r[6] <= 24 or r[9] > 100 or r[10] > 2:
        return None
    return r[9], _full(r[9], r[10])


def _retro87(r, d):
    if r[:2] != b"\x02\x04":
        return None
    if r[2] == 0xC0:
        return OFF
    if r[2:4] != b"\x03\x0a" or r[10] > 100:
        return None
    return r[10], _full(r[10], d.pid == 0x2028)


def _retro87_link(r, d):
    if r[:3] == b"\x02\x04\xc0":
        return False
    return bool(r[10]) if r[:4] == b"\x02\x04\x03\x0b" else None


def _made90(r, d):
    ok = r[:7] == b"\x00\x08\x08\x13\x00\x01\x00" and r[9:11] == b"\x01\x0a"
    return (r[11], "unknown") if ok and r[11] <= 100 else None


def _sc900(r, d):
    level = r[1] & 0x7F
    if r[0] != 0x09 or r[2] >> 4 >= 6 or r[2] & 0x0F > 6 or not 1 <= level <= 100:
        return None
    return level, _plug(r[1] & 0x80)


def _incott(r, d):
    level = r[2] & 0x7F
    ok = r[:2] == b"\x09\x89" and r[8] == 0x5A and 1 <= level <= 100
    return (level, _plug(r[2] & 0x80)) if ok else None


# 第 1 字节是型号；不认识的型号电量格式不确定，不猜
_BEKEN = {0x55, 0x10, 0x85, 0x4D, 0x4E, 0xBE, 0x07, 0x41, 0x42, 0x71, 0x72, 0x73, 0x74,
          0x90, 0x92, 0x93, 0x95, 0x98, 0x99}


def _beken(r, d):
    if r[0] != 0x03 or r[2] not in (0x40, 0x41):
        return None
    model, state, value = r[1], r[3], r[4]
    if d.pid == 0x212C or (model == 0x0E and d.pid == 0xFA60):      # G3 Pro
        if model != 0x0E or state not in (1, 2, 3):
            return None
        if state == 2:
            return 100, "full"
        if state == 3 and d.pid == 0x212C:
            return None, "charging"         # 插线充电时电量不更新
        return (value, _plug(state == 3)) if 1 <= value <= 100 else None
    tens = model in (0x10, 0x85) or (d.pid == 0xFA60 and model <= 1 and re.search(
        r"^GM3324D Pro$" if model else r"^GM332(3D|4D Pro)$", d.product or "", re.I))
    if model not in _BEKEN and not tens:
        return None
    if state == 2 and model not in (0x10, 0x4E) and not (model == 0x85 and 1 <= value <= 10):
        return 100, "full"
    if not 1 <= value <= (10 if model == 0x10 else 100):
        return None
    charging = model != 0x10 and (
        state in (0x02, 0x03, 0x80) or (len(r) >= 8 and any(r[5:8])))
    return value * 10 if tens and value <= 10 else value, _plug(charging)


def _l7mix(r, d):
    cable = d.pid == 0xFF4E
    if r[:2] != b"\x51\x06" or r[4:8] != b"\x8a\x24\x4e\xff" or r[10] & 7 != (not cable):
        return None
    if not cable and not r[10] & 8:
        return OFF
    return (r[11], _plug(r[12])) if r[11] <= 100 and r[12] <= 1 else None


def _m6x_pro(r, d):
    if r[0] != 0x0C:
        return None
    if not r[21]:
        return OFF
    return (r[18], _state(r[19])) if r[18] <= 100 and r[19] <= 2 else None


def _hp_e1(r, d):
    ok = r[:4] == b"\xb5\x05\x20\x04" and r[4] <= 100 and r[6] <= 1
    return (r[4], _full(r[4], r[6])) if ok else None


def _rog_mouse(r, d):
    p = r if r[:2] == b"\x12\x07" else r[1:]
    if p[:2] == b"\xff\xaa":
        return OFF
    if p[:2] != b"\x12\x07" or p[4] > 100:
        return None
    level, charge = p[4], p[9]
    volts = [int.from_bytes(p[7:9], order) for order in ("little", "big")]
    if not level and not charge:
        return OFF
    if level <= 4 and not charge and not any(2500 <= v <= 5000 for v in volts):
        level *= 25             # 老型号只有 0–4 档
    return level, _plug(charge)


def _nova7(r, d):
    r = _bare(r)
    if r[0] != 0xB0:
        return None
    if r[1] != 0x03 or not r[3]:
        return OFF              # 耳机关了，留着的是旧电量
    return min(r[2] * 25 if r[2] <= 4 else r[2], 100), _plug(r[3] in (1, 2))


def _airoha(r, d):
    r = r if r[0] == 0x05 else r[1:]
    if r[0] != 0x05 or r[6] or r[8] > 100:
        return None
    kind = r[1], r[4], r[5]
    if kind == (0x5B, 0xCF, 0x30):
        return r[8], _plug(r[7])
    return (r[8], "discharging") if kind == (0x5D, 0xD6, 0x0C) else None


def _void_elite(r, d):
    r = _bare(r)
    if r[0] != 0x64 or r[3] != 0xB1:
        return None
    if not r[4]:
        return OFF
    level = r[2] & 0x7F
    return (level, _plug(r[4] in (4, 5))) if level <= 100 else None


def _inzone(r, d):
    """头戴式报 [状态, 电量]；真无线报左、右、充电盒三组，取两只里低的。"""
    if r[0] != 0x02 or r[2:4] != b"\x04\xff" or r[6:10] != b"\x96\xc3\x14\x04" or (
            r[10] not in (0x10, 0x20)) or r[4] < 11:
        return None
    end = 4 + r[4]
    if sum(r[5:end]) & 0xFF != r[end]:
        return None
    if r[4] - 9 < 6:
        return OFF if r[14] == 0xFF else (r[14], "discharging") if r[14] <= 100 else None
    levels = [v for v in (r[14], r[16]) if v <= 100]
    return (min(levels), "discharging") if levels else OFF


_IKF_ASK = [0x02, 0x55, 0x80, 0x00, 0x06, 0x00, 0xFF, 0x00, 0x02, 0xFA, 0x0C, 0xAA]


def _ikf(r, d):
    p = r if r[0] == 0x55 else r[1:]
    if p[0] != 0x55:
        return None
    size = p[3] | p[4] << 8
    m = re.search(rb"\xff.(.)(\xfa?\x0c.+)", p[5:5 + size], re.S)
    if not m or m[2][m[1][0]] != 0xAA:
        return None
    body = m[2][:m[1][0]].removeprefix(b"\xfa")
    if d.pid == 0x3419:
        return (body[1], "unknown") if 1 <= body[1] <= 100 else None
    levels = [v for v in body[1:3] if 1 <= v <= 100]
    if not levels:
        return None
    return min(levels), _plug(body[4] if len(body) > 4 else 0)


def _ikf_v11_2(d, prof, dev):
    """用输出报告问，回复在 3 号 Feature 里。"""
    if not send(dev, _pad(_IKF_ASK, d.output_len)):
        return None
    rep = _poll_feature(dev, 0x03, d.feature_len, 0.3, lambda r: bool(_try(_ikf, r, d)))
    return (*_ikf(rep, d), rep) if rep else None


def _pro_x2(r, d):
    if r[:9] != b"\x51\x0b\x00\x03\x10\x00\x06\x00\x04" or (
            r[9] not in (0, 1, 0x0B)) or r[10] > 100 or r[12] > 3:
        return None
    return r[10], {0: "discharging", 3: "full"}.get(r[12], "charging")


def _dareu_a3(r, d):
    if r[:4] != b"\x02\x12\x01\x00":
        return None
    if r[4] == 0xBC:
        return None, "charging"
    return (r[4], "discharging") if 1 <= r[4] <= 100 else None


def _zg4(r, d):
    if r[:8] != b"\xce\xea\x80\x00\x08\x00\xff\x01" or r[8:10] != b"\x04\x07" or (
            r[13] != 0xAA) or r[10] & 0x7F > 100:
        return None
    return r[10] & 0x7F, _plug(r[10] & 0x80)


def _rose(r, d):
    """DD 序号 + 若干“长度 类型 数据” + 校验和 + AA；类型 0C 是左、右、盒（头戴式用第三个）。"""
    if len(r) != 64 or r[0] != 0xDD:
        return None
    at, found = 2, None
    while at < 62 and r[at] >= 2 and at + 1 + r[at] <= 62:
        if r[at] == 4 and r[at + 1] == 0x0C:
            found = r[at + 2:at + 5]
        at += 1 + r[at]
        if r[at + 1] == 0xAA and r[at] in (sum(r[:at]) & 0xFF, sum(r[2:at]) & 0xFF):
            break
    else:
        return None
    if not found:
        return None
    ears = [v for v in found[:2] if 1 <= v & 0x7F <= 100]
    if ears:
        low = min(ears, key=lambda v: v & 0x7F)
        return low & 0x7F, "unknown" if low & 0x80 else "discharging"
    level = found[2] & 0x7F
    return (level, _plug(found[2] & 0x80)) if 1 <= level <= 100 else None


def _k03s(r, d):
    if r[:2] != b"\x55\x10":
        return None
    if r[2] == 0x09 and d.pid == 0xF016:
        level = r[4] & 0x7F
    elif r[2] == 0x01 and r[4] <= 2 and r[13] <= 1 and r[14] <= 0x10:
        if not r[4]:
            return OFF
        level = r[7] & 0x7F
    else:
        return None
    return (level, "unknown") if level <= 100 else None


def _k03s_71(r, d):
    if r[:2] != b"\x55\x65" or r[2] > 100:
        return None
    if r[3] == 0x02:
        return r[2], "discharging"
    return (None, "charging") if not r[3] and r[2] > 1 else None


def _a7pro(r, d):
    if r[:2] != b"\x55\x65" or r[2] > 100 or r[3] not in (0, 2):
        return None
    # 状态 0、电量 1 和自己发出的请求分不开
    return None if not r[3] and r[2] <= 1 else (r[2], _full(r[2], not r[3]))


def _flydigi_v1(r, d):
    if r[0] != 0x04 or r[1] == 0xFE or r[15] != 0xEC or not r[3]:
        return None
    raw = r[11]
    if r[3] == 0x19 and r[12] == 2 and not raw:
        return OFF              # 初代黑武士不报电量
    state, step = raw >> 4, raw & 0x0F
    if state <= 2 and step <= 5:
        if state == 1 and not step:
            return None, "charging"
        return 100 if state == 2 else step * 20, _state(state)
    return ((raw - 98) * 100 // 16, "discharging") if 98 <= raw <= 114 else None


def _flydigi_v2(r, d):
    p = r if r[0] == 0x5A else r[1:]
    if p[:3] != b"\x5a\xa5\x01":
        return None
    at = 4 if not p[5] and p[4] else 5
    model, state, step = p[at], p[at + 6] >> 4, p[at + 6] & 0x0F
    top = 10 if d.pid == 0x2502 or model in (149, 150, 152) else 5
    if not model or state > 2 or step > top:
        return None
    return 100 if state == 2 else step * 100 // top, _state(state)


# ===========================================================================
# 型号表
#
# 每行一个 VID，后面是“接收器 PID/有线 PID 型号”。只写“/PID”的是没有对应接收器的
# 有线型号；PID 前有“-”表示接收器已经在 vendors.py 里，这里只补有线那一头。
# ===========================================================================
def _table(kind: str, text: str, **spec) -> list[dict]:
    rows, cable = [], set()
    for line in text.strip().splitlines():
        vid, models = line.split(":", 1)
        for model in models.split(","):
            ids, name = model.split(maxsplit=1)
            known = ids.startswith("-")
            first, _, second = ids.lstrip("-").partition("/")
            wired = int(second, 16) if second else None
            pid = int(first, 16) if first else None
            row = {"name": name, "kind": kind, "vid": int(vid, 16),
                   "pids": tuple(p for p in (None if known else pid, wired) if p)}
            if wired:
                cable.add(wired)
                if pid:
                    row["wired"] = {wired: pid}
            rows.append(row)
    spec.setdefault("reader", _ask)
    return [{**row, **spec, "cable": cable, "source": "Octans"} for row in rows]


# Octans 查明没有可读电量、或者另有接口的 PID，不用通配协议去试
_NO_GUESS = {tuple(int(x, 16) for x in s.split(":")) for s in """
372E:10BB 38A6:2915 38A6:2F1A 38A6:28F9 36F9:F016 24AE:1914 24AE:1460 24AE:4660 24AE:14A7
24AE:46A7 0B05:1B84 0B05:1CAC 3837:6008 3837:60C4 3837:6003 391D:1A16 391D:1019 38B1:3419
03F0:0FCC 03F0:01CD 03F0:0AC1 37D7:6001 37D7:2503 37D7:2F05 37D7:1001 37D7:1002 37D7:1003
37D7:1004 37D7:1005 37D7:1101 37D7:1105
""".split()}


def _brand(kind: str | None, vids: str, name: str, **spec) -> list[dict]:
    """整厂通配。表里有这个 PID 的专用协议时不会用到（见 vendors.lookup）。"""
    spec.setdefault("reader", _ask)
    more = spec.get("when")
    spec["when"] = lambda d: (d.vid, d.pid) not in _NO_GUESS and (not more or more(d))
    return [{"name": name, **({"kind": kind} if kind else {}), "vid": int(vid, 16),
             "pids": (), **spec, "cable": set(), "guess": True, "source": "Octans"}
            for vid in vids.split()]


def _size(**least):
    """接口的报告长度至少要有多少。"""
    return lambda d: all(getattr(d, k + "_len") >= n for k, n in least.items())


_EV_LEVEL = [0x04, 0x20, 0x00, 0x1A, 0x06]
_EV64 = {"page": 0xFF1C, "usage": 0x0092, "frame": 64}
_VENDOR64 = {"min_page": 0xFF00, "frame": 64, "min_frame": True}
_KINGSTON = [0x06, 0, 0x02, 0, 0x9A, 0, 0, 0x68, 0x4A, 0x8E, 0x0A, 0, 0, 0, 0xBB]
_COMPX = [0x08, 0x04] + [0x00] * 14 + [0x49]

PROFILES = [
    # ---- 鼠标 ----
    *_table("mouse", """
24AE: 1410/4610 Rapoo VT0, 1420/4620 Rapoo VT0 MAX, 14A1/46A1 Rapoo VT0 Air MAX, 144A/464A Rapoo VT0 MAX Master
24AE: 1415/4615 Rapoo VT1, 1444/4644 Rapoo VT1 MAX, 146A/466A Rapoo VT1S V2, 1B0A/4B0A Rapoo VT1S MAX V2
24AE: 1422/4622 Rapoo VT2, 1468/4668 Rapoo VT2 V2, 1423/4623 Rapoo VT2 MAX, 1B09/4B09 Rapoo VT2 MAX V2, 1475/4675 Rapoo VT2 MAX Master V2
24AE: 1B20/4B20 Rapoo VT2 RT V2, 14A4/46A4 Rapoo VT2K MAX, 1B12/4B12 Rapoo VT2 Air MAX V2, 1B13/4B13 Rapoo VT2S Air MAX V2
24AE: 145D/465D Rapoo VT2S V2, 1B04/4B04 Rapoo VT2S MAX V2, 1476/4676 Rapoo VT2S MAX Master V2
24AE: 1412/4612 Rapoo VT3, 1462/4662 Rapoo VT3 V2, 14A5/46A5 Rapoo VT3 Pro V2, 1417/4617 Rapoo VT3 MAX, 1B06/4B06 Rapoo VT3 MAX V2
24AE: 146D/466D Rapoo VT3 MAX Master V2, 1B0C/4B0C Rapoo VT3 Air MAX V2, -1411/4611 Rapoo VT3S, -1464/4664 Rapoo VT3S V2
24AE: 14A6/46A6 Rapoo VT3S Pro V2, 1421/4621 Rapoo VT3S MAX, 1B07/4B07 Rapoo VT3S MAX V2, 144B/464B Rapoo VT3S MAX Master
24AE: 146E/466E Rapoo VT3S MAX Master V2, 14A2/46A2 Rapoo VT3S Air MAX, 1B0D/4B0D Rapoo VT3S Air MAX V2
24AE: 145B/465B Rapoo VT4 V2, 1B03/4B03 Rapoo VT4 MAX V2, 1477/4677 Rapoo VT4 MAX Master V2, 1B14/4B14 Rapoo VT4 Air MAX V2
24AE: 1451/4651 Rapoo VT6, 1452/4652 Rapoo VT6 MAX
24AE: 1413/4613 Rapoo VT7, 1460/4660 Rapoo VT7 V2, 14A7/46A7 Rapoo VT7 Pro V2, 1416/4616 Rapoo VT7 MAX, 1B05/4B05 Rapoo VT7 MAX V2
24AE: 1470/4670 Rapoo VT7 MAX Master V2, 1B0E/4B0E Rapoo VT7 Air MAX V2, 1459/4659 Rapoo VT7S V2, 14A8/46A8 Rapoo VT7S Pro V2
24AE: 1B02/4B02 Rapoo VT7S MAX V2, 1471/4671 Rapoo VT7S MAX Master V2, 1B0F/4B0F Rapoo VT7S Air MAX V2
24AE: 146C/466C Rapoo VT8 V2, 1B0B/4B0B Rapoo VT8 MAX V2, 1478/4678 Rapoo VT8 MAX Master V2, 1B15/4B15 Rapoo VT8 Air MAX V2
24AE: 1466/4666 Rapoo VT9 V2, 14A9/46A9 Rapoo VT9 Pro V2, 1418/4618 Rapoo VT9 MAX, 1B08/4B08 Rapoo VT9 MAX V2, 1473/4673 Rapoo VT9 MAX Master V2
24AE: 1B10/4B10 Rapoo VT9 Air MAX V2, 1453/4653 Rapoo VT9S V2, 14AA/46AA Rapoo VT9S Pro V2, 1B01/4B01 Rapoo VT9S MAX V2
24AE: 1474/4674 Rapoo VT9S MAX Master V2, 1B11/4B11 Rapoo VT9S Air MAX V2
""", page=0xFF00, listen=True, reader=_listen, rid=0x07, seconds=4.5, parse=_rapoo,
            frame=(19, 64), pushed=lambda pid: _rapoo_model(pid) in _RAPOO_PUSHED),

    *(p for page in (0xFF02, 0xFF04) for p in _table("mouse", """
3554: F5F4 Scyrox, F5F7 Scyrox, /F5F6 Scyrox, F512 Kysona Chimera V2, F527 Compx 8K
3554: F58A VXE R1, F58E VXE R1, F58D VXE R1 4K, FB12 VXE, /F58C VXE R1 Pro / Pro Max, /F58F VXE R1 / SE / SE+
3554: F503 ATK F1, F50B ATK F1, F505 ATK F1 4K, /F502 ATK F1 Pro, /F506 ATK F1 Pro Max / MOBA, /F50A ATK F1S
373B: 1085/1271 VXE R1, /1272 VXE R1 Pro, /1273 VXE R1 Pro Max
25A7: FA7C/FA7B Pulsar X2 / Xlite
3537: 2106 VXE R1
35BB: D3FB/D3FC HECATE G3M Pro, D019/D018 HECATE G3M Ultra, D013/D012 HECATE G5M Pro, D017/D016 HECATE G5M Ultra
35BB: D011/D010 HECATE G2M Pro, /D3FA HECATE, /D3FD HECATE
391D: 1A32/1038 VGN F1 V2 SE+
""", page=page, usage=0x0002, frame=17, asks=[_COMPX], parse=_compx,
        set_report=page == 0xFF02)),

    *_table("mouse", "373B: 1303 ATK 8K", page=0xFF02, usage=0x0002, mi=1, frame=17,
            link=([0x08, 0x03] + [0x00] * 14 + [0x4A], _compx_link),
            asks=[_COMPX], parse=_compx),
    *_table("mouse", "373B: /132A ATK F1 V3", page=0xFF02, usage=0x0002, mi=1, frame=17,
            product=r"PIKACHU", asks=[_COMPX], parse=_compx),
    *_table("mouse", """
395A: 0004/0003 Scyrox V12L, 0006/0005 Scyrox V12M, 0008/0007 Scyrox V12L Ultra, 000A/0009 Scyrox V12M Ultra
395A: 000C/000B Scyrox V6S, 000E/000D Scyrox V8s, 0010/000F Scyrox V10, 0012/0011 Scyrox LX08
""", page=0xFF00, usage=0x0002, mi=2, frame=64,
            asks=[[0x08, 0x2E] + [0x00] * 61 + [0x36]], parse=_scyrox),
    *_table("mouse", "373B: 124F ATK Phantom, 12F5 ATK Phantom", page=0xFF05,
            usage=0x0001, frame=64, asks=[_phantom_ask(0x07)], parse=_phantom_level,
            charge=(_phantom_ask(0x0F), _phantom_charge)),
    *_table("mouse", "373B: 1155 ATK 8K L1", page=0xFF05, usage=0x0001, mi=3, frame=64,
            asks=[_phantom_ask(0x07)], parse=_phantom_level),
    *_table("mouse", "373B: /1154 ATK Zero", page=0xFF05, usage=0x0001, mi=3, frame=64,
            asks=[_phantom_ask(0x07, True)], parse=_phantom_level,
            charge=(_phantom_ask(0x0F, True), _phantom_charge)),
    *(p for page in (0xFF0A, 0xFF00) for p in _table("mouse", """
1915: 520C/521C CHAOS M1, 520B CHAOS M1, 530C/531C CHAOS M1 Pro, 530B CHAOS M1 Pro
1915: 540C/541C CHAOS M2 Pro, 540B CHAOS M2 Pro, 550C/551C CHAOS M3 Pro, 550B CHAOS M3 Pro
""", page=page, usage=0x0001, frame=33, min_frame=True, parse=_chaos,
        asks=lambda d: [[0x02, 0x11, 0x01 if d.pid & 0xFF == 0x1C else 0x02]])),
    *_table("mouse", """
1915: 232A/232C RAWM SA-MH01, 232B RAWM, 2328 RAWM, 2335 RAWM, 2336 RAWM, 233B RAWM, 233C RAWM
1915: 2346 RAWM, 2347 RAWM, 234B RAWM, /2348 RAWM, /2349 RAWM, /2352 RAWM
""", page=0xFF00, usage=0x0001, frame=64, min_frame=True, reader=_rawm),
    *_table("mouse", """
320F: 221D Delux M618XSD, 2260/226D Delux M900 Pro+, 225B/225A Delux M800 / M600 Ultra, /2271 Delux M700 Pro+
320F: /2289 Delux M800 Ultra, 226F Redragon M999, 22A0 AULA X9 Ultra
""", **_EV64, asks=[_EV_LEVEL], parse=_delux),
    *_table("mouse", "248A: 5B50 Delux M618XSD\n0C45: 1007 Delux M618XSD", **_VENDOR64,
            asks=[_EV_LEVEL], parse=_delux),
    *_table("mouse", """
320F: 7062 HECATE G3M Pro, 7063 HECATE G3M Pro, 706A HECATE G3M Pro, 706F HECATE G3M Pro
320F: 7064 HECATE G4M Pro, 7065 HECATE G4M Pro, 706B HECATE G4M Pro, 706E HECATE G4M Pro
""", **_VENDOR64, asks=[_EV_LEVEL], parse=_hecate_mouse),
    *_table("mouse", "35BB: D00B HECATE G5M Pro\n38EE: 000F Akko 8K, 000C Akko V9 Dash Pro",
            **_EV64, asks=[_EV_LEVEL], parse=_hecate_mouse),
    *_table("mouse", """
3837: 4042 VGN Dragonfly 3 SE
A8A4: /2255 EWEADN X23 Pro
391D: 1A14/1017 VGN F1 V2 Pro, 1A09/100A VGN Y2 V2 Pro, 1A0A/100B VGN Y2 V2 Plus
""", page=0xFF01, usage=0x0010, frame=64, min_frame=True, asks=_freq_asks, parse=_freq),
    *_table("mouse", """
258A: 2022 Glorious Model O
3973: 0210 ThundeRobot X7s Pro, 0211 ThundeRobot X7s Pro, 0214 ThundeRobot X7s Ultra, 0215 ThundeRobot X7s Ultra
""", page=0xFFA0, feature=65, reader=_feature, parse=_sino,
            request=lambda d: [0, 0, 0, 0x02, 0x02, 0, 0x83]),
    *_table("mouse", "373E: 0084/0054 LUNA33 EVO, 0033/0032 LUNA33, 0086/0085 Oyrein PONG ZERO",
            page=0xFFFF, mi=2, feature=65, reader=_feature, parse=_oyrein,
            request=lambda d: [0, 0, 0, 0 if d.pid in (0x0085, 0x0054, 0x0032) else 2,
                               0x02, 0, 0x83]),
    *_table("mouse", """
391D: 1A29/1037 VGN Falcon 3 Extreme+, 1A2A/102E VGN Falcon 3 Extreme, 1A18/101B VGN F1 V2 Extreme
""", page=0xFFA0, usage=0x0002, frame=33, min_frame=True,
            asks=[[0xA0, 0x02, 0x25]], parse=_ldms,
            charge=([0xA0, 0x02, 0xB4], _ldms_charge)),
    *_table("mouse", """
369B: 0123 Machenike L8 MAX, 0044/0043 Machenike L8 MAX, 00F3 ThundeRobot ML9 mini, 0114 ThundeRobot ML9 mini
369B: 0024/0023 ThundeRobot ML903
3973: 0212 ThundeRobot X7s Pro Max, 0213 ThundeRobot X7s Pro Max
""", page=0xFFA0, usage=0x0002, min_out=3, parse=_iton,
            asks=lambda d: [[0xA0, 0x50], [0xA0, 0x02]] if d.pid in (0x23, 0x24, 0x43, 0x44)
            else [[0xA0, 0x02], [0xA0, 0x50]]),
    *_table("mouse", """
36F9: -AA20/AA10 CROCIRIS X7, AA22/AA21 CROCIRIS X7S, /AA23 CROCIRIS X7 Pro Max, /AA25 CROCIRIS X7 Ultra Max
""", page=0xFF0A, usage=0x0001, frame=64, min_frame=True, shift=True,
            asks=[[0xAA, 0x12]], parse=_crociris),
    *_table("mouse", "372E: 1026 EWEADN S9", page=0xFF00, usage=0x0001, mi=2, feature=64,
            product=r"EWEADN S9", reader=_s9),
    *_table("mouse", """
372E: 1033 EWEADN S9, 1055 EWEADN S9, /1029 EWEADN S9 Pro, /1027 EWEADN S9 Ultra, /105E EWEADN S9 Max, /108D EWEADN S9 Ultra+
""", page=0xFF00, usage=0x0001, feature=64, reader=_s9),
    *_table("mouse", "1038: 1830 SteelSeries Rival 3 Wireless, 1872 SteelSeries Rival 3 Gen 2",
            page=0xFFC0, min_out=64, set_report=True, asks=[[0x00, 0xAA, 0x01]],
            parse=_rival),
    *_table("mouse", "03F0: 0D97 HyperX Haste 2, 0F98 HyperX Haste 2", page=0xFF00, mi=2,
            min_out=52, set_report=True, asks=[[0x50, 0x02]], parse=_hyperx_51),
    *_table("mouse", "1B1C: 1B7F Corsair Dark Core Pro SE, 1BDC Corsair M75 Wireless",
            page=0xFF42, usage=0x0001, frame=64, min_frame=True, shift=True,
            asks=_corsair_asks, parse=_corsair),

    # ---- 键盘 ----
    *_table("keyboard", "320F: 50C3 AJAZZ AK992", **_EV64, asks=[_EV_LEVEL], parse=_delux),
    *_table("keyboard", "A8A4: /2355 VGN N87", page=0xFF01, usage=0x0010, frame=64,
            min_frame=True, asks=_freq_asks, parse=_freq),
    *_table("keyboard", """
3837: 201B MCHOSE G87 V2
258A: 0150 RK / KZZI, 0233 KZZI K75 V2, 024F VGN V98 Pro V3, 027F VGN V98 Pro V3, 027B VGN V87 V2
379A: A002 Bytech, A006 Bytech, A009 Bytech
391D: 2A01 VGN N75 V2, 2A02 VGN V108
""", page=0xFF02, frame=20, asks=[[0x13, 0x4A, 0x01] + [0x00] * 16 + [0x5E]],
            parse=_bytech),
    *_table("keyboard", "3837: -1015/2029 MCHOSE G87 V3, -1015/2023 MCHOSE K87 V3, "
            "-1015/2025 MCHOSE G98 V3", page=0xFF80, usage=0x0001, frame=32, min_frame=True,
            asks=[_qhw_ask(0x0904, 1), _qhw_ask(0x0900, 2)], parse=_qhw),
    *(p for page, usage in ((0xFF31, 0x0074), (0x0001, 0x0000)) for p in _table(
        "keyboard", """
19F5: 8F0B RK R87 Pro V2
3837: 3033 MCHOSE GLW, /200E MCHOSE K87S, /2020 MCHOSE K99 V3, /2021 MCHOSE G75 / G87 V2
""", page=page, usage=usage, frame=64, min_frame=True, reader=_glw)),
    *_table("keyboard", "046A: 00EA/00E3 Cherry MX 3.0S, 01DB Cherry MX 8.3 TKL, "
            "01DA Cherry MX 8.3 TKL", page=0xFF1C, usage=0x0092, min_out=8,
            asks=[[0x04, 0x72, 0x00, 0x1A, 0x03, 0x00, 0x00, 0x55]], parse=_cherry),
    *_table("keyboard", "320F: 22FB KZZI, 22FC KZZI, 22FD KZZI, 22FE KZZI", page=0xFF1C,
            usage=0x0092, min_out=32, parse=_evision,
            asks=[[0x04, 0x00, 0x00, 0x1A, 0x06], [0x04, 0x01, 0x00, 0x1A, 0x06]]),
    *(p for page in (0xFF60, 0xFF00) for p in _table(
        "keyboard", "373B: 1242/1241 ATK A87 Ultra, 1244/1243 ATK A98 Ultra, "
        "124B/1247 ATK V75X Ultra", page=page, frame=33, shift=True,
        asks=[[0x02, 0x96, 0x24]], parse=_hfd)),
    *_table("keyboard", """
0B05: 1A07 ROG Strix Scope RX TKL, 196B ROG Claymore II, 1AAE ROG Strix Scope II 96, 1B78 ROG Strix Scope II 96 RX
0B05: 1A85/1A83 ROG Azoth, 1B3F ROG Azoth Extreme, 1CEF ROG Azoth Extreme SE, 1C25/1C24 ROG Azoth X
0B05: 193E/193C ROG Falchion, 1B04 ROG Falchion RX
""", page=0xFF00, frame=64, min_frame=True, asks=[[0x00, 0x12, 0x01]],
            parse=_rog_keyboard),
    *_table("keyboard", "1038: 1644 SteelSeries Apex Pro TKL, 1624 SteelSeries Apex Pro Mini",
            page=0xFFC0, usage=0x0001, mi=3, min_out=64, set_report=True,
            link=([0x00, 0xBC], lambda r, d: (
                _bare(r)[1] == 1 if _bare(r)[0] == 0xBC else None)),
            asks=[[0x00, 0xD2]], parse=_apex),
    *_table("keyboard", "1B1C: 2B07 Corsair K65 Plus Wireless", page=0xFF42, usage=0x0001,
            frame=64, min_frame=True, shift=True, asks=_corsair_asks, parse=_corsair),

    # ---- 耳机 ----
    *_table("headset", """
3837: 6045 MCHOSE X9
38B1: 3412 iKF V11 Pro
20F8: A962 iKF V11 Pro, A963 iKF V11 Pro, A964 iKF V11 Pro
046A: 01ED iKF V11 Pro
3142: 00C3 FIFINE HT6
""", **_VENDOR64, seconds=0.9, parse=_ch5565, asks=lambda d: (
        [[0x55, 0x65, 0x01]] + ([[0x00, 0x55, 0x65, 0x01]] if d.output_len == 65 else []))),
    *_table("headset", "3837: 6013 MCHOSE R9, 6011 MCHOSE V9 Pro 2", **_VENDOR64,
            seconds=0.9, parse=_mc_audio,
            asks=[[0x55, 0xAA, 0x01, 0x00, 0x01, 0x00, 0x01, 0x0B, 0x00]]),
    *_table("headset", """
1038: 2232 SteelSeries Arctis Nova 5, 2253 SteelSeries Arctis Nova 5X, 2269 SteelSeries Arctis Nova 3P, 226D SteelSeries Arctis Nova 3X
""", page=0xFFC0, usage=0x0001, mi=3, min_out=64, set_report=True, asks=[[0x00, 0xB0]],
            parse=_nova5),
    *_table("headset", """
1038: 220E SteelSeries Arctis 7+, 2212 SteelSeries Arctis 7+, 2216 SteelSeries Arctis 7+, 2236 SteelSeries Arctis 7+
""", page=0xFFC0, usage=0x0001, mi=3, min_out=64, set_report=True, asks=[[0x00, 0xB0]],
            parse=_arctis7_plus),
    *_table("headset", """
1038: 12B3 SteelSeries Arctis 1, 12B6 SteelSeries Arctis 1, 12D7 SteelSeries Arctis 7X, 12D5 SteelSeries Arctis 7P
""", page=0xFF43, usage=0x0202, mi=3, min_out=8, set_report=True, asks=[[0x06, 0x12]],
            parse=_arctis1),
    *_table("headset", "1038: 12AD SteelSeries Arctis 7", min_page=0xFF00, mi=5, min_out=8,
            set_report=True, link=([0x06, 0x14], lambda r, d: (
                r[2] == 3 if r[:2] == b"\x06\x14" else None)),
            asks=[[0x06, 0x18]], parse=_arctis7),
    *_table("headset", "1038: 1260 SteelSeries Arctis 7, 1252 SteelSeries Arctis Pro",
            min_page=0xFF00, mi=5, min_out=8, set_report=True, asks=[[0x06, 0x18]],
            parse=_arctis7),
    *_table("headset", "1038: 12C2 SteelSeries Arctis 9", min_page=0xFF00, mi=0, min_out=8,
            set_report=True, asks=[[0x00, 0x20]], parse=_arctis9),
    *_table("headset", "1038: 1290 SteelSeries Arctis Pro Wireless", min_page=0xFF00, mi=0,
            min_out=31, set_report=True, link=([0x41, 0xAA], lambda r, d: (
                r[0] == 4 if r[0] in (2, 4) else None)),
            asks=[[0x40, 0xAA]], parse=_pro_wireless),
    *_table("headset", "1038: 230A SteelSeries GameBuds, 2317 SteelSeries GameBuds",
            page=0xFFC0, usage=0x0001, mi=3, min_out=64, set_report=True,
            asks=[[0x00, 0xB0]], parse=_gamebuds),
    *_table("headset", "1038: 2244 SteelSeries Arctis Nova Elite", page=0xFFC0, mi=3,
            min_out=64, set_report=True, asks=[[0x01, 0xB0]], parse=_nova_elite),
    *_table("headset", "03F0: 0696 HyperX Cloud II, 018B HyperX Cloud II", page=0xFF90,
            usage=0x0303, min_out=52, set_report=True, asks=[[0x06, 0xFF, 0xBB, 0x02]],
            parse=_hyperx(b"\x06\xff\xbb\x02", 7),
            charge=([0x06, 0xFF, 0xBB, 0x03], _hyperx_charge(b"\x06\xff\xbb\x03", 4))),
    *_table("headset", """
03F0: 05B7 HyperX Cloud III, 0C9D HyperX Cloud III, 0995 HyperX Cloud II Core, 0795 HyperX Cloud II Core
""", page=0xFF13, usage=0x0001, min_out=52, asks=[[0x66, 0x89]],
            parse=_hyperx(b"\x66\x89", 4, alive=(2, 3))),
    *_table("headset", "03F0: 0FCC HyperX Cloud III", page=0xFF13, usage=0x0001, mi=3,
            frame=62, asks=[[0x66, 0x89]], parse=_hyperx(b"\x66\x89", 4, alive=(2, 3)),
            charge=([0x66, 0x8A], _hyperx_charge(b"\x66\x8a", 2))),
    *_table("headset", "03F0: 02CC HyperX Cloud III S, 06BE HyperX Cloud III S",
            min_page=0xFF00, min_out=64, set_report=True, parse=_cloud3s,
            asks=[[0x0C, 0x02, 0x03, 0x01, 0x00, 0x06]],
            charge=([0x0C, 0x02, 0x03, 0x01, 0x00, 0x48], lambda r, d: (
                _plug(r[6]) if r[0] == 0x0C and r[5] == 0x48 else None))),
    *_table("headset", "03F0: 0AC1 HyperX Cloud Flight 2", page=0xFF90, usage=0xFF00, mi=3,
            frame=64, asks=[[0x50, 0x02]], parse=_hyperx_51),
    *_table("headset", "03F0: 08BE HyperX Cloud Alpha 2", page=0xFF13, usage=0xFF00,
            min_out=52, asks=[[0x50, 0x02]], parse=_hyperx_51),
    *_table("headset", "03F0: 098D HyperX Cloud Alpha Wireless", page=0xFF43, usage=0x0202,
            mi=3, min_out=31, set_report=True, asks=[[0x21, 0xBB, 0x0B]],
            parse=_hyperx(b"\x21\xbb\x0b", 3),
            charge=([0x21, 0xBB, 0x0C], _hyperx_charge(b"\x21\xbb\x0c", 3))),
    *_table("headset", "0951: 1718 HyperX Cloud II Wireless", page=0xFF13, usage=0x0001,
            min_out=62, asks=[_KINGSTON + [0x02]], parse=_kingston(0x02),
            charge=(_KINGSTON + [0x03], _kingston(0x03))),
    *_table("headset", "0951: 16C4 HyperX Cloud Flight, 1723 HyperX Cloud Flight",
            min_page=0xFF00, min_out=20, seconds=1.4, asks=[[0x21, 0xFF, 0x05]],
            parse=_cloud_flight),
    *_table("headset", "1B1C: 2A08 Corsair Void v2, 2A02 Corsair Virtuoso Max, 0A97 Corsair HS80 Max",
            min_page=0xFF00, mi=4, frame=64, min_frame=True, shift=True,
            wake=dict.fromkeys((0x2A08, 0x2A02, 0x0A97), _CORSAIR_WAKE),
            asks=_corsair_asks, parse=_corsair),
    *_table("headset", "1B1C: /0A69 Corsair HS80", page=0xFF42, mi=3, frame=64,
            min_frame=True, shift=True, asks=_corsair_asks, parse=_corsair),
    *(p for route, text in (
        (0x09, "1B1C: 0A40 Corsair Virtuoso SE, 0A3E Corsair Virtuoso SE, 0A64 Corsair Virtuoso XT"),
        (0x08, "1B1C: /0A3D Corsair Virtuoso SE, -0A64/0A62 Corsair Virtuoso XT"))
      for p in _table("headset", text, page=0xFF42, usage=0x0001, frame=64, min_frame=True,
                      shift=True, wake={0x0A40: _CORSAIR_WAKE}, asks=_corsair_asks,
                      parse=_corsair, charge=([0x02, route, 0x02, 0x10], lambda r, d: (
                          {1: "charging", 2: "discharging"}.get(_corsair_value(r)))))),
    *(p for page, text in (
        (0xFF00, "1532: 0556 Razer BlackShark V2 Pro, 053A Razer Barracuda Pro, "
                 "0536 Razer Barracuda X, 0583 Razer BlackShark"),
        (0xFF14, "1532: 057A Razer BlackShark V3"))
      for p in _table("headset", text, page=page, frame=64, set_report=True,
                      wake=dict.fromkeys((0x0556, 0x053A, 0x0536, 0x0583, 0x057A), _RAZER_WAKE),
                      asks=[_razer_ask(0x21)], parse=_razer_audio(0x21),
                      charge=(_razer_ask(0x2A), _razer_audio(0x2A)))),

    # ---- 手柄 ----
    *_table("gamepad", """
20BC: 5127 Beitong KP40A, 5146/5145 Beitong KP40, 5155/5154 Beitong KP40, 515E/515D Beitong KP40, 516A/5169 Beitong KP40
""", page=0x00FF, usage=0x0003, frame=64, asks=[[0x02, 0xAD] + [0x08] * 62], parse=_kp40a),
    *_table("gamepad", """
20BC: 515C/515B Beitong KP40D, 5164/5163 Beitong KP40D, 5166/5165 Beitong KP40D
""", page=0x00FF, usage=0x0003, frame=64, asks=[[0x02, 0x15]], parse=_kp40d),
    *_table("gamepad", """
3537: 100B/1053 GameSir Cyclone 2, 102A/101D GameSir Cyclone 2, 10C8 GameSir G7 Pro 8K, 6701 GameSir G7 Pro
""", page=0xFFF0, min_out=3, seconds=0.8, asks=[[0x0F, 0xF2]], parse=_gamesir),
    *_table("gamepad", "054C: 0BA0 DualShock 4, /05C4 DualShock 4, /09CC DualShock 4",
            page=0x0001, usage=0x0005, frame=64, listen=True, reader=_listen, seconds=1.0,
            parse=_dualshock),
]


# 漫步者 HECATE 耳机：几个集合长得一样，靠接口号和集合号区分（接收器, 有线）
_HECATE = {}
for _line in """
G5 MAX:A00B 3 3:A211 3 2
G5 MAX V2:A23F 4 3:A23E 3 2
G5 MAX Dock:A228 4 3:A229 3 2
G4 MAX Dock:A22D 3 2:A22C 3 2
G3 MAX:A226 3 3:A225 3 2
G3 MAX Dock:A22B 3 3:A22A 3 2
G3:A220 3 3:A21F 3 2
G2 MAX:A239 3 2:A238 3 3
G2 MAX Standard:A24A 3 2:A249 3 3
V5 MAX Dock:A233 4 3:A232 3 2
V3 MAX Dock:A235 3 3:A234 3 2
AIR3:A213 3 3
""".strip().splitlines():
    _model, *_sides = _line.split(":")
    _ids = [int(s.split()[0], 16) for s in _sides]
    for _pid, _side in zip(_ids, _sides):
        _mi, _col = map(int, _side.split()[1:])
        _HECATE[_pid] = (_mi, _col, _pid != _ids[0])
        PROFILES.append({
            "name": f"HECATE {_model}", "kind": "headset", "vid": 0x35BB, "pids": (_pid,),
            "page": 0xFF02, "usage": 0x0002, "mi": _mi, "col": _col, "frame": 64,
            "min_frame": True, "asks": _hecate_asks, "parse": _hecate, "reader": _ask,
            "source": "Octans",
            **({"wired": {_pid: _ids[0]}} if _pid != _ids[0] else {})})


# ===========================================================================
# 几家共用 VID:PID 的型号：产品名要对得上
# ===========================================================================
_KEY33 = {"min_page": 0xFF00, "min_out": 33, "shift": True, "asks": [_ASK20]}
_WAKE20 = {"wake": {0x024F: (_OPEN20,)}}
_AA = {"min_page": 0xFF00, "min_out": 32}
_SC900 = {"page": 0xFF05, "frame": 33, "listen": True, "reader": _listen, "seconds": 4.5,
          "parse": _sc900}
_INCOTT = {"reader": _feature, "rid": 0x09, "parse": _incott, "when": _size(feature=9),
           "request": lambda d: [0x09, 0x89]}
_BEKEN_PUSH = {"page": 0x000A, "usage": 0, "listen": True, "reader": _listen,
               "seconds": 4.5, "parse": _beken}
_BLK = {"page": 0xFF90, "usage": 0x0001, "frame": 64, "asks": [[0x55, 0x65, 0x01]]}

PROFILES += [
    # ---- 键盘 ----
    *_table("keyboard", "0C45: FEFE AULA F87 Pro V2", **_AA, usage=0x0061, mi=3, frame=33,
            product=r"AULA F87ProV2D", reader=_INFO_F87),
    *_table("keyboard", "0C45: FEFE AULA", **_AA, reader=_INFO,
            product=r"^(?!.*(F87ProV2D|GS3075T|SMART ?875|Langtu|LT\d|F88|VK))"
                    r".*(AULA|F87|F108|NOVA|F75|MINI6|8K Wireless)",
            when=lambda d: d.usage_page in (0xFF60, 0xFF67, 0xFF68, 0xFF80)),
    *_table("keyboard", "0C45: FEFE GANSS GS3075T", **_AA, page=0xFF60, usage=0x0061,
            product=r"GS3075T", reader=_INFO_GS3075),
    *_table("keyboard", "0C45: FEFE EWEADN Smart875", **_AA, page=0xFF60, usage=0x0061,
            product=r"SMART ?875", reader=_INFO_S875),
    *_table("keyboard", "0C45: /8006 EWEADN Smart875", min_out=64, page=0xFF68, usage=0x0061,
            product=r"SMART ?875", reader=_INFO_S875),
    *(p for page, ids, name, more in (
        (0xFF60, "FEFE LANGTU T87", r"Langtu T87", {"frame": (32, 33)}),
        (0xFF80, "FEFC LANGTU T87 Ultra", r"T87Ultra", {"frame": (32, 33, 64, 65)}),
        (0xFF68, "/8006 LANGTU T87", r"Langtu T87", {"frame": (64, 65)}),
        (0xFF60, "/8006 LANGTU T87", r"Langtu T87", {"frame": (64, 65)}),
        (0xFF68, "/80A1 LANGTU T87 Ultra", r"T87Ultra", {"frame": (64, 65)}),
        (0xFF60, "/80A1 LANGTU T87 Ultra", r"T87Ultra", {"frame": (64, 65)}))
      for p in _table("keyboard", "0C45: " + ids, page=page, product=name, reader=_INFO_T87,
                      **more)),
    *_table("keyboard", "0C45: FEF9 AULA F75 Master", **_AA, usage=0x0061, frame=(33, 65),
            product=r"^F75 Master Dongle$", reader=_INFO),
    *_table("keyboard", "0C45: FEF9 WEIKAV NUT75", **_AA, page=0xFF60, usage=0x0061,
            product=r"NUT75", reader=_INFO),
    *_table("keyboard", "0C45: FEF9 1STPLAYER NEO108 V2", page=0xFF60, usage=0x0061,
            frame=65, product=r"2\.4G Wireless Receiver", reader=_INFO),
    *_table("keyboard", "0C45: /8006 LANGTU LT95 V2", **_AA, product=r"LT95",
            when=lambda d: d.usage_page != 0xFF00 or d.output_len >= 64, reader=_INFO),
    *_table("keyboard", "05AC: 024F LANGTU T88", **_KEY33, **_WAKE20, mi=3, frame=33,
            product=r"^T88-2\.4G$", parse=_cmd20(False)),
    *_table("keyboard", "05AC: 024F LANGTU LT95 / LT75\n0C45: FEFE LANGTU F88", **_KEY33,
            mi=3, product=r"LT95|LT75|F88|LANGTU(?! T87)", parse=_cmd20(False)),
    *_table("keyboard", "05AC: /024F LANGTU LT75\n0C45: /8009 LANGTU LT95 / LT75 Pro, "
            "/8006 LANGTU F88", **_KEY33, mi=2, product=r"LT95|LT75|F88|LANGTU(?! T87)",
            parse=_cmd20(False)),
    *_table("keyboard", "05AC: 024F GANSS GS3104T Pro", **_KEY33, mi=3, product=r"3104",
            parse=_cmd20(False)),
    *_table("keyboard", "05AC: /024F GANSS GS3104T Pro", **_KEY33, mi=0, product=r"3104",
            parse=_cmd20(False)),
    *_table("keyboard", "05AC: 024F GANSS GS3108T Pro", **_KEY33, mi=3, frame=33, page=0xFF60,
            product=r"^GS3108T-PRO 2\.4G$", parse=_cmd20(False)),
    *_table("keyboard", "05AC: 024F GANSS XS75T / XS98T", **_KEY33, **_WAKE20, mi=3, frame=33,
            product=r"XS75T|XS98T", parse=_cmd20(True)),
    *_table("keyboard", "05AC: 024F AULA F98 Pro V3", **_KEY33, mi=3, product=r"F98",
            parse=_cmd20(False)),
    *_table("keyboard", "0C45: /800A AULA F98 Pro V3", **_KEY33, mi=0, product=r"F98",
            parse=_cmd20(False)),
    *_table("keyboard", "05AC: 024F VALKYRIE VK75 / VK99", **_KEY33, **_WAKE20, mi=3,
            page=0xFF60, frame=33, product=r"^VK( 75|99Pro) Wireless Receiver$",
            parse=_cmd20(True)),
    *_table("keyboard", "05AC: 024F VALKYRIE", **_KEY33, mi=3, parse=_cmd20(True),
            product=r"^(?!VK( 75|99Pro) Wireless Receiver$).*(Valkyrie|VK)"),
    *_table("keyboard", "0C45: FEFE VALKYRIE VK75", **_KEY33, mi=3, product=r"Valkyrie|VK",
            parse=_cmd20(True)),
    *_table("keyboard", "05AC: /024F VALKYRIE VK75 / VK99", **_KEY33, mi=2,
            product=r"Valkyrie|VK", parse=_cmd20(True)),
    *_table("keyboard", "342D: E411 Red Square Alumix TKL", page=0xFF60, usage=0x0061,
            min_out=32, product=r"RSQ", parse=_redsquare,
            asks=[[0x07, 0x05, 0x01, 0x01, 0x0A, 0x07, 0x8B]]),
    *_table("keyboard", "6D66: 8572 AULA Neos75\n1EA7: /4884 AULA Neos75", page=0xFF60,
            usage=0x0061, frame=33, product=r"^AULA-Neos75( dongle)?$", parse=_neos75,
            asks=[[0x00, 0x51, 0x16, 0x00, 0x00, 0x00, 0x00, 0xB5, 0x38]]),
    *_table("keyboard", "2DC8: 202E 8BitDo Retro 87", page=0xFFA0, usage=0x0001, frame=64,
            min_frame=True, product=r"^8BitDo Retro 87 (Adapter|Keyboard) X$",
            link=([0x81, 0x04, 0x0B], _retro87_link), asks=[[0x81, 0x04, 0x0A]],
            parse=_retro87),
    *_table("keyboard", "2DC8: /2028 8BitDo Retro 87", page=0xFFA0, usage=0x0001, frame=64,
            min_frame=True, product=r"^8BitDo Retro 87 (Adapter|Keyboard) X$",
            asks=[[0x81, 0x04, 0x0A]], parse=_retro87),
    *_table("keyboard", "3854: 0303 MelGeek MADE90", page=0xFF60, usage=0x0061, mi=2,
            frame=65, maker=r"^MelGeek$", product=r"^MADE90 PW-2\.4G$", listen=True,
            reader=_listen, seconds=4.5, parse=_made90),

    # ---- 鼠标 ----
    *_table("mouse", "093A: 522C AULA SC900 Pro", **_SC900, usage=0x0001, mi=3,
            product=r"^SC900 ?PRO$"),
    *_table("mouse", "093A: 522C INCOTT, /622C INCOTT", **_SC900, usage=0x0001,
            product=r"^(?!.*G24).*INCOTT"),
    *(p for page in (0xFF05, 0xFF00) for p in _table(
        "mouse", "093A: 522C INCOTT G24, /622C INCOTT G24", page=page,
        product=r"INCOTT.*G24|G24.*INCOTT", **_INCOTT)),
    *(p for usage in (0x0001, 0x0004) for p in (
        *_table("mouse", "093A: 522C Lingbao M9, /622C Lingbao M9", **_SC900, usage=usage,
                product=r"LINGBAO"),
        *_table("mouse", "379A: 0CF0/0CEF Lingbao M9\n248A: 5B4A/5B49 Lingbao M9", **_SC900,
                usage=usage))),
    *_table("mouse", "1D57: /212C Attack Shark G3 Pro", **_BEKEN_PUSH, mi=2, frame=5,
            product=r"^G3PRO Mouse$"),
    *_table("mouse", "1D57: FA65 Inphic", **_BEKEN_PUSH),
    *_table("mouse", """
1D57: FA60 Attack Shark, FA62 Attack Shark X6, /FA55 Attack Shark X11, /FA50 Attack Shark X3
1D57: /FA56 Attack Shark X6, /FA61 Attack Shark R1
""", **_BEKEN_PUSH, mi=2),
    *_table("mouse", "248A: FF4C/FF4E Machenike L7", page=0x008C, usage=0x0001, frame=33,
            product=r"^L7 Mix$", when=_size(feature=21), reader=_feature, rid=0x51,
            request=lambda d: [0x51, 0x06], parse=_l7mix),
    *_table("mouse", "17EF: 61B7 Lenovo Legion M6X Pro", page=0xFF00, usage=0x0001, mi=1,
            feature=33, product=r"^Legion M6X Pro 2\.4G$", reader=_feature, rid=0x0C,
            when=lambda d: not d.input_len and not d.output_len,
            request=lambda d: [0x0C, 0x01, 0x20], parse=_m6x_pro),
    *_table("mouse", "17EF: 61B8 Lenovo Legion M6X Pro", page=0xFF00, usage=0x0001,
            feature=33, reader=_feature, rid=0x0C, request=lambda d: [0x0C, 0x01, 0x20],
            parse=_m6x_pro),
    *_table("mouse", "276D: 3507 HP Engineer 1", page=0xFFB5, usage=0x0001, frame=8,
            product=r"^HP Engineer 1 Mouse$",
            link=([0xB5, 0x01], lambda r, d: (
                r[4] == 0 if r[:4] == b"\xb5\x01\x01\x38" and r[4] in (0, 0x1F) else None)),
            asks=[[0xB5, 0x05, 0x00, 0x60]], parse=_hp_e1),

    # ---- 耳机 ----
    *_table("headset", "046D: 0AF7 Logitech PRO X 2 LIGHTSPEED", page=0xFFA0, usage=0x0001,
            mi=3, frame=64, product=r"^PRO X 2 LIGHTSPEED$", parse=_pro_x2,
            asks=[[0x51, 0x08, 0x00, 0x03, 0x11, 0x00, 0x03, 0x00, 0x04, 0x01]]),
    *_table("headset", "260D: 2038 Dareu A3", page=0x008C, usage=0x0001, mi=3, frame=64,
            product=r"^DAREU-A3$", parse=_dareu_a3,
            asks=[[0x02, 0x12, 0x01] + [0x00] * 59 + [0x71, 0x12]]),
    *_table("headset", "3654: 5055 ZhuAudio ZG4", page=0xFF05, usage=0x0001, mi=4, frame=64,
            product=r"^ZhuAudio ZG4$", seconds=1.8, parse=_zg4, asks=[
                [0xCD, 0xEE, 0x80, 0, 6, 0, 0xFF, 1, 2, 0xFE, 7, 0xAA]]),
    *_table("headset", "38FF: 0001 ROSE FIRST ANGEL", page=0xFF66, usage=0x0001, mi=3,
            frame=64, product=r"^ROSE FIRST ANGEL$", seconds=1.0, parse=_rose,
            asks=[[0xFF, 0x00, 0x02, 0xFA, 0x0C, 0x07, 0xAA]]),
    *_table("headset", "10D6: 4801 XIBERIA K03S\n36F9: F016 XIBERIA K03S",
            **{**_BLK, "asks": [[0x55, 0x10, 0x01]]}, mi=0, product=r"^XIBERIA K03S$",
            parse=_k03s),
    *_table("headset", "36F9: C001 XIBERIA K03S 7.1", **_BLK, mi=0, seconds=1.0,
            product=r"^XIBERIA K03S Wireless 7\.1$", parse=_k03s_71),
    *_table("headset", "38A6: 0001 AULA A7 Pro", **_BLK, mi=0, product=r"^AULA-A7Pro$",
            parse=_a7pro),
    *_table("headset", "291D: 385D MCHOSE V9 / S9 Pro", **_BLK, seconds=0.9, parse=_ch5565),
    *_table("headset", "38B1: 3419 iKF V11 Pro 2.0", page=0xFF00, min_out=64,
            when=_size(feature=12), reader=_ikf_v11_2),
    *_table("headset", "054C: 0EC2 Sony INZONE Buds, 0FA8 Sony INZONE H9 II", page=0xFF04,
            usage=0x0001, frame=64, min_frame=True, parse=_inzone, seconds=1.0,
            asks=[[0x02, 0x0C, 0x01, 0x00, 0xFC, 0x08, 0x96, 0xC3, 0x41, 0x04, 0x01, 0x01,
                   0x00, 0xA0]]),
]


# ===========================================================================
# 整厂通配：只在没有专用协议时用。除了标明“只听”的，都只发一条读电量的请求
# ===========================================================================
_SINO = {"page": 0xFFFF, "feature": 65, "reader": _feature, "parse": _sino,
         "request": lambda d: [0, 0, 0, 0x02, 0x02, 0, 0x83]}
_COMPX17 = {"frame": 17, "asks": [_COMPX], "parse": _compx}
_RY = {"page": 0xFFFF, "usage": 0x0002, "reader": _rongyuan, "when": _size(feature=64)}
_PAR = {"page": 0xFF00, "usage": 0x0001, "reader": _feature, "rid": 0x03,
        "parse": _valkyrie, "when": _size(feature=64),
        "request": lambda d: [0x03, 0x22, 0x50, 0x00, 0x02, 0x4F, 0x81]}
_DURGOD = {"reader": _feature, "parse": _durgod, "when": _size(feature=8),
           "request": lambda d: [0, 0x82] if d.feature_len >= 9 else [0x82]}
_SS = {"page": 0xFFC0, "min_out": 64, "set_report": True}
_FLYDIGI = {"min_out": 32, "seconds": 0.5, "parse": _flydigi_v2,
            "when": lambda d: (d.output_len <= 65 and d.input_len >= 32
                               and d.pid >> 8 != 0x28),
            "asks": lambda d: [[rid, 0x5A, 0xA5, 0x01, 0x02] for rid in (
                (3, 0) if d.pid == 0x2501 else (0, 3))]}

PROFILES += [
    # ---- 鼠标 ----
    *_table("mouse", "373E: 000A/0009 Arbiter Studio Akitsu, 0039/0038 Arbiter Studio Akitsu 3950, "
            "0067/0066 Arbiter Studio Akitsu Medium", **_SINO),
    *_brand("mouse", "36A7", "WLmouse", **_SINO),
    *_brand("mouse", "33E4", "G-Wolves", **_SINO),
    *_brand("mouse", "373E 37B0", "LAMZU", mi=2, **_SINO),
    *_brand("mouse", "2023", "MCHOSE A5 Pro Max", **_SINO),
    *_brand("mouse", "3710", "Pulsar", page=0xFF02, usage=0x0002, **_COMPX17),
    *_brand("mouse", "3770", "Hitscan Hyperlight", page=0xFF02, usage=0x0002, **_COMPX17),
    *(p for page in (0xFF02, 0xFF04) for p in _brand(
        "mouse", "3554", "Compx", page=page, usage=0x0002, **_COMPX17)),
    *_table("mouse", "260D: 1074 Dareu A950 / A955, /1097 Dareu A955, /1084 Dareu A950",
            feature=17, via="feature", asks=[_COMPX], parse=_compx),
    *_table("mouse", "3367: 1961 Endgame Gear XM2we\n046A: 0330 Cherry XTRFY", page=0xFF02,
            usage=0x0002, feature=17, via="feature", asks=[_COMPX], parse=_compx),
    *_brand("mouse", "260D", "Dareu", feature=17, via="feature", asks=[_COMPX], parse=_compx),
    *_brand("mouse", "14A5", "i-Rocks", page=0xFF02, usage=0x0002, feature=17, via="feature",
            asks=[_COMPX], parse=_compx),
    *(p for page in (0xFF02, 0xFF04) for p in _brand(
        "mouse", "373B", "ATK / VXE", page=page, **_COMPX17)),
    *_brand("mouse", "373B", "ATK / VXE", page=0xFF05, frame=64, parse=_phantom_level,
            asks=[_phantom_ask(0x07)], charge=(_phantom_ask(0x0F), _phantom_charge)),
    *_table("mouse", "373B: /112D ATK A9 Pro, /10EC ATK U2 Pro, /10D8 ATK X1", page=0xFF10,
            usage=0x0001, when=_size(feature=8), reader=_holtek),
    *_brand("mouse", "373B", "ATK / VXE", page=0xFF10, usage=0x0001, when=_size(feature=8),
            reader=_holtek),
    *(p for page, usage in ((0xFFA0, 0x0002), (0xFF88, 0x0088), (0xFF04, None))
      for p in _brand("mouse", "373B", "ATK / VXE", page=page, usage=usage, min_out=64,
                      asks=[[rid, 0x13] for rid in (0x0B, 0x08, 0x06)], parse=_mouse_info)),
    *_table("mouse", "373B: /1147 ATK A9 Pro Max", page=0xFFA0, usage=0x0002, min_out=64,
            asks=[[rid, 0x13] for rid in (0x0B, 0x08, 0x06)], parse=_mouse_info),
    # 雷柏只听，不写
    *(p for usage in (0x0002, 0x000E) for p in _brand(
        "mouse", "24AE", "Rapoo", page=0xFF00, usage=usage, frame=(19, 64), listen=True,
        reader=_listen, seconds=4.5, parse=_rapoo)),
    *_brand("mouse", "1956", "Bloody 8K", page=0xFF01, usage=0x0001, listen=True,
            reader=_listen, seconds=4.5, parse=_bloody),
    *_brand("mouse", "369B", "Machenike / ThundeRobot", page=0xFFA0, usage=0x0002, min_out=3,
            asks=[[0xA0, 0x02], [0xA0, 0x50]], parse=_iton),
    *_brand("mouse", "36F9", "CROCIRIS", page=0xFF0A, usage=0x0001, frame=64, min_frame=True,
            shift=True, asks=[[0xAA, 0x12]], parse=_crociris),
    *_brand("mouse", "3057", "VAXEE / ZYGEN", page=0xFF05, reader=_feature, rid=0x0E,
            when=_size(feature=64), request=lambda d: [0x0E, 0xA5, 0x0B, 0x01, 0x01],
            parse=_vaxee),
    *_table("mouse", "374A: A316/A315 VALKYRIE VK M3 Pro, A313/A312 VALKYRIE VK M3", **_PAR),
    *_brand("mouse", "374A", "VALKYRIE", **_PAR),
    *_brand("mouse", "391D", "VGN", page=0xFF01, usage=0x0010, frame=64, min_frame=True,
            asks=_freq_asks, parse=_freq),
    *_brand("mouse", "391D", "VGN", page=0xFFA0, usage=0x0002, frame=33, min_frame=True,
            asks=[[0xA0, 0x02, 0x25]], parse=_ldms,
            charge=([0xA0, 0x02, 0xB4], _ldms_charge)),
    *_brand("mouse", "391D", "VGN", page=0xFF02, usage=0x0002, **_COMPX17),
    *_table("mouse", "0B05: /1B63 ROG Harpe Ace Mini", page=0xFF00, mi=0, frame=64,
            min_frame=True, asks=[[0x00, 0x12, 0x07]], parse=_rog_mouse),
    *_brand("mouse", "0B05", "ROG", page=0xFF00, mi=0, frame=64, min_frame=True,
            product=r"gladius|harpe|keris|chakram|spatha|pugio|strix (impact|carry)"
                    r"|TUF gaming m\d|mouse", asks=[[0x00, 0x12, 0x07]], parse=_rog_mouse),
    *_brand("mouse", "1038", "SteelSeries Aerox", **_SS, asks=[[0x00, 0xD2]], parse=_apex,
            product=r"^(?!.*(arctis|nova|gamebuds|apex))"),

    # ---- 键盘，或者键鼠都可能 ----
    *_table("keyboard", "3151: 5043 WOB Rainy S1", **_RY),
    *_table("mouse", "374A: 0331 VALKYRIE VK M3 Basic\n3151: 4026 VALKYRIE M1", mi=2, **_RY),
    *_table("mouse", "391D: 1A13/1015 VGN F1 V2 Pro Max", **_RY),
    *_table("keyboard", "3151: 504E ilovbee B75 Pro / VK87, 4011 MonsGeek, 5006 Akko Air 01",
            mi=2, **_RY),
    *_brand(None, "3151 38EE", "Akko / MonsGeek", mi=2, **_RY),
    *_brand(None, "374A", "VALKYRIE", mi=2, **_RY),
    *_brand("keyboard", "25AA", "DURGOD", **_DURGOD, min_page=0xFF00),
    *_brand("keyboard", "3151 342D 347A 374A 3794 25A7", "DURGOD", **_DURGOD,
            min_page=0xFF00, product=r"DURGOD"),
    *_brand("keyboard", "0B05", "ROG", page=0xFF00, frame=64, min_frame=True,
            product=r"azoth|falchion|claymore|strix (scope|flare)|keyboard",
            asks=[[0x00, 0x12, 0x01]], parse=_rog_keyboard),
    *_brand("keyboard", "046A", "Cherry", page=0xFF1C, usage=0x0092, min_out=8,
            asks=[[0x04, 0x72, 0x00, 0x1A, 0x03, 0x00, 0x00, 0x55]], parse=_cherry),
    *_brand("keyboard", "373B", "ATK / VXE", page=0xFF1C, usage=0x0092, min_out=32,
            asks=[[0x04, 0x00, 0x00, 0x1A, 0x06], [0x04, 0x01, 0x00, 0x1A, 0x06]],
            parse=_evision),
    *_brand("keyboard", "3837", "MCHOSE", page=0xFF80, usage=0x0001, frame=32, min_frame=True,
            asks=[_qhw_ask(0x0904, 1), _qhw_ask(0x0900, 2)], parse=_qhw),
    *_brand("keyboard", "3837 391D", "MCHOSE / VGN", page=0xFF02, frame=20,
            asks=[[0x13, 0x4A, 0x01] + [0x00] * 16 + [0x5E]], parse=_bytech),
    *_brand("keyboard", "38A6", "AULA", **_AA, usage=0x0061, reader=_INFO,
            when=lambda d: d.usage_page in (0xFF60, 0xFF67, 0xFF68)),
    *(p for page in (0xFFE7, 0xFF00) for p in _brand(
        "keyboard", "320F 372E", "AULA", min_out=32, page=page, product=r"AULA",
        reader=_INFO)),

    # ---- 耳机 ----
    *_brand("headset", "1038", "SteelSeries Arctis Nova 7", **_SS, mi=3, asks=[[0x00, 0xB0]],
            parse=_nova7, product=r"^(?!.*(aerox|rival|prime|sensei|apex|mouse))"),
    *_brand("headset", "03F0 0951", "HyperX", page=0xFF13, min_out=8, seconds=0.8,
            asks=[[0x05, 0x5A, 0x03, 0x00, 0xD6, 0x0C], [0x05, 0x5A, 0x02, 0x00, 0xCF, 0x30]],
            shift=True, parse=_airoha),
    *_brand("headset", "1B1C", "Corsair Void Elite", page=0xFFC5, usage=0x0001, min_out=2,
            set_report=True, asks=[[0xC9, 0x64]], parse=_void_elite),
    *_brand(None, "1B1C", "Corsair", page=0xFF42, frame=64, min_frame=True, shift=True,
            asks=[[0x09, 0x02, 0x0F], [0x02, 0x09, 0x02, 0x0F]], parse=_corsair),
    *_brand("headset", "054C", "Sony INZONE", page=0xFF04, usage=0x0001, frame=64,
            min_frame=True, seconds=1.0, parse=_inzone,
            asks=[[0x02, 0x0C, 0x01, 0x00, 0xFC, 0x08, 0x96, 0xC3, 0x41, 0x04, 0x01, 0x01,
                   0x00, 0xA0]]),
    *_brand("headset", "3837 291D 41E4", "MCHOSE", page=0xFF90, frame=64, min_frame=True,
            seconds=0.9, asks=[[0x55, 0x65, 0x01]], parse=_ch5565),
    *_brand("headset", "38B1", "iKF", page=0xFF00, usage=0x0001, min_out=12, seconds=1.0,
            asks=[_IKF_ASK], parse=_ikf),

    # ---- 手柄 ----
    *_table("gamepad", "37D7: 2501 Flydigi Apex 5, 2502 Flydigi Apex 6", page=0xFFA0,
            usage=0x0001, **_FLYDIGI),
    *(p for page in (0xFFA0, 0xA0FF) for p in _brand(
        "gamepad", "37D7", "Flydigi", page=page, **_FLYDIGI)),
    *(p for vid in ("04B4", "04B5") for p in _table(
        "gamepad", vid + ": 2410 Flydigi, 2411 Flydigi, 2412 Flydigi, 2413 Flydigi, "
        "2414 Flydigi, 2415 Flydigi", min_page=0xFF00, min_out=12, parse=_flydigi_v1,
        product=r"^(?!.*Direwolf 3)", asks=[[0x05, 0xEC]],
        when=lambda d: (d.output_len <= 64 and d.input_len >= 16
                        and _place(d).get("col") != 2))),
    *_brand("gamepad", "20BC", "Beitong", page=0x00FF, usage=0x0003, mi=1, frame=64,
            asks=[[0x02, 0x15]], parse=_kp40d),
]
