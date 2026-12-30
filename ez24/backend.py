"""后端：HID 枚举、电量读取、配置、自启动和抓包解析。

只用标准库，不依赖界面；启动时最先加载，所以不常用的模块都在用到时才导入。
"""
from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import dataclasses
import json
import os
import re
import sys
import threading
import time
from typing import Callable, Optional

from . import vendors

# ===========================================================================
# Win32 基础
# ===========================================================================
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
setupapi = ctypes.WinDLL("setupapi", use_last_error=True)
hid = ctypes.WinDLL("hid", use_last_error=True)
shell32 = ctypes.WinDLL("shell32", use_last_error=True)
advapi32 = ctypes.WinDLL("advapi32", use_last_error=True)
ole32 = ctypes.WinDLL("ole32", use_last_error=True)
INVALID_HANDLE_VALUE = wt.HANDLE(-1).value
GENERIC_READ = 0x80000000
GENERIC_WRITE = 0x40000000
FILE_SHARE_RW = 0x00000001 | 0x00000002
OPEN_EXISTING = 3
FILE_FLAG_OVERLAPPED = 0x40000000
ERROR_IO_PENDING = 997
WAIT_TIMEOUT = 0x102
CHARGE_JUMP = 20
kernel32.CreateFileW.restype = wt.HANDLE
kernel32.CreateFileW.argtypes = [wt.LPCWSTR, wt.DWORD, wt.DWORD, ctypes.c_void_p,
                                 wt.DWORD, wt.DWORD, wt.HANDLE]
kernel32.CloseHandle.argtypes = [wt.HANDLE]
kernel32.WriteFile.argtypes = [wt.HANDLE, ctypes.c_void_p, wt.DWORD,
                               ctypes.POINTER(wt.DWORD), ctypes.c_void_p]
kernel32.ReadFile.argtypes = [wt.HANDLE, ctypes.c_void_p, wt.DWORD,
                              ctypes.POINTER(wt.DWORD), ctypes.c_void_p]
kernel32.CreateEventW.restype = wt.HANDLE
kernel32.CreateEventW.argtypes = [ctypes.c_void_p, wt.BOOL, wt.BOOL, wt.LPCWSTR]
kernel32.WaitForSingleObject.argtypes = [wt.HANDLE, wt.DWORD]
kernel32.GetOverlappedResult.argtypes = [wt.HANDLE, ctypes.c_void_p,
                                         ctypes.POINTER(wt.DWORD), wt.BOOL]
kernel32.CancelIoEx.argtypes = [wt.HANDLE, ctypes.c_void_p]


class GUID(ctypes.Structure):
    _fields_ = [("Data1", wt.DWORD), ("Data2", wt.WORD), ("Data3", wt.WORD),
                ("Data4", ctypes.c_ubyte * 8)]

    def __init__(self, s: str = ""):
        super().__init__()
        self.parse(s or "{00000000-0000-0000-0000-000000000000}")

    def parse(self, s: str):
        s = s.strip().strip("{}")
        parts = s.split("-", 3)
        self.Data1 = int(parts[0], 16)
        self.Data2 = int(parts[1], 16)
        self.Data3 = int(parts[2], 16)
        rest = bytes.fromhex(parts[3].replace("-", ""))
        for i in range(8):
            self.Data4[i] = rest[i]

    def as_str(self) -> str:
        return ("{%08X-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X}"
                % (self.Data1, self.Data2, self.Data3,
                   self.Data4[0], self.Data4[1], self.Data4[2], self.Data4[3],
                   self.Data4[4], self.Data4[5], self.Data4[6], self.Data4[7]))


class HIDD_ATTRIBUTES(ctypes.Structure):
    _fields_ = [("Size", wt.ULONG), ("VendorID", wt.USHORT),
                ("ProductID", wt.USHORT), ("VersionNumber", wt.USHORT)]


class HIDP_CAPS(ctypes.Structure):
    _fields_ = [
        ("Usage", wt.USHORT), ("UsagePage", wt.USHORT),
        ("InputReportByteLength", wt.USHORT),
        ("OutputReportByteLength", wt.USHORT),
        ("FeatureReportByteLength", wt.USHORT),
        ("Reserved", wt.USHORT * 17),
        ("NumberLinkCollectionNodes", wt.USHORT),
        ("NumberInputButtonCaps", wt.USHORT),
        ("NumberInputValueCaps", wt.USHORT),
        ("NumberInputDataIndices", wt.USHORT),
        ("NumberOutputButtonCaps", wt.USHORT),
        ("NumberOutputValueCaps", wt.USHORT),
        ("NumberOutputDataIndices", wt.USHORT),
        ("NumberFeatureButtonCaps", wt.USHORT),
        ("NumberFeatureValueCaps", wt.USHORT),
        ("NumberFeatureDataIndices", wt.USHORT),
    ]


class HIDP_RANGE(ctypes.Structure):
    _fields_ = [("UsageMin", wt.USHORT), ("UsageMax", wt.USHORT),
                ("StringMin", wt.USHORT), ("StringMax", wt.USHORT),
                ("DesignatorMin", wt.USHORT), ("DesignatorMax", wt.USHORT),
                ("DataIndexMin", wt.USHORT), ("DataIndexMax", wt.USHORT)]


class HIDP_NOTRANGE(ctypes.Structure):
    _fields_ = [("Usage", wt.USHORT), ("Reserved1", wt.USHORT),
                ("StringIndex", wt.USHORT), ("Reserved2", wt.USHORT),
                ("DesignatorIndex", wt.USHORT), ("Reserved3", wt.USHORT),
                ("DataIndex", wt.USHORT), ("Reserved4", wt.USHORT)]


class HIDP_UNION(ctypes.Union):
    _fields_ = [("Range", HIDP_RANGE), ("NotRange", HIDP_NOTRANGE)]


class HIDP_VALUE_CAPS(ctypes.Structure):
    _fields_ = [
        ("UsagePage", wt.USHORT), ("ReportID", ctypes.c_ubyte),
        ("IsAlias", ctypes.c_ubyte), ("BitField", wt.USHORT),
        ("LinkCollection", wt.USHORT), ("LinkUsage", wt.USHORT),
        ("LinkUsagePage", wt.USHORT), ("IsRange", ctypes.c_ubyte),
        ("IsStringRange", ctypes.c_ubyte), ("IsDesignatorRange", ctypes.c_ubyte),
        ("IsAbsolute", ctypes.c_ubyte), ("HasNull", ctypes.c_ubyte),
        ("Reserved", ctypes.c_ubyte), ("BitSize", wt.USHORT),
        ("ReportCount", wt.USHORT), ("Reserved2", wt.USHORT * 5),
        ("UnitsExp", wt.ULONG), ("Units", wt.ULONG),
        ("LogicalMin", wt.LONG), ("LogicalMax", wt.LONG),
        ("PhysicalMin", wt.LONG), ("PhysicalMax", wt.LONG),
        ("u", HIDP_UNION),
    ]


class SP_DEVICE_INTERFACE_DATA(ctypes.Structure):
    _fields_ = [("cbSize", wt.DWORD), ("InterfaceClassGuid", GUID),
                ("Flags", wt.DWORD), ("Reserved", ctypes.c_void_p)]


class SP_DEVINFO_DATA(ctypes.Structure):
    _fields_ = [("cbSize", wt.DWORD), ("ClassGuid", GUID),
                ("DevInst", wt.DWORD), ("Reserved", ctypes.c_size_t)]


setupapi.SetupDiGetClassDevsW.restype = wt.HANDLE
setupapi.SetupDiGetClassDevsW.argtypes = [ctypes.POINTER(GUID), wt.LPCWSTR,
                                          wt.HWND, wt.DWORD]
setupapi.SetupDiEnumDeviceInterfaces.argtypes = [
    wt.HANDLE, ctypes.c_void_p, ctypes.POINTER(GUID), wt.DWORD,
    ctypes.POINTER(SP_DEVICE_INTERFACE_DATA)]
setupapi.SetupDiGetDeviceInterfaceDetailW.argtypes = [
    wt.HANDLE, ctypes.POINTER(SP_DEVICE_INTERFACE_DATA), ctypes.c_void_p,
    wt.DWORD, ctypes.POINTER(wt.DWORD), ctypes.c_void_p]
setupapi.SetupDiDestroyDeviceInfoList.argtypes = [wt.HANDLE]
setupapi.SetupDiEnumDeviceInfo.argtypes = [
    wt.HANDLE, wt.DWORD, ctypes.POINTER(SP_DEVINFO_DATA)]
