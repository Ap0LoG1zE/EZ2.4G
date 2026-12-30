"""厂商电量协议：协议表和读取。

协议主要来自 sdparklab/Voltide（MIT，全文见 THIRD_PARTY_NOTICES.md），从 Octans 移植的
在 octans.py。罗技的充电状态、雷蛇的电量换算按 Solaar 和 OpenRazer 公开的字段定义。
只发送查询，不改设备设置。

这里不直接打开设备：调用方传入 HidDevice 类。读取结果是 (电量, 状态, 原始回复)，
电量为 None 表示设备正在充电、报不出可信的数字；读不到（休眠、无应答）返回 None。
"""
from __future__ import annotations

import re
import time
from typing import Optional

_CHARGE = {0: "discharging", 1: "charging"}
_CHARGE_FULL = {0: "discharging", 1: "charging", 2: "full"}
_PLACE = re.compile(r"&(mi|col)_?([0-9a-f]{2})", re.I)


class NoBattery(Exception):
    """设备明确回复：不支持电量查询，或者不是这个型号。"""


# ===========================================================================
# 协议表
#
# 选哪个 HID 集合：
#   vid / pids          pids 为空表示这个厂商的所有接收器，靠集合特征区分
#   page / usage        用途页和用途；mi / col 限定接口号和集合号；min_page 用途页下限
#   product / maker     产品名 / 厂商名要符合的正则，用来区分共用一个 PID 的设备
#   when                函数，再按接口细看一次（排除个别 PID、限定长度等）
#   guess               整厂通配：没读到过电量之前，不算“已支持”
#   frame               输入报文长度，可以给几种；min_frame=True 时允许更长
#   min_out             只要求输出报文不短于这个长度，不限定 frame
#   out / feature       输出、Feature 报文长度，默认输出同 frame
#   wired               有线直连时的 PID，读数算在接收器那台设备上
# 怎么读：
#   reader              特殊流程的读取函数；没有就按下面的字段做一次“请求 → 回复”
#   request             请求帧，不足的部分补 0；listen=True 只听设备主动上报
#   set_report          True = 优先 SET_REPORT，否则优先 WriteFile；失败换另一种
#   precheck            先发这一帧，回复对上才继续（确认设备醒着，或确认型号）
#   wait                第一次等回复的秒数
# 怎么认回复：
#   header / expect     开头字节（默认同请求前两字节）/ 指定位置必须等于的值
#   check               校验函数
#   offline             {位置: 值}，对上就说明接收器在、设备不在
# 取数：
#   offset / state_index / states / strict    电量、充电状态的位置和含义；
#                       strict = 不认识的状态视为无效
#   parse               特殊换算，返回 (电量, 状态) 或 None
# ===========================================================================
def _sum4d(r):
    return sum(r[1:17]) & 0xFF == 0x4D


def _sum_last(first: int, length: int):
    """末字节等于 first 到它前面所有字节之和。"""
    return lambda r: sum(r[first:length - 1]) & 0xFF == r[length - 1]


def _xor_v2(r):
    end = 8 + r[3]
    x = 0
    for b in r[2:end]:
        x ^= b
    return end < len(r) and x == r[end]


def _inzone_ok(r):
    end = r[1]
    return 14 <= end < len(r) - 1 and sum(r[5:end + 1]) & 0xFF == r[end + 1]


def _x87(r):
    state = r[27]
    return r[26], "charging" if state & 0x80 else _CHARGE_FULL.get(state, "unknown")


def _dualsense(r):
    """低 4 位是电量档（每档 10%），高 4 位是充电状态。"""
    return (min((r[53] & 0x0F) * 10, 100),
            _CHARGE_FULL.get(r[53] >> 4, "unknown"))


def _nova(r):
    """电量只有 0–8 档。"""
    if r[6] > 8:
        return None
    return round(r[6] * 12.5), {2: "charging", 8: "discharging"}.get(r[15], "unknown")


def _flydigi(r):
    """电量只有 0–6 档；充电时不报档位。"""
    if r[12] >> 4 == 1:
        return None, "charging"
    level = r[12] & 0x0F
    return (round(level * 100 / 6), "discharging") if level <= 6 else None


def _fa09_event(r):
    return (r[6], _CHARGE.get(r[7] >> 4, "unknown")) if r[6] else None


def _leadjoy(r):
    """A5 长度 CC + MessagePack + 校验和；mb 是主电池，cs 是充电状态。"""
    end = 1 + r[2]
    if not 6 <= end <= len(r) or sum(r[1:end - 1]) & 0xFF != r[end - 1]:
        return None
    body = r[4:end - 1]
    level, state = body.find(b"\xa2mb"), body.find(b"\xa2cs")
    if b"\xa1c\x0e" not in body or b"\xa1e\x00" not in body or level < 0:
        return None
    return (body[level + 3],
            _CHARGE.get(body[state + 3], "unknown") if state >= 0 else "unknown")


