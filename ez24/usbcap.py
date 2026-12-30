"""提权助手：用 USBPcap 抓取一台设备的 HID 通信。

所有 USB 控制器同时开抓，在内存里解析，只把目标设备的 HID 请求和回复写进
结果文件；声音流、鼠标移动、按键和其他设备的数据都不落盘。
"""
from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import dataclasses
import json
import os
import queue
import struct
import subprocess
import threading
import time
from typing import BinaryIO, Iterator, Optional

from . import backend as be

CREATE_NO_WINDOW = 0x08000000
MAX_HUBS = 64
MAX_EVENTS = 20000
MAX_SECONDS = 300
# 这些用途的输入是移动、按键和摇杆，和电量无关，也不该被记录
_INPUT_NOISE = {(0x01, u) for u in (0x01, 0x02, 0x04, 0x05, 0x06, 0x07, 0x08)}


# ---------------------------------------------------------------------------
# pcap 流
# ---------------------------------------------------------------------------
@dataclasses.dataclass
class Packet:
    t: float
    irp: int
    done: bool              # True 为设备侧完成后的返回
    addr: tuple[int, int]   # (bus, device)
    ep: int
    transfer: int           # 0 同步 / 1 中断 / 2 控制 / 3 批量
    stage: int              # 控制传输阶段；其他传输为 -1
    data: bytes


_USBPCAP = struct.Struct("<HQIHBHHBBI")


def _read_exact(f: BinaryIO, n: int) -> bytes:
    out = b""
    while len(out) < n:
        part = f.read(n - len(out))
        if not part:
            return b""
        out += part
    return out


def packets(f: BinaryIO) -> Iterator[Packet]:
    """逐包解析 USBPcap 的输出，直到流结束。"""
    head = _read_exact(f, 24)
    if len(head) < 24 or head[:4] != b"\xd4\xc3\xb2\xa1":
        return
    while True:
        ph = _read_exact(f, 16)
        if not ph:
            return
        sec, usec, size, _ = struct.unpack("<IIII", ph)
        if not 0 < size <= 64 << 20:
            return
        raw = _read_exact(f, size)
        if not raw:
            return
        if size < _USBPCAP.size:
            continue
        hlen, irp, _status, _fn, info, bus, dev, ep, transfer, dlen = (
            _USBPCAP.unpack_from(raw))
        if not _USBPCAP.size <= hlen <= size:
            continue
        yield Packet(sec + usec / 1e6, irp, bool(info & 1), (bus, dev), ep, transfer,
                     raw[27] if transfer == 2 and hlen > 27 else -1,
                     raw[hlen:hlen + dlen])


# ---------------------------------------------------------------------------
# 从 USB 包还原 HID 请求和回复
# ---------------------------------------------------------------------------
class Decoder:
    """只解析目标 VID:PID 的包，产出 HID 事件。

    事件：io 为 out / in；via 为通道；mi 是接口号；rid 是报告编号（中断传输
    里看不出来，为 None）；data 是线上的原始字节。
    """

    def __init__(self, vid: int, pid: int):
        self.want = (vid, pid)
        self.ids: dict[tuple, tuple] = {}
        self.endpoints: dict[tuple, dict[int, tuple[int, int]]] = {}
        self.pending: dict[tuple, bytes] = {}
        self.foreign = 0        # 不走 HID 的厂商通信次数

    @property
    def found(self) -> bool:
        return self.want in self.ids.values()

    def feed(self, p: Packet) -> Optional[dict]:
        if p.transfer == 0:
            return None         # 声音、视频
        if p.transfer == 2:
            return self._control(p)
        if self.ids.get(p.addr) != self.want or not p.data:
            return None
        mi, cls = self.endpoints.get(p.addr, {}).get(p.ep, (None, 3))
        if cls != 3:
            self.foreign += cls == 0xFF
            return None
        if p.ep & 0x80:
            return self._event(p, "in", "input", mi, None, p.data)
        return None if p.done else self._event(p, "out", "output", mi, None, p.data)

    @staticmethod
    def _event(p, io, via, mi, rid, data) -> dict:
        return {"t": round(p.t, 4), "io": io, "via": via, "mi": mi, "rid": rid,
                "data": bytes(data)}

    def _control(self, p: Packet) -> Optional[dict]:
        key = (p.addr, p.irp)
        if p.stage == 0 and len(p.data) >= 8:
            setup, body = p.data[:8], p.data[8:]
            if setup[0] & 0x80 or (not body and setup[6] | setup[7] << 8):
                self.pending[key] = setup       # 数据在后面的包里
                if len(self.pending) > 4096:
                    self.pending.clear()
                return None
        elif p.data and (key in self.pending or p.data[:2] == b"\x12\x01"):
            setup = self.pending.pop(key, b"\x80\x06\x00\x01\x00\x00\x12\x00")
            body = p.data[8:] if p.data[:8] == setup else p.data
        else:
            if p.data or p.stage != 0:
                self.pending.pop(key, None)
            return None
        kind, request, value_lo, value_hi = setup[:4]
        if (kind, request) == (0x80, 0x06):
            self._descriptor(p.addr, value_hi, body)
            return None
        if self.ids.get(p.addr) != self.want:
            return None
        if kind & 0x60 == 0x40:
            self.foreign += 1
            return None
        via = {(0x21, 0x09, 2): "set_output", (0x21, 0x09, 3): "set_feature",
               (0xA1, 0x01, 1): "get_input", (0xA1, 0x01, 3): "feature"}.get(
                   (kind, request, value_hi))
        if not via or not body:
            return None
        return self._event(p, "in" if kind & 0x80 else "out", via, setup[4], value_lo,
                           body)

    def _descriptor(self, addr: tuple, which: int, d: bytes):
        # 只认标准的 GET_DESCRIPTOR 回复。在任意数据里搜 12 01 会撞上声音数据
        if which == 1 and len(d) >= 18 and d[:2] == b"\x12\x01":
            self.ids[addr] = struct.unpack_from("<HH", d, 8)
        elif which == 2 and d[:2] == b"\x09\x02":
            eps, i, mi, cls = {}, 0, 0, 0
            while i + 2 <= len(d) and d[i] >= 2:
                if d[i + 1] == 4 and i + 9 <= len(d):
                    mi, cls = d[i + 2], d[i + 5]
                elif d[i + 1] == 5 and i + 3 <= len(d):
                    eps[d[i + 2]] = (mi, cls)
                i += d[i]
            if len(eps) >= len(self.endpoints.get(addr, ())):
                self.endpoints[addr] = eps      # 枚举时会先读一段不完整的