setupapi.SetupDiGetDeviceInstanceIdW.argtypes = [
    wt.HANDLE, ctypes.POINTER(SP_DEVINFO_DATA), wt.LPWSTR, wt.DWORD,
    ctypes.POINTER(wt.DWORD)]
hid.HidD_GetAttributes.argtypes = [wt.HANDLE, ctypes.POINTER(HIDD_ATTRIBUTES)]
hid.HidD_GetPreparsedData.argtypes = [wt.HANDLE, ctypes.POINTER(ctypes.c_void_p)]
hid.HidD_FreePreparsedData.argtypes = [ctypes.c_void_p]
hid.HidP_GetCaps.argtypes = [ctypes.c_void_p, ctypes.POINTER(HIDP_CAPS)]
hid.HidD_GetProductString.argtypes = [wt.HANDLE, ctypes.c_void_p, wt.ULONG]
hid.HidD_GetManufacturerString.argtypes = [wt.HANDLE, ctypes.c_void_p, wt.ULONG]
hid.HidD_GetFeature.argtypes = [wt.HANDLE, ctypes.c_void_p, wt.ULONG]
hid.HidD_SetFeature.argtypes = [wt.HANDLE, ctypes.c_void_p, wt.ULONG]
hid.HidD_SetOutputReport.argtypes = [wt.HANDLE, ctypes.c_void_p, wt.ULONG]
hid.HidP_GetValueCaps.argtypes = [ctypes.c_int, ctypes.POINTER(HIDP_VALUE_CAPS),
                                  ctypes.POINTER(wt.USHORT), ctypes.c_void_p]
hid.HidP_GetValueCaps.restype = wt.ULONG
hid.HidP_GetButtonCaps.argtypes = hid.HidP_GetValueCaps.argtypes
hid.HidD_GetInputReport.argtypes = [wt.HANDLE, ctypes.c_void_p, wt.ULONG]
hid.HidP_GetUsageValue.argtypes = [ctypes.c_int, wt.USHORT, wt.USHORT, wt.USHORT,
                                   ctypes.POINTER(wt.ULONG), ctypes.c_void_p,
                                   ctypes.c_void_p, wt.ULONG]
hid.HidP_GetUsageValue.restype = wt.ULONG
# HidP_* 返回 NTSTATUS：成功是 0x00110000，失败码同样非 0，不能当布尔值用
HIDP_STATUS_SUCCESS = 0x00110000
GUID_DEVINTERFACE_HID = GUID("{4D1E55B2-F16F-11CF-88CB-001111000030}")
DIGCF_PRESENT = 0x02
DIGCF_DEVICEINTERFACE = 0x10
HIDP_FEATURE = 2


@dataclasses.dataclass
class HidIface:
    path: str
    vid: int
    pid: int
    usage_page: int
    usage: int
    input_len: int
    output_len: int
    feature_len: int
    product: str = ""
    manufacturer: str = ""
    instance: str = ""

    @property
    def label(self) -> str:
        return (f"{self.vid:04X}:{self.pid:04X} "
                f"UP={self.usage_page:04X} U={self.usage:04X} "
                f"in={self.input_len} out={self.output_len} feat={self.feature_len}")


def _open_path(path: str, access: int, overlapped: bool = False) -> int:
    flags = FILE_FLAG_OVERLAPPED if overlapped else 0
    return kernel32.CreateFileW(path, access, FILE_SHARE_RW, None,
                                OPEN_EXISTING, flags, None)


_PATH_ID = re.compile(r"vid_([0-9a-f]{4})&pid_([0-9a-f]{4})", re.I)


