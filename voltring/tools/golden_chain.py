"""整台设备的读取顺序、用户学过的协议、类别识别、配置和状态变化的对照数据。"""
import json
import os
import random
import tempfile
import threading

import golden_env as env
import golden_replies as gr
from golden_env import app, backend, octans, vendors

PROFILES = vendors.PROFILES


def reading(r):
    return {"ok": r.ok, "level": r.level, "status": r.status, "source": r.source,
            "detail": r.detail, "name": r.name, "raw": bytes(r.raw).hex(), "present": r.present,
            "stale": r.stale, "vid": r.vid, "pid": r.pid, "usage_page": r.usage_page,
            "hid_known": r.hid_known, "kind": r.kind}


def chain(device, ifaces, script=None, config=None, audio=(), pads=(), battery=None):
    config = config or {}
    pads = None if pads is None else [list(p) for p in pads]
    env.enter(env.World(ifaces, script, config, audio, pads, battery))
    try:
        want = reading(backend.read_saved_device(device, [env.obj(d) for d in ifaces]))
        if want["detail"].startswith("读取失败"):
            want = "exc"
    except Exception:                           # noqa: BLE001
        want = "exc"
    return {"device": device, "ifaces": ifaces, "script": script or {}, "config": config,
            "audio": [list(a) for a in audio], "pads": pads, "battery": battery or {},
            "ops": env.ops(), "want": want, "config_after": env.WORLD.config}


def dev(vid, pid, name=""):
    return {"vid": vid, "pid": pid, "name": name}


def table_cases(rng):
    """表里每个 VID:PID 走一遍完整顺序。"""
    out, seen = [], set()
    for p in PROFILES:
        pids = p["pids"] or (0x1234,)
        for pid in pids:
            if (p["vid"], pid) in seen:
                continue
            seen.add((p["vid"], pid))
            ifaces, script = gr.scenario(p, pid, 60, 0)
            out.append(chain(dev(p["vid"], pid), ifaces, script))
    return out


def sleeping_cases(rng):
    """每种读取函数各一条：设备没应答、带名字、带保存过的协议。"""
    out, seen = [], set()
    for p in PROFILES:
        name = gr.reader_name(p)
        if (name, bool(p.get("guess"))) in seen:
            continue
        seen.add((name, bool(p.get("guess"))))
        pid = (p["pids"] or (0x1234,))[0]
        ifaces, script = gr.scenario(p, pid, 60, 0)
        key = f"{p['vid']:04X}:{pid:04X}"
        for config in ({}, {"protocols": {key: {"kind": "vendor"}}},
                       {"protocols": {key: {"kind": "standard"}}}):
            out.append(chain(dev(p["vid"], pid, "我的设备"), ifaces, {}, config))
        for state in (1, 2):
            ifaces2, script2 = gr.scenario(p, pid, 100, state)
            out.append(chain(dev(p["vid"], pid), ifaces2, script2))
        out.append(chain(dev(p["vid"], pid), [], {}))
        broken = {d["path"]: {"openfail": True} for d in ifaces}
        out.append(chain(dev(p["vid"], pid), ifaces, broken))
    # 设备明确说没有电量
    for p in PROFILES:
        name = gr.reader_name(p)
        if name not in ("_razer", "_keychron", "_logitech"):
            continue
        pid = (p["pids"] or (0x1234,))[0]
        ifaces, _ = gr.scenario(p, pid, 60, 0)
        path = ifaces[0]["path"]
        if name == "_razer":
            rep = gr.put(91, [], {1: 5, 2: 0x1F, 7: 7, 8: 0x80})
            queue = []
            for tx in (0x1F, 0x3F, 0xFF, 0x20):
                rep[2] = tx
                queue.append(bytes(rep).hex())
            script = {path: {"feature": queue}}
        elif name == "_keychron":
            rep = gr.put(21, [0x51, 0x06, 0, 0, 1, 2, 3, 4, 0, 0, 8, 50])
            script = {path: {"feature": [rep.hex()]}}
        else:
            ping = gr.put(20, [0x11, 1, 0x00, 0x1E, 4, 2, 0x5A]).hex()
            none = [gr.put(20, [0x11, 1, 0x00, 0x0E, 0]).hex()] * 2
            script = {path: {"read": [ping, *none]}}
        out.append(chain(dev(p["vid"], pid), ifaces, script))
        out.append(chain(dev(p["vid"], pid), ifaces, script,
                         {"protocols": {f"{p['vid']:04X}:{pid:04X}": {"kind": "vendor"}}}))
    return out