class Layout:
    """按本机 HID 集合给事件补上报告编号和用途，并统一成 Windows 的报告格式。"""

    def __init__(self, vid: int, pid: int, ifaces: Optional[list] = None):
        self.ident = (vid, pid)
        self.at = 0.0
        self.ifaces = ifaces or []

    def _load(self):
        if not self.ifaces and time.monotonic() - self.at > 1.5:
            self.at = time.monotonic()
            self.ifaces = be.enumerate_hid({self.ident})

    def annotate(self, ev: dict) -> bool:
        """改写事件；返回 False 表示这条和电量无关，应丢掉。"""
        self._load()
        kind = {"input": 0, "get_input": 0, "output": 1, "set_output": 1}.get(
            ev["via"], 2)
        owner, rid, data = be.own_report(self.ifaces, kind, ev["mi"], ev["rid"],
                                         ev["data"])
        ev["data"], ev["rid"] = data, rid
        if owner is None:
            ev["page"] = ev["usage"] = None
            # 不知道是谁的短输入很可能是移动或按键
            return ev["via"] != "input" or len(data) > 9
        ev["mi"] = be.interface_no(owner)
        ev["page"], ev["usage"] = owner.usage_page, owner.usage
        return ev["via"] != "input" or (owner.usage_page, owner.usage) not in _INPUT_NOISE


class Recorder:
    """收集事件，去掉连续重复的回复。"""

    def __init__(self, layout: Layout):
        self.layout = layout
        self.events: list[dict] = []
        self.outs = self.ins = self.dropped = 0
        self._recent: set = set()

    def add(self, ev: dict):
        if not self.layout.annotate(ev):
            self.dropped += 1
            return
        if ev["io"] == "out":
            self._recent.clear()
            self.outs += 1
        else:
            key = (ev["via"], ev["mi"], ev["data"])
            if key in self._recent:
                self.dropped += 1
                return
            self._recent.add(key)
            self.ins += 1
        if len(self.events) < MAX_EVENTS:
            self.events.append(ev)


def dump_events(events: list[dict]) -> list[dict]:
    return [dict(e, data=e["data"].hex(" ")) for e in events]


def load_events(raw: list[dict]) -> list[dict]:
    return [dict(e, data=bytes.fromhex(e["data"])) for e in raw]


# ---------------------------------------------------------------------------
# 助手进程（以管理员身份运行）
# ---------------------------------------------------------------------------
def hub_exists(n: int) -> bool:
    h = be._open_path(r"\\.\USBPcap%d" % n, 0)
    err = ctypes.get_last_error()
    if h and h != be.INVALID_HANDLE_VALUE:
        be.kernel32.CloseHandle(h)
        return True
    return err == 5         # 拒绝访问：存在，只是没有权限


def hubs() -> list[int]:
    return [n for n in range(1, MAX_HUBS + 1) if hub_exists(n)]


class _BASIC_LIMITS(ctypes.Structure):
    _fields_ = [("PerProcessUserTimeLimit", ctypes.c_longlong),
                ("PerJobUserTimeLimit", ctypes.c_longlong),
                ("LimitFlags", wt.DWORD),
                ("MinimumWorkingSetSize", ctypes.c_size_t),
                ("MaximumWorkingSetSize", ctypes.c_size_t),
                ("ActiveProcessLimit", wt.DWORD),
                ("Affinity", ctypes.c_size_t),
                ("PriorityClass", wt.DWORD), ("SchedulingClass", wt.DWORD)]