# Compx 方案鼠标：ATK、VXE、达尔优等共用
_COMPX = {
    "kind": "mouse", "page": 0xFF02, "frame": 17,
    "request": [0x08, 0x04] + [0x00] * 14 + [0x49],
    "offset": 6, "state_index": 7, "states": _CHARGE, "check": _sum4d,
}
_ATK = {**_COMPX, "vid": 0x373B, "set_report": True, "expect": {5: 0x02}}
_HEADSET_5565 = {
    "kind": "headset", "page": 0xFF90, "frame": 64, "request": [0x55, 0x65, 0x01],
    "offset": 2, "state_index": 3,
    "states": {0x02: "discharging", 0x03: "charging", 0x04: "full"},
}
_MCHOSE_KEYS = {
    "kind": "keyboard", "page": 0xFF02, "frame": 20, "set_report": True,
    "request": [0x13, 0x4A, 0x01] + [0x00] * 16 + [0x5E],
    "expect": {2: 0x01, 3: 0x00, 4: 0x02}, "check": _sum_last(0, 20),
    "offset": 5, "parse": lambda r: (r[5], _CHARGE.get(r[6] >> 4, "unknown")),
}
# 迈丛新一代协议：回复 [8..11] 是设备自己的 VID:PID，[18] 是连接方式
_MCHOSE_V2 = {
    "vid": 0x3837, "kind": "mouse", "page": 0xFF01, "usage": 0x0001, "frame": 64,
    "mi": 2, "request": [0x4D, 0x01, 0x01, 0x00, 0x00, 0x09, 0x00, 0x00, 0x08],
    "header": [0x4D, 0x01, 0x01, 0x10, 0x00, 0x09], "check": _xor_v2,
    "offline": {18: 0x00}, "offset": 20, "state_index": 19,
    "states": _CHARGE_FULL, "strict": True,
}