def standard_cases(rng):
    out = []
    vid, pid = 0x1111, 0x2222
    fields = ((6, 0x20), (0x0D, 0x3B), (0x85, 0x65), (6, 0x21), (1, 0x30))
    for _ in range(300):
        ifaces = [env.iface(vid, pid, 0x0001, 2, 8, 0, 0, "Pad Mouse", mi=0),
                  env.iface(vid, pid, 0xFF00, 1, 64, 64, rng.choice((0, 8, 65)), "", mi=1)]
        caps = []
        for _ in range(rng.randrange(3)):
            page, usage = rng.choice(fields)
            lo, hi = rng.choice(((0, 100), (0, 255), (0, 0), (10, 20), (0, 4), (100, 0), (0, 7)))
            value = rng.choice((None, 0, 1, 2, 3, 5, 50, 100, 101, 200, 255))
            caps.append([page, usage, rng.randrange(1, 9), lo, hi, value])
        rid_data = gr.put(8, [1, rng.randrange(256)]).hex()
        script = {ifaces[1]["path"]: {"caps": caps, "feature": [rid_data] * rng.randrange(3)}}
        if rng.random() < 0.1:
            script[ifaces[1]["path"]]["openfail"] = True
        config = rng.choice(({}, {"protocols": {"1111:2222": {"kind": "standard"}}}))
        out.append(chain(dev(vid, pid, rng.choice(("", "手柄"))), ifaces, script, config))
    return out


def alias_cases(rng):
    out = []
    for key, value in vendors.wired_aliases().items():
        vid, wired = (int(x, 16) for x in key.split(":"))
        receiver = int(value.split(":")[1], 16)
        p = next(p for p in PROFILES if p["vid"] == vid and wired in p["pids"]) \
            if any(p["vid"] == vid and wired in p["pids"] for p in PROFILES) else None
        if p is None:
            continue
        ifaces, script = gr.scenario(p, wired, 80, 0)
        out.append(chain(dev(vid, receiver), ifaces, script))
        out.append(chain(dev(vid, receiver, "鼠标"), ifaces, {}))
    # 配置里自己加的别名，包括写得不规范的
    p = PROFILES[0]
    ifaces, script = gr.scenario(p, p["pids"][0], 80, 0)
    wired = f"{p['vid']:04X}:{p['pids'][0]:04X}"
    for src, dst in ((wired, "AAAA:BBBB"), (wired.lower(), " aaaa : bbbb "),
                     ("0x" + wired.replace(":", ":0x"), "AAAA:BBBB"), ("junk", "AAAA:BBBB"),
                     (wired, "AAAA"), (wired, 5), (wired.replace(":", "_:"), "AAAA:BBBB")):
        config = {"aliases": {src: dst}}
        out.append(chain(dev(0xAAAA, 0xBBBB), ifaces, script, config))
    out.append(chain(dev(0xAAAA, 0xBBBB), ifaces, script, {"aliases": []}))
    return out


def xinput_cases(rng):
    out = []
    for i in range(300):
        vid, pid = rng.choice(((0x045E, 0x028E), (0x045E, 0x02FF), (0x2DC8, 0x3106), (0x1111, 1)))
        path = f"\\\\?\\hid#vid_{vid:04x}&pid_{pid:04x}&{rng.choice(('ig_00', 'IG_01', 'mi_00'))}#x#{{g}}"
        ifaces = [env.iface(vid, pid, 1, rng.choice((4, 5)), 16, 0, 0, "Controller", path=path)]
        pads = None if i % 23 == 0 else [
            (slot, rng.choice((vid, vid, 0x045E)), rng.choice((pid, pid, 0x02FF)))
            for slot in rng.sample(range(4), rng.randrange(3))]
        battery = {str(s): [rng.randrange(5), rng.randrange(5)] for s in range(4)
                   if rng.random() < 0.85}
        out.append(chain(dev(vid, pid), ifaces, {}, {}, (), pads, battery))
    return out


