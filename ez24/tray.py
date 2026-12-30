"""系统托盘：每台设备一个电量圆环。只用 Win32，不依赖 Qt，启动时最先出现。"""
from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import math
import queue
import threading
import time
from typing import Optional

from .backend import GUID, kernel32, shell32

user32 = ctypes.WinDLL("user32", use_last_error=True)
gdi32 = ctypes.WinDLL("gdi32", use_last_error=True)

WM_APP = 0x8000
WM_TRAYICON = WM_APP + 1
WM_APP_REFRESH = WM_APP + 2
WM_APP_SHOW = WM_APP + 3
WM_APP_INTERVAL = WM_APP + 4
WM_APP_NOTIFY = WM_APP + 5
WM_TIMER = 0x0113
WM_DESTROY = 0x0002
WM_CLOSE = 0x0010
WM_SETTINGCHANGE = 0x001A
WM_DEVICECHANGE = 0x0219
WM_LBUTTONUP = 0x0202
WM_RBUTTONUP = 0x0205
DBT_DEVNODES_CHANGED = 0x0007
NIM_ADD, NIM_MODIFY, NIM_DELETE = 0, 1, 2
NIF_MESSAGE, NIF_ICON, NIF_TIP, NIF_INFO = 1, 2, 4, 0x10
NIIF_USER, NIIF_LARGE_ICON = 0x4, 0x20
SM_CXSMICON = 49

TIMER_REFRESH, TIMER_HOTPLUG = 1, 2
EMPTY = ""          # 没有可显示的设备时，占位图标用的键

WNDPROC = ctypes.WINFUNCTYPE(ctypes.c_ssize_t, wt.HWND, wt.UINT,
                             wt.WPARAM, wt.LPARAM)


class WNDCLASSW(ctypes.Structure):
    _fields_ = [("style", wt.UINT), ("lpfnWndProc", WNDPROC),
                ("cbClsExtra", ctypes.c_int), ("cbWndExtra", ctypes.c_int),
                ("hInstance", wt.HINSTANCE), ("hIcon", wt.HICON),
                ("hCursor", wt.HANDLE), ("hbrBackground", wt.HBRUSH),
                ("lpszMenuName", wt.LPCWSTR), ("lpszClassName", wt.LPCWSTR)]


class NOTIFYICONDATAW(ctypes.Structure):
    _fields_ = [("cbSize", wt.DWORD), ("hWnd", wt.HWND), ("uID", wt.UINT),
                ("uFlags", wt.UINT), ("uCallbackMessage", wt.UINT),
                ("hIcon", wt.HICON), ("szTip", wt.WCHAR * 128),
                ("dwState", wt.DWORD), ("dwStateMask", wt.DWORD),
                ("szInfo", wt.WCHAR * 256), ("uVersion", wt.UINT),
                ("szInfoTitle", wt.WCHAR * 64), ("dwInfoFlags", wt.DWORD),
                ("guidItem", GUID), ("hBalloonIcon", wt.HICON)]


class NOTIFYICONIDENTIFIER(ctypes.Structure):
    _fields_ = [("cbSize", wt.DWORD), ("hWnd", wt.HWND), ("uID", wt.UINT),
                ("guidItem", GUID)]


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [("biSize", wt.DWORD), ("biWidth", wt.LONG),
                ("biHeight", wt.LONG), ("biPlanes", wt.WORD),
                ("biBitCount", wt.WORD), ("biCompression", wt.DWORD),
                ("biSizeImage", wt.DWORD), ("biXPelsPerMeter", wt.LONG),
                ("biYPelsPerMeter", wt.LONG), ("biClrUsed", wt.DWORD),
                ("biClrImportant", wt.DWORD)]


class ICONINFO(ctypes.Structure):
    _fields_ = [("fIcon", wt.BOOL), ("xHotspot", wt.DWORD),
                ("yHotspot", wt.DWORD), ("hbmMask", wt.HBITMAP),
                ("hbmColor", wt.HBITMAP)]


def _sig(fn, res, *args):
    fn.restype, fn.argtypes = res, list(args)