PROFILES = [
    # ---- 鼠标 ----
    {**_ATK, "name": "ATK A9 Air", "pids": (0x1278,)},
    {**_ATK, "name": "ATK F1 Extreme", "pids": (0x1031,)},
    {**_ATK, "name": "ATK X1 Ultimate", "pids": (0x101B, 0x11A7, 0x103D)},
    {**_ATK, "name": "VXE", "pids": (0x10C9,)},

    # 达尔优：先确认鼠标醒着，状态 2 = 已充满
    {**_COMPX, "name": "Dareu A950", "vid": 0x260D, "pids": (0x1175,),
     "usage": 0x0002, "expect": {5: 0x02}, "strict": True, "check": None,
     "states": _CHARGE_FULL,
     "precheck": {"request": [0x08, 0x03] + [0x00] * 14 + [0x4A],
                  "expect": {6: 0x01}}},

    # Imecoo：[2] 非 0 表示接收器拒绝了命令
    {**_COMPX, "name": "Imecoo", "vid": 0x3554, "pids": (0xFB34,),
     "expect": {2: 0x00}},

    {**_MCHOSE_V2, "name": "MCHOSE K7 V2 Ultra+", "pids": (0x1014,),
     "expect": {8: 0x37, 9: 0x38, 10: 0x26, 11: 0x40}},
    {**_MCHOSE_V2, "name": "MCHOSE V7 Pro", "pids": (0x101D,),
     "expect": {8: 0x37, 9: 0x38, 10: 0x3E, 11: 0x40}},

    # 雷柏：设备主动上报，只监听不写
    {"name": "Rapoo", "kind": "mouse", "vid": 0x24AE,
     "pids": (0x1411, 0x1414, 0x4614), "wired": {0x4614: 0x1414},
     "page": 0xFF00, "usage": 0x0002, "frame": 19, "listen": True, "wait": 4.5,
     "header": [0x07], "offset": 8, "state_index": 7,
     "states": {1: "discharging", 2: "charging", 3: "charging"}},

    # 雷柏组合接收器：几款键鼠共用，不知道是哪种
    {"name": "Rapoo", "vid": 0x24AE, "pids": (0x1464,), "page": 0xFF00,
     "usage": 0x0002, "frame": 19, "listen": True, "wait": 4.5, "header": [0x07],
     "offset": 8, "state_index": 7,
     "states": {1: "discharging", 2: "charging", 3: "charging"}},

    # CROCIRIS X7（与西伯利亚同一个 VID，要排在它前面）
    {"name": "CROCIRIS X7", "kind": "mouse", "vid": 0x36F9, "pids": (0xAA20,),
     "page": 0xFF0A, "frame": 65, "min_frame": True,
     "request": [0x00, 0xAA, 0x12], "header": [0x00, 0x55, 0x12],
     "offset": 6, "state_index": 5, "states": _CHARGE},

    {"name": "TAIDU", "kind": "mouse", "vid": 0xA8A5, "pids": (),
     "page": 0xFF01, "usage": 0x0010, "frame": 65,
     "request": [0x00, 0x55, 0x30, 0xA5, 0x0B, 0x2E, 0x01, 0x01, 0x01],
     "header": [0x00, 0xAA, 0x30], "offset": 9, "state_index": 10,
     "states": _CHARGE},

    # 鼠标没连上时接收器会回旧电量，所以按 [20] 判断是否在线；有线直连时它恒为 0
    *({"name": "AUSDOM G03 Ultra", "kind": "mouse", "vid": 0x363C, "pids": (pid,),
       "page": 0xFFA0, "usage": 0x0002, "frame": 64, "out": 256, "wait": 1.4,
       "request": [0x0B, 0x13], "header": [0x0A, 0x13], "expect": {3: 0x00},
       "offset": 18, "state_index": 17, "states": _CHARGE, **more}
      for pid, more in ((0xFF9F, {"offline": {20: 0x00}}),
                        (0xFF9E, {"wired": {0xFF9E: 0xFF9F}}))),

    *({"name": "VALKYRIE VK M3", "kind": "mouse", "vid": 0x249A, "pids": (0x5C2F,),
       "page": page, "usage": usage, "frame": 33, "min_frame": True, "wait": 1.2,
       "request": [0x00, 0x10], "offset": 14,
       "parse": lambda r: (r[14], "charging" if r[13] else "discharging")}
      for page, usage in ((0x0001, 0x0000), (0xFF01, 0x0010))),

    # ---- 键盘 ----
    {**_MCHOSE_KEYS, "name": "MCHOSE Z75S", "vid": 0x258A, "pids": (0x01BB,)},
    # 3554:FA09 是很多厂商共用的键盘接收器。CX、SIN 这两种方案和惠普 GT98 收到查询会
    # 闪灯、断连（Octans 收集的用户反馈），所以对它们只听主动上报，绝不写入
    {**_MCHOSE_KEYS, "name": "MCHOSE K99 / G75", "vid": 0x3554, "pids": (0xFA09,),
     "maker": r"^(?!(CX|SIN)$)", "product": r"^(?!.*GT98)"},
    *({"name": "FA09", "kind": "keyboard", "vid": 0x3554, "pids": (0xFA09,),
       "page": 0xFF02, "usage": 0x0002, "frame": 20, "listen": True, "wait": 4.5,
       "header": [0x13, 0x0A, 0x01, 0x00], "expect": {5: 0x05},
       "check": _sum_last(0, 20), "offset": 6, "parse": _fa09_event, **more}
      for more in ({"maker": r"^(CX|SIN)$"},
                   {"maker": r"^(?!(CX|SIN)$)", "product": r"GT98"})),
    {**_MCHOSE_KEYS, "name": "MCHOSE G98 V2", "vid": 0x41E4, "pids": (0x2004,)},
    {**_MCHOSE_V2, "name": "MCHOSE G87 V3", "kind": "keyboard", "pids": (0x1015,),
     "page": 0xFF80, "usage": None, "mi": None,
     "request": [0x4D, 0x01, 0x01, 0x10, 0x00, 0x09] + [0x00] * 18 + [0x18],
     "header": [0x4D, 0x01], "check": None,
     "expect": {4: 0x00, 5: 0x09, 8: 0x37, 9: 0x38}},

    # VGN V98 Pro 与 ATK V75 共用接收器 PID，靠集合和回复区分
    {"name": "VGN V98 Pro", "kind": "keyboard", "vid": 0x320F,
     "pids": (0x5088, 0x5055), "wired": {0x5055: 0x5088},
     "page": 0xFF1C, "usage": 0x0092, "frame": 64, "min_frame": True,
     "request": [0x04, 0x00, 0x00, 0x1A, 0x06], "header": [0x04, 0x00, 0x00, 0x1A],
     "offset": 8, "state_index": 9, "states": _CHARGE},
    {"name": "ATK V75", "kind": "keyboard", "vid": 0x320F, "pids": (0x5088,),
     "col": 4, "frame": 64, "request": [0x04, 0x11, 0x00, 0x1A],
     "header": [0x04, 0x11, 0x00, 0x1A], "offset": 8, "state_index": 9,
     "states": _CHARGE_FULL},

    # 共用接收器，[21..24] 是厂商和型号编号
    {"name": "EWEADN X87", "kind": "keyboard", "vid": 0x0C45, "pids": (0xFEFE,),
     "page": 0xFF60, "usage": 0x0061, "frame": 33,
     "request": [0x00, 0xAA, 0x10, 0x18],
     "header": [0x00, 0x55, 0x10, 0x18, 0x00, 0x00],
     "expect": {21: 2, 22: 0, 23: 5, 24: 0}, "offset": 26, "parse": _x87},

    # 接收器冒用苹果键盘的 ID，先问真实身份（0C45:8006）再读
    {"name": "XINMENG", "kind": "keyboard", "vid": 0x05AC, "pids": (0x024F,),
     "page": 0xFF60, "frame": 33, "request": [0xAA, 0x20], "header": [0x00, 0x20],
     "check": _sum_last(1, 33), "offset": 4,
     "precheck": {"request": [0xAA, 0x02], "header": [0x00, 0x02],
                  "expect": {8: 0x45, 9: 0x0C, 10: 0x06, 11: 0x80}}},

    # ---- 耳机 ----
    {**_HEADSET_5565, "name": "ATK N9V2", "vid": 0x373B, "pids": (0x1262,)},
    {**_HEADSET_5565, "name": "MCHOSE V9 Turbo+", "vid": 0x3837, "pids": (0x600A,),
     "strict": True},
    {**_HEADSET_5565, "name": "MCHOSE V9 Turbo", "vid": 0x3837, "pids": (0x600D,),
     "strict": True},

    # 西伯利亚 T7：[2] 是设备索引，0 是接收器（恒为 100），1 才是耳机
    {"name": "XIBERIA T7", "kind": "headset", "vid": 0x36F9, "pids": (),
     "page": 0xFF00, "frame": 64, "min_frame": True,
     "request": [0x55, 0x65, 0x01], "header": [0x55, 0x65, 0x01], "offset": 3},

    {"name": "Sony INZONE H5", "kind": "headset", "vid": 0x054C, "pids": (0x0EBF,),
     "page": 0xFF04, "frame": 64,
     "request": [0x02, 0x0C, 0x01, 0x00, 0xFC, 0x08, 0x96, 0xC3, 0x41, 0x04, 0x01,
                 0x01, 0x00, 0xA0],
     "header": [0x02], "expect": {2: 0x04, 3: 0xFF, 8: 0x14, 9: 0x04},
     "check": _inzone_ok, "offline": {14: 0xFF}, "offset": 14,
     "parse": lambda r: (r[14], "charging" if r[13] else "discharging")},

    {"name": "SteelSeries Nova Pro", "kind": "headset", "vid": 0x1038,
     "pids": (0x12E0, 0x12E5), "page": 0xFFC0, "frame": 64, "min_frame": True,
     "request": [0x06, 0xB0], "offline": {15: 0x01}, "offset": 6, "parse": _nova},

    # 充电状态要另外问一次
    {"name": "ROG Delta II / Pelta", "kind": "headset", "vid": 0x0B05,
     "pids": (0x1AFA, 0x1D41, 0x1B82, 0x1B84), "page": 0xFF00, "frame": 64,
     "min_frame": True, "request": [0xCC, 0x12, 0x07], "header": [0xCC, 0x12, 0x07],
     "offset": 6,
     "charge": {"request": [0xCC, 0x12, 0x08], "header": [0xCC, 0x12, 0x08],
                "index": 5}},
    {"name": "Razer BlackShark V2 Pro", "kind": "headset", "vid": 0x1532,
     "pids": (0x0555,), "page": 0xFF00, "frame": 64,
     "request": [0x02, 0x80, 0x09, 0x00, 0x00, 0x50, 0x41, 0x08, 0x00, 0x04, 0x21,
                 0x00, 0x01, 0x01],
     "header": [0x02], "offset": 15,
     "expect": {2: 0x50, 3: 0x49, 12: 0x21, 13: 0x01, 14: 0x01},
     "charge": {"request": [0x02, 0x80, 0x09, 0x00, 0x00, 0x50, 0x41, 0x08, 0x00,
                            0x04, 0x2A, 0x00, 0x01, 0x01],
                "header": [0x02], "index": 15,
                "expect": {2: 0x50, 3: 0x49, 12: 0x2A, 13: 0x01, 14: 0x01}}},

    # ---- 手柄 ----
    {"name": "Sony DualSense", "kind": "gamepad", "vid": 0x054C,
     "pids": (0x0CE6, 0x0DF2), "page": 0x0001, "usage": 0x0005, "frame": 64,
     "listen": True, "wait": 1.0, "header": [0x01], "offset": 53,
     "parse": _dualsense},
    {"name": "LEADJOY Saber Plus", "kind": "gamepad", "vid": 0x4131,
     "pids": (0x3519,), "page": 0xFF80, "frame": 65, "min_frame": True,
     "request": [0x00, 0xA5, 0x08, 0xCC, 0x81, 0xA1, 0x63, 0x0E, 0x0C],
     "header": [0x00, 0xA5], "expect": {3: 0xCC}, "offset": 6, "parse": _leadjoy},
    {"name": "Flydigi Vader 5 Pro", "kind": "gamepad", "vid": 0x37D7,
     "pids": (0x2401,), "page": 0xFFA0, "frame": 33, "min_frame": True,
     "request": [0x00, 0x5A, 0xA5, 0x01, 0x02, 0x03, 0x06],
     "header": [0x00, 0x5A, 0xA5, 0x01], "offset": 12, "parse": _flydigi},
]


