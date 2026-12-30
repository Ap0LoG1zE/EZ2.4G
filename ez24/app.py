"""应用主控：状态、后台刷新、热插拔和启动流程。界面（Qt）最后才加载。"""
from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import os
import threading
import time
from typing import Callable, Optional

from . import backend as be
from .backend import Reading, device_key
from .tray import (Tray, WM_APP_INTERVAL, WM_APP_REFRESH, WM_APP_SHOW, WM_CLOSE,
                   user32)

APP_ID = "2.4GDevice.BatteryPanel"
PRELOAD_DELAY = 2.0     # 托盘出现后，隔多久在后台预加载界面（秒）
# 开机启动时只跑托盘和读电量，等系统闲下来再加载界面，不和别的启动项抢资源
BOOT_MIN, BOOT_MAX = 20, 180    # 最少、最多等多久（秒）
BOOT_STEP = 2.0                 # 每隔多久看一次 CPU
BOOT_IDLE, BOOT_CALM = 0.25, 3  # 占用低于 25%，连续几次算稳定
_THEME = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"


class App:
    def __init__(self, panel_only: bool = False, booting: bool = False):
        self.panel_only = panel_only
        self.booting = booting      # 开机启动，还没等到系统稳定
        cfg = be.load_config()
        self.interval = be.clamp_interval(cfg.get("interval", 60))
        self.devices = be.load_saved_devices()
        self.last_refresh = 0.0
        self.tray: Optional[Tray] = None
        self.wake = threading.Event()           # 界面加载前，叫醒主线程
        self.show_key: Optional[str] = None     # 界面加载前收到的打开请求
        self.stopping = False
        self.pending_adds: list[dict] = []
        # 界面注册的回调，都可能在后台线程里调用
        self.on_change: Callable = lambda: None
        self.on_show: Callable = lambda key: None
        self.on_quit: Callable = lambda: None
        self._lock = threading.RLock()
        self._readings: dict[str, Reading] = {}
        self._refreshing = False
        self._again = False
        self._charging: set[str] = set()
        self._load_theme()
        self._prime()

    # -- 状态 --------------------------------------------------------------
    def _load_theme(self):
        self.light = be.reg_dword(_THEME, "AppsUseLightTheme", 1) != 0
        self.taskbar_light = be.reg_dword(_THEME, "SystemUsesLightTheme", 1) != 0

    def _prime(self):
        """用上次电量填好初始状态，托盘不用等设备应答就能显示。"""
        present = be.present_ids()
        self._seen = set(present)
        last = be._last_store()
        blank = {}
        for d in self.devices:
            key = device_key(d["vid"], d["pid"])
            here = bool(be.wanted_ids([d]) & present)
            blank[key] = Reading(
                ok=False, present=here, name=d["name"] or key,
                status="asleep" if here else "unplugged",
                detail="正在读取" if here else "未连接",
                vid=d["vid"], pid=d["pid"],
                kind=be.device_kind(d["vid"], d["pid"], d["name"]))
        self._readings = be.apply_last_known(blank, save=False)
        for key, r in self._readings.items():
            r.kind = self.chosen_kind(key) or r.kind
        # 上次就是满电的设备，开机后不重复通知
        self._full = {k for k, v in last.items()
                      if isinstance(v, dict) and v.get("level") == 100}

    def chosen_kind(self, key: str) -> str:
        """用户手动选的设备类别；空串表示自动识别。"""
        return next((d.get("kind", "") for d in self.devices
                     if device_key(d["vid"], d["pid"]) == key), "")

    def snapshot(self) -> dict[str, Reading]:
        with self._lock:
            return dict(self._readings)

    def _changed(self):
        if self.tray:
            self.tray.post(WM_APP_REFRESH)
        self.on_change()

    # -- 刷新 --------------------------------------------------------------
    def refresh(self):
        with self._lock:
            if self._refreshing:
                self._again = True      # 刷新途中又有新请求，结束后补一次
                return
            self._refreshing = True
        threading.Thread(target=self._worker, daemon=True).start()

    @property
    def refreshing(self) -> bool:
        return self._refreshing

    def _worker(self):
        while True:
            try:
                be.read_saved_devices(self.devices, self._publish)
            except Exception:
                pass
            with self._lock:
                if not self._again:
                    self._refreshing = False
                    break
                self._again = False
        self.on_change()

    def _publish(self, key: str, r: Reading):
        self._mark_charging(key, r)
        r = be.apply_last_known({key: r})[key]
        with self._lock:
            if key not in {device_key(d["vid"], d["pid"]) for d in self.devices}:
                return      # 读取途中设备被删掉了
            old = self._readings.get(key)
            r.kind = self.chosen_kind(key) or r.kind or (old.kind if old else "")
            self._readings[key] = r
        self._check_full(key, r)
        self._changed()

    def _mark_charging(self, key: str, r: Reading):
        """走有线接口且电量突然大幅跳变，视为插线充电。"""
        if not (r.ok and r.source.startswith("有线别名")):
            self._charging.discard(key)
            return
        if key not in self._charging:
            old = self.snapshot().get(key)
            if (old is None or old.level is None or r.level is None
                    or abs(r.level - old.level) < be.CHARGE_JUMP):
                return
            self._charging.add(key)
            self._full.discard(key)
        r.status = "charging"

    def _check_full(self, key: str, r: Reading):
        """充到 100% 通知一次，掉到 97% 以下后重新计。"""
        if not r.ok or r.level is None or r.stale:
            return
        if r.level >= 100:
            if key not in self._full and self.tray:
                self.tray.notify(key, f"{r.name} 已经充满电啦")
        elif r.level < 97:
            self._full.discard(key)

    def notified(self, key: str):
        self._full.add(key)

    # -- 热插拔 ------------------------------------------------------------
    def check_hotplug(self):
        threading.Thread(target=self._hotplug, daemon=True).start()

    def _hotplug(self):
        try:
            present = be.present_ids()
        except Exception:
            return
        with self._lock:
            new, gone = present - self._seen, self._seen - present
            self._seen = present
            self.pending_adds = [a for a in self.pending_adds
                                 if (a["vid"], a["pid"]) in present]
        wanted = be.wanted_ids(self.devices)
        if (new | gone) & wanted:
            self.refresh()
        unknown = new - wanted - be.ignored_ids()
        for vid, pid in sorted(unknown):
            r = be.read_saved_device({"vid": vid, "pid": pid, "name": ""},
                                     be.enumerate_hid({(vid, pid)}))
            if not r.present:
                continue
            with self._lock:
                self.pending_adds.append(
                    {"vid": vid, "pid": pid, "name": r.name, "kind": r.kind,
                     "level": r.level if r.ok else None})
            if self.booting:
                self.show_key = self.show_key or ""     # 等界面加载好再问
            else:
                self.request_show(None)

    # -- 界面操作 ----------------------------------------------------------
    def request_show(self, key: Optional[str]):
        self.show_key = key or ""
        self.wake.set()
        self.on_show(key)

    def set_interval(self, sec: int):
        self.interval = be.clamp_interval(sec)
        be.update_config(lambda c: c.update(interval=self.interval))
        if self.tray:
            self.tray.post(WM_APP_INTERVAL)

    def on_theme_changed(self):
        self._load_theme()
        self._changed()

    def _save_devices(self):
        be.save_saved_devices(self.devices)

    def rename_device(self, key: str, name: str):
        name = name.strip()
        if not name:
            return
        with self._lock:
            for d in self.devices:
                if device_key(d["vid"], d["pid"]) == key:
                    d["name"] = name
            if key in self._readings:
                self._readings[key].name = name
        self._save_devices()
        be.set_custom_name(key, name)
        self._changed()

    def set_kind(self, key: str, kind: str):
        """手动指定设备类别；传空串恢复自动识别。"""
        with self._lock:
            dev = next((d for d in self.devices
                        if device_key(d["vid"], d["pid"]) == key), None)
            if dev is None:
                return
            dev.pop("kind", None)
            if kind:
                dev["kind"] = kind
            shown = kind or be.guess_kind(dev)
            if key in self._readings:
                self._readings[key].kind = shown
        self._save_devices()
        self._changed()

    def add_device(self, vid: int, pid: int, name: str):
        with self._lock:
            if any((d["vid"], d["pid"]) == (vid, pid) for d in self.devices):
                return
            self.devices = self.devices + [{"vid": vid, "pid": pid, "name": name}]
        self._save_devices()
        self.refresh()

    def remove_device(self, key: str):
        with self._lock:
            gone = [d for d in self.devices
                    if device_key(d["vid"], d["pid"]) == key]
            self.devices = [d for d in self.devices if d not in gone]
            self._readings.pop(key, None)
        ids = {f"{d['vid']:04X}:{d['pid']:04X}" for d in gone}

        def change(cfg):
            cfg["devices"] = self.devices
            for section, names in (("protocols", ids), ("learning", ids), ("last", {key}),
                                   ("names", {key})):
                if isinstance(cfg.get(section), dict):
                    for n in names:
                        cfg[section].pop(n, None)

        be.update_config(change)
        self._changed()

    def quit(self):
        if self.stopping:
            return
        self.stopping = True
        if self.tray:
            self.tray.post(WM_CLOSE)
        self.wake.set()
        self.on_quit()

    # -- 主循环 ------------------------------------------------------------
    def _wait_calm(self):
        """等开机的忙碌过去；用户点开托盘或退出时立即返回。"""
        start, calm, last = time.monotonic(), 0, be.cpu_times()
        while not self.wake.wait(BOOT_STEP):
            now = be.cpu_times()
            total = now[1] - last[1]
            busy = 1 - (now[0] - last[0]) / total if total else 1
            calm = calm + 1 if busy < BOOT_IDLE else 0
            last, waited = now, time.monotonic() - start
            if waited >= BOOT_MAX or (waited >= BOOT_MIN and calm >= BOOT_CALM):
                return

    def run(self):
        if not self.panel_only:
            self.tray = Tray(self)
            self.tray.start()
            self.tray.ready.wait(5)
        self.refresh()
        threading.Thread(target=be.migrate_startup_link, daemon=True).start()
        if self.panel_only:
            self.show_key = ""
        elif self.booting:
            self._wait_calm()
            self.booting = False
        else:
            # 先让托盘出现并读完电量，再加载较重的 Qt；用户点开则立即加载
            self.wake.wait(PRELOAD_DELAY)
        if not self.stopping:
            from .ui import run_ui
            run_ui(self)
        self.quit()
        if self.tray:
            # 等托盘线程删掉图标，避免留下残影
            for _ in range(50):
                if not self.tray.nids:
                    break
                threading.Event().wait(0.01)
        os._exit(0)


