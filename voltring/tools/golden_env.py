"""对照测试用的假环境：假时钟、假设备、假系统查询、内存里的配置。

golden.py 用它驱动 Python 版，记下每一步请求；Rust 测试按同样的规则重放。
"""
import copy
import ctypes
import os
import sys
import tempfile

sys.dont_write_bytecode = True
# 临时目录一律放在 target 下
TMP = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "target", "golden_tmp"))
os.makedirs(TMP, exist_ok=True)
os.environ["APPDATA"] = tempfile.mkdtemp(prefix="voltring_golden_", dir=TMP)
for _place in ("python", "."):      # 仓库里 Python 版就在上一级，排在前面
    sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", _place)))

from ez24 import app, backend, vendors, octans  # noqa: E402

START_US = 12_345_678
UNIX = 1_800_000_000.5


class Stamp:
    """整数微秒的时刻，避免浮点累加在边界上和 Rust 版不一致。"""

    def __init__(self, us):
        self.us = us

    def __add__(self, seconds):
        return Stamp(self.us + round(seconds * 1e6))

    def __lt__(self, other):
        return self.us < other.us

    def __ge__(self, other):
        return self.us >= other.us

    def __mul__(self, n):
        return self.us * n / 1_000_000


class FakeTime:
    def __init__(self):
        import time
        self.us = START_US
        self.log = []
        self.localtime, self.strftime = time.localtime, time.strftime

    def monotonic(self):
        return Stamp(self.us)

    def time(self):
        return UNIX

    def sleep(self, seconds):
        ms = round(seconds * 1000)
        self.log.append(f"s{ms}")
        self.us += ms * 1000


CLOCK = FakeTime()
vendors.time = octans.time = backend.time = CLOCK


def iface(vid, pid, page=0xFF00, usage=1, inp=64, out=64, feat=0, product="", mi=1, col=None,
          extra="", maker="", path=None):
    if path is None:
        path = (f"\\\\?\\hid#vid_{vid:04x}&pid_{pid:04x}{extra}&mi_{mi:02x}"
                + (f"&col{col:02x}" if col is not None else "") + f"#{page:04x}{usage:04x}#{{g}}")
    return dict(path=path, vid=vid, pid=pid, usage_page=page, usage=usage, input_len=inp,
                output_len=out, feature_len=feat, product=product, manufacturer=maker)


def obj(d):
    return backend.HidIface(**d)


def blob(data):
    """尾部的 0 折叠成长度。"""
    return f"{bytes(data).rstrip(bytes(1)).hex()}/{len(data)}"


class World:
    """一次用例看到的外部世界。script[路径] 里是各类读取依次返回的内容。"""

    def __init__(self, ifaces, script=None, config=None, audio=(), pads=None, battery=None):
        self.ifaces = ifaces
        self.script = copy.deepcopy(script or {})
        self.config = copy.deepcopy(config or {})
        self.audio = [tuple(a) for a in audio]
        self.pads, self.battery = pads, battery or {}
        self.index = {d["path"]: i for i, d in enumerate(ifaces)}

    def pop(self, path, queue):
        items = self.script.get(path, {}).get(queue)
        return items.pop(0) if items else None

    def flag(self, path, name):
        return bool(self.script.get(path, {}).get(name))


WORLD = World([])


class FakeDevice:
    def __init__(self, path, write=False):
        self.path, self.n = path, WORLD.index[path]
        CLOCK.log.append(f"o{self.n}{'w' if write else 'r'}")
        if WORLD.flag(path, "openfail"):
            raise backend.HidError("打开接口失败")

    def close(self):
        pass

    def write_output(self, data):
        CLOCK.log.append(f"W{self.n}:{blob(data)}")
        if WORLD.flag(self.path, "nowrite"):
            raise backend.HidError("写入失败")
        return len(data)

    def set_output_report(self, data):
        CLOCK.log.append(f"O{self.n}:{blob(data)}")
        return not WORLD.flag(self.path, "nooutput")

    def set_feature(self, data):
        CLOCK.log.append(f"S{self.n}:{blob(data)}")
        return not WORLD.flag(self.path, "nofeature")

    def read_input(self, length, timeout_ms=800):
        CLOCK.log.append(f"R{self.n}:{length}:{timeout_ms}")
        got = WORLD.pop(self.path, "stale" if timeout_ms in (5, 15) else "read")
        if got is None:
            CLOCK.us += timeout_ms * 1000
            return None
        CLOCK.us += 1000
        return bytes.fromhex(got)[:length]

    def get_feature_report(self, rid, length):
        CLOCK.log.append(f"F{self.n}:{rid}:{length}")
        got = WORLD.pop(self.path, "feature")
        return None if got is None else bytes.fromhex(got)[:length]

    def get_input_report(self, rid, length):
        CLOCK.log.append(f"G{self.n}:{rid}:{length}")
        got = WORLD.pop(self.path, "getin")
        return None if got is None else bytes.fromhex(got)[:length]

    def drain(self):
        while self.read_input(256, 15):
            pass

    def value_caps(self, kind):
        out = []
        for page, usage, rid, lo, hi, _ in WORLD.script.get(self.path, {}).get("caps", []):
            cap = backend.HIDP_VALUE_CAPS()
            cap.UsagePage, cap.ReportID, cap.LogicalMin, cap.LogicalMax = page, rid, lo, hi
            cap.u.NotRange.Usage = usage
            out.append(cap)
        return out

    def usage_value(self, kind, report, cap):
        for page, usage, rid, _, _, value in WORLD.script.get(self.path, {}).get("caps", []):
            if (page, usage, rid) == (cap.UsagePage, cap.u.NotRange.Usage, cap.ReportID):
                return value
        return None


class FakeXInput:
    def __init__(self, name):
        pass

    def __getitem__(self, ordinal):
        def details(flag, slot, flags, caps):
            for s, vid, pid in WORLD.pads:
                if s == slot:
                    caps[20], caps[21] = vid & 255, vid >> 8
                    caps[22], caps[23] = pid & 255, pid >> 8
                    return 0
            return 1167
        if WORLD.pads is None:
            raise OSError("no xinput")
        return details

    def XInputGetBatteryInformation(self, slot, kind, info):
        got = WORLD.battery.get(str(slot))
        if got is None:
            return 1167
        info[0], info[1] = got
        return 0


ctypes.WinDLL = FakeXInput
backend.HidDevice = FakeDevice
backend.audio_ids = lambda: set(WORLD.audio)
backend.present_ids = lambda: {(d["vid"], d["pid"]) for d in WORLD.ifaces}
backend.enumerate_hid = lambda only=None: [
    obj(d) for d in WORLD.ifaces if only is None or (d["vid"], d["pid"]) in only]


def _report_ids(path):
    return tuple(set(x) for x in WORLD.script.get(path, {}).get("ids", [[], [], []]))


backend.report_ids = _report_ids
ORIG_LOAD_CONFIG = backend.load_config
backend.load_config = lambda: copy.deepcopy(WORLD.config)


def _save_config(data):
    WORLD.config = copy.deepcopy(data)


backend.save_config = _save_config


def enter(world):
    """换一个世界，时钟和记录归零。"""
    global WORLD
    WORLD = world
    CLOCK.us = START_US
    CLOCK.log = []
    vendors._HIDPP_INDEX.clear()


def ops():
    """连续重复的步骤合并成 步骤*次数。"""
    out = []
    for item in CLOCK.log:
        if out and out[-1][0] == item:
            out[-1][1] += 1
        else:
            out.append([item, 1])
    return " ".join(k if n == 1 else f"{k}*{n}" for k, n in out)