# ===========================================================================
# 通用读取：请求 → 回复
# ===========================================================================
def _pad(data, length: int) -> bytes:
    data = bytes(data)
    return data + bytes(max(0, length - len(data)))


def send(dev, req: bytes, set_report: bool = False) -> bool:
    """发一帧输出报告：WriteFile 和 SET_REPORT 先试一种，失败换另一种。"""
    def write():
        try:
            return dev.write_output(req) > 0
        except OSError:
            return False

    def report():
        return dev.set_output_report(req)

    first, second = (report, write) if set_report else (write, report)
    return first() or second()


def _place(d) -> dict:
    return {m[1].lower(): int(m[2], 16) for m in _PLACE.finditer(d.path)}


def _fits(d, prof: dict) -> bool:
    """这个 HID 集合是不是协议要找的那个。"""
    if any(prof.get(k) is not None and prof[k] != v
           for k, v in (("page", d.usage_page), ("usage", d.usage),
                        ("feature", d.feature_len))):
        return False
    if d.usage_page < prof.get("min_page", 0) or d.output_len < prof.get("min_out", 0):
        return False
    if any(key in prof and not re.search(prof[key], text or "", re.I)
           for key, text in (("product", d.product), ("maker", d.manufacturer))):
        return False
    if "when" in prof and not prof["when"](d):
        return False
    for key in ("mi", "col"):
        if prof.get(key) is not None and _place(d).get(key) != prof[key]:
            return False
    frame = prof.get("frame")
    if frame is None:
        return True

    def same(length: int, want) -> bool:
        if isinstance(want, tuple):
            return length in want
        return length >= want if prof.get("min_frame") else length == want

    return same(d.input_len, frame) and (
        bool(prof.get("listen")) or same(d.output_len, prof.get("out", frame)))