def hid_paths() -> list[str]:
    """列出当前所有 HID 接口路径；不打开设备，几毫秒内完成。"""
    hdev = setupapi.SetupDiGetClassDevsW(
        ctypes.byref(GUID_DEVINTERFACE_HID), None, None,
        DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
    if hdev == INVALID_HANDLE_VALUE or not hdev:
        return []
    out = []
    try:
        idx = 0
        while True:
            did = SP_DEVICE_INTERFACE_DATA()
            did.cbSize = ctypes.sizeof(did)
            if not setupapi.SetupDiEnumDeviceInterfaces(
                    hdev, None, ctypes.byref(GUID_DEVINTERFACE_HID), idx,
                    ctypes.byref(did)):
                break
            idx += 1
            need = wt.DWORD(0)
            setupapi.SetupDiGetDeviceInterfaceDetailW(
                hdev, ctypes.byref(did), None, 0, ctypes.byref(need), None)
            if not need.value:
                continue
            buf = ctypes.create_string_buffer(need.value)
            ctypes.cast(buf, ctypes.POINTER(wt.DWORD))[0] = 8
            if setupapi.SetupDiGetDeviceInterfaceDetailW(
                    hdev, ctypes.byref(did), buf, need.value,
                    ctypes.byref(need), None):
                # DevicePath 紧跟在 cbSize(DWORD) 之后，偏移 4
                out.append(ctypes.wstring_at(ctypes.addressof(buf) + 4))
    finally:
        setupapi.SetupDiDestroyDeviceInfoList(hdev)
    return out


def path_id(path: str) -> Optional[tuple[int, int]]:
    m = _PATH_ID.search(path)
    return (int(m[1], 16), int(m[2], 16)) if m else None


def present_ids() -> set[tuple[int, int]]:
    """当前插着的设备 VID:PID，只看路径，不打开设备。"""
    return {i for i in map(path_id, hid_paths()) if i}


def _describe(path: str) -> Optional[HidIface]:
    h = _open_path(path, 0)
    if not h or h == INVALID_HANDLE_VALUE:
        return None
    try:
        attrs = HIDD_ATTRIBUTES()
        attrs.Size = ctypes.sizeof(attrs)
        hid.HidD_GetAttributes(h, ctypes.byref(attrs))
        caps = HIDP_CAPS()
        pp = ctypes.c_void_p()
        if hid.HidD_GetPreparsedData(h, ctypes.byref(pp)):
            hid.HidP_GetCaps(pp, ctypes.byref(caps))
            hid.HidD_FreePreparsedData(pp)
        prod = ctypes.create_unicode_buffer(256)
        hid.HidD_GetProductString(h, prod, 512)
        manu = ctypes.create_unicode_buffer(256)
        hid.HidD_GetManufacturerString(h, manu, 512)
        return HidIface(
            path=path, vid=attrs.VendorID, pid=attrs.ProductID,
            usage_page=caps.UsagePage, usage=caps.Usage,
            input_len=caps.InputReportByteLength,
            output_len=caps.OutputReportByteLength,
            feature_len=caps.FeatureReportByteLength,
            product=prod.value, manufacturer=manu.value,
            instance="\\".join(path[4:].split("#")[:3]))
    finally:
        kernel32.CloseHandle(h)


def enumerate_hid(only: Optional[set] = None) -> list[HidIface]:
    """枚举 HID 接口。only 给出 {(vid, pid)} 时跳过无关设备，不去打开它们。"""
    out = []
    for path in hid_paths():
        ident = path_id(path)
        if only is not None and ident is not None and ident not in only:
            continue
        iface = _describe(path)
        if iface is not None:
            out.append(iface)
    return out


class HidError(OSError):
    pass


class OVERLAPPED(ctypes.Structure):
    _fields_ = [("Internal", ctypes.c_void_p), ("InternalHigh", ctypes.c_void_p),
                ("Offset", wt.DWORD), ("OffsetHigh", wt.DWORD),
                ("hEvent", wt.HANDLE)]


class HidDevice:
    """一个打开的 HID 接口。

    读句柄单独用 FILE_FLAG_OVERLAPPED 打开，绝不在同一个句柄上并发做
    阻塞 ReadFile 和 WriteFile / IOCTL（实测会直接卡死进程）。
    """

    def __init__(self, path: str, write: bool = False):
        self.path = path
        self.write_mode = write
        self.h = 0
        self.rh = 0
        access = GENERIC_READ | (GENERIC_WRITE if write else 0)
        self.h = _open_path(path, access)
        if not self.h or self.h == INVALID_HANDLE_VALUE:
            err = ctypes.get_last_error()
            if write:       # 有些鼠标接口拒绝读权限，只写也能收发 Feature
                self.h = _open_path(path, GENERIC_WRITE)
                if not self.h or self.h == INVALID_HANDLE_VALUE:
                    self.h = _open_path(path, 0)
            if not self.h or self.h == INVALID_HANDLE_VALUE:
                raise HidError(f"打开接口失败（错误码 {err}）")
            self.write_mode = False
        self.rh = _open_path(path, GENERIC_READ, overlapped=True)
        if not self.rh or self.rh == INVALID_HANDLE_VALUE:
            self.rh = 0

    def close(self):
        for h in (self.rh, self.h):
            if h and h != INVALID_HANDLE_VALUE:
                kernel32.CloseHandle(h)
        self.rh = 0
        self.h = 0

    def write_output(self, data: bytes) -> int:
        buf = ctypes.create_string_buffer(data, len(data))
        written = wt.DWORD(0)
        ok = kernel32.WriteFile(self.h, buf, len(data),
                                ctypes.byref(written), None)
        if not ok:
            raise HidError(f"写入失败（错误码 {ctypes.get_last_error()}）")
        return written.value

    def read_input(self, length: int, timeout_ms: int = 800) -> Optional[bytes]:
        if not self.rh:
            return None
        ev = kernel32.CreateEventW(None, True, False, None)
        if not ev:
            return None
        try:
            ov = OVERLAPPED()
            ov.hEvent = ev
            buf = ctypes.create_string_buffer(length)
            got = wt.DWORD(0)
            ok = kernel32.ReadFile(self.rh, buf, length,
                                   ctypes.byref(got), ctypes.byref(ov))
            if not ok and ctypes.get_last_error() != ERROR_IO_PENDING:
                return None
            if kernel32.WaitForSingleObject(ev, timeout_ms) == WAIT_TIMEOUT:
                # 必须等取消真正结束，否则驱动可能写入已释放的缓冲区；
                # 若取消前恰好读完，数据照常返回
                kernel32.CancelIoEx(self.rh, ctypes.byref(ov))
                if not kernel32.GetOverlappedResult(
                        self.rh, ctypes.byref(ov), ctypes.byref(got), True):
                    return None
                return bytes(buf.raw[:got.value])
            kernel32.GetOverlappedResult(self.rh, ctypes.byref(ov),
                                         ctypes.byref(got), False)
            return bytes(buf.raw[:got.value])
        finally:
            kernel32.CloseHandle(ev)

    def get_feature(self, length: int) -> Optional[bytes]:
        buf = ctypes.create_string_buffer(length)
        if hid.HidD_GetFeature(self.h, buf, length):
            return bytes(buf.raw[:length])
        return None

    def get_feature_report(self, report_id: int, length: int) -> Optional[bytes]:
        buf = ctypes.create_string_buffer(length)
        ctypes.cast(buf, ctypes.POINTER(ctypes.c_ubyte))[0] = report_id & 0xFF
        if hid.HidD_GetFeature(self.h, buf, length):
            return bytes(buf.raw[:length])
        return None

    def set_feature(self, data: bytes) -> bool:
        buf = ctypes.create_string_buffer(data, len(data))
        return bool(hid.HidD_SetFeature(self.h, buf, len(data)))

    def get_input_report(self, report_id: int, length: int) -> Optional[bytes]:
        buf = ctypes.create_string_buffer(bytes([report_id]), length)
        if hid.HidD_GetInputReport(self.h, buf, length):
            return bytes(buf.raw[:length])
        return None

    def set_output_report(self, data: bytes) -> bool:
        buf = ctypes.create_string_buffer(data, len(data))
        return bool(hid.HidD_SetOutputReport(self.h, buf, len(data)))

    def drain(self):
        while self.rh and self.read_input(256, 15):
            pass

    def value_caps(self, kind: int) -> list[HIDP_VALUE_CAPS]:
        pp = ctypes.c_void_p()
        if not hid.HidD_GetPreparsedData(self.h, ctypes.byref(pp)):
            return []
        try:
            n = wt.USHORT(0)
            hid.HidP_GetValueCaps(kind, None, ctypes.byref(n), pp)
            if not n.value:
                return []
            arr = (HIDP_VALUE_CAPS * n.value)()
            if (hid.HidP_GetValueCaps(kind, arr, ctypes.byref(n), pp)
                    != HIDP_STATUS_SUCCESS):
                return []
            return list(arr[:n.value])
        finally:
            hid.HidD_FreePreparsedData(pp)

    def usage_value(self, kind: int, report: bytes,
                    cap: HIDP_VALUE_CAPS) -> Optional[int]:
        pp = ctypes.c_void_p()
        if not hid.HidD_GetPreparsedData(self.h, ctypes.byref(pp)):
            return None
        try:
            val = wt.ULONG(0)
            buf = ctypes.create_string_buffer(report, len(report))
            usage = (cap.u.NotRange.Usage if not cap.IsRange
                     else cap.u.Range.UsageMin)
            rc = hid.HidP_GetUsageValue(kind, cap.UsagePage, cap.LinkCollection,
                                        usage, ctypes.byref(val),
                                        pp, buf, len(report))
            return val.value if rc == HIDP_STATUS_SUCCESS else None
        finally:
            hid.HidD_FreePreparsedData(pp)


# ===========================================================================
# 读取结果
# ===========================================================================
@dataclasses.dataclass
class Reading:
    ok: bool = False
    level: Optional[int] = None
    status: str = "unknown"
    source: str = ""
    detail: str = ""
    name: str = ""
    raw: bytes = b""
    ts: float = dataclasses.field(default_factory=time.time)
    present: bool = True     # 设备接口是否存在（False = 真的没插）
    stale: bool = False      # True = 本次没读到，用的是上次成功值
    vid: int = 0
    pid: int = 0
    usage_page: int = 0
    hid_known: bool = False
    kind: str = ""           # 见 KINDS，界面图标用；空串表示认不出

    @property
    def text(self) -> str:
        return f"{self.level}%" if self.ok and self.level is not None else "未连接"


def _clamp(v, lo=0, hi=100):
    return max(lo, min(hi, int(v)))


# ===========================================================================
def _battery_percent(usage_page: int, usage: int, val: int,
                     cap: HIDP_VALUE_CAPS) -> int:
    """通用设备页的电池强度按逻辑范围换算成百分比；其余字段本身就是百分比。"""
    lo, hi = cap.LogicalMin, cap.LogicalMax
    if (usage_page, usage) == (0x0006, 0x0020) and hi > lo:
        return _clamp(round((val - lo) * 100 / (hi - lo)))
    return _clamp(val)


def read_standard_battery(iface: HidIface) -> Optional[Reading]:
    if not iface.feature_len:
        return None
    dev = HidDevice(iface.path, write=False)
    try:
        for cap in dev.value_caps(HIDP_FEATURE):
            usage = cap.u.NotRange.Usage if not cap.IsRange else cap.u.Range.UsageMin
            if (cap.UsagePage, usage) not in ((0x0006, 0x0020), (0x000D, 0x003B),
                                              (0x0085, 0x0065)):
                continue
            rep = dev.get_feature_report(cap.ReportID, iface.feature_len)
            if not rep:
                continue
            val = dev.usage_value(HIDP_FEATURE, rep, cap)
            if val is None:
                continue
            return Reading(ok=True,
                           level=_battery_percent(cap.UsagePage, usage, val, cap),
                           source="标准 HID 电量字段",
                           detail=f"UsagePage=0x{cap.UsagePage:04X} "
                                  f"Usage=0x{usage:04X} 原={val}", raw=rep)
    except HidError as e:
        return Reading(ok=False, source="标准 HID 电量字段", detail=str(e))
    finally:
        dev.close()
    return None


def device_key(vid: int, pid: int) -> str:
    return f"x{vid:04X}{pid:04X}"


def has_device_protocol(vid: int, pid: int) -> bool:
    """内置厂商协议，或保存过协议（标准 HID / 抓包）。"""
    return (vendors.supported(vid, pid)
            or f"{vid:04X}:{pid:04X}" in user_protocols())


def save_standard_protocol(vid: int, pid: int, kind: str = "standard") -> None:
    """记下这台设备能读：standard = 标准 HID / XInput，vendor = 整厂通配协议。"""
    key = f"{vid:04X}:{pid:04X}"
    with _CONFIG_LOCK:
        cfg = load_config()
        protos = cfg.get("protocols")
        if not isinstance(protos, dict):
            protos = {}
        if key not in protos:
            protos[key] = {"kind": kind}
            cfg["protocols"] = protos
            save_config(cfg)


def _id_pair(text: str):
    try:
        a, b = str(text).split(":", 1)
        return int(a, 16), int(b, 16)
    except Exception:
        return None


def device_aliases() -> dict:
    """有线直连的 VID:PID → 已保存的无线设备；内置的加上配置里的。"""
    out = vendors.wired_aliases()
    raw = load_config().get("aliases")
    if not isinstance(raw, dict):
        return out
    for src, dst in raw.items():
        a = _id_pair(src)
        b = _id_pair(dst)
        if a and b:
            out[f"{a[0]:04X}:{a[1]:04X}"] = f"{b[0]:04X}:{b[1]:04X}"
    return out


def ignored_ids() -> set:
    raw = load_config().get("ignored")
    if not isinstance(raw, list):
        return set()
    return {p for p in (_id_pair(x) for x in raw) if p}


def load_saved_devices() -> list:
    raw = load_config().get("devices")
    if not isinstance(raw, list):
        return []
    out = []
    for d in raw:
        try:
            vid = int(d["vid"])
            pid = int(d["pid"])
        except Exception:
            continue
        item = {"vid": vid, "pid": pid, "name": str(d.get("name", ""))}
        if d.get("kind") in KINDS:      # 用户手动选过的类别
            item["kind"] = d["kind"]
        out.append(item)
    return out


def save_saved_devices(devs: list) -> None:
    with _CONFIG_LOCK:
        cfg = load_config()
        cfg["devices"] = devs
        save_config(cfg)


KINDS = ("mouse", "keyboard", "headset", "gamepad", "other")
_KIND_WORDS = (
    ("headset", ("耳机", "耳麦", "headset", "headphone", "earphone", "earbud")),
    ("keyboard", ("键盘", "keyboard")),
    ("mouse", ("鼠标", "mouse")),
    ("gamepad", ("手柄", "摇杆", "gamepad", "joystick", "game controller",
                 "wireless controller", "xbox", "dualsense", "dualshock")))
_KIND_USAGES = {(0x01, 0x02): "mouse", (0x01, 0x06): "keyboard",
                (0x01, 0x04): "gamepad", (0x01, 0x05): "gamepad"}
_INTERFACE = re.compile(r"&mi_([0-9a-f]{2})|&col([0-9a-f]{2})", re.I)
GUID_CLASS_MEDIA = GUID("{4D36E96C-E325-11CE-BFC1-08002BE10318}")


def audio_ids() -> set[tuple[int, int]]:
    """带 USB 声卡的设备 VID:PID；耳机接收器才有声卡。"""
    hdev = setupapi.SetupDiGetClassDevsW(
        ctypes.byref(GUID_CLASS_MEDIA), None, None, DIGCF_PRESENT)
    if hdev == INVALID_HANDLE_VALUE or not hdev:
        return set()
    out = set()
    try:
        info = SP_DEVINFO_DATA()
        info.cbSize = ctypes.sizeof(info)
        buf = ctypes.create_unicode_buffer(256)
        idx = 0
        while setupapi.SetupDiEnumDeviceInfo(hdev, idx, ctypes.byref(info)):
            idx += 1
            if setupapi.SetupDiGetDeviceInstanceIdW(
                    hdev, ctypes.byref(info), buf, len(buf), None):
                ident = path_id(buf.value)
                if ident:
                    out.add(ident)
    finally:
        setupapi.SetupDiDestroyDeviceInfoList(hdev)
    return out


def _kind_from_name(name: str) -> str:
    """名字里只提到一类设备才算数；“键鼠接收器”这类名字不下结论。"""
    low = name.lower()
    hits = [k for k, words in _KIND_WORDS if any(w in low for w in words)]
    return hits[0] if len(hits) == 1 else ""


def _interface_order(d: HidIface) -> tuple[int, int]:
    mi = col = 0
    for m in _INTERFACE.finditer(d.path):
        if m[1]:
            mi = int(m[1], 16)
        else:
            col = int(m[2], 16)
    return mi, col


def device_kind(vid: int, pid: int, name: str = "", ifaces=()) -> str:
    """猜设备类别，认不出时返回空串，不硬猜。

    依次看：内置表、名字、产品名、USB 声卡或电话用途（耳机）、HID 用途。
    鼠标接收器常附带键盘接口，反过来也一样，所以同时有几种用途时取排在
    最前面的接口，厂商一般把主功能放在那里。
    """
    profs = vendors.lookup(vid, pid, ifaces or None)
    guess = any(p.get("guess") for p in profs)
    if profs and profs[0]["pids"]:
        if profs[0].get("kind"):
            return profs[0]["kind"]
    elif ifaces or not guess:   # 整厂通配：几条说法一致才信，而且名字优先
        kinds = {p.get("kind") for p in profs}
        named = guess and _kind_from_name(" ".join((name, *(d.product for d in ifaces))))
        if len(kinds) == 1 and None not in kinds and not named:
            return kinds.pop()
    for text in (name, *dict.fromkeys(d.product for d in ifaces)):
        kind = _kind_from_name(text)
        if kind:
            return kind
    found = {}
    for d in sorted(ifaces, key=_interface_order):
        kind = _KIND_USAGES.get((d.usage_page, d.usage))
        if kind:
            found.setdefault(kind)
    # 有些手柄也带耳机孔和声卡，所以先排除手柄
    if ifaces and "gamepad" not in found and (
            any(d.usage_page == 0x0B for d in ifaces)
            or {(d.vid, d.pid) for d in ifaces} & audio_ids()):
        return "headset"
    return next(iter(found), "")


def guess_kind(dev: dict) -> str:
    """重新识别一台已保存的设备；没插着就沿用上次识别的结果。"""
    vid, pid = dev["vid"], dev["pid"]
    kind = device_kind(vid, pid, dev.get("name", ""), enumerate_hid({(vid, pid)}))
    last = _last_store().get(device_key(vid, pid))
    return kind or (last.get("kind", "") if isinstance(last, dict) else "")


def read_saved_device(dev: dict, ifaces=None) -> Reading:
    vid = int(dev["vid"])
    pid = int(dev["pid"])
    name = dev.get("name") or ""
    ifaces = ifaces if ifaces is not None else enumerate_hid()
    key = f"{vid:04X}:{pid:04X}"
    exact = [d for d in ifaces if d.vid == vid and d.pid == pid]
    alias_cand = []
    for src, dst in device_aliases().items():
        if dst != key:
            continue
        pair = _id_pair(src)
        if not pair:
            continue
        alt = [d for d in ifaces
               if d.vid == pair[0] and d.pid == pair[1]]
        if alt:
            alias_cand = alt
            break
    # 有线别名优先，插线充电时直接读有线接口
    cand = alias_cand or exact
    alias_used = bool(alias_cand)
    if not cand:
        return Reading(ok=False, present=False,
                       name=name or key,
                       status=("unplugged" if has_device_protocol(vid, pid)
                               else "unknown_proto"),
                       vid=vid, pid=pid, detail="未连接",
                       kind=device_kind(vid, pid, name))
    prod = next((d.product for d in cand if d.product), "")
    if not name:
        name = prod or f"{vid:04X}:{pid:04X}"
    # 读取顺序：标准 HID → 内置厂商协议（VID:PID 必须在表里）→ XInput → 抓包协议。
    # 不在表里的设备不做厂商协议试探；整厂通配只用于厂商自己的 VID 和专用接口。
    r, refused = None, ""
    for d in cand:
        try:
            rr = read_standard_battery(d)
        except Exception:
            rr = None
        if rr and rr.ok and rr.level is not None:
            r = rr
            break
    proto = user_protocols().get(key)
    if r is not None:
        if proto is None:
            # 标准 HID 能直接读：保存成协议，之后休眠也算“有协议”
            save_standard_protocol(vid, pid)
    else:
        # 走有线别名时，接口的 VID:PID 与保存的设备不同，按实际接口查表
        table = vendors.lookup(cand[0].vid, cand[0].pid, cand)
        for prof in table:
            try:
                got = vendors.read(cand, prof, HidDevice)
            except vendors.NoBattery as e:
                refused = str(e)
                continue
            except Exception:
                continue
            if got:
                r = _vendor_reading(got, prof["name"])
                if prof.get("guess") and proto is None:
                    save_standard_protocol(vid, pid, "vendor")
                    proto = {"kind": "vendor"}
                break
        if r is None and all(p.get("guess") for p in table) and any("&ig_" in d.path.lower() for d in cand):
            got = vendors.read_xinput(cand[0].vid, cand[0].pid)
            if got:
                r = _vendor_reading(got, "XInput 四档")
                if proto is None:
                    save_standard_protocol(vid, pid)
        if (r is None and proto is not None
                and proto.get("kind", "captured") not in ("standard", "vendor")):
            try:
                rr = _read_user_protocol(cand, proto)
                if rr and rr.ok:
                    r = rr
            except Exception:
                pass
    # 厂商通用协议要看接口合不合；明确回复不支持的，也当作未知设备
    supported = key in user_protocols() or (
        not refused and vendors.supported(cand[0].vid, cand[0].pid, cand))
    if r is None:
        r = Reading(
            ok=False, present=True, name=name,
            status="asleep" if supported else "unknown_proto",
            detail=("设备休眠" if supported
                    else refused or "协议未知，无法读取电量"))
    elif not r.ok and supported and r.status != "charging":
        r.status = "asleep"
        r.source = ("标准 HID 电量"
                    if proto is not None and proto.get("kind") == "standard"
                    else "厂商协议" if proto is not None and proto.get("kind") == "vendor"
                    else "抓包协议")
        r.detail = "设备休眠"
    if alias_used and r.ok and r.source:
        r.source = "有线别名 · " + r.source
    r.name = name
    r.present = True
    meta = next((d for d in cand if d.usage_page >= 0xFF00), cand[0])
    r.vid, r.pid = vid, pid
    r.usage_page = meta.usage_page
    r.hid_known = True
    r.kind = device_kind(vid, pid, name, exact or cand)
    return r


# ---------------------------------------------------------------------------
def _last_store() -> dict:
    cfg = load_config()
    last = cfg.get("last")
    return last if isinstance(last, dict) else {}


def _save_last(items: dict) -> None:
    """只写入仍在设备列表里的条目：刷新途中删掉的设备不会再冒出来。"""
    def change(cfg):
        last = cfg.get("last")
        if not isinstance(last, dict):
            last = cfg["last"] = {}
        alive = {device_key(d["vid"], d["pid"]) for d in load_saved_devices()}
        last.update({k: v for k, v in items.items() if k in alive})

    update_config(change)


def forget_last(vid: int, pid: int) -> None:
    with _CONFIG_LOCK:
        cfg = load_config()
        last = cfg.get("last")
        if isinstance(last, dict):
            last.pop(device_key(vid, pid), None)
            save_config(cfg)


def apply_last_known(res: dict[str, Reading],
                     save: bool = True) -> dict[str, Reading]:
    last = _last_store()
    fresh = {}
    out: dict[str, Reading] = {}
    for key, r in res.items():
        if not r.kind and isinstance(last.get(key), dict):
            r.kind = last[key].get("kind", "")      # 没插着时沿用上次的识别结果
        if r.ok and r.level is not None:
            fresh[key] = {"level": r.level, "ts": r.ts, "name": r.name,
                          "source": r.source, "status": r.status,
                          "vid": r.vid, "pid": r.pid,
                          "usage_page": r.usage_page,
                          "hid_known": r.hid_known, "kind": r.kind}
            out[key] = r
            continue
        if ((not r.ok) and key in last
                and r.status not in ("unknown_proto", "unplugged")):
            item = last[key]
            try:
                level = int(item.get("level"))
            except Exception:
                level = None
            if level is not None:
                ts = float(item.get("ts", time.time()))
                stamp = time.strftime("%H:%M", time.localtime(ts))
                out[key] = Reading(
                    ok=True, level=level,
                    # 充电状态只对当时有效，沿用旧电量时不再显示“充电中”
                    status=("unknown" if item.get("status") == "charging"
                            else item.get("status", "unknown")),
                    source=item.get("source", ""),
                    name=r.name or item.get("name", ""),
                    ts=ts, stale=True,
                    detail=f"上次更新 {stamp} · {r.detail}",
                    kind=r.kind)
                out[key].vid = int(item.get("vid", 0) or 0)
                out[key].pid = int(item.get("pid", 0) or 0)
                out[key].usage_page = int(item.get("usage_page", 0) or 0)
                out[key].hid_known = bool(item.get("hid_known", False))
                continue
        out[key] = r
    if fresh and save:
        _save_last(fresh)
    return out


# ===========================================================================
def reg_dword(path: str, name: str, default: int = 0) -> int:
    advapi32.RegGetValueW.argtypes = [ctypes.c_void_p, wt.LPCWSTR, wt.LPCWSTR,
                                      wt.DWORD, ctypes.POINTER(wt.DWORD),
                                      ctypes.c_void_p, ctypes.POINTER(wt.DWORD)]
    advapi32.RegGetValueW.restype = wt.LONG
    val = wt.DWORD(0)
    size = wt.DWORD(4)
    try:
        rc = advapi32.RegGetValueW(
            ctypes.c_void_p(0x80000001),  # HKEY_CURRENT_USER
            path, name, 0x00000010, None,
            ctypes.byref(val), ctypes.byref(size))
        if rc == 0:
            return val.value
    except Exception:
        pass
    return default


def is_light_theme() -> bool:
    return reg_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                     "AppsUseLightTheme", 1) != 0