def user_ifaces():
    vid, pid = 0x1A2B, 0x3C4D
    return vid, pid, [
        env.iface(vid, pid, 0x0001, 2, 8, 0, 0, "Learn Mouse", mi=0),
        env.iface(vid, pid, 0xFF00, 1, 33, 33, 9, "", mi=1, col=1),
        env.iface(vid, pid, 0xFF01, 1, 64, 0, 65, "", mi=1, col=2),
        env.iface(vid, pid, 0xFF02, 1, 20, 20, 0, "", mi=2),
    ]


def learned_cases(rng):
    """新旧两种抓包协议，随机组合，包括缺字段和类型不对的。"""
    out = []
    vid, pid, ifaces = user_ifaces()
    key = f"{vid:04X}:{pid:04X}"
    for i in range(1500):
        via = rng.choice(("input", "input", "feature", "get_input", "bogus" if i % 7 == 0 else "input"))
        rid = rng.choice((0, 1, 2, 4, 5))
        offset = rng.choice((0, 1, 2, 3, 6, -1, 40, 70))
        match = rng.choice(({}, {"1": 0xAA}, {"1": 0xAA, "2": 1}, {"-1": 0}, {"200": 1}))
        reply = {"via": via, "rid": rid, "mi": rng.choice((0, 1, 2, 3)), "offset": offset,
                 "match": match}
        steps = []
        for _ in range(rng.choice((0, 1, 1, 2, 3))):
            data = rng.choice(("04 01 02", "0401020000", "01aa", "05", "02 00", "", "zz",
                               "040", "04AA01"))
            steps.append({"via": rng.choice(("write", "set_output", "set_feature")),
                          "mi": rng.choice((0, 1, 2, 3)), "data": data})
        proto = {"v": 2, "kind": "captured", "reply": reply, "steps": steps}
        if rng.random() < 0.3:
            proto["invert"] = rng.choice((True, False, 0, 1, ""))
        if i % 11 == 0:
            where = rng.choice((proto, reply, steps[0] if steps else proto))
            where.pop(rng.choice(list(where)), None)
        if i % 13 == 5:
            if rng.random() < 0.5:
                proto = {"kind": "captured", "offset": rng.choice((2, "3", 0, -1, 1.5, "x", None)),
                         "request": "04 01 02"}
        if i % 3 == 1:
            proto = {"offset": rng.choice((1, 2, 5, 40, "2")),
                     rng.choice(("request", "requests")): rng.choice(
                         ("04 01 02", "0401", "04", "zz 11", "", 1234, ["04 01", "zz", "05 00 00"],
                          ["02" + " 00" * 25], None))}
            if rng.random() < 0.3:
                proto["invert"] = True
        script = {}
        for d in ifaces:
            reps = []
            for _ in range(rng.randrange(4)):
                r = gr.make(rng.choice((2, 8, 20, 33, 64)))
                r[0] = rng.choice((rid, rid, rid, 0, 4))
                if len(r) > 1:
                    r[1] = rng.choice((0xAA, 0xAA, 1, 0))
                for j in range(2, len(r)):
                    r[j] = rng.choice((0, 0, 1, 30, 77, 100, 101, 200))
                if rng.random() < 0.1 and steps:       # 回显
                    try:
                        r = bytearray.fromhex(steps[-1]["data"]) + bytes(20)
                    except (ValueError, KeyError):
                        pass
                if r:
                    reps.append(bytes(r).hex())
            ids = [[], [], []]
            if rng.random() < 0.5:
                ids = [rng.choice(([], [0], [rid], [1, 2], [4, 5])) for _ in range(3)]
            entry = {"read": reps, "feature": list(reps), "getin": list(reps), "ids": ids,
                     "stale": reps[:rng.randrange(2)]}
            for flag in ("openfail", "nowrite", "nooutput", "nofeature"):
                if rng.random() < 0.04:
                    entry[flag] = True
            script[d["path"]] = entry
        config = {"protocols": {key: proto}}
        if i % 97 == 0:
            config = {"protocols": {key: rng.choice((None, 5, "x", [], {}))}}
        out.append(chain(dev(vid, pid, "学过的"), ifaces, script, config))
    return out