def _is_reply(rep: bytes, req: bytes, rule: dict, frame: int) -> bool:
    """回复必须来自这次查询：长度、开头和固定字节都要对上。"""
    if len(rep) < frame or (req and rep[:frame] == req[:frame]):
        return False        # 接收器先原样回显请求，不是电量
    header = bytes(rule.get("header") or req[:2])
    if rep[:len(header)] != header:
        return False
    if any(rep[i] != v for i, v in rule.get("expect", {}).items()):
        return False
    check = rule.get("check")
    return check is None or bool(check(rep))


def _wait(dev, d, req: bytes, rule: dict, frame: int, seconds: float):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        rep = dev.read_input(d.input_len, 200)
        if rep and _is_reply(rep, req, rule, frame):
            return rep
    return None


def _parse(rep: bytes, prof: dict) -> Optional[tuple]:
    if "parse" in prof:
        got = prof["parse"](rep)
        if got is None:
            return None
        level, status = got
    else:
        level, status = rep[prof["offset"]], "unknown"
        if "state_index" in prof:
            status = prof["states"].get(rep[prof["state_index"]])
            if status is None:
                if prof.get("strict"):
                    return None
                status = "unknown"
    if level is not None and level > 100:
        return None
    return level, status, rep


def _query(d, prof: dict, dev) -> Optional[tuple]:
    frame, first = prof["frame"], prof.get("wait", 1.0)
    if prof.get("listen"):
        rep = _wait(dev, d, b"", prof, frame, first)
        return _parse(rep, prof) if rep else None
    dev.drain()
    by_report = bool(prof.get("set_report"))
    pre = prof.get("precheck")
    if pre:
        req = _pad(pre["request"], d.output_len)
        if (not send(dev, req, by_report)
                or not _wait(dev, d, req, pre, frame, 0.9)):
            return None
    req = _pad(prof["request"], d.output_len)
    for attempt in range(3):
        if attempt:
            time.sleep(0.12)
        if not send(dev, req, by_report):
            return None
        rep = _wait(dev, d, req, prof, frame, 0.7 if attempt else first)
        if not rep:
            continue
        if any(rep[i] == v for i, v in prof.get("offline", {}).items()):
            return None
        got = _parse(rep, prof)
        extra = prof.get("charge")
        if got and extra:
            req = _pad(extra["request"], d.output_len)
            state = (_wait(dev, d, req, extra, frame, 0.6)
                     if send(dev, req, by_report) else None)
            if state:
                got = (got[0], _CHARGE.get(state[extra["index"]], "unknown"), got[2])
        return got
    return None


# ===========================================================================
# 特殊流程
# ===========================================================================
def _poll_feature(dev, rid: int, length: int, seconds: float, ok, pause=0.02):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        rep = dev.get_feature_report(rid, length)
        if rep and ok(rep):
            return rep
        time.sleep(pause)
    return None


_HIDPP_INDEX: dict[str, int] = {}       # 接收器路径 → 鼠标配对在第几个槽位


def _logitech(d, prof, dev):
    """HID++ 2.0：先找设备槽位，再问电量功能的编号，最后读电量。

    0x1000 功能 0 和 0x1004 功能 1 都返回电量百分比，充电状态在回复 [6]。
    0x1004 功能 0 不能用：它返回的不是电量，还会让 G HUB 显示错误。
    """
    def call(index, feature, function, args=(), seconds=0.6):
        req = _pad([0x11, index, feature, function << 4 | 0x0E, *args], 20)
        if not send(dev, req):
            return None
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            rep = dev.read_input(d.input_len, 60)
            if rep and len(rep) >= 7 and rep[:4] == req[:4] and rep != req:
                return rep
        return None

    dev.drain()
    index = _HIDPP_INDEX.get(d.path)
    if index is None:
        # 休眠的鼠标要一秒多才醒，多数接收器只用前两个槽位；0xFF 是有线直连
        for index, seconds in ((1, 1.1), (2, 1.1), (0xFF, 0.3), (3, 0.5), (4, 0.5)):
            if call(index, 0x00, 1, (0, 0, 0x5A), seconds):
                _HIDPP_INDEX[d.path] = index
                break
        else:
            return None
    for feature, function in ((0x1000, 0), (0x1004, 1)):
        ask = (index, 0x00, 0, (feature >> 8, feature & 0xFF))
        found = call(*ask) or call(*ask)    # 刚醒来的鼠标常漏掉第一次请求
        if not found:
            return None
        if not found[4]:
            continue
        rep = call(index, found[4], function)
        if not rep or not 0 < rep[4] <= 100:
            return None
        status = {0: "discharging", 1: "charging", 2: "charging", 3: "full",
                  4: "charging"}.get(rep[6], "unknown")
        return rep[4], status, rep
    raise NoBattery("这台设备不上报电量百分比")