# ===========================================================================
def _shell_folder(csidl: int) -> str:
    buf = ctypes.create_unicode_buffer(260)
    shell32.SHGetFolderPathW(None, csidl, None, 0, buf)
    return buf.value


def desktop_dir() -> str:
    return _shell_folder(0x0010)  # CSIDL_DESKTOPDIRECTORY


def cpu_times() -> tuple[int, int]:
    """开机以来全部核心的（空闲, 总）时间。"""
    idle, kernel, user = wt.FILETIME(), wt.FILETIME(), wt.FILETIME()
    kernel32.GetSystemTimes(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user))
    i, k, u = (t.dwHighDateTime << 32 | t.dwLowDateTime for t in (idle, kernel, user))
    return i, k + u         # 内核时间里已经包含空闲时间


def logon_age() -> float:
    """桌面（资源管理器）启动了多少秒。开了快速启动时系统运行时间不会清零，不能用。"""
    user32 = ctypes.WinDLL("user32")
    user32.GetShellWindow.restype = wt.HWND
    pid = wt.DWORD()
    user32.GetWindowThreadProcessId(wt.HWND(user32.GetShellWindow()), ctypes.byref(pid))
    open_process = ctypes.WinDLL("kernel32").OpenProcess
    open_process.restype = wt.HANDLE
    h = open_process(0x1000, False, pid.value) if pid.value else None
    if not h:
        return 0.0          # 桌面还没出来
    try:
        made, *rest = (wt.FILETIME() for _ in range(4))
        if not kernel32.GetProcessTimes(wt.HANDLE(h), ctypes.byref(made),
                                        *(ctypes.byref(t) for t in rest)):
            return float("inf")
        ticks = made.dwHighDateTime << 32 | made.dwLowDateTime
        return time.time() - (ticks / 1e7 - 11644473600)
    finally:
        kernel32.CloseHandle(wt.HANDLE(h))


