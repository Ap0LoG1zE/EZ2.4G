"""抓包学习的流程控制：启动提权助手、轮询进度、分析结果。不含界面。"""
from __future__ import annotations

import ctypes
import glob
import json
import os
import sys
import tempfile
import threading
import time
from typing import Callable

from . import backend as be, learn, usbcap

_ERRORS = {
    "nousbpcap": "找不到 USBPcapCMD.exe，请重新选择或重装 USBPcap",
    "nodriver": "USBPcap 驱动还没有生效：安装后要重启一次电脑",
    "notfound": "没有找到这个接收器。请直接插在电脑上，开始抓包后拔插一次",
    "error": "USBPcap 没有抓到任何数据，请重启电脑或重装 USBPcap",
}


class CaptureSession:
    """state：idle 可开始 / running 抓包中 / busy 分析中 / level 等用户填电量。"""

    def __init__(self, vid: int, pid: int, changed: Callable[[], None]):
        self.vid, self.pid = vid, pid
        self.changed = changed
        self.state = "idle"
        self.status = "准备好后点“开始抓包”"
        self.saved = False
        self.failed = ""            # 最近一次失败的类型；非空时可以导出诊断
        self.capture: dict = {}     # 助手交回的事件
        self.level = 0
        self.dir = os.path.join(tempfile.gettempdir(), "BatteryTrayCapture")
        self._proc = None
        self._closed = False
        self._purge()

    def _path(self, name: str) -> str:
        return os.path.join(self.dir, name)

    def _set(self, state: str, status: str):
        self.state, self.status = state, status
        if not self._closed:
            self.changed()

    def _purge(self):
        for pattern in ("*.pcap", "*.json*", "*.log", "stop.flag"):
            for p in glob.glob(self._path(pattern)):
                try:
                    os.remove(p)
                except OSError:
                    pass

    def start(self):
        if self.state in ("running", "busy"):
            return
        self.failed = ""
        cmd = be.usbpcap_path(refresh=True)
        if not cmd:
            self._set("idle", "没有找到 USBPcap，请先安装或手动选择")
            return
        if not usbcap.hubs():
            self._fail("nodriver", _ERRORS["nodriver"])
            return
        os.makedirs(self.dir, exist_ok=True)
        self._purge()
        args = (f'--capture-helper "{cmd}" {self.vid:04X} {self.pid:04X} '
                f'"{self.dir}"')
        if not getattr(sys, "frozen", False):
            args = f'"{be.script_path()}" {args}'
        sei = be._SHELLEXECUTEINFOW()
        sei.cbSize = ctypes.sizeof(sei)
        sei.fMask = 0x40            # SEE_MASK_NOCLOSEPROCESS
        sei.lpVerb = "runas"
        sei.lpFile = sys.executable
        sei.lpParameters = args
        sei.lpDirectory = self.dir
        if self._proc:
            be.kernel32.CloseHandle(self._proc)
            self._proc = None
        if not ctypes.windll.shell32.ShellExecuteExW(ctypes.byref(sei)):
            self._set("idle", "没有启动：可能取消了管理员授权")
            return
        self._proc = sei.hProcess
        self._set("running", "正在查找接收器…")

    def _fail(self, kind: str, status: str, state: str = "idle"):
        self.failed = kind
        self._set(state, status)

    def poll(self):
        """界面定时调用。"""
        if self.state != "running":
            return
        # 先看进程再读文件：进程退出前写好的结果不会被漏掉
        ended = bool(self._proc) and (
            be.kernel32.WaitForSingleObject(self._proc, 0) == 0)
        try:
            with open(self._path("status.json"), encoding="utf-8") as f:
                info = json.load(f)
        except (OSError, ValueError):
            info = {}
        state = info.get("state", "")
        if state == "done":
            self._collect()
        elif state in _ERRORS:
            detail = info.get("detail", "")
            self._fail(state, _ERRORS[state] + (f"（{detail}）" if detail else ""))
        elif ended:
            self._fail("crashed", "抓包程序意外退出，请重试")
        elif not os.path.exists(self._path("stop.flag")):
            text = self.status
            if state == "waiting":
                text = "还没看到接收器，请把它拔下来再插上"
            elif state == "capturing" and not info.get("ins"):
                text = "正在抓包。现在打开厂商软件，等它显示电量"
            elif state == "capturing":
                text = (f"已抓到 {info.get('outs', 0)} 条请求、{info['ins']} 条回复。"
                        "厂商软件显示电量后，点“停止”")
            if text != self.status:
                self._set("running", text)

    def _collect(self):
        try:
            with open(self._path("events.json"), encoding="utf-8") as f:
                raw = json.load(f)
            self.capture = dict(raw, events=usbcap.load_events(raw["events"]))
        except (OSError, ValueError, KeyError) as e:
            self._fail("broken", f"读不到抓包结果：{e}")
            return
        finally:
            self._purge()
        if not any(e["io"] == "in" for e in self.capture["events"]):
            r = learn.learn(self.vid, self.pid, self.capture, 50)
            self._fail(r.state, r.message)
        else:
            self._set("level", "厂商软件现在显示的电量是多少？")

    def stop(self):
        if self.state == "running":
            with open(self._path("stop.flag"), "w", encoding="utf-8") as f:
                f.write("1")
            self._set("running", "正在停止…")

    def submit(self, level: int):
        if self.state != "level":
            return
        self.level, self.failed = int(level), ""
        self._set("busy", "正在匹配，并向设备回读验证…")
        threading.Thread(target=self._learn, daemon=True).start()

    def _learn(self):
        try:
            r = learn.learn(self.vid, self.pid, self.capture, self.level)
        except Exception as e:
            self._fail("crashed", f"分析失败：{e}", "level")
            return
        if r.state == "learned":
            self.saved = True
            self._set("idle", r.message)
        else:
            # 数据还在，改个数字或唤醒设备后可以直接再试，不用重抓
            self._fail(r.state, r.message,
                       "idle" if r.state in ("ambiguous", "foreign") else "level")

    def report(self) -> dict:
        """诊断内容：只有这台设备的 HID 请求和回复，不含移动和按键。"""
        ifaces = be.enumerate_hid({(self.vid, self.pid)})
        events = [e for e in self.capture.get("events", ())
                  if e.get("page") is not None][:3000]
        return {
            "format": 1,
            "time": time.strftime("%Y-%m-%d %H:%M"),
            "device": f"{self.vid:04X}:{self.pid:04X}",
            "product": next((d.product for d in ifaces if d.product), ""),
            "result": self.failed, "message": self.status, "level": self.level,
            "foreign": self.capture.get("foreign", 0),
            "dropped": self.capture.get("dropped", 0),
            "interfaces": [
                {"mi": be.interface_no(d), "page": f"{d.usage_page:04X}",
                 "usage": f"{d.usage:04X}",
                 "length": [d.input_len, d.output_len, d.feature_len],
                 "ids": [sorted(i) for i in be.report_ids(d.path)]} for d in ifaces],
            "events": usbcap.dump_events(events),
        }

    def close(self):
        self._closed = True
        if self.state == "running":
            self.stop()
        proc, self._proc = self._proc, None
        if not proc:
            self._purge()
            return

        def clean():
            # 助手看到停止信号后才会退出；等它放开文件再删
            be.kernel32.WaitForSingleObject(proc, 60000)
            be.kernel32.CloseHandle(proc)
            self._purge()
        threading.Thread(target=clean, daemon=True).start()