def kind_cases(rng):
    names = ("", "USB Receiver", "Wireless Mouse", "游戏耳机", "机械键盘", "2.4G Keyboard Mouse",
             "Xbox Controller", "HEADSET", "耳麦手柄", "DualSense Wireless Controller", "Earbuds",
             "摇杆", "接收器 鼠标", "Gaming Joystick", "x")
    ids = sorted({(p["vid"], x) for p in PROFILES for x in p["pids"]})
    brands = sorted({p["vid"] for p in PROFILES if not p["pids"]})
    out = []
    for i in range(3000):
        if i % 3 == 0:
            vid, pid = rng.choice(ids)
        elif i % 3 == 1:
            vid, pid = rng.choice(brands), rng.randrange(65536)
        else:
            vid, pid = 0x1111, rng.randrange(4)
        ifaces = []
        for _ in range(rng.choice((0, 1, 1, 2, 3))):
            ifaces.append(env.iface(
                vid, pid, rng.choice((1, 1, 0x0B, 0x0C, 0xFF00, 0xFF01, 0xFF02, 0xFF60)),
                rng.choice((0, 1, 2, 4, 5, 6)), rng.choice((8, 64, 65, 33, 17)),
                rng.choice((0, 64, 65, 33, 17)), rng.choice((0, 8, 65)),
                rng.choice(names), mi=rng.randrange(3), col=rng.choice((None, 1, 2))))
        audio = [(vid, pid)] if rng.random() < 0.2 else []
        name = rng.choice(names)
        env.enter(env.World(ifaces, audio=audio))
        want = backend.device_kind(vid, pid, name, [env.obj(d) for d in ifaces])
        out.append({"vid": vid, "pid": pid, "name": name, "ifaces": ifaces,
                    "audio": [list(a) for a in audio], "want": want})
    return out


GOOD = ('{"devices":[{"vid":1,"pid":2,"name":"甲","extra":[1]},{"vid":"3","pid":4.9},'
        '{"vid":"x","pid":1},{"pid":1},{"vid":5,"pid":6,"kind":"mouse"},'
        '{"vid":7,"pid":8,"kind":"toaster","name":null},{"vid":true,"pid":" 1_0 "},5,"no",'
        '{"vid":9,"pid":10,"name":12}],"interval":"120","unknown":{"b":1,"a":[null,2.5]}}')


def config_cases(rng):
    """读配置：坏文件、备份、BOM、缺字段、多字段、各种类型的 interval。"""
    texts = {"good": GOOD, "bom": "\ufeff" + GOOD, "broken": '{"devices":[', "list": "[1,2]",
             "empty": "", "min": "{}", "bak": '{"interval":300,"from":"bak"}',
             "old": '{"interval":9999,"from":"old"}', "nodev": '{"devices":{"vid":1}}'}
    layouts = [{}, {"config.json": "good"}, {"config.json": "bom"}, {"config.json": "min"},
               {"config.json": "nodev"}, {"config.json": "broken"}, {"config.json": "list"},
               {"config.json": "broken", "config.json.bak": "bak"},
               {"config.json": "empty", "config.json.bak": "broken", "config.json.old": "old"},
               {"config.json.bak": "bak", "config.json.old": "old"},
               {"config.json.old": "old"}, {"config.json": "good", "config.json.bak": "bak"}]
    for interval in ("30", "29", "1801", '"45"', '" 90 "', '"1.5"', "null", "true", "75.9",
                     "[]", '"abc"', "-5"):
        texts["i" + interval] = '{"interval":%s}' % interval
        layouts.append({"config.json": "i" + interval})
    out = []
    old_appdata = os.environ["APPDATA"]
    patched = backend.load_config
    backend.load_config = env.ORIG_LOAD_CONFIG
    try:
        for layout in layouts:
            files = {name: texts[k] for name, k in layout.items()}
            os.environ["APPDATA"] = tempfile.mkdtemp(prefix="voltring_cfg_", dir=env.TMP)
            folder = os.path.join(os.environ["APPDATA"], "BatteryTray")
            os.makedirs(folder)
            for name, text in files.items():
                with open(os.path.join(folder, name), "w", encoding="utf-8") as f:
                    f.write(text)
            cfg = backend.load_config()
            out.append({"files": files, "want": {
                "config": cfg, "devices": backend.load_saved_devices(),
                "interval": backend.clamp_interval(cfg.get("interval", 60))}})
    finally:
        os.environ["APPDATA"] = old_appdata
        backend.load_config = patched
    return out