def startup_dir() -> str:
    return _shell_folder(0x0007)  # CSIDL_STARTUP


def startup_lnk() -> str:
    return os.path.join(startup_dir(), "2.4G.lnk")


def legacy_startup_lnk() -> str:
    return os.path.join(startup_dir(), "电量托盘.lnk")


def startup_enabled() -> bool:
    return (os.path.isfile(startup_lnk())
            or os.path.isfile(legacy_startup_lnk()))


def project_dir() -> str:
    return os.path.dirname(script_path())


def script_path() -> str:
    if getattr(sys, "frozen", False):
        return os.path.abspath(sys.executable)
    return os.path.join(os.path.dirname(os.path.dirname(
        os.path.abspath(__file__))), "my_devices.py")


def pythonw_path() -> str:
    exe = sys.executable or ""
    if exe.lower().endswith("python.exe"):
        cand = exe[:-len("python.exe")] + "pythonw.exe"
        if os.path.isfile(cand):
            return cand
    if exe.lower().endswith("pythonw.exe"):
        return exe
    return exe


def _com_method(obj, index, restype, *argtypes):
    vt = ctypes.cast(obj, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p)))[0]
    proto = ctypes.WINFUNCTYPE(restype, ctypes.c_void_p, *argtypes)
    return proto(vt[index])