_sig(user32.DefWindowProcW, ctypes.c_ssize_t, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)
_sig(user32.RegisterClassW, wt.ATOM, ctypes.POINTER(WNDCLASSW))
_sig(user32.CreateWindowExW, wt.HWND, wt.DWORD, wt.LPCWSTR, wt.LPCWSTR, wt.DWORD,
     ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wt.HWND, wt.HMENU,
     wt.HINSTANCE, ctypes.c_void_p)
_sig(user32.DestroyWindow, wt.BOOL, wt.HWND)
_sig(user32.GetMessageW, ctypes.c_int, ctypes.POINTER(wt.MSG), wt.HWND, wt.UINT, wt.UINT)
_sig(user32.DispatchMessageW, ctypes.c_ssize_t, ctypes.POINTER(wt.MSG))
_sig(user32.RegisterWindowMessageW, wt.UINT, wt.LPCWSTR)
_sig(user32.PostMessageW, wt.BOOL, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)
_sig(user32.PostQuitMessage, None, ctypes.c_int)
_sig(user32.SetTimer, ctypes.c_size_t, wt.HWND, ctypes.c_size_t, wt.UINT, ctypes.c_void_p)
_sig(user32.KillTimer, wt.BOOL, wt.HWND, ctypes.c_size_t)
_sig(user32.CreateIconIndirect, wt.HICON, ctypes.POINTER(ICONINFO))
_sig(user32.DestroyIcon, wt.BOOL, wt.HICON)
_sig(shell32.Shell_NotifyIconW, wt.BOOL, wt.DWORD, ctypes.POINTER(NOTIFYICONDATAW))
_sig(shell32.Shell_NotifyIconGetRect, ctypes.c_long,
     ctypes.POINTER(NOTIFYICONIDENTIFIER), ctypes.POINTER(wt.RECT))
_sig(kernel32.GetModuleHandleW, wt.HMODULE, wt.LPCWSTR)
_sig(gdi32.CreateDIBSection, wt.HBITMAP, wt.HDC, ctypes.c_void_p, wt.UINT,
     ctypes.POINTER(ctypes.c_void_p), wt.HANDLE, wt.DWORD)
_sig(gdi32.CreateBitmap, wt.HBITMAP, ctypes.c_int, ctypes.c_int, wt.UINT, wt.UINT,
     ctypes.c_void_p)
_sig(gdi32.DeleteObject, wt.BOOL, wt.HGDIOBJ)


def level_color(level: Optional[int], light: bool) -> tuple[int, int, int]:
    """电量颜色，取自 Windows 11 的系统状态色；托盘和浮层共用。"""
    if level is None:
        return (138, 138, 138)
    if level >= 60:
        return (15, 123, 15) if light else (108, 203, 95)
    if level >= 30:
        return (193, 119, 0) if light else (252, 194, 0)
    return (196, 43, 28) if light else (255, 110, 120)


def ring_pixels(level: Optional[int], light: bool, size: int) -> bytes:
    """按几何距离直接算出抗锯齿圆环（预乘 BGRA）。"""
    c = size / 2.0
    thick = size * 0.15
    radius = c - thick / 2.0 - size * 0.03
    fg = level_color(level, light)
    track = (0, 0, 0, 0.28) if light else (255, 255, 255, 0.30)
    sweep = 0.0 if level is None else max(2, min(100, level)) / 100.0
    full = sweep >= 1.0
    out = bytearray(size * size * 4)
    for y in range(size):
        dy = y + 0.5 - c
        for x in range(size):
            dx = x + 0.5 - c
            dist = math.hypot(dx, dy)
            cover = min(1.0, max(0.0, thick / 2 + 0.5 - abs(dist - radius)))
            if cover <= 0.0:
                continue
            on = 1.0 if full else 0.0
            if 0.0 < sweep < 1.0:
                # 从 12 点顺时针的角度比例；弧两端按像素弧长做过渡
                a = (math.atan2(dx, -dy) / (2 * math.pi)) % 1.0
                arc = 2 * math.pi * radius
                edge = min(a, sweep - a) if a <= sweep else max(sweep - a, a - 1.0)
                on = min(1.0, max(0.0, edge * arc + 0.5))
            alpha = track[3] * (1 - on) + on
            rgb = [track[i] * track[3] * (1 - on) + fg[i] * on for i in range(3)]
            o = (y * size + x) * 4
            out[o] = int(rgb[2] * cover)
            out[o + 1] = int(rgb[1] * cover)
            out[o + 2] = int(rgb[0] * cover)
            out[o + 3] = int(255 * alpha * cover)
    return bytes(out)


