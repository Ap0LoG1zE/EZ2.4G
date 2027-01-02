//! 系统调用：枚举和读写 HID 接口、查声卡设备、XInput、时钟。协议代码只通过 device.rs 的 trait 用它。

use std::{
    collections::HashMap,
    ffi::c_void,
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use windows::{
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::*,
            HumanInterfaceDevice::*,
        },
        Foundation::*,
        Storage::FileSystem::*,
        System::{
            IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
            LibraryLoader::{GetProcAddress, LoadLibraryW},
            Threading::{CreateEventW, WaitForSingleObject},
            Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
        },
    },
    core::{GUID, HSTRING, PCSTR, PCWSTR, w},
};

use crate::device::{Clock, Device, Fail, Host, Iface, Pad, ValueCap};

const CLASS_MEDIA: GUID = GUID::from_u128(0x4D36E96C_E325_11CE_BFC1_08002BE10318);
/// 按键类和数值类一次最多取这么多个描述
const MAX_CAPS: u16 = 512;

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: 句柄由本结构独占，只在这里关闭一次
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn open_path(path: &str, access: u32, overlapped: bool) -> windows::core::Result<Handle> {
    let flags = if overlapped { FILE_FLAG_OVERLAPPED } else { FILE_FLAGS_AND_ATTRIBUTES(0) };
    // SAFETY: HSTRING 在调用期间有效
    unsafe {
        CreateFileW(&HSTRING::from(path), access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, flags, None)
    }
    .map(Handle)
}

/// 设备路径或实例编号里的 vid_XXXX&pid_XXXX。
fn path_id(path: &str) -> Option<(u16, u16)> {
    let low = path.to_ascii_lowercase();
    low.match_indices("vid_").find_map(|(i, _)| {
        let t = low.get(i + 4..i + 17)?;
        let (vid, rest) = (t.get(..4)?, t.get(4..)?);
        let pid = rest.strip_prefix("&pid_")?;
        let hex = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit()).then(|| u16::from_str_radix(s, 16).ok()).flatten();
        Some((hex(vid)?, hex(pid)?))
    })
}

struct DevInfoList(HDEVINFO);

impl DevInfoList {
    fn new(class: &GUID, flags: SETUP_DI_GET_CLASS_DEVS_FLAGS) -> Option<DevInfoList> {
        // SAFETY: class 在调用期间有效
        unsafe { SetupDiGetClassDevsW(Some(class), PCWSTR::null(), HWND::default(), flags) }.ok().map(DevInfoList)
    }
}

