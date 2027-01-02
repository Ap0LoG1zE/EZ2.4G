"""用 Python 版生成对照数据 tests/golden.json；Rust 的 cargo test 逐条比较。

运行：PYTHONUTF8=1 python -B tools/golden.py
覆盖不全（有协议条目或解析函数没读出过电量）时直接报错。
"""
import json
import os
import random
import re

import golden_env as env
import golden_replies as gr
from golden_env import backend, octans, vendors

RNG = random.Random(20270101)
OUT = os.path.join(os.path.dirname(__file__), "..", "tests", "golden.json")
PROFILES = vendors.PROFILES
RANDOM = 200


def result_of(got):
    if got is None:
        return None
    return [got[0], got[1], got[2].hex()]


def run_read(index, ifaces, script, config=None):
    """只跑一条协议。"""
    env.enter(env.World(ifaces, script))
    p = PROFILES[index]
    try:
        got = result_of(vendors.read([env.obj(d) for d in ifaces], p, env.FakeDevice))
    except vendors.NoBattery as e:
        got = {"nobattery": str(e)}
    except IndexError:
        got = "short"
    except Exception as e:                      # noqa: BLE001
        got = "io" if isinstance(e, OSError) else "bad"
    return {"p": index, "ifaces": ifaces, "script": script, "ops": env.ops(), "want": got}


def pids_of(p):
    if p["pids"]:
        return list(p["pids"])
    for pid in (0x1234, 0x0F1C, 0x2468):
        if (p["vid"], pid) not in octans._NO_GUESS:
            return [pid]
    raise ValueError("no pid")


def got_level(case):
    want = case["want"]
    return isinstance(want, list) and (want[0] is not None or want[1] == "charging")


def parser_key(f):
    extra = [x.hex() if isinstance(x, bytes) else x for x in gr.cells(f) if not callable(x)]
    inner = [c for x in gr.cells(f) if callable(x) for c in gr.cells(x)]
    return f"{f.__qualname__}:{f.__code__.co_firstlineno}:{extra}{inner}"


def parsers_of(p):
    out = []
    if "parse" in p:
        out.append(("parse", p["parse"]))
    if "link" in p:
        out.append(("link", p["link"][1]))
    if isinstance(p.get("charge"), tuple):
        out.append(("charge", p["charge"][1]))
    return out


def read_cases():
    cases, level_rows, level_pids, failed = [], set(), set(), []
    for index, p in enumerate(PROFILES):
        for n, pid in enumerate(pids_of(p)):
            level = RNG.choice((5, 25, 50, 75, 100)) if n else 75
            ifaces, script = gr.scenario(p, pid, level, 0)
            case = run_read(index, ifaces, script)
            cases.append(case)
            if got_level(case):
                level_rows.add(index)
                level_pids.add((index, pid))
            else:
                failed.append((index, p["name"], f"{pid:04X}", gr.reader_name(p), case["want"]))
        # 充电、充满、没有应答、写不进去、打不开
        pid = pids_of(p)[0]
        for level, state in ((100, 1), (100, 2), (1, 0)):
            cases.append(run_read(index, *gr.scenario(p, pid, level, state)))
        ifaces, _ = gr.scenario(p, pid, 50, 0)
        cases.append(run_read(index, ifaces, {}))
        cases.append(run_read(index, ifaces, {d["path"]: {"nowrite": True, "nooutput": True,
                                                         "nofeature": True} for d in ifaces}))
        cases.append(run_read(index, ifaces, {d["path"]: {"openfail": True} for d in ifaces}))
    if failed:
        raise SystemExit(f"{len(failed)} 个条目没读出电量，前 40 个：\n" +
                         "\n".join(map(str, failed[:40])))
    return cases, level_rows, level_pids


def mutate(reply):
    """保留开头，改后面的内容；有时截短。"""
    r = bytearray(reply)
    keep = RNG.choice((1, 2, 2, 3))
    body = range(keep, len(r))
    mode = RNG.randrange(6)
    if mode == 0:
        for i in body:
            r[i] = RNG.randrange(256)
    elif mode in (1, 2, 3):
        # 只改前面用得到的少数几个字节
        span = list(range(keep, min(len(r), 30)))
        for i in RNG.sample(span, min(len(span), RNG.randint(1, 4))):
            r[i] = RNG.choice((0, 1, 2, 3, 4, 5, 10, 11, 20, 25, 99, 100, 101, 127, 128, 129,
                               200, 228, 254, 255, RNG.randrange(256)))
    elif mode == 4:
        for i in body:
            r[i] = RNG.choice((0, 0, 0, 1, 2, RNG.randrange(256)))
    else:
        i = RNG.randrange(keep, len(r)) if len(r) > keep else 0
        r[i] ^= 1 << RNG.randrange(8)
    return r


def call_parser(f, reply, d):
    try:
        got = f(reply, d) if f.__code__.co_argcount == 2 else f(reply)
    except IndexError:
        return "short"
    except (ValueError, KeyError, ZeroDivisionError):
        return "bad"
    if got is None:
        return None
    if got is octans.OFF:
        return "off"
    if isinstance(got, bool):
        return {"link": got}
    if isinstance(got, str):
        return {"state": got}
    return [got[0], got[1]]