def _razer(d, prof, dev):
    """91 字节 Feature：命令 07 80 读电量（0–255），07 84 读充电状态。

    不同型号认的事务编号不同，逐个试；鼠标休眠时要多发几次才醒。
    """
    def ask(command, tx):
        req = bytearray(91)
        req[2], req[6], req[7], req[8] = tx, 2, 0x07, command
        for b in req[3:89]:
            req[89] ^= b
        if not dev.set_feature(bytes(req)):
            return None
        return _poll_feature(
            dev, 0, 91, 0.25, pause=0.01,
            ok=lambda r: r[1] in (2, 3, 4, 5) and r[2] == tx
            and r[7:9] == req[7:9])

    refused = 0
    for tx in (0x1F, 0x3F, 0xFF, 0x20) * 2:
        rep = ask(0x80, tx)
        if rep and rep[1] == 2 and rep[10]:     # 0 = 鼠标没醒，还没有读数
            charge = ask(0x84, tx)
            status = (_CHARGE.get(charge[10], "unknown")
                      if charge and charge[1] == 2 else "unknown")
            return round(rep[10] * 100 / 255), status, rep
        refused += bool(rep and rep[1] == 5)
        if refused >= 4:
            raise NoBattery("这台设备不支持电量查询")
        time.sleep(0.05)
    return None


def _mchose_ost(d, prof, dev):
    """迈丛 A5 V3 / A7 Ultra：65 字节 Feature，内容按位取反。

    先发 03 唤醒，再发 06 查询。A5 准备好后会发一条 E5 06 通知，A7 没有，等一下就行。
    """
    def ask(command):
        return dev.set_feature(bytes([0x11, command ^ 0xFF]) + b"\xff" * 63)

    dev.drain()
    ask(0x03)
    time.sleep(0.12)
    dev.drain()
    vid = d.vid.to_bytes(2, "little")
    for attempt in range(3):
        if attempt:
            time.sleep(0.2)
        if not ask(0x06):
            continue
        if prof.get("notify"):
            deadline = time.monotonic() + 1.0
            while time.monotonic() < deadline:
                rep = dev.read_input(d.input_len, 120)
                if rep and rep[1:3] == b"\x1a\xf9":     # E5 06 取反
                    break
            else:
                continue
        else:
            time.sleep(0.08)
        for _ in range(4):
            rep = dev.get_feature_report(0x11, 65)
            if rep and rep[1] == 0xF9:
                rep = rep[:1] + bytes(b ^ 0xFF for b in rep[1:])
            if rep and rep[1] == 0x06:
                if rep[2:4] == vid and 0 < rep[11] <= 100:
                    return rep[11], "charging" if rep[12] else "discharging", rep
                break
    return None


def _eweadn_s9(d, prof, dev):
    """充电时电量按充电电压算，很快涨到 100，不可信，所以只报充电。"""
    req = _pad([0x03, 0x20, 0x50, 0x00, 0x00, 0x4F, 0x81], 64)
    for attempt in range(4):
        if attempt:
            time.sleep(0.14)
        if not dev.set_feature(req):
            continue
        time.sleep(0.06)
        rep = _poll_feature(dev, 0x03, 64, 0.15, ok=lambda r: (
            r[1] == 0x50 and r[3] == 0x0B and r[13:15] == b"\xa5\x5a"))
        if rep and rep[6] & 0x80:
            return None, "charging", rep
        if rep and rep[6] <= 100:
            return rep[6], "discharging", rep
    return None


def _eweadn_a5(d, prof, dev):
    """[1] 是后面所有字节之和，[5] 是序号；充电时电量为 0xFF。"""
    seq = int(time.monotonic() * 10) & 0xFF
    req = _pad([0x09, (12 + seq) & 0xFF, 0x09, 0x01, 0x01, seq, 0x01], 520)
    if not dev.set_feature(req):
        return None
    time.sleep(0.1)
    rep = _poll_feature(dev, 0x09, 520, 0.3, ok=lambda r: (
        r[2:8] == bytes([0x09, 0x01, 0x01, seq, 0x01, 0x00])))
    if not rep:
        return None
    if rep[8] == 0xFF:
        return None, "charging", rep[:16]
    return (rep[8], "discharging", rep[:16]) if rep[8] <= 100 else None