def _register_identity():
    """让 Windows 通知显示 2.4G，而不是 Python。"""
    try:
        import winreg
        path = r"Software\Classes\AppUserModelId\%s" % APP_ID
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, path) as k:
            winreg.SetValueEx(k, "DisplayName", 0, winreg.REG_SZ, "2.4G")
    except Exception:
        pass
    be.shell32.SetCurrentProcessExplicitAppUserModelID(ctypes.c_wchar_p(APP_ID))


def run_gui(panel_only: bool = False, booting: bool = False) -> int:
    be.kernel32.CreateMutexW.restype = wt.HANDLE
    ctypes.set_last_error(0)
    # EZ24_PROFILE 只供测试：与正在使用的程序并存
    name = "Local\\BatteryTrayDSH_Mutex" + os.environ.get("EZ24_PROFILE", "")
    mutex = be.kernel32.CreateMutexW(None, False, ctypes.c_wchar_p(name))
    if mutex and ctypes.get_last_error() == 183:    # ERROR_ALREADY_EXISTS
        user32.FindWindowW.restype = wt.HWND
        hwnd = user32.FindWindowW(ctypes.c_wchar_p(Tray.CLASS_NAME), None)
        if hwnd:
            user32.AllowSetForegroundWindow(-1)
            user32.PostMessageW(hwnd, WM_APP_SHOW, 0, 0)
        return 0
    # 每显示器 DPI（V2），与 Qt 的设置一致，托盘图标按真实像素绘制
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    _register_identity()
    # 旧快捷方式没有 --startup，刚登录不久也算开机启动
    App(panel_only, booting or be.logon_age() < 180).run()
    return 0


HELP = """2.4G 外设电量

  （无参数）   托盘常驻
  --once       读一次电量并打印
  --list       列出 HID 接口
  --panel      只打开浮层，不常驻托盘
  --startup    开机自启用：先只跑托盘，系统空闲后再加载界面
  --install    创建开机自启和桌面入口
"""


def main(argv: list[str]) -> int:
    if argv and argv[0] == "--capture-helper":
        from .usbcap import helper
        helper(argv[1:])
    elif "--help" in argv or "-h" in argv:
        print(HELP)
    elif "--once" in argv:
        be.print_once()
    elif "--list" in argv:
        be.list_devices()
    elif "--install" in argv:
        be.install_all()
    else:
        return run_gui("--panel" in argv, "--startup" in argv)
    return 0