def make_icon(level: Optional[int], light: bool, size: int) -> int:
    pixels = ring_pixels(level, light, size)
    hdr = BITMAPINFOHEADER(ctypes.sizeof(BITMAPINFOHEADER), size, -size, 1, 32)
    bits = ctypes.c_void_p()
    color = gdi32.CreateDIBSection(None, ctypes.byref(hdr), 0,
                                   ctypes.byref(bits), None, 0)
    if not color:
        return 0
    ctypes.memmove(bits, pixels, len(pixels))
    mask = gdi32.CreateBitmap(size, size, 1, 1, None)
    try:
        return user32.CreateIconIndirect(
            ctypes.byref(ICONINFO(1, 0, 0, mask, color))) or 0
    finally:
        gdi32.DeleteObject(mask)
        gdi32.DeleteObject(color)


class Tray:
    CLASS_NAME = "BatteryTrayWndDSH"

    def __init__(self, app):
        self.app = app
        self.hwnd = 0
        self.nids: dict[int, NOTIFYICONDATAW] = {}
        self.keys: dict[int, str] = {}
        self.icons: dict[tuple, int] = {}       # (电量, 主题, 尺寸) → HICON
        self.notices: queue.SimpleQueue = queue.SimpleQueue()
        self.taskbar_created = user32.RegisterWindowMessageW("TaskbarCreated")
        self._wndproc = WNDPROC(self._proc)
        self.ready = threading.Event()

    def start(self):
        threading.Thread(target=self._run, daemon=True).start()

    def post(self, msg: int):
        if self.hwnd:
            user32.PostMessageW(self.hwnd, msg, 0, 0)

    def notify(self, key: str, text: str):
        """排队发通知；发送成功后回调 app.notified(key)。"""
        self.notices.put((key, text))
        self.post(WM_APP_NOTIFY)

    def icon_rect(self, key: str) -> Optional[tuple[int, int, int, int]]:
        for uid, k in list(self.keys.items()):
            if k == key:
                ident = NOTIFYICONIDENTIFIER(
                    ctypes.sizeof(NOTIFYICONIDENTIFIER), self.hwnd, uid)
                rc = wt.RECT()
                if shell32.Shell_NotifyIconGetRect(
                        ctypes.byref(ident), ctypes.byref(rc)) == 0:
                    return rc.left, rc.top, rc.right, rc.bottom
        return None

    # -- 托盘线程 ----------------------------------------------------------
    def _run(self):
        hinst = kernel32.GetModuleHandleW(None)
        wc = WNDCLASSW()
        wc.lpfnWndProc = self._wndproc
        wc.hInstance = hinst
        wc.lpszClassName = self.CLASS_NAME
        user32.RegisterClassW(ctypes.byref(wc))
        self.hwnd = user32.CreateWindowExW(0, self.CLASS_NAME, "2.4G", 0,
                                           0, 0, 0, 0, None, None, hinst, None)
        if self.hwnd:
            self._sync()
            self._set_timer()
            self.ready.set()
            msg = wt.MSG()
            while user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
                user32.DispatchMessageW(ctypes.byref(msg))
        self.ready.set()
        # 托盘窗口没了，整个程序也要结束，不留下看不见的进程
        self.app.quit()

    def _set_timer(self):
        user32.SetTimer(self.hwnd, TIMER_REFRESH, self.app.interval * 1000, None)

    def _icon(self, level: Optional[int], size: int = 0) -> int:
        size = size or max(16, user32.GetSystemMetrics(SM_CXSMICON))
        k = (level, self.app.taskbar_light, size)
        if k not in self.icons:
            self.icons[k] = make_icon(*k)
        return self.icons[k]

    def _sync(self):
        """按当前读数增减、更新图标；一台都没有时留一个灰环，保证有入口。"""
        snap = self.app.snapshot()
        shown = [k for k, r in snap.items()
                 if r.present and r.ok and r.level is not None][:4] or [EMPTY]
        for uid in [u for u in self.nids if u > len(shown)]:
            shell32.Shell_NotifyIconW(NIM_DELETE, ctypes.byref(self.nids.pop(uid)))
            self.keys.pop(uid, None)
        for uid, key in enumerate(shown, 1):
            nid = self.nids.get(uid)
            new = nid is None
            if new:
                nid = NOTIFYICONDATAW()
                nid.cbSize = ctypes.sizeof(NOTIFYICONDATAW)
                nid.hWnd = self.hwnd
                nid.uID = uid
                nid.uCallbackMessage = WM_TRAYICON
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP
            r = snap.get(key)
            if r is None:
                nid.hIcon = self._icon(None)
                nid.szTip = "2.4G · 没有已连接的设备"
            else:
                nid.hIcon = self._icon(r.level)
                stamp = time.strftime("%H:%M", time.localtime(r.ts))
                state = " · 充电中" if r.status == "charging" else ""
                nid.szTip = f"{r.name}：{r.level}%{state}（{stamp}）"[:127]
            ok = shell32.Shell_NotifyIconW(NIM_ADD if new else NIM_MODIFY,
                                           ctypes.byref(nid))
            if ok or not new:
                self.nids[uid] = nid
                self.keys[uid] = key
            else:
                # 刚开机任务栏还没就绪：稍后再试
                user32.SetTimer(self.hwnd, 100 + uid, 1000, None)

    def _notify_pending(self):
        while not self.notices.empty():
            key, text = self.notices.get()
            nid = self.nids.get(1)
            if nid is None:
                continue
            nid.uFlags = NIF_INFO
            nid.szInfo = text[:255]
            nid.szInfoTitle = "2.4G"
            nid.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON
            nid.hBalloonIcon = self._icon(100, 64)
            ok = shell32.Shell_NotifyIconW(NIM_MODIFY, ctypes.byref(nid))
            nid.szInfo = nid.szInfoTitle = ""
            if ok:
                self.app.notified(key)

    def _destroy(self):
        for nid in self.nids.values():
            shell32.Shell_NotifyIconW(NIM_DELETE, ctypes.byref(nid))
        self.nids.clear()
        for h in self.icons.values():
            user32.DestroyIcon(h)
        self.icons.clear()

    def _proc(self, hwnd, msg, wparam, lparam):
        app = self.app
        if msg == WM_TRAYICON:
            event = lparam & 0xFFFF
            if event == WM_RBUTTONUP:
                app.request_show(self.keys.get(wparam, EMPTY))
            elif event == WM_LBUTTONUP:
                app.refresh()
            return 0
        if msg == WM_TIMER:
            if wparam == TIMER_REFRESH:
                app.refresh()
            elif wparam == TIMER_HOTPLUG:
                user32.KillTimer(hwnd, TIMER_HOTPLUG)
                app.check_hotplug()
            else:
                user32.KillTimer(hwnd, wparam)
                self._sync()
            return 0
        if msg == self.taskbar_created:
            self.nids.clear()
            self.keys.clear()
            self._sync()
            return 0
        if msg == WM_SETTINGCHANGE:
            if lparam and ctypes.wstring_at(lparam) == "ImmersiveColorSet":
                app.on_theme_changed()
            return 0
        if msg == WM_DEVICECHANGE:
            if wparam == DBT_DEVNODES_CHANGED:
                # 插拔一次会连发多条，合并到最后一条之后再处理
                user32.SetTimer(hwnd, TIMER_HOTPLUG, 500, None)
            return 1
        if msg == WM_APP_REFRESH:
            self._sync()
            return 0
        if msg == WM_APP_NOTIFY:
            self._notify_pending()
            return 0
        if msg == WM_APP_SHOW:
            app.request_show(self.keys.get(1, EMPTY))
            return 0
        if msg == WM_APP_INTERVAL:
            self._set_timer()
            return 0
        if msg == WM_CLOSE:
            user32.DestroyWindow(hwnd)
            return 0
        if msg == WM_DESTROY:
            self._destroy()
            user32.PostQuitMessage(0)
            return 0
        return user32.DefWindowProcW(hwnd, msg, wparam, lparam)
