"""亚克力底层：用 Windows.UI.Composition 画一块圆角亚克力，和系统托盘面板同源。

DWM 自带的 8px 圆角一定会附带一圈很大的窗口阴影，无法单独关闭；合成引擎
可以只要亚克力和抗锯齿圆角，阴影由界面按系统面板的参数自己画。
接口编号（vtable 下标）取自 Windows.UI.winmd。
"""
from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
from typing import Optional

from .backend import GUID, kernel32
from .tray import WNDCLASSW, WNDPROC, user32

user32.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int,
                                ctypes.c_int, ctypes.c_int, wt.UINT]
HRESULT = ctypes.c_long
F = ctypes.c_float


class Vec2(ctypes.Structure):
    _fields_ = [("x", F), ("y", F)]


class _QueueOptions(ctypes.Structure):
    _fields_ = [("size", wt.DWORD), ("thread", ctypes.c_int),
                ("apartment", ctypes.c_int)]


class Com:
    """一个 COM 指针，按下标调用方法。"""

    def __init__(self, ptr: ctypes.c_void_p):
        self.ptr = ptr

    def call(self, index: int, *args, types=()):
        vt = ctypes.cast(self.ptr, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p)))[0]
        fn = ctypes.WINFUNCTYPE(HRESULT, ctypes.c_void_p, *types)(vt[index])
        hr = fn(self.ptr, *args)
        if hr < 0:
            raise OSError(f"COM 调用 {index} 失败 0x{hr & 0xFFFFFFFF:08X}")

    def get(self, index: int, *args, types=()) -> "Com":
        out = ctypes.c_void_p()
        self.call(index, *args, ctypes.byref(out),
                  types=(*types, ctypes.POINTER(ctypes.c_void_p)))
        return Com(out)

    def query(self, iid: str) -> "Com":
        return self.get(0, ctypes.byref(GUID(iid)), types=(ctypes.POINTER(GUID),))

    def put(self, index: int, value):
        self.call(index, value, types=(type(value),))

    def put_object(self, index: int, other: "Com"):
        self.call(index, other.ptr, types=(ctypes.c_void_p,))


def _activate(name: str) -> Com:
    combase = ctypes.WinDLL("combase")
    text = ctypes.c_void_p()
    combase.WindowsCreateString(ctypes.c_wchar_p(name), len(name), ctypes.byref(text))
    out = ctypes.c_void_p()
    try:
        hr = combase.RoActivateInstance(text, ctypes.byref(out))
    finally:
        combase.WindowsDeleteString(text)
    if hr:
        raise OSError(f"{name} 不可用 0x{hr & 0xFFFFFFFF:08X}")
    return Com(out)


class Acrylic:
    """垫在界面窗口下面的亚克力窗口；坐标都是物理像素。"""

    CLASS_NAME = "BatteryTrayAcrylic"

    def __init__(self):
        self._proc = WNDPROC(lambda h, m, w, l: user32.DefWindowProcW(h, m, w, l))
        wc = WNDCLASSW()
        wc.lpfnWndProc = self._proc
        wc.hInstance = kernel32.GetModuleHandleW(None)
        wc.lpszClassName = self.CLASS_NAME
        user32.RegisterClassW(ctypes.byref(wc))
        # 不参与激活、不进任务栏、没有普通绘图表面
        ex = 0x08000000 | 0x00200000 | 0x00000080 | 0x00000008 | 0x00000020
        self.hwnd = user32.CreateWindowExW(
            ex, self.CLASS_NAME, "", 0x80000000, 0, 0, 1, 1, None, None,
            wc.hInstance, None)
        on = ctypes.c_int(1)
        ctypes.WinDLL("dwmapi").DwmSetWindowAttribute(
            wt.HWND(self.hwnd), 17, ctypes.byref(on), 4)    # 允许取用背后的画面

        # 合成引擎要求线程上有调度队列；用 Qt 的消息循环驱动
        self._queue = ctypes.c_void_p()
        hr = ctypes.WinDLL("CoreMessaging").CreateDispatcherQueueController(
            _QueueOptions(12, 2, 0), ctypes.byref(self._queue))
        if hr:
            raise OSError(f"调度队列创建失败 0x{hr & 0xFFFFFFFF:08X}")
        self._root = _activate("Windows.UI.Composition.Compositor")
        comp = self._root.query("{B403CA50-7F8C-4E83-985F-CC45060036D8}")
        desktop = self._root.query("{29E691FA-4567-4DCA-B319-D0F207EB6807}")
        self._target = desktop.get(3, wt.HWND(self.hwnd), 0,
                                   types=(wt.HWND, wt.BOOL))
        sprite = comp.get(22)
        self._sprite = sprite
        self._visual = sprite.query("{117E202D-A859-4C89-873B-C2AA566788E3}")
        brush = self._root.query("{C9DD8EF0-6EB1-4E3C-A658-675D9C64D4AB}").get(6)
        base = brush.query("{AB0D7608-30C0-40E9-B568-B60A6BD1FB46}")
        sprite.query("{08E05581-1AD1-4F97-9757-402D76E4233B}").put_object(7, base)
        self._clip = self._root.query(
            "{D3483FAD-9A12-53BA-BFC8-88B7FF7977C6}").get(8)
        self._visual.put_object(15, self._clip.query(
            "{1CCD2A52-CFC7-4ACE-9983-146BB8EB6A3C}"))
        self._target.query(
            "{A1BEA8BA-D726-4663-8129-6B5E7927FFA6}").put_object(7, self._visual)
        self._size = None

    def place(self, x: int, y: int, w: int, h: int, radius: float, after: int):
        if (w, h, radius) != self._size:
            self._size = (w, h, radius)
            self._visual.put(36, Vec2(w, h))
            self._clip.put(15, F(w))        # Right
            self._clip.put(7, F(h))         # Bottom
            for i in (9, 11, 19, 21):       # 四个角的半径
                self._clip.put(i, Vec2(radius, radius))
        user32.SetWindowPos(wt.HWND(self.hwnd), wt.HWND(after), x, y, w, h,
                            0x0010 | 0x0200)

    def show(self, on: bool):
        user32.ShowWindow(wt.HWND(self.hwnd), 4 if on else 0)


def create() -> Optional[Acrylic]:
    """系统不支持（Windows 10）时返回 None，界面改用纯色底。"""
    try:
        return Acrylic()
    except Exception:
        return None