def create_shortcut(lnk_path: str, target: str, args: str = "",
                    workdir: str = "", desc: str = "",
                    icon: str = "") -> None:
    ole32.CoInitializeEx(None, 0x2)  # COINIT_APARTMENTTHREADED
    CLSID_ShellLink = GUID("{00021401-0000-0000-C000-000000000046}")
    IID_IShellLinkW = GUID("{000214F9-0000-0000-C000-000000000046}")
    IID_IPersistFile = GUID("{0000010B-0000-0000-C000-000000000046}")

    psl = ctypes.c_void_p()
    hr = ole32.CoCreateInstance(ctypes.byref(CLSID_ShellLink), None, 1,
                                ctypes.byref(IID_IShellLinkW), ctypes.byref(psl))
    if hr != 0 or not psl:
        raise RuntimeError(f"CoCreateInstance(CLSID_ShellLink) 失败 hr=0x{hr & 0xFFFFFFFF:08X}")

    # IShellLinkW: SetPath=20, SetArguments=11, SetWorkingDirectory=9,
    #              SetDescription=7, SetIconLocation=17
    _com_method(psl, 20, ctypes.c_long, ctypes.c_wchar_p)(psl, ctypes.c_wchar_p(target))
    if args:
        _com_method(psl, 11, ctypes.c_long, ctypes.c_wchar_p)(psl, ctypes.c_wchar_p(args))
    if workdir:
        _com_method(psl, 9, ctypes.c_long, ctypes.c_wchar_p)(psl, ctypes.c_wchar_p(workdir))
    if desc:
        _com_method(psl, 7, ctypes.c_long, ctypes.c_wchar_p)(psl, ctypes.c_wchar_p(desc))
    if icon:
        _com_method(psl, 17, ctypes.c_long, ctypes.c_wchar_p, ctypes.c_int)(
            psl, ctypes.c_wchar_p(icon), 0)

    ppf = ctypes.c_void_p()
    _com_method(psl, 0, ctypes.c_long, ctypes.POINTER(GUID),
                ctypes.POINTER(ctypes.c_void_p))(
        psl, ctypes.byref(IID_IPersistFile), ctypes.byref(ppf))
    if not ppf:
        _com_method(psl, 2, ctypes.c_ulong)(psl)
        raise RuntimeError("QueryInterface(IPersistFile) 失败")
    # IPersistFile: Save=6, SaveCompleted=7
    _com_method(ppf, 6, ctypes.c_long, ctypes.c_wchar_p, ctypes.c_int)(
        ppf, ctypes.c_wchar_p(lnk_path), 1)
    _com_method(ppf, 2, ctypes.c_ulong)(ppf)
    _com_method(psl, 2, ctypes.c_ulong)(psl)
    ole32.CoUninitialize()


def install_startup() -> bool:
    path = startup_lnk()
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if getattr(sys, "frozen", False):
        create_shortcut(path, script_path(), "--startup", project_dir(),
                        "2.4G", script_path())
    else:
        create_shortcut(path, pythonw_path(), f'"{script_path()}" --startup',
                        project_dir(), "2.4G", pythonw_path())
    if os.path.isfile(path):
        try:
            os.remove(legacy_startup_lnk())
        except FileNotFoundError:
            pass
    return os.path.isfile(path)


def remove_startup() -> None:
    for p in (startup_lnk(), legacy_startup_lnk()):
        try:
            os.remove(p)
        except FileNotFoundError:
            pass


def migrate_startup_link() -> None:
    """把旧的“电量托盘.lnk”迁移成“2.4G.lnk”，指向当前程序。"""
    if os.path.isfile(legacy_startup_lnk()):
        try:
            install_startup()
        except Exception:
            pass


kernel32.CreateSymbolicLinkW.restype = wt.BOOL
kernel32.CreateSymbolicLinkW.argtypes = [wt.LPCWSTR, wt.LPCWSTR, wt.DWORD]


def _create_dir_link(link: str, target: str) -> bool:
    try:
        if kernel32.CreateSymbolicLinkW(link, target, 0x1 | 0x2):
            if os.path.isdir(link):
                return True
    except Exception:
        pass
    # 降级：junction
    import subprocess
    try:
        subprocess.run(["cmd", "/c", "mklink", "/J", link, target],
                       capture_output=True, shell=False)
        return os.path.isdir(link)
    except Exception:
        return False


def _create_file_link(link: str, target: str) -> bool:
    try:
        if kernel32.CreateSymbolicLinkW(link, target, 0x2):
            if os.path.isfile(link):
                return True
    except Exception:
        pass
    try:
        os.link(target, link)
        return os.path.isfile(link)
    except Exception:
        pass
    # 跨卷或没有建符号链接的权限：改建 .lnk
    try:
        create_shortcut(link + ".lnk", target, "", project_dir(),
                        "外设电量启动脚本", pythonw_path())
        return os.path.isfile(link + ".lnk")
    except Exception:
        return False


def install_desktop_links() -> list[str]:
    created = []
    desk = desktop_dir()
    if getattr(sys, "frozen", False):
        lnk = os.path.join(desk, "外设电量.lnk")
        if not os.path.exists(lnk):
            try:
                create_shortcut(lnk, script_path(), "", project_dir(),
                                "外设电量", script_path())
                created.append(lnk)
            except Exception:
                pass
        return created
    dlink = os.path.join(desk, "外设电量")
    flink = os.path.join(desk, "my_devices.py")
    if not os.path.exists(dlink):
        if _create_dir_link(dlink, project_dir()):
            created.append(dlink)
    if not os.path.exists(flink):
        if _create_file_link(flink, script_path()):
            created.append(flink if os.path.exists(flink) else flink + ".lnk")
    return created


# ===========================================================================
def config_dir() -> str:
    base = os.environ.get("APPDATA") or project_dir()
    return os.path.join(base, "BatteryTray")


def config_file() -> str:
    return os.path.join(config_dir(), "config.json")


def clamp_interval(sec) -> int:
    try:
        sec = int(sec)
    except Exception:
        return 60
    return max(30, min(1800, sec))


_CONFIG_LOCK = threading.RLock()


def _read_config_file(path: str):
    """读一份配置；带 BOM 也能读。失败返回 None。"""
    try:
        with open(path, "r", encoding="utf-8-sig") as f:
            data = json.load(f)
        return data if isinstance(data, dict) else None
    except Exception:
        return None


_CONFIG_CACHE = {"stamp": None, "text": ""}


def load_config() -> dict:
    """读配置。文件没变时用内存里的内容，每次都返回独立副本。"""
    with _CONFIG_LOCK:
        path = config_file()
        try:
            st = os.stat(path)
            stamp = (path, st.st_mtime_ns, st.st_size)
        except OSError:
            stamp = None
        if stamp is not None and stamp == _CONFIG_CACHE["stamp"]:
            return json.loads(_CONFIG_CACHE["text"])
        data = _read_config_file(path)
        if data is not None:
            _CONFIG_CACHE.update(stamp=stamp, text=json.dumps(data))
            return data
        # 主文件缺失或损坏时，退回上一次保存成功的备份
        for alt in (path + ".bak", path + ".old"):
            data = _read_config_file(alt)
            if data is not None:
                return data
        return {}


def save_config(data: dict) -> None:
    with _CONFIG_LOCK:
        try:
            directory = config_dir()
            os.makedirs(directory, exist_ok=True)
            path = config_file()
            tmp = path + ".tmp"
            with open(tmp, "w", encoding="utf-8") as f:
                json.dump(data, f, ensure_ascii=False, indent=2)
                f.flush()
                os.fsync(f.fileno())
            # 覆盖前先留一份当前可解析的旧配置
            previous = _read_config_file(path)
            if previous is not None:
                try:
                    with open(path + ".bak", "w", encoding="utf-8") as f:
                        json.dump(previous, f, ensure_ascii=False, indent=2)
                except Exception:
                    pass
            os.replace(tmp, path)
        except Exception:
            pass


_USBPCAP_NAME = "USBPcapCMD.exe"
_USBPCAP_CACHE = {"path": None, "stamp": 0.0}
_USBPCAP_CACHE_TTL = 30.0


def _usbpcap_standard_dirs() -> list:
    """所有盘符下的常见安装目录（不写死 C:，换盘也能找到）。"""
    out = []
    for env in ("ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"):
        base = os.environ.get(env)
        if base:
            out.append(os.path.join(base, "USBPcap"))
    for letter in "CDEFGHIJKLMNOPQRSTUVWXYZAB":
        root = f"{letter}:\\"
        if not os.path.isdir(root):
            continue
        out.append(os.path.join(root, "Program Files", "USBPcap"))
        out.append(os.path.join(root, "Program Files (x86)", "USBPcap"))
    seen, uniq = set(), []
    for d in out:
        low = d.lower()
        if low not in seen:
            seen.add(low)
            uniq.append(d)
    return uniq