def _keychron(d, prof, dev):
    """接收器由多款鼠标共用，回复里的 VID:PID 对上 M6 才算。"""
    time.sleep(0.2)     # 接收器处理上一条命令需要时间
    if not dev.set_feature(_pad([0x51, 0x06], 21)):
        return None
    time.sleep(0.2)
    rep = _poll_feature(dev, 0x51, 21, 1.0, pause=0.05, ok=lambda r: r[1] == 0x06)
    if not rep or (d.pid != 0xD03F and not rep[10] & 0x08):
        return None
    if rep[4:8] != b"\x34\x34\x3f\xd0":
        raise NoBattery("接收器上的鼠标不是 M6")
    if rep[11] > 100:
        return None
    return rep[11], "charging" if rep[12] else "discharging", rep


def _aula(d, prof, dev):
    for seq in range(1, 4):
        if dev.set_feature(_pad([0x0C, 0x01, 0x20, 0x00, seq], 33)):
            rep = _poll_feature(dev, 0x0C, 33, 0.1, ok=lambda r: (
                r[2:4] == b"\x20\x00" and r[8:12] == b"M057" and r[15] == 0x25))
            if rep:
                got = _parse(rep, {"offset": 18, "state_index": 19,
                                   "states": _CHARGE_FULL, "strict": True})
                return got if rep[21] else None     # [21] 为 0：鼠标没醒
        time.sleep(0.03)
    return None


def _zowie_percent(mv: int) -> int:
    """鼠标只报电压，按它自己指示灯的分档折算，是估计值。"""
    points = ((4200, 100), (4000, 75), (3890, 50), (3760, 25), (3680, 10), (3500, 0))
    if mv >= points[0][0]:
        return 100
    for (hi, a), (lo, b) in zip(points, points[1:]):
        if mv >= lo:
            return round(b + (a - b) * (mv - lo) / (hi - lo))
    return 0


def _zowie(ifaces, prof, device):
    """命令和回复在两个集合上。只发三条查询，别的命令会让接收器重启并丢失配对。

    鼠标关机后接收器仍回旧电压，所以前后各问一次鼠标固件版本，0000 就是不在。
    """
    out = next((d for d in ifaces if d.usage_page == 0xFF03 and d.output_len == 16), None)
    back = next((d for d in ifaces if d.usage_page == 0xFF04 and d.input_len == 16
                 and out and _place(d).get("mi") == _place(out).get("mi")), None)
    if not back:
        return None
    tx, rx = device(out.path, write=True), None
    try:
        rx = device(back.path)
        rx.drain()

        def ask(command, mark):
            for _ in range(2):
                try:
                    tx.write_output(_pad([0x08, 0xB4, command], 16))
                except OSError:
                    return None
                rep = _wait(rx, back, b"", {"header": [0x09], "expect": {mark: 0xC8}},
                            16, 0.8)
                if rep:
                    return rep
            return None

        before = ask(0x25, 3)
        volts = before and any(before[1:3]) and ask(0x15, 4)
        after = volts and ask(0x25, 3)
        if not after or after[1:3] != before[1:3]:
            return None
        mv = (volts[1] << 8 | volts[2]) * 10
        return (_zowie_percent(mv), "unknown", volts) if 3000 <= mv <= 5000 else None
    finally:
        tx.close()
        if rx:
            rx.close()


def _rog_omni(ifaces, prof, device):
    """一个接收器可以配一把键盘和一只鼠标。两台都有时读键盘。"""
    def ask(page, request, size):
        d = next((d for d in ifaces if d.usage_page == page and d.input_len >= 64
                  and d.output_len >= 64), None)
        if not d:
            return None
        dev = device(d.path, write=True)
        try:
            dev.drain()
            req = _pad(request, d.output_len)
            return send(dev, req) and _wait(
                dev, d, req, {"header": request}, size, 0.9)
        finally:
            dev.close()

    pairs = ask(0xFF02, [0x01, 0xA0, 0x00], 13)
    reports = {pairs[i + 2] for i in (5, 9)[:pairs[3]]
               if any(pairs[i:i + 2])} if pairs else {2}
    if 2 in reports:
        rep = ask(0xFF00, [0x02, 0x12, 0x01], 14)
        level, charge, volts = 6, 9, 12
    elif 3 in reports:
        rep = ask(0xFF01, [0x03, 0x12, 0x07], 11)
        level, charge, volts = 5, 10, 8
    else:
        return None
    if not rep or rep[level] > 100:
        return None
    charging = rep[charge] == 1 if level == 6 else rep[charge] > 0
    if not rep[level] and not charging and not any(rep[volts:volts + 2]):
        return None     # 待机时接收器回一个全 0 的状态
    return rep[level], "charging" if charging else "discharging", rep