class Recorder:
    def __init__(self):
        self.notices = []

    def notify(self, key, text):
        self.notices.append([key, text])

    def post(self, msg):
        pass


def new_app(config):
    a = app.App.__new__(app.App)
    a.devices = backend.load_saved_devices()
    a.tray, a.on_change, a._lock = Recorder(), lambda: None, threading.RLock()
    a._charging, a._refreshing, a._again = set(), False, False
    a.pending_adds, a.booting = [], False
    a._prime()
    return a


def state_cases(rng):
    """一串读数进来之后：上次电量、充电判断、充满通知、热插拔。"""
    out = []
    ignored = backend.ignored_ids
    backend.ignored_ids = lambda: {(v, p) for v in (1, 5, 9) for p in range(12)}
    try:
        for case in range(250):
            devices = [{"vid": 1, "pid": 2, "name": "鼠标"}, {"vid": 5, "pid": 6, "name": ""}]
            if case % 3 == 0:
                devices[1]["kind"] = "gamepad"
            last = {}
            for d in devices:
                if rng.random() < 0.6:
                    item = {"level": rng.choice((100, 100, 80, 50, "40", "x", None, 97)),
                            "ts": rng.choice((1_700_000_000.0, 1_799_999_000, "1700000100")),
                            "name": "旧名", "source": rng.choice(("厂商协议", "有线别名 · x", "")),
                            "status": rng.choice(("charging", "discharging", "full", "unknown")),
                            "vid": d["vid"], "pid": d["pid"],
                            "usage_page": rng.choice((0xFF00, None, 0)),
                            "hid_known": rng.choice((True, False, 1)), "kind": "mouse"}
                    for drop in rng.sample(list(item), rng.choice((0, 0, 0, 1, 2))):
                        del item[drop]
                    last[backend.device_key(d["vid"], d["pid"])] = item
            config = {"devices": devices, "last": last, "keep": 1}
            wired = [[1, 9]] if case % 2 else []
            if wired:
                config["aliases"] = {"0001:0009": "0001:0002"}
            present = [env.iface(1, 2)] if rng.random() < 0.7 else []
            env.enter(env.World(present, config=config))
            a = new_app(config)
            steps = [{"op": "prime", "present": [[d["vid"], d["pid"]] for d in present]}]

            def snap():
                # 没读到电量时的时间是真实时刻，写成空值，生成结果才能复现
                return {k: dict(reading(r), ts=r.ts if r.ok else None) for k, r in a.snapshot().items()}
            steps[0]["readings"] = snap()
            for _ in range(rng.randrange(3, 14)):
                roll = rng.random()
                if roll < 0.75:
                    d = rng.choice(devices)
                    key = backend.device_key(d["vid"], d["pid"])
                    ok = rng.random() < 0.75
                    r = backend.Reading(
                        ok=ok, level=rng.choice((100, 100, 99, 97, 96, 60, 45, 25, 5)) if ok else None,
                        status=rng.choice(("discharging", "charging", "full", "unknown")) if ok
                        else rng.choice(("asleep", "unplugged", "unknown_proto", "charging")),
                        source=rng.choice(("厂商协议 · a", "有线别名 · 厂商协议 · a", "抓包协议")),
                        detail=rng.choice(("设备休眠", "未连接", "回复 01")), name=d["name"] or key,
                        ts=rng.choice((1_800_000_100.25, 1_800_003_700.0)), vid=d["vid"], pid=d["pid"],
                        usage_page=0xFF00, hid_known=True, kind=rng.choice(("", "mouse", "headset")))
                    step = {"op": "publish", "key": key, "in": dict(reading(r), ts=r.ts)}
                    a.tray.notices = []
                    a._publish(key, r)
                    step["notices"] = a.tray.notices
                elif roll < 0.85 and a.tray.notices:
                    key = a.tray.notices[0][0]
                    a.notified(key)
                    step = {"op": "notified", "key": key}
                else:
                    now = rng.sample(([1, 2], [5, 6], [1, 9], [9, 9]), rng.randrange(4))
                    env.WORLD.ifaces = [env.iface(v, p) for v, p in now]
                    calls = []
                    a.refresh = lambda: calls.append(1)
                    a._hotplug()
                    step = {"op": "hotplug", "present": now, "refresh": bool(calls)}
                step["readings"] = snap()
                steps.append(step)
            out.append({"config": config, "steps": steps, "config_after": env.WORLD.config})
    finally:
        backend.ignored_ids = ignored
    return out


