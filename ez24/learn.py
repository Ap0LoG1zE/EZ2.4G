"""从抓到的请求和回复里学出电量协议。

思路：厂商软件发一条请求，设备随后回一条；电量就在某条回复的某个字节里。
先列出所有可能（请求、回复、位置），再逐个向设备重放，能读回同样电量的才算数。
剩下不止一个时，记住它们，等电量变化后再抓一次取交集。
"""
from __future__ import annotations

import dataclasses
import json
import time

from . import backend as be

REPLY_WINDOW = 1.0      # 请求发出后多久之内的回复算数（秒）
MAX_STEPS = 8           # 需要先握手的设备，最多往前重放几条
MAX_GROUPS = 40
BUDGET = 30.0           # 回读验证的总时间上限（秒）


@dataclasses.dataclass
class Group:
    """同一个电量位置，和可能触发这条回复的几种发送方式。"""
    key: tuple          # 通道、接口、报告编号、命令字节、位置、是否取反
    score: float
    tries: list         # [(steps, reply)]
    count: int = 1


def _steps(outs: list[dict]) -> list[dict]:
    return [{"via": e["via"], "mi": e["mi"], "data": e["data"].hex(" ")} for e in outs]


def _reply(ev: dict, off: int, req: bytes) -> dict:
    """回复的特征：和请求相同的命令字节；没有的话就认第 1 字节。"""
    d = ev["data"]
    match = {str(p): d[p] for p in range(1, min(off, 6))
             if p < len(req) and d[p] == req[p] and d[p]}
    if not match and off > 1:
        match = {"1": d[1]}
    return {"via": ev["via"], "mi": ev["mi"], "rid": d[0], "offset": off,
            "match": match}


def find_groups(events: list[dict], level: int) -> list[Group]:
    """列出所有可能的电量位置，最像的排前面。"""
    groups: dict[tuple, Group] = {}
    outs: list[dict] = []
    for ev in events:
        if ev["io"] == "out":
            outs = [e for e in outs if e["data"] != ev["data"]][-MAX_STEPS + 1:] + [ev]
            continue
        d = ev["data"]
        recent = [e for e in reversed(outs) if ev["t"] - e["t"] <= REPLY_WINDOW]
        if any(e["data"].rstrip(b"\0") == d.rstrip(b"\0") for e in recent):
            continue        # 请求的回显
        for off in range(1, len(d)):
            direct = d[off] == level
            if not direct and not (100 - level >= 5 and d[off] == 100 - level):
                continue
            key = (ev["via"], ev["mi"], d[0], d[1] if off > 1 else None, off, not direct)
            tries = [([e], _reply(ev, off, e["data"])) for e in recent[:3]]
            if len(recent) > 1:
                # 单发不灵时，按原顺序重放前几条（有的设备要先握手）
                tries += [(recent[:n][::-1], _reply(ev, off, recent[0]["data"]))
                          for n in (2, MAX_STEPS) if n <= len(recent) or n > 2]
            if ev["via"] != "input" or not recent:
                tries.append(([], _reply(ev, off, b"")))
            g = groups.get(key)
            if g:
                g.count += 1
                if len(g.tries) < 12:
                    g.tries += [t for t in ((_steps(a), b) for a, b in tries)
                                if t not in g.tries]
                continue
            score = 0.0
            score += 3 if (ev.get("page") or 0) >= 0xFF00 else 0
            score += 2 if recent and tries[0][1]["match"] and d[1:2] == \
                recent[0]["data"][1:2] else 0
            score -= 2 if not recent else 0
            score -= 6 if not direct else 0
            # 请求里同一位置也是这个数，多半是回显的参数
            score -= 4 if recent and recent[0]["data"][off:off + 1] == d[off:off + 1] else 0
            groups[key] = Group(key, score, [(_steps(a), b) for a, b in tries])
    ranked = sorted(groups.values(), key=lambda g: (-g.score, -min(g.count, 3), g.key[4]))
    return ranked[:MAX_GROUPS]


@dataclasses.dataclass
class Result:
    state: str          # learned / ambiguous / none / silent / mismatch / quiet / foreign
    message: str
    proto: dict | None = None
    shown: int | None = None


def _verify(groups: list[Group], ifaces: list, level: int):
    """逐个重放。返回（能读回这个电量的位置, 有没有收到过应答）。"""
    good, answered = [], False
    seen: dict[str, bytes | None] = {}
    end = time.monotonic() + BUDGET
    for g in groups:
        for steps, reply in g.tries:
            if time.monotonic() > end:
                return good, answered
            what = json.dumps([steps, dict(reply, offset=0)], sort_keys=True)
            if what not in seen:
                seen[what] = be.exchange(ifaces, steps, reply, 0.8 if steps else 3.0)
            rep = seen[what]
            if rep is None or len(rep) <= reply["offset"]:
                continue
            answered = True
            raw = rep[reply["offset"]]
            value = 100 - raw if g.key[5] else raw
            if abs(value - level) <= 2:
                good.append((g, {"steps": steps, "reply": reply, "invert": g.key[5]},
                             value))
                break
    return good, answered


def _narrow(good: list) -> list:
    """能直接排除的先排除：有正向的就不要取反的，有更像的就不要回显参数。"""
    direct = [x for x in good if not x[0].key[5]]
    good = direct or good
    best = max((x[0].score for x in good), default=0)
    return [x for x in good if x[0].score > best - 4]


def learn(vid: int, pid: int, capture: dict, level: int) -> Result:
    events = capture["events"]
    outs = sum(e["io"] == "out" for e in events)
    ins = len(events) - outs
    if not 1 <= level <= 100:
        return Result("none", "电量要在 1 到 100 之间")
    if not ins:
        if capture.get("foreign"):
            return Result("foreign", "厂商软件没有用 HID 和设备通信，暂时不支持这台设备")
        return Result("quiet", "没有抓到厂商软件和设备的通信。请先彻底退出厂商软件"
                      "（包括托盘图标），开始抓包后再打开它")
    groups = find_groups(events, level)
    if not groups:
        return Result("none", f"抓到 {outs} 条请求、{ins} 条回复，但都没有 {level} 这个数。"
                      "请核对电量；也可能这台设备只上报电压或格数")
    name = f"{vid:04X}:{pid:04X}"
    ifaces = be.enumerate_hid({(vid, pid)})
    good, answered = _verify(groups, ifaces, level)
    if not good:
        if answered:
            return Result("mismatch", f"设备有应答，但读回的不是 {level}%。"
                          "请核对厂商软件现在的电量，再点“确定”")
        return Result("silent", "设备没有应答，可能睡着了。动一下设备，再点“确定”")
    good = _narrow(good)
    learning = be.load_config().get("learning")
    before = learning.get(name) if isinstance(learning, dict) else None
    if before and before.get("level") != level:
        old = {tuple(k) for k in before.get("keys", [])}
        good = [x for x in good if x[0].key in old] or good
    if len(good) == 1:
        _group, proto, value = good[0]
        be.save_user_protocol(vid, pid, proto)
        be.forget_last(vid, pid)
        return Result("learned", f"学会了，回读电量 {value}%", proto, value)
    keys = [list(x[0].key) for x in good]

    def remember(cfg):
        if not isinstance(cfg.get("learning"), dict):
            cfg["learning"] = {}
        # 同一个电量重复抓，不要覆盖成更宽的范围
        cfg["learning"][name] = {"level": level, "keys": keys}

    be.update_config(remember)
    return Result("ambiguous", f"有 {len(good)} 个位置都是 {level}，已经记住。"
                  "等电量变化后再抓一次就能确定，可以先关掉这里")
