//! 协议代码能看到的全部外部世界：接口描述、打开的设备、系统查询和时钟。
//! 真实实现在 hid.rs，对照测试换成假的。

use std::{collections::HashMap, sync::Mutex};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Iface {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub input_len: usize,
    pub output_len: usize,
    pub feature_len: usize,
    pub product: String,
    pub manufacturer: String,
    pub instance: String,
}

impl Iface {
    pub fn label(&self) -> String {
        format!(
            "{:04X}:{:04X} UP={:04X} U={:04X} in={} out={} feat={}",
            self.vid, self.pid, self.usage_page, self.usage, self.input_len, self.output_len, self.feature_len
        )
    }
}

/// 一次读取失败的原因。各层按种类决定是换下一个接口、换下一条协议还是放弃，
/// 和 Python 版的异常类型一一对应。
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// 打开或读写接口失败（OSError）：换下一个接口
    Io(String),
    /// 报文比预期短（IndexError）
    Short,
    /// 其他内容错误（ValueError、KeyError 之类）
    Bad,
    /// 设备明确回复不支持电量查询
    NoBattery(&'static str),
}

/// Feature 报告里的一个数值字段。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueCap {
    pub usage_page: u16,
    pub usage: u16,
    pub report_id: u8,
    pub link_collection: u16,
    pub logical_min: i32,
    pub logical_max: i32,
}

pub trait Device {
    fn write_output(&mut self, data: &[u8]) -> Result<usize, Fail>;
    fn read_input(&mut self, len: usize, timeout_ms: u32) -> Option<Vec<u8>>;
    fn get_feature(&mut self, report_id: u8, len: usize) -> Option<Vec<u8>>;
    fn set_feature(&mut self, data: &[u8]) -> bool;
    fn get_input_report(&mut self, report_id: u8, len: usize) -> Option<Vec<u8>>;
    fn set_output_report(&mut self, data: &[u8]) -> bool;
    fn value_caps(&mut self) -> Vec<ValueCap>;
    fn usage_value(&mut self, report: &[u8], cap: &ValueCap) -> Option<u32>;

    /// 清掉之前积压的输入报告。
    fn drain(&mut self) {
        // 有上限：设备不停上报时也要能退出
        for _ in 0..256 {
            if self.read_input(256, 15).is_none_or(|r| r.is_empty()) {
                break;
            }
        }
    }
}

/// XInput 的一个已连接手柄。
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    pub slot: u32,
    pub vid: u16,
    pub pid: u16,
}

pub trait Host: Sync {
    fn open(&self, path: &str, write: bool) -> Result<Box<dyn Device + '_>, Fail>;
    /// only 给出时跳过无关设备，不去打开它们
    fn enumerate(&self, only: Option<&[(u16, u16)]>) -> Vec<Iface>;
    /// 当前插着的设备，只看路径
    fn present_ids(&self) -> Vec<(u16, u16)>;
    /// 带 USB 声卡的设备
    fn audio_ids(&self) -> Vec<(u16, u16)>;
    /// None 表示系统没有可用的 XInput
    fn xinput_pads(&self) -> Option<Vec<Pad>>;
    /// (电池类型, 电量档)
    fn xinput_battery(&self, slot: u32) -> Option<[u8; 2]>;
    /// 接口的（输入, 输出, Feature）报告编号；0 表示不用编号
    fn report_ids(&self, path: &str) -> [Vec<u8>; 3];
}

pub trait Clock: Sync {
    /// 单调时钟，微秒
    fn now_us(&self) -> u64;
    fn sleep_ms(&self, ms: u64);
    /// 自 1970 年起的秒数
    fn unix_time(&self) -> f64;

    /// 从现在起 ms 毫秒后的时刻。
    fn after(&self, ms: u64) -> u64 {
        self.now_us() + ms * 1000
    }
}

/// 一次读取要用到的环境。
#[derive(Clone, Copy)]
pub struct Ctx<'a> {
    pub host: &'a dyn Host,
    pub clock: &'a dyn Clock,
    /// HID++ 接收器路径 → 鼠标配对在第几个槽位
    pub hidpp: &'a Mutex<HashMap<String, u8>>,
}