def parser_cases():
    """每个解析函数单独对照：正常值、边界、截短、校验错、随机内容。"""
    seen, out, missing = {}, [], []
    for index, p in enumerate(PROFILES):
        for which, f in parsers_of(p):
            seen.setdefault(parser_key(f), (index, which, f, p))
    for key, (index, which, f, p) in seen.items():
        cases, read_level = [], False
        users = [(i, q) for i, q in enumerate(PROFILES)
                 if any(parser_key(g) == key for _, g in parsers_of(q))]
        # 有些解析按 PID 或产品名分支：挑几个不同的
        picks, pids = [], set()
        for i, q in users:
            for pid in pids_of(q):
                if pid not in pids:
                    pids.add(pid)
                    picks.append((q, pid))
        RNG.shuffle(picks)
        first = [(p, pids_of(p)[0])]
        chosen = first + picks[:12]
        for q, pid in chosen:
            if reader_name(q) in ("_zowie", "_rog_omni"):
                continue
            d = gr.iface_for(q, pid)
            o = env.obj(d)
            n = d["input_len"] or d["feature_len"]
            good = []
            for level, state in ((75, 0), (0, 0), (100, 0), (100, 1), (100, 2), (1, 0), (50, 1),
                                 (101, 0), (255, 0)):
                if level > 250 and f.__name__ in ("_corsair", "<lambda>"):
                    level = 101
                try:
                    good.append(bytes(gr.parser_reply(f, q, o, level, state, max(n, 20))))
                except (ValueError, StopIteration):
                    pass
            d_index = len(out_ifaces)
            out_ifaces.append(d)
            for r in good:
                got = call_parser(f, r, o)
                read_level |= isinstance(got, list) or which != "parse" and got is not None
                cases.append([d_index, r.hex(), got])
            base = good[0]
            for cut in range(0, min(len(base), 24)):
                cases.append([d_index, base[:cut].hex(), call_parser(f, base[:cut], o)])
            for i in (len(base) - 1, 16, 19):
                if 0 <= i < len(base):
                    bad = bytearray(base)
                    bad[i] ^= 0x55
                    cases.append([d_index, bad.hex(), call_parser(f, bytes(bad), o)])
            for _ in range(RANDOM // len(chosen) + 20):
                r = bytes(mutate(RNG.choice(good)))
                if RNG.random() < 0.08:
                    r = r[:RNG.randrange(1, len(r) + 1)]
                cases.append([d_index, r.hex(), call_parser(f, r, o)])
        if not read_level:
            missing.append(key)
        out.append({"p": index, "which": which, "name": key, "cases": cases})
    if missing:
        raise SystemExit("这些解析函数没有读出结果的用例：\n" + "\n".join(missing))
    return out


def reader_name(p):
    return gr.reader_name(p)


def random_reads():
    """整条读取流程喂随机回复。没有单独解析函数的条目靠这里覆盖。"""
    seen, cases = {}, []
    for index, p in enumerate(PROFILES):
        name = reader_name(p)
        check = p.get("check")
        if name == "_query":
            key = (name, p.get("offset"), p.get("state_index"), check and check.__qualname__,
                   p.get("parse") and parser_key(p["parse"]), bool(p.get("precheck")),
                   bool(p.get("charge")), bool(p.get("listen")), bool(p.get("offline")))
        elif name in ("_ask", "_listen", "_feature"):
            continue
        elif name == "_hub":
            key = (name, str(gr.cells(p["reader"])[0]), parser_key(gr.cells(p["reader"])[1]))
        else:
            key = (name,)
        seen.setdefault(key, index)
    # 有单独解析函数的读取流程各挑几条，检查收发和放弃的时机
    for name in ("_ask", "_listen", "_feature"):
        rows = [i for i, p in enumerate(PROFILES) if reader_name(p) == name]
        for i in RNG.sample(rows, min(40, len(rows))):
            seen[(name, i)] = i
    for key, index in seen.items():
        p = PROFILES[index]
        pid = pids_of(p)[0]
        count = RANDOM if key[0] not in ("_ask", "_listen", "_feature") else 12
        for i in range(count):
            level, state = RNG.choice((0, 1, 50, 75, 100, 101, 255)), RNG.choice((0, 1, 2))
            try:
                ifaces, script = gr.scenario(p, pid, level if level < 100 or i % 2 else 99, state)
            except (ValueError, OverflowError, StopIteration):
                ifaces, script = gr.scenario(p, pid, 50, 0)
            if i >= 6:
                for q in script.values():
                    for k in ("read", "feature"):
                        items = []
                        for x in q.get(k, []):
                            if x is None:
                                items.append(None)
                                continue
                            roll = RNG.random()
                            if roll < 0.45:
                                x = bytes(mutate(bytes.fromhex(x))).hex()
                            elif roll < 0.55:
                                x = x[:2 * RNG.randrange(0, len(x) // 2 + 1)]
                            elif roll < 0.6:
                                items.append(None)
                            elif roll < 0.65:
                                items.append(x)
                            items.append(x)
                        if k in q:
                            q[k] = items
            cases.append(run_read(index, ifaces, script))
    return cases


def lookup_cases():
    ids = set()
    for p in PROFILES:
        for pid in p["pids"]:
            ids.update({(p["vid"], pid), (p["vid"], (pid + 1) & 0xFFFF), (p["vid"], (pid - 1) & 0xFFFF)})
        if not p["pids"]:
            ids.update({(p["vid"], x) for x in (0x0000, 0x0001, 0x1234, 0xC547, 0xFFFF,
                                                RNG.randrange(65536))})
        ids.add(((p["vid"] + 1) & 0xFFFF, pids_of(p)[0]))
    ids.update(octans._NO_GUESS)
    index = {id(p): i for i, p in enumerate(PROFILES)}

    def found(vid, pid, ifaces=None):
        objs = None if ifaces is None else [env.obj(d) for d in ifaces]
        return [[index[id(p)] for p in vendors.lookup(vid, pid, objs)],
                vendors.supported(vid, pid, objs)]

    plain = [[vid, pid, *found(vid, pid)] for vid, pid in sorted(ids)]
    fitted = []
    for i, p in enumerate(PROFILES):
        for pid in pids_of(p):
            if reader_name(p) in ("_zowie", "_rog_omni"):
                ifaces = gr.scenario(p, pid, 50, 0)[0]
            else:
                ifaces = [gr.iface_for(p, pid)]
            fitted.append([ifaces, *found(p["vid"], pid, ifaces)])
            # 换掉接口的一个特征
            d = dict(ifaces[0])
            what = RNG.choice(("usage_page", "usage", "input_len", "output_len", "feature_len",
                               "product", "manufacturer", "path"))
            if what in ("product", "manufacturer"):
                d[what] = RNG.choice(("", "x", "USB Device", d[what] + " 2", d[what][:-1]))
            elif what == "path":
                d[what] = d[what].replace("&mi_0", "&mi_1").replace("&col0", "&col1")
            else:
                d[what] = RNG.choice((0, 1, d[what] + 1, 64, 65, 0xFF00, 0x000C))
            fitted.append([[d], *found(p["vid"], pid, [d])])
    aliases = vendors.wired_aliases()
    return {"plain": plain, "ifaces": fitted, "aliases": list(aliases.items())}


def pattern_cases():
    patterns = sorted({p[k] for p in PROFILES for k in ("product", "maker") if k in p}
                      | {r"^GM3324D Pro$", r"^GM332(3D|4D Pro)$"})
    words = []
    for pattern in patterns:
        words.append(gr.sample(pattern))
    texts = set(words) | {"", "x"}
    for w in words:
        texts.update({w.lower(), w.upper(), w + " ", " " + w, w + "2", w[:-1], w[1:],
                      w + " Wireless", "My " + w, w.replace(" ", "")})
        for _ in range(8):
            chars = list(w)
            if chars:
                chars[RNG.randrange(len(chars))] = RNG.choice("aA1 .-xX3DProMe")
            texts.add("".join(chars))
    texts = sorted(texts)
    return [[pattern, [t for t in texts if re.search(pattern, t, re.I)],
             [t for t in texts if not re.search(pattern, t, re.I)]] for pattern in patterns]


out_ifaces = []


def main():
    import golden_chain
    reads, level_rows, level_pids = read_cases()
    parsers = parser_cases()
    rnd = random_reads()
    lookups = lookup_cases()
    chain = golden_chain.build(RNG)
    stats = {
        "profiles": len(PROFILES),
        "profiles_with_level": len(level_rows),
        "profile_pid_pairs_with_level": len(level_pids),
        "pid_rows": sum(len(p["pids"]) for p in PROFILES),
        "distinct_vid_pid": len({(p["vid"], x) for p in PROFILES for x in p["pids"]}),
        "brand_profiles": sum(not p["pids"] for p in PROFILES),
        "parser_functions": len(parsers),
        "read_cases": len(reads),
        "random_read_cases": len(rnd),
        "parser_cases": sum(len(x["cases"]) for x in parsers),
        "lookup_plain": len(lookups["plain"]),
        "lookup_ifaces": len(lookups["ifaces"]),
        "pattern_cases": sum(len(a) + len(b) for _, a, b in pattern_cases()),
        **{f"{k}_cases": len(v) for k, v in chain.items()},
    }
    assert len(level_rows) == len(PROFILES)
    data = {"stats": stats, "reads": reads, "random_reads": rnd, "parsers": parsers,
            "parser_ifaces": out_ifaces, "lookup": lookups, "patterns": pattern_cases(), **chain}
    text = json.dumps(data, ensure_ascii=False, separators=(",", ":"))
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "wb") as f:
        f.write(text.encode())
    print(json.dumps(stats, ensure_ascii=False, indent=1))
    print("未压缩", len(text) // 1024, "KB")


if __name__ == "__main__":
    main()