PROFILES += [
    {"name": "Logitech HID++", "vid": 0x046D, "pids": (), "page": 0xFF00,
     "usage": 0x0002, "frame": 20, "reader": _logitech},
    {"name": "Razer", "vid": 0x1532, "pids": (), "feature": 91, "reader": _razer},
    {"name": "MCHOSE A5 V3", "kind": "mouse", "vid": 0x3837, "pids": (),
     "page": 0xFF01, "feature": 65, "notify": True, "reader": _mchose_ost},
    {"name": "MCHOSE A7 Ultra", "kind": "mouse", "vid": 0x5253,
     "pids": (0x1020, 0x0011), "wired": {0x0011: 0x1020},
     "page": 0xFF01, "feature": 65, "reader": _mchose_ost},
    {"name": "EWEADN S9 Pro", "kind": "mouse", "vid": 0x372E, "pids": (0x103D,),
     "page": 0xFF00, "feature": 64, "reader": _eweadn_s9},
    {"name": "EWEADN A5 Pro", "kind": "mouse", "vid": 0x258A, "pids": (0x0138,),
     "page": 0xFF02, "usage": 0x0002, "feature": 520, "reader": _eweadn_a5},
    {"name": "Keychron M6", "kind": "mouse", "vid": 0x3434,
     "pids": (0xD03F, 0xD030, 0xD031), "wired": {0xD03F: 0xD030},
     "page": 0x008C, "usage": 0x0001, "reader": _keychron},
    {"name": "AULA SC580 SE", "kind": "mouse", "vid": 0x248D, "pids": (0x5B5F,),
     "page": 0xFF00, "usage": 0x0001, "feature": 33, "reader": _aula},
    {"name": "ZOWIE DW", "kind": "mouse", "vid": 0x04A5, "pids": (0x800A,),
     "group": True, "reader": _zowie},
    {"name": "ROG Omni", "vid": 0x0B05, "pids": (0x1ACE,), "group": True,
     "reader": _rog_omni},
]


# octans.py 要用上面的收发函数，所以只能在这里导入
from . import octans    # noqa: E402

PROFILES += octans.PROFILES


# ===========================================================================
# 对外接口
# ===========================================================================
def lookup(vid: int, pid: int, ifaces=None) -> list[dict]:
    """适配这台设备的协议。给出 ifaces 时，还要求有协议要找的 HID 集合。"""
    found = [p for p in PROFILES
             if p["vid"] == vid and (not p["pids"] or pid in p["pids"])]
    exact = [p for p in found if p["pids"]]
    if ifaces is None:
        return exact or found
    fit = [p for p in found if p.get("group") or any(_fits(d, p) for d in ifaces)]
    # 有专用协议就不用厂商通用的；但共用 ID 的条目产品名对不上时，说明不是那台设备
    if any("product" not in p or p in fit for p in exact):
        return [p for p in fit if p["pids"]]
    return [p for p in fit if not (exact and p.get("guess"))]


def supported(vid: int, pid: int, ifaces=None) -> bool:
    """确定支持。整厂通配只是可能支持，要读到一次才算。"""
    return any(not p.get("guess") for p in lookup(vid, pid, ifaces))


def wired_aliases() -> dict[str, str]:
    """有线直连的 VID:PID → 对应接收器的 VID:PID。"""
    return {f"{p['vid']:04X}:{a:04X}": f"{p['vid']:04X}:{b:04X}"
            for p in PROFILES for a, b in p.get("wired", {}).items()}


def read(ifaces: list, prof: dict, device) -> Optional[tuple]:
    """按一条协议读一次。device 是 HidDevice 类。"""
    if prof.get("group"):
        return prof["reader"](ifaces, prof, device)
    for d in ifaces:
        if not _fits(d, prof):
            continue
        dev = None
        try:
            dev = device(d.path, write=not prof.get("listen"))
            got = prof["reader"](d, prof, dev) if "reader" in prof else _query(
                d, prof, dev)
            if got:
                return (100, *got[1:]) if got[1] == "full" else got
        except OSError:
            pass
        finally:
            if dev is not None:
                dev.close()
    return None


# ===========================================================================
# XInput 手柄
# ===========================================================================
def read_xinput(vid: int, pid: int) -> Optional[tuple]:
    """Xbox 兼容手柄：系统只给四档电量，取每档的大致值。"""
    import ctypes
    try:
        dll = ctypes.WinDLL("XInput1_4.dll")
        details = dll[108]      # XInputGetCapabilitiesEx，未公开，能问出 VID:PID
    except (OSError, AttributeError):
        return None
    slots = []
    for slot in range(4):
        caps = (ctypes.c_ubyte * 64)()
        if details(1, slot, 0, caps) == 0:
            raw = bytes(caps)
            slots.append((slot, int.from_bytes(raw[20:22], "little"),
                          int.from_bytes(raw[22:24], "little")))
    mine = [s for s, v, p in slots if (v, p) == (vid, pid)]
    if not mine and vid == 0x045E and len(slots) == 1:
        mine = [slots[0][0]]    # Xbox 手柄的 HID 接口用的是虚拟 PID
    if len(mine) != 1:
        return None             # 两只同型号手柄分不清是哪只
    info = (ctypes.c_ubyte * 2)()
    if dll.XInputGetBatteryInformation(mine[0], 0, info) != 0:
        return None
    kind, level = info
    if kind not in (2, 3) or level > 3:
        return None             # 1 = 有线，不给电量
    return (5, 20, 50, 100)[level], "unknown", bytes(info)