def edit_world():
    """操作序列里会出现的接口：已添加的几台，和几种插上来的新设备。"""
    plain = [env.iface(v, p) for v, p in ((1, 2), (5, 6), (7, 8), (0x1111, 3))]
    unsupported = env.iface(9, 0xA, product="神秘设备")
    standard = env.iface(9, 0xB, page=0x01, usage=0x06, feat=8, product="USB Keyboard")
    ignored = env.iface(9, 0xC, product="忽略我")
    wired = env.iface(1, 9, product="有线鼠标")
    nameless = env.iface(9, 0xD, page=0x01, usage=0x02)
    p = next(p for p in PROFILES if p["pids"])
    table = gr.iface_for(p, p["pids"][0])
    script = {standard["path"]: {"caps": [[0x85, 0x65, 1, 0, 100, 64]],
                                 "feature": ["0140000000000000"] * 60}}
    return plain + [unsupported, standard, ignored, wired, nameless, table], script


def edit_cases():
    """改名、删除、换图标、改间隔、插拔、回答询问的随机序列，交给真实的 App 执行。"""
    # 单独的随机数发生器：不能打乱其他对照数据
    rng = random.Random(20270102)
    pool, script = edit_world()
    out = []
    for case in range(320):
        added = rng.sample([(1, 2, "鼠标"), (5, 6, ""), (7, 8, "键盘"), (0x1111, 3, "手柄")],
                           rng.choice((0, 1, 2, 2, 3, 4)))
        devices = [{"vid": v, "pid": p, "name": n} for v, p, n in added]
        for d in devices:
            if rng.random() < 0.3:
                d["kind"] = rng.choice(backend.KINDS)
        config = {"keep": {"z": 1, "a": 2}, "devices": devices}
        ids = [f"{d['vid']:04X}:{d['pid']:04X}" for d in devices] + ["0003:0004"]
        keys = [backend.device_key(d["vid"], d["pid"]) for d in devices] + ["x00030004"]
        if rng.random() < 0.7:
            config["protocols"] = {i: {"kind": "standard"} for i in ids if rng.random() < 0.6}
            config["learning"] = {i: {"kind": "captured"} for i in ids if rng.random() < 0.4}
            config["last"] = {k: {"level": rng.choice((100, 80, 30)), "ts": 1_700_000_000.0,
                                  "name": "旧", "source": "厂商协议", "status": "discharging",
                                  "vid": 1, "pid": 2, "usage_page": 0, "hid_known": True,
                                  "kind": rng.choice(("mouse", "headset", ""))}
                              for k in keys if rng.random() < 0.6}
            config["names"] = {k: "备注" for k in keys if rng.random() < 0.3}
        if rng.random() < 0.5:
            config["ignored"] = ["0009:000C"] + (["0009:000A"] if rng.random() < 0.2 else [])
        if rng.random() < 0.3:
            config["aliases"] = {"0001:0009": "0001:0002"}
        if rng.random() < 0.5:
            config["interval"] = rng.choice((30, 300, 5, "600", 99999))
        present = [d for d in pool if rng.random() < 0.3]
        env.enter(env.World(present, script, config))
        a = new_app(config)
        a.wake, a.show_key, a.on_show = threading.Event(), None, lambda key: None
        a.interval = backend.clamp_interval(config.get("interval", 60))
        asked = []
        a.refresh = lambda: asked.append(1)

        def state():
            return {"readings": {k: dict(reading(r), ts=r.ts if r.ok else None)
                                 for k, r in a.snapshot().items()},
                    "pending": [dict(p) for p in a.pending_adds],
                    "config": json.loads(json.dumps(env.WORLD.config))}

        steps = []
        start = {"present": present, "readings": state()["readings"]}
        for _ in range(rng.randrange(6, 16)):
            asked.clear()
            a.tray.notices = []
            mine = [backend.device_key(d["vid"], d["pid"]) for d in a.devices]
            key = rng.choice(mine) if mine and rng.random() < 0.9 else rng.choice(keys)
            roll = rng.random()
            if roll < 0.30:
                now = [d for d in pool if rng.random() < rng.choice((0.15, 0.4, 0.7))]
                env.WORLD.ifaces = now
                env.WORLD.index = {d["path"]: i for i, d in enumerate(now)}
                a._hotplug()
                step = {"op": "hotplug", "ifaces": now}
            elif roll < 0.45 and a.pending_adds:
                item, add = a.pending_adds[0], rng.random() < 0.6
                # 询问页的 _answer：先从列表拿掉，再决定加不加
                a.pending_adds.remove(item)
                if add:
                    a.add_device(item["vid"], item["pid"], item["name"])
                step = {"op": "answer", "vid": item["vid"], "pid": item["pid"], "add": add}
            elif roll < 0.55:
                name = rng.choice(("新名字", "  两边空格 ", "", "   ", "Mouse 耳机", "a" * 40))
                a.rename_device(key, name)
                step = {"op": "rename", "key": key, "name": name}
            elif roll < 0.65:
                kind = rng.choice(("", "", *backend.KINDS))
                a.set_kind(key, kind)
                step = {"op": "kind", "key": key, "kind": kind}
            elif roll < 0.73:
                a.remove_device(key)
                step = {"op": "remove", "key": key}
            elif roll < 0.78:
                seconds = rng.choice((30, 60, 120, 300, 600, 1800, 5, 99999))
                a.set_interval(seconds)
                step = {"op": "interval", "seconds": seconds}
            else:
                d = next((d for d in a.devices
                          if backend.device_key(d["vid"], d["pid"]) == key), None)
                ok = rng.random() < 0.75
                vid, pid = (d["vid"], d["pid"]) if d else (1, 2)
                r = backend.Reading(
                    ok=ok, level=rng.choice((100, 99, 96, 60, 25)) if ok else None,
                    status=rng.choice(("discharging", "charging")) if ok
                    else rng.choice(("asleep", "unplugged", "unknown_proto")),
                    source=rng.choice(("厂商协议 · a", "有线别名 · 厂商协议 · a")),
                    detail="设备休眠", name=(d and d["name"]) or key, ts=1_800_000_100.25,
                    vid=vid, pid=pid, usage_page=0xFF00, hid_known=True,
                    kind=rng.choice(("", "mouse")))
                step = {"op": "publish", "key": key, "in": dict(reading(r), ts=r.ts)}
                a._publish(key, r)
                if a.tray.notices and rng.random() < 0.5:
                    a.notified(a.tray.notices[0][0])
                    step["notified"] = True
            step.update(state(), refresh=bool(asked), notices=a.tray.notices)
            steps.append(step)
        out.append({"config": config, "script": script, "ifaces": present, "start": start,
                    "steps": steps})
    return out


def build(rng):
    return {
        "table": table_cases(rng),
        "sleeping": sleeping_cases(rng),
        "standard": standard_cases(rng),
        "alias": alias_cases(rng),
        "xinput": xinput_cases(rng),
        "learned": learned_cases(rng),
        "kind": kind_cases(rng),
        "config": config_cases(rng),
        "state": state_cases(rng),
        "edits": edit_cases(),
    }