def _usbpcap_from_registry() -> list:
    """从卸载信息里找回安装目录：盘符或路径变了也能自愈。"""
    out = []
    try:
        import winreg
    except Exception:
        return out
    roots = ((winreg.HKEY_LOCAL_MACHINE,
              r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
             (winreg.HKEY_LOCAL_MACHINE,
              r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
             (winreg.HKEY_CURRENT_USER,
              r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"))

    def reg_str(key, field):
        for i in range(64):
            try:
                name, value, _kind = winreg.EnumValue(key, i)
            except OSError:
                break
            if name.lower() == field.lower() and isinstance(value, str):
                return value
        return ""

    for hive, key_path in roots:
        try:
            key = winreg.OpenKey(hive, key_path)
        except OSError:
            continue
        try:
            for i in range(256):
                try:
                    sub_name = winreg.EnumKey(key, i)
                except OSError:
                    break
                try:
                    sub = winreg.OpenKey(key, sub_name)
                except OSError:
                    continue
                try:
                    if winreg.QueryValueEx(sub, "DisplayName")[0].lower().find(
                            "usbpcap") < 0:
                        continue
                except OSError:
                    continue
                for field in ("InstallLocation", "DisplayIcon",
                              "UninstallString"):
                    raw = reg_str(sub, field).strip().strip('"')
                    raw = raw.split('"')[0].strip()
                    if not raw:
                        continue
                    folder = raw if os.path.isdir(raw) else os.path.dirname(raw)
                    if folder:
                        out.append(os.path.join(folder, _USBPCAP_NAME))
                winreg.CloseKey(sub)
        finally:
            winreg.CloseKey(key)
    return out


def _usbpcap_candidates() -> list:
    """依次尝试：已保存路径 → 自有 exe 目录 → 注册表 → 各盘标准目录 → PATH。"""
    cands = []
    saved = load_config().get("usbpcap")
    if isinstance(saved, str) and saved:
        cands.append(saved)
    if getattr(sys, "frozen", False):
        cands.append(os.path.join(
            os.path.dirname(os.path.abspath(sys.executable)), _USBPCAP_NAME))
    try:
        cands.extend(_usbpcap_from_registry())
    except Exception:
        pass
    for d in _usbpcap_standard_dirs():
        cands.append(os.path.join(d, _USBPCAP_NAME))
    try:
        import shutil
        w = shutil.which(_USBPCAP_NAME)
        if w:
            cands.append(w)
    except Exception:
        pass
    seen, uniq = set(), []
    for c in cands:
        low = c.lower()
        if low not in seen:
            seen.add(low)
            uniq.append(c)
    return uniq


def usbpcap_path(refresh: bool = False) -> str:
    """返回可用的 USBPcapCMD.exe 路径。

    不依赖配置里的绝对路径：保存的路径失效（换电脑/换盘/重装）后
    自动按注册表、各盘标准目录、PATH 重新定位，并把新路径写回配置。
    """
    now = time.monotonic()
    if (not refresh and _USBPCAP_CACHE["path"]
            and now - _USBPCAP_CACHE["stamp"] < _USBPCAP_CACHE_TTL
            and os.path.isfile(_USBPCAP_CACHE["path"])):
        return _USBPCAP_CACHE["path"]
    found = ""
    for c in _usbpcap_candidates():
        if os.path.isfile(c):
            found = c
            break
    _USBPCAP_CACHE["path"] = found
    _USBPCAP_CACHE["stamp"] = now
    if found:
        saved = load_config().get("usbpcap")
        if saved != found:
            try:
                set_usbpcap_path(found)
            except Exception:
                pass
    return found


def set_usbpcap_path(path: str) -> None:
    with _CONFIG_LOCK:
        cfg = load_config()
        cfg["usbpcap"] = path
        save_config(cfg)
    _USBPCAP_CACHE["path"] = path
    _USBPCAP_CACHE["stamp"] = time.monotonic()


def user_protocols() -> dict:
    v = load_config().get("protocols")
    return v if isinstance(v, dict) else {}


def save_user_protocol(vid: int, pid: int, proto: dict) -> None:
    key = f"{vid:04X}:{pid:04X}"

    def change(cfg):
        if not isinstance(cfg.get("protocols"), dict):
            cfg["protocols"] = {}
        cfg["protocols"][key] = dict(proto, kind="captured", v=2)
        if isinstance(cfg.get("learning"), dict):
            cfg["learning"].pop(key, None)

    update_config(change)


def _vendor_reading(got: tuple, name: str) -> Reading:
    level, status, raw = got
    if level is None:       # 充电时报不出可信的电量
        return Reading(ok=False, status=status, source=f"厂商协议 · {name}",
                       detail="充电中，拔掉线后更新", raw=raw)
    return Reading(ok=True, level=level, status=status,
                   source=f"厂商协议 · {name}",
                   detail=f"回复 {raw[:10].hex(' ')}", raw=raw)


# ---------------------------------------------------------------------------
# 抓包学到的协议
#
# 一条协议：steps 是要发送的报告，reply 说明从哪里取回复、怎么认、电量在第几字节。
# 所有报告都是 Windows 的格式：第 0 字节是报告编号，没有编号的设备为 0。
# ---------------------------------------------------------------------------
_REPORT_IDS: dict[str, tuple] = {}
_REPORT_LEN = ("input_len", "output_len", "feature_len")
_REPLY_KIND = {"input": 0, "get_input": 0, "feature": 2}


def report_ids(path: str) -> tuple:
    """接口的（输入, 输出, Feature）报告编号集合；0 表示不用编号。"""
    if path in _REPORT_IDS:
        return _REPORT_IDS[path]
    h = _open_path(path, 0)
    if not h or h == INVALID_HANDLE_VALUE:
        return (set(), set(), set())
    out = (set(), set(), set())
    pp = ctypes.c_void_p()
    try:
        if hid.HidD_GetPreparsedData(h, ctypes.byref(pp)):
            for kind in range(3):
                # 按键类和数值类的描述结构大小相同，报告编号的位置也相同
                for query in (hid.HidP_GetValueCaps, hid.HidP_GetButtonCaps):
                    n = wt.USHORT(512)
                    arr = (HIDP_VALUE_CAPS * n.value)()
                    if query(kind, arr, ctypes.byref(n), pp) == HIDP_STATUS_SUCCESS:
                        out[kind].update(c.ReportID for c in arr[:n.value])
            hid.HidD_FreePreparsedData(pp)
            _REPORT_IDS[path] = out
    finally:
        kernel32.CloseHandle(h)
    return out


def interface_no(d: HidIface) -> int:
    return _interface_order(d)[0]


def _known_ids(ifaces: list, d: HidIface, kind: int) -> Optional[set]:
    """d 在这个方向上的报告编号；None 表示用了编号，但描述符没写明是几号。

    HID 规定同一接口要么都用编号，要么都不用，所以可以从别的集合推断。
    """
    ids = report_ids(d.path)[kind]
    if ids:
        return ids
    numbered = any(i for x in ifaces if interface_no(x) == interface_no(d)
                   for group in report_ids(x.path) for i in group)
    return None if numbered else {0}


def own_report(ifaces: list, kind: int, mi: Optional[int], rid: Optional[int],
               data: bytes) -> tuple:
    """认出线上一条报告属于哪个集合，返回（集合, 报告编号, Windows 格式的数据）。

    没有报告编号的设备，线上的数据比 Windows 里少开头那个 0。
    """
    near = [d for d in ifaces if getattr(d, _REPORT_LEN[kind])
            and (mi is None or interface_no(d) == mi)]
    ids = {d.path: _known_ids(ifaces, d, kind) for d in near}
    if data and rid != 0:
        want = data[0] if rid is None else rid
        full = data if data[0] == want else bytes([want]) + data
        for d in near:
            if want and ids[d.path] and want in ids[d.path]:
                return d, want, full
        for d in near:
            if want and ids[d.path] is None and len(full) <= getattr(
                    d, _REPORT_LEN[kind]):
                return d, want, full
    if not rid:
        for d in near:
            if ids[d.path] and 0 in ids[d.path] and (
                    len(data) < getattr(d, _REPORT_LEN[kind])):
                return d, 0, b"\0" + data
    if rid is None:
        return None, data[0] if data else 0, data
    return None, rid, data if rid and data[:1] == bytes([rid]) else bytes([rid]) + data


def _collection(ifaces: list, kind: int, mi: Optional[int], rid: int):
    known, guess = [], []
    for d in ifaces:
        if getattr(d, _REPORT_LEN[kind]):
            ids = _known_ids(ifaces, d, kind)
            if ids is None:
                guess.append(d)
            elif rid in ids:
                known.append(d)
    hits = [d for d in known + guess if interface_no(d) == mi] or known + guess
    return hits[0] if hits else None


def reply_matches(rep: Optional[bytes], reply: dict) -> bool:
    return (bool(rep) and len(rep) > reply["offset"] and rep[0] == reply["rid"]
            and all(rep[int(p)] == v for p, v in reply["match"].items()))


def exchange(ifaces: list, steps: list, reply: dict,
             seconds: float = 1.0) -> Optional[bytes]:
    """依次发送 steps，返回第一条符合 reply 的回复；没有应答返回 None。"""
    source = _collection(ifaces, _REPLY_KIND[reply["via"]], reply["mi"], reply["rid"])
    if source is None:
        return None
    opened: list[HidDevice] = []

    def device(d: HidIface, write: bool) -> HidDevice:
        dev = HidDevice(d.path, write=write)
        opened.append(dev)
        return dev

    try:
        # 请求和回复常常分属不同的集合，要分别打开；先打开读取端，免得漏掉回复
        reader = device(source, reply["via"] != "input")
        sent = []
        for i, step in enumerate(steps):
            kind = 2 if step["via"] == "set_feature" else 1
            data = bytes.fromhex(step["data"])
            target = _collection(ifaces, kind, step["mi"], data[0])
            if target is None:
                return None
            data = data.ljust(getattr(target, _REPORT_LEN[kind]), b"\0")
            if i:
                time.sleep(0.03)
            if reply["via"] == "input" and i == len(steps) - 1:
                for _ in range(64):         # 清掉之前积压的报告
                    if not reader.read_input(source.input_len, 5):
                        break
            dev = device(target, True)
            ok = (dev.set_feature(data) if kind == 2
                  else vendors.send(dev, data, step["via"] == "set_output"))
            if not ok:
                return None
            sent.append(data.rstrip(b"\0"))
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if reply["via"] == "input":
                rep = reader.read_input(source.input_len, 200)
            else:
                time.sleep(0.03)
                rep = (reader.get_feature_report(reply["rid"], source.feature_len)
                       if reply["via"] == "feature"
                       else reader.get_input_report(reply["rid"], source.input_len))
            # 有些设备会先把请求原样回显一次
            if reply_matches(rep, reply) and rep.rstrip(b"\0") not in sent:
                return rep
    except HidError:
        pass
    finally:
        for dev in opened:
            dev.close()
    return None


def _read_user_protocol(ifaces: list, proto: dict) -> Optional[Reading]:
    if proto.get("v") != 2:
        return _read_old_protocol(ifaces, proto)
    reply = proto["reply"]
    for _ in range(2):
        rep = exchange(ifaces, proto["steps"], reply, 1.0 if proto["steps"] else 2.0)
        if rep and rep[reply["offset"]] <= 100:
            raw = rep[reply["offset"]]
            return Reading(ok=True, level=100 - raw if proto.get("invert") else raw,
                           source="抓包协议", detail=f"回复 {rep[:8].hex(' ')}", raw=rep)
    return None


def _read_old_protocol(ifaces: list, proto: dict):
    """旧版保存的抓包协议（逐个尝试候选请求帧）。"""
    off = int(proto.get("offset", 2))
    if off < 1:
        return None
    raw = proto.get("requests")
    if not isinstance(raw, list):
        raw = [proto.get("request", "")]
    reqs = []
    for s in raw:
        try:
            b = bytes.fromhex(str(s).replace(" ", ""))
        except Exception:
            continue
        if len(b) >= 2:
            reqs.append(b)
    if not reqs:
        return None
    for req in reqs:
        for d in ifaces:
            if d.output_len < len(req) or d.input_len <= off:
                continue
            dev = None
            try:
                dev = HidDevice(d.path, write=True)
                buf = bytes(req) + bytes(max(0, d.output_len - len(req)))
                dev.drain()
                dev.write_output(buf)
                deadline = time.monotonic() + 1.2
                while time.monotonic() < deadline:
                    rep = dev.read_input(max(64, d.input_len), 250)
                    if not rep or len(rep) <= off:
                        continue
                    if 0 <= rep[off] <= 100:
                        val = rep[off]
                        if proto.get("invert"):
                            val = 100 - val
                        return Reading(ok=True, level=val,
                                       source="抓包协议",
                                       detail=f"回复 {rep[:8].hex(' ')}",
                                       raw=rep)
            except Exception:
                pass
            finally:
                if dev is not None:
                    try:
                        dev.close()
                    except Exception:
                        pass
    return None


def update_config(change: Callable[[dict], None]) -> None:
    """在同一把锁里读、改、写，避免后台刷新覆盖界面上的修改。"""
    with _CONFIG_LOCK:
        cfg = load_config()
        change(cfg)
        save_config(cfg)


def set_custom_name(key: str, name: str) -> None:
    name = (name or "").strip()

    def change(cfg):
        names = cfg.get("names")
        if not isinstance(names, dict):
            names = cfg["names"] = {}
        if name:
            names[key] = name
        else:
            names.pop(key, None)

    update_config(change)


# ===========================================================================
# CLI
# ===========================================================================
def wanted_ids(devices: list) -> set[tuple[int, int]]:
    """已添加的设备，加上指向它们的有线别名。"""
    ids = {(d["vid"], d["pid"]) for d in devices}
    for src, dst in device_aliases().items():
        if _id_pair(dst) in ids:
            ids.add(_id_pair(src))
    return ids


def read_saved_devices(devices: list,
                       on_result: Optional[Callable] = None) -> dict:
    """同时读取所有设备；on_result(key, reading) 在每台读完时立即回调。

    休眠的设备要等几秒才超时，并行后不会拖住其他设备。
    """
    devices = list(devices)
    ifaces = enumerate_hid(wanted_ids(devices))
    res = {}

    def one(d):
        key = device_key(d["vid"], d["pid"])
        try:
            r = read_saved_device(d, ifaces)
        except Exception as e:
            r = Reading(ok=False, name=d.get("name") or key, status="asleep",
                        vid=d["vid"], pid=d["pid"], detail=f"读取失败：{e}")
        res[key] = r
        if on_result:
            on_result(key, r)

    threads = [threading.Thread(target=one, args=(d,), daemon=True)
               for d in devices]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    return {k: res[k] for k in (device_key(d["vid"], d["pid"])
                                for d in devices) if k in res}


def print_once():
    devices = load_saved_devices()
    if not devices:
        print("还没有添加设备：请先运行托盘程序，插入接收器后按提示添加")
        return
    # 不写回上次电量，避免和正在运行的托盘程序抢同一个配置文件
    res = apply_last_known(read_saved_devices(devices), save=False)
    for r in res.values():
        if not r.ok:
            print(f"{r.name}：{r.detail or r.text}")
            continue
        charging = "，充电中" if r.status == "charging" else ""
        note = r.detail if r.stale else r.source
        print(f"{r.name}：{r.level}%{charging}（{note}）")


def list_devices():
    for d in enumerate_hid():
        print(d.label, "|", d.manufacturer, "|", d.product, "|", d.instance)


def install_all():
    ok = install_startup()
    links = install_desktop_links()
    print("开机自启", startup_lnk(), "（已创建）" if ok else "（失败）")
    for l in links:
        print("桌面链接", l)
    if not links:
        print("桌面链接：已存在，未重创建")


class _SHELLEXECUTEINFOW(ctypes.Structure):
    _fields_ = [
        ("cbSize", wt.DWORD), ("fMask", ctypes.c_ulong),
        ("hwnd", wt.HWND), ("lpVerb", wt.LPCWSTR),
        ("lpFile", wt.LPCWSTR), ("lpParameters", wt.LPCWSTR),
        ("lpDirectory", wt.LPCWSTR), ("nShow", ctypes.c_int),
        ("hInstApp", wt.HINSTANCE), ("lpIDList", ctypes.c_void_p),
        ("lpClass", wt.LPCWSTR), ("hkeyClass", wt.HKEY),
        ("dwHotKey", wt.DWORD), ("hIcon", wt.HANDLE),
        ("hProcess", wt.HANDLE),
    ]