impl Drop for DevInfoList {
    fn drop(&mut self) {
        // SAFETY: 列表由本结构独占
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

/// 列出当前所有 HID 接口路径；不打开设备。
fn hid_paths() -> Vec<String> {
    // SAFETY: HidD_GetHidGuid 只写入这个 GUID
    let class = unsafe { HidD_GetHidGuid() };
    let Some(list) = DevInfoList::new(&class, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else { return Vec::new() };
    let mut out = Vec::new();
    for index in 0.. {
        let mut data = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        // SAFETY: data 的 cbSize 已按结构大小填好
        if unsafe { SetupDiEnumDeviceInterfaces(list.0, None, &class, index, &mut data) }.is_err() {
            break;
        }
        let mut need = 0u32;
        // SAFETY: 第一次只问所需大小
        let _ = unsafe { SetupDiGetDeviceInterfaceDetailW(list.0, &data, None, 0, Some(&mut need), None) };
        if need < 8 {
            continue;
        }
        // 用 u32 数组保证对齐；开头是 cbSize，路径从偏移 4 开始
        let mut buf = vec![0u32; (need as usize).div_ceil(4)];
        buf[0] = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        let detail = buf.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
        // SAFETY: 缓冲区至少有 need 字节
        if unsafe { SetupDiGetDeviceInterfaceDetailW(list.0, &data, Some(detail), need, None, None) }.is_err() {
            continue;
        }
        // 按 u16 取：前两个是 cbSize
        let units = buf.iter().flat_map(|&v| [v as u16, (v >> 16) as u16]).take(need as usize / 2).skip(2);
        let wide: Vec<u16> = units.take_while(|&c| c != 0).collect();
        out.push(String::from_utf16_lossy(&wide));
    }
    out
}

/// HidD_GetPreparsedData 的结果，离开作用域时释放。
struct Preparsed(PHIDP_PREPARSED_DATA);

impl Preparsed {
    fn of(h: HANDLE) -> Option<Preparsed> {
        let mut pp = PHIDP_PREPARSED_DATA::default();
        // SAFETY: pp 接收系统分配的数据
        unsafe { HidD_GetPreparsedData(h, &mut pp) }.as_bool().then_some(Preparsed(pp))
    }
}

impl Drop for Preparsed {
    fn drop(&mut self) {
        // SAFETY: 数据来自 HidD_GetPreparsedData
        unsafe {
            HidD_FreePreparsedData(self.0);
        }
    }
}

type StringQuery = unsafe fn(HANDLE, *mut c_void, u32) -> BOOLEAN;

fn device_string(h: HANDLE, query: StringQuery) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: 长度按缓冲区前 512 字节给出，末尾总留有 0
    unsafe {
        let _ = query(h, buf.as_mut_ptr().cast(), 510);
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

unsafe fn product_string(h: HANDLE, buf: *mut c_void, len: u32) -> BOOLEAN {
    // SAFETY: 由调用者保证缓冲区有效
    unsafe { HidD_GetProductString(h, buf, len) }
}

unsafe fn manufacturer_string(h: HANDLE, buf: *mut c_void, len: u32) -> BOOLEAN {
    // SAFETY: 由调用者保证缓冲区有效
    unsafe { HidD_GetManufacturerString(h, buf, len) }
}

fn describe(path: String) -> Option<Iface> {
    let h = open_path(&path, 0, false).ok()?;
    let mut attrs = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
    let mut caps = HIDP_CAPS::default();
    // SAFETY: 两个结构都按要求初始化
    unsafe {
        let _ = HidD_GetAttributes(h.0, &mut attrs);
        if let Some(pp) = Preparsed::of(h.0) {
            let _ = HidP_GetCaps(pp.0, &mut caps);
        }
    }
    let instance = path.get(4..).unwrap_or("").split('#').take(3).collect::<Vec<_>>().join("\\");
    Some(Iface {
        vid: attrs.VendorID,
        pid: attrs.ProductID,
        usage_page: caps.UsagePage,
        usage: caps.Usage,
        input_len: caps.InputReportByteLength.into(),
        output_len: caps.OutputReportByteLength.into(),
        feature_len: caps.FeatureReportByteLength.into(),
        product: device_string(h.0, product_string),
        manufacturer: device_string(h.0, manufacturer_string),
        instance,
        path,
    })
}

/// 一个打开的 HID 接口。
///
/// 读句柄单独用 FILE_FLAG_OVERLAPPED 打开，绝不在同一个句柄上并发做
/// 阻塞 ReadFile 和 WriteFile / IOCTL（实测会直接卡死进程）。
pub struct HidDevice {
    h: Handle,
    rh: Option<Handle>,
}

impl HidDevice {
    fn open(path: &str, write: bool) -> Result<HidDevice, Fail> {
        let access = GENERIC_READ.0 | if write { GENERIC_WRITE.0 } else { 0 };
        let h = open_path(path, access, false)
            .or_else(|e| {
                // 有些鼠标接口拒绝读权限，只写也能收发 Feature
                if !write {
                    return Err(e);
                }
                open_path(path, GENERIC_WRITE.0, false).or_else(|_| open_path(path, 0, false)).map_err(|_| e)
            })
            .map_err(|e| Fail::Io(format!("打开接口失败（错误码 {}）", e.code().0 & 0xFFFF)))?;
        let rh = open_path(path, GENERIC_READ.0, true).ok();
        Ok(HidDevice { h, rh })
    }

    fn report(
        &self,
        report_id: u8,
        len: usize,
        query: unsafe fn(HANDLE, *mut c_void, u32) -> BOOLEAN,
    ) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; len];
        *buf.first_mut()? = report_id;
        // SAFETY: 缓冲区长度和传入的长度一致
        unsafe { query(self.h.0, buf.as_mut_ptr().cast(), len as u32) }.as_bool().then_some(buf)
    }
}

unsafe fn feature_report(h: HANDLE, buf: *mut c_void, len: u32) -> BOOLEAN {
    // SAFETY: 由调用者保证缓冲区有效
    unsafe { HidD_GetFeature(h, buf, len) }
}

unsafe fn input_report(h: HANDLE, buf: *mut c_void, len: u32) -> BOOLEAN {
    // SAFETY: 由调用者保证缓冲区有效
    unsafe { HidD_GetInputReport(h, buf, len) }
}

impl Device for HidDevice {
    fn write_output(&mut self, data: &[u8]) -> Result<usize, Fail> {
        let mut written = 0u32;
        // SAFETY: 句柄不带 OVERLAPPED，同步写
        unsafe { WriteFile(self.h.0, Some(data), Some(&mut written), None) }
            .map_err(|e| Fail::Io(format!("写入失败（错误码 {}）", e.code().0 & 0xFFFF)))?;
        Ok(written as usize)
    }

    fn read_input(&mut self, len: usize, timeout_ms: u32) -> Option<Vec<u8>> {
        let rh = self.rh.as_ref()?.0;
        // SAFETY: 事件是手动复位、初始无信号
        let event = Handle(unsafe { CreateEventW(None, true, false, None) }.ok()?);
        let mut ov = OVERLAPPED { hEvent: event.0, ..Default::default() };
        let mut buf = vec![0u8; len];
        let mut got = 0u32;
        // SAFETY: buf、ov、got 在读取完成或取消完成之前一直有效：
        // 超时后取消，并用 GetOverlappedResult(wait) 等到内核不再写缓冲区才返回
        unsafe {
            if let Err(e) = ReadFile(rh, Some(&mut buf), Some(&mut got), Some(&mut ov))
                && e.code() != ERROR_IO_PENDING.to_hresult()
            {
                return None;
            }
            if WaitForSingleObject(event.0, timeout_ms) != WAIT_OBJECT_0 {
                // 若取消前恰好读完，数据照常返回
                let _ = CancelIoEx(rh, Some(&ov));
                GetOverlappedResult(rh, &ov, &mut got, true).ok()?;
            } else {
                let _ = GetOverlappedResult(rh, &ov, &mut got, false);
            }
        }
        buf.truncate(got as usize);
        Some(buf)
    }

    fn get_feature(&mut self, report_id: u8, len: usize) -> Option<Vec<u8>> {
        self.report(report_id, len, feature_report)
    }

    fn set_feature(&mut self, data: &[u8]) -> bool {
        // SAFETY: 缓冲区长度和传入的长度一致
        unsafe { HidD_SetFeature(self.h.0, data.as_ptr().cast(), data.len() as u32) }.as_bool()
    }

    fn get_input_report(&mut self, report_id: u8, len: usize) -> Option<Vec<u8>> {
        self.report(report_id, len, input_report)
    }

    fn set_output_report(&mut self, data: &[u8]) -> bool {
        // SAFETY: 缓冲区长度和传入的长度一致
        unsafe { HidD_SetOutputReport(self.h.0, data.as_ptr().cast(), data.len() as u32) }.as_bool()
    }

    fn value_caps(&mut self) -> Vec<ValueCap> {
        let Some(pp) = Preparsed::of(self.h.0) else { return Vec::new() };
        let mut n = 0u16;
        // SAFETY: 先问个数，再按个数分配
        unsafe {
            let _ = HidP_GetValueCaps(HidP_Feature, std::ptr::null_mut(), &mut n, pp.0);
        }
        if n == 0 {
            return Vec::new();
        }
        let mut caps = vec![HIDP_VALUE_CAPS::default(); n.into()];
        // SAFETY: 数组有 n 项
        if unsafe { HidP_GetValueCaps(HidP_Feature, caps.as_mut_ptr(), &mut n, pp.0) } != HIDP_STATUS_SUCCESS {
            return Vec::new();
        }
        caps.iter()
            .take(n.into())
            .map(|c| ValueCap {
                usage_page: c.UsagePage,
                // SAFETY: IsRange 决定联合体里哪一支有效
                usage: unsafe {
                    if c.IsRange.as_bool() { c.Anonymous.Range.UsageMin } else { c.Anonymous.NotRange.Usage }
                },
                report_id: c.ReportID,
                link_collection: c.LinkCollection,
                logical_min: c.LogicalMin,
                logical_max: c.LogicalMax,
            })
            .collect()
    }

    fn usage_value(&mut self, report: &[u8], cap: &ValueCap) -> Option<u32> {
        let pp = Preparsed::of(self.h.0)?;
        let mut value = 0u32;
        // SAFETY: report 是完整长度的 Feature 报告
        let rc = unsafe {
            HidP_GetUsageValue(HidP_Feature, cap.usage_page, cap.link_collection, cap.usage, &mut value, pp.0, report)
        };
        (rc == HIDP_STATUS_SUCCESS).then_some(value)
    }
}

type Capabilities = unsafe extern "system" fn(u32, u32, u32, *mut u8) -> u32;
type Battery = unsafe extern "system" fn(u32, u8, *mut u8) -> u32;

/// (XInputGetCapabilitiesEx, XInputGetBatteryInformation)
fn xinput() -> Option<(Capabilities, Battery)> {
    // SAFETY: 系统库，不卸载；两个函数的签名是公开且固定的
    unsafe {
        let dll = LoadLibraryW(w!("XInput1_4.dll")).ok()?;
        // 108 号是未公开的 XInputGetCapabilitiesEx，能问出 VID:PID
        let details = GetProcAddress(dll, PCSTR(108 as *const u8))?;
        let battery = GetProcAddress(dll, windows::core::s!("XInputGetBatteryInformation"))?;
        Some((
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Capabilities>(details),
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Battery>(battery),
        ))
    }
}

#[derive(Default)]
pub struct System {
    report_ids: Mutex<HashMap<String, [Vec<u8>; 3]>>,
}

impl Host for System {
    fn open(&self, path: &str, write: bool) -> Result<Box<dyn Device + '_>, Fail> {
        Ok(Box::new(HidDevice::open(path, write)?))
    }

    fn enumerate(&self, only: Option<&[(u16, u16)]>) -> Vec<Iface> {
        hid_paths()
            .into_iter()
            .filter(|p| match (only, path_id(p)) {
                (Some(only), Some(id)) => only.contains(&id),
                _ => true,
            })
            .filter_map(describe)
            .collect()
    }

    fn present_ids(&self) -> Vec<(u16, u16)> {
        let mut ids: Vec<_> = hid_paths().iter().filter_map(|p| path_id(p)).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    fn audio_ids(&self) -> Vec<(u16, u16)> {
        let Some(list) = DevInfoList::new(&CLASS_MEDIA, DIGCF_PRESENT) else { return Vec::new() };
        let mut out = Vec::new();
        for index in 0.. {
            let mut info = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            // SAFETY: info 的 cbSize 已填好
            if unsafe { SetupDiEnumDeviceInfo(list.0, index, &mut info) }.is_err() {
                break;
            }
            let mut buf = [0u16; 256];
            // SAFETY: 缓冲区长度由切片带入
            if unsafe { SetupDiGetDeviceInstanceIdW(list.0, &info, Some(&mut buf), None) }.is_ok() {
                let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                out.extend(path_id(&String::from_utf16_lossy(&buf[..end])));
            }
        }
        out
    }

    fn xinput_pads(&self) -> Option<Vec<Pad>> {
        let (details, _) = xinput()?;
        let mut pads = Vec::new();
        for slot in 0..4 {
            let mut caps = [0u8; 64];
            // SAFETY: 结构比实际需要的大
            if unsafe { details(1, slot, 0, caps.as_mut_ptr()) } == 0 {
                let word = |i: usize| u16::from_le_bytes([caps[i], caps[i + 1]]);
                pads.push(Pad { slot, vid: word(20), pid: word(22) });
            }
        }
        Some(pads)
    }

    fn xinput_battery(&self, slot: u32) -> Option<[u8; 2]> {
        let (_, battery) = xinput()?;
        let mut info = [0u8; 2];
        // SAFETY: XINPUT_BATTERY_INFORMATION 就是两个字节
        (unsafe { battery(slot, 0, info.as_mut_ptr()) } == 0).then_some(info)
    }

    fn report_ids(&self, path: &str) -> [Vec<u8>; 3] {
        let mut cache = self.report_ids.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ids) = cache.get(path) {
            return ids.clone();
        }
        let mut out: [Vec<u8>; 3] = Default::default();
        let Ok(h) = open_path(path, 0, false) else { return out };
        if let Some(pp) = Preparsed::of(h.0) {
            for (ids, kind) in out.iter_mut().zip([HidP_Input, HidP_Output, HidP_Feature]) {
                let mut values = vec![HIDP_VALUE_CAPS::default(); MAX_CAPS.into()];
                let mut buttons = vec![HIDP_BUTTON_CAPS::default(); MAX_CAPS.into()];
                let (mut v, mut b) = (MAX_CAPS, MAX_CAPS);
                // SAFETY: 数组大小和传入的个数一致
                unsafe {
                    if HidP_GetValueCaps(kind, values.as_mut_ptr(), &mut v, pp.0) == HIDP_STATUS_SUCCESS {
                        ids.extend(values.iter().take(v.into()).map(|c| c.ReportID));
                    }
                    if HidP_GetButtonCaps(kind, buttons.as_mut_ptr(), &mut b, pp.0) == HIDP_STATUS_SUCCESS {
                        ids.extend(buttons.iter().take(b.into()).map(|c| c.ReportID));
                    }
                }
                ids.sort_unstable();
                ids.dedup();
            }
            cache.insert(path.into(), out.clone());
        }
        out
    }
}

pub struct SystemClock(Instant);

impl Default for SystemClock {
    fn default() -> SystemClock {
        SystemClock(Instant::now())
    }
}

impl Clock for SystemClock {
    fn now_us(&self) -> u64 {
        self.0.elapsed().as_micros() as u64
    }

    fn sleep_ms(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    fn unix_time(&self) -> f64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
    }
}

/// 时间戳换算成本地的（时, 分, 秒）。
pub fn local_time(ts: f64) -> (u16, u16, u16) {
    // FILETIME 从 1601 年起，单位 100 纳秒
    let ticks = ((ts + 11_644_473_600.0).max(0.0) * 1e7) as u64;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: 指针都指向本地变量
    unsafe {
        if FileTimeToSystemTime(&file, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return (0, 0, 0);
        }
    }
    (local.wHour, local.wMinute, local.wSecond)
}