class _EXTENDED_LIMITS(ctypes.Structure):
    _fields_ = [("Basic", _BASIC_LIMITS), ("IoInfo", ctypes.c_ulonglong * 6),
                ("ProcessMemoryLimit", ctypes.c_size_t),
                ("JobMemoryLimit", ctypes.c_size_t),
                ("PeakProcessMemoryUsed", ctypes.c_size_t),
                ("PeakJobMemoryUsed", ctypes.c_size_t)]


_job = None         # 句柄要保留到进程结束


def _tie_children():
    """助手退出时连带结束 USBPcapCMD，不留下后台抓包。"""
    k = be.kernel32
    k.CreateJobObjectW.restype = wt.HANDLE
    k.GetCurrentProcess.restype = wt.HANDLE
    k.SetInformationJobObject.argtypes = [wt.HANDLE, ctypes.c_int, ctypes.c_void_p,
                                          wt.DWORD]
    k.AssignProcessToJobObject.argtypes = [wt.HANDLE, wt.HANDLE]
    job = k.CreateJobObjectW(None, None)
    if job:
        info = _EXTENDED_LIMITS()
        info.Basic.LimitFlags = 0x2000      # KILL_ON_JOB_CLOSE
        k.SetInformationJobObject(job, 9, ctypes.byref(info), ctypes.sizeof(info))
        k.AssignProcessToJobObject(job, k.GetCurrentProcess())
    return job


class _Tap:
    """一个 USB 控制器上的抓包进程；解析在自己的线程里进行。"""

    def __init__(self, cmd: str, hub: int, vid: int, pid: int, out: queue.Queue,
                 log: str):
        self.hub = hub
        self.decoder = Decoder(vid, pid)
        self.count = 0
        self.log = log
        self._out = out
        with open(log, "wb") as err:
            self.proc = subprocess.Popen(
                [cmd, "-d", r"\\.\USBPcap%d" % hub, "-A", "--inject-descriptors",
                 "-o", "-"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=err,
                creationflags=CREATE_NO_WINDOW)
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for p in packets(self.proc.stdout):
            self.count += 1
            ev = self.decoder.feed(p)
            if ev:
                self._out.put(ev)

    def alive(self) -> bool:
        return self.proc.poll() is None

    def stop(self):
        try:
            self.proc.kill()
            self.proc.wait(3)
        except Exception:
            pass

    def error(self) -> str:
        try:
            with open(self.log, "rb") as f:
                text = f.read().decode("mbcs", "replace").strip()
            return text.splitlines()[-1][:200] if text else ""
        except (OSError, IndexError):
            return ""


def helper(args: list[str]):
    """参数：USBPcapCMD 路径、VID、PID、工作目录。"""
    cmd, vid, pid, folder = args[0], int(args[1], 16), int(args[2], 16), args[3]
    global _job
    _job = _tie_children()
    stop_file = os.path.join(folder, "stop.flag")

    def write(name: str, data):
        path = os.path.join(folder, name)
        with open(path + ".tmp", "w", encoding="utf-8") as f:
            json.dump(data, f)
        for _ in range(20):
            try:
                os.replace(path + ".tmp", path)
                return
            except OSError:     # 界面正在读
                time.sleep(0.02)

    if not os.path.isfile(cmd):
        return write("status.json", {"state": "nousbpcap"})
    found = hubs()
    if not found:
        return write("status.json", {"state": "nodriver"})
    write("status.json", {"state": "searching"})
    events: queue.Queue = queue.Queue()
    taps, detail = [], ""
    for n in found:
        try:
            taps.append(_Tap(cmd, n, vid, pid, events,
                             os.path.join(folder, f"hub{n}.log")))
        except OSError as e:
            detail = str(e)
    rec = Recorder(Layout(vid, pid))
    started = time.monotonic()
    target, last = None, None
    while not os.path.exists(stop_file) and time.monotonic() - started < MAX_SECONDS:
        if target is None:
            target = next((t for t in taps if t.decoder.found), None)
            if target:
                for t in taps:
                    if t is not target:
                        t.stop()
        try:
            rec.add(events.get(timeout=0.15))
            while True:
                rec.add(events.get_nowait())
        except queue.Empty:
            pass
        watching = [target] if target else taps
        if not any(t.alive() for t in watching):
            detail = next((t.error() for t in watching if t.error()), detail)
            break
        now = {"state": "capturing" if target
               else "waiting" if time.monotonic() - started > 6 else "searching",
               "hub": target.hub if target else 0, "outs": rec.outs, "ins": rec.ins}
        if now != last:
            last = now
            write("status.json", now)
    for t in taps:
        t.stop()
    time.sleep(0.1)
    while not events.empty():
        rec.add(events.get_nowait())
    if target is None:
        seen = sum(t.count for t in taps)
        return write("status.json", {"state": "notfound" if seen else "error",
                                     "detail": detail})
    write("events.json", {"events": dump_events(rec.events), "dropped": rec.dropped,
                          "foreign": target.decoder.foreign, "hub": target.hub,
                          "packets": target.count})
    write("status.json", {"state": "done"})
