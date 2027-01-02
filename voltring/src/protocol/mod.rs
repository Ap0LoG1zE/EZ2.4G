//! 协议：表的结构、按设备查表、按一条协议读一次。只依赖 device 里的 trait，不碰系统调用。

pub mod learned;
pub mod octans;
pub mod parsers;
pub mod pattern;
pub mod readers;
pub mod table;

use crate::device::{Ctx, Fail, Iface};

pub use table::PROFILES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Discharging,
    Charging,
    Full,
    Unknown,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Discharging => "discharging",
            Status::Charging => "charging",
            Status::Full => "full",
            Status::Unknown => "unknown",
        }
    }
}

/// 读到的结果。level 为 None 表示设备在充电、报不出可信的数字。
#[derive(Clone, Debug, PartialEq)]
pub struct Got {
    pub level: Option<i64>,
    pub status: Status,
    pub raw: Vec<u8>,
}

/// 回复的校验方式。
#[derive(Clone, Copy, Debug)]
pub enum Check {
    Sum4d,
    /// 末字节等于 first 到它前面所有字节之和：(first, length)
    SumLast(usize, usize),
    XorV2,
    Inzone,
}

/// vendors.py 里的追问：precheck（醒没醒、是不是这个型号）和充电状态。
pub struct Rule {
    pub request: &'static [u8],
    pub header: Option<&'static [u8]>,
    pub expect: &'static [(usize, u8)],
    pub check: Option<Check>,
    /// 充电状态在回复里的位置
    pub index: usize,
}

impl Rule {
    pub const NONE: Rule = Rule { request: &[], header: None, expect: &[], check: None, index: 0 };
}

/// 回复解析函数。每个取值对应 Python 版的一个函数。
#[derive(Clone, Copy, Debug)]
pub enum Parse {
    // vendors.py
    X87,
    Dualsense,
    Nova,
    FlydigiVader,
    Fa09Event,
    Leadjoy,
    MchoseKeys,
    ValkyrieM3,
    InzoneH5,
    // octans.py
    Rapoo,
    Compx,
    CompxLink,
    Scyrox,
    PhantomLevel,
    PhantomCharge,
    Chaos,
    Delux,
    HecateMouse,
    Freq,
    Sino,
    Oyrein,
    Ldms,
    LdmsCharge,
    Iton,
    Crociris,
    Bytech,
    Qhw,
    Cherry,
    Evision,
    Hfd,
    RogKeyboard,
    Hecate,
    Ch5565,
    McAudio,
    Nova5,
    Arctis7Plus,
    Arctis1,
    Arctis7,
    Arctis9,
    ProWireless,
    Gamebuds,
    NovaElite,
    Rival,
    Apex,
    ApexLink,
    Arctis7Link,
    ProWirelessLink,
    Hyperx { head: &'static [u8], at: usize, alive: &'static [usize] },
    HyperxCharge { head: &'static [u8], at: usize },
    Hyperx51,
    Cloud3s,
    Cloud3sCharge,
    Kingston(u8),
    CloudFlight,
    Corsair,
    CorsairCharge,
    RazerAudioLevel,
    RazerAudioCharge,
    Kp40a,
    Kp40d,
    Gamesir,
    Dualshock,
    MouseInfo,
    Vaxee,
    Bloody,
    Valkyrie,
    Durgod,
    HubLevel,
    HubT87,
    Smart875,
    Gs3075,
    Cmd20 { clamp: bool },
    Redsquare,
    Neos75,
    Retro87,
    Retro87Link,
    Made90,
    Sc900,
    Incott,
    Beken,
    L7mix,
    M6xPro,
    HpE1,
    HpLink,
    RogMouse,
    Nova7,
    Airoha,
    VoidElite,
    Inzone,
    Ikf,
    ProX2,
    DareuA3,
    Zg4,
    Rose,
    K03s,
    K03s71,
    A7pro,
    FlydigiV1,
    FlydigiV2,
}

/// 读取流程。
#[derive(Clone, Copy, Debug)]
pub enum Reader {
    /// vendors.py 的通用“请求 → 回复”
    Query,
    Logitech,
    Razer,
    MchoseOst,
    EweadnS9,
    EweadnA5,
    Keychron,
    Aula,
    Zowie,
    RogOmni,
    Ask,
    Listen,
    Feature,
    Rawm,
    S9,
    Glw,
    Holtek,
    Rongyuan,
    IkfV11,
    /// 分段读设备信息：(短报告的分段, 长报告的分段)，每段是 (长度, 偏移, 末段标记)
    Hub(&'static [&'static [(u8, u8, u8)]]),
}

/// 依次尝试的请求。
#[derive(Clone, Copy, Debug)]
pub enum Asks {
    Fixed(&'static [&'static [u8]]),
    Freq,
    Hecate,
    Corsair,
    Chaos,
    Iton,
    Ch5565,
    Flydigi,
}

/// Feature 流程的请求帧。
#[derive(Clone, Copy, Debug)]
pub enum Req {
    Fixed(&'static [u8]),
    Oyrein,
    Durgod,
}

/// 除了固定字段外，接口还要满足的条件。
#[derive(Clone, Copy, Debug)]
pub enum When {
    /// 不在“查明不能试探”的名单里
    Guessable,
    Size { input: usize, output: usize, feature: usize },
    UsagePageIn(&'static [u16]),
    Lt95,
    FeatureOnly,
    Flydigi1,
    Flydigi2,
}

/// 一条协议。字段含义见 Python 版 vendors.py 开头的说明。
pub struct Profile {
    pub name: &'static str,
    pub kind: Option<&'static str>,
    pub vid: u16,
    /// 空表示这个厂商的所有接收器
    pub pids: &'static [u16],
    pub page: Option<u16>,
    pub usage: Option<u16>,
    pub feature: Option<usize>,
    pub mi: Option<u8>,
    pub col: Option<u8>,
    pub min_page: u16,
    pub min_out: usize,
    /// 空表示不限；多个值表示其中之一
    pub frame: &'static [usize],
    pub min_frame: bool,
    pub out: Option<usize>,
    pub product: Option<&'static str>,
    pub maker: Option<&'static str>,
    pub when: &'static [When],
    pub guess: bool,
    pub group: bool,
    pub listen: bool,
    pub set_report: bool,
    /// (有线 PID, 接收器 PID)
    pub wired: &'static [(u16, u16)],
    pub reader: Reader,
    pub parse: Option<Parse>,

    // vendors.py 的通用流程
    pub request: &'static [u8],
    pub header: Option<&'static [u8]>,
    pub expect: &'static [(usize, u8)],
    pub check: Option<Check>,
    pub offline: &'static [(usize, u8)],
    pub offset: usize,
    pub state_index: Option<usize>,
    pub states: &'static [(u8, Status)],
    pub strict: bool,
    pub precheck: Option<&'static Rule>,
    pub follow: Option<&'static Rule>,
    pub wait_ms: u64,
    pub notify: bool,

    // octans.py 的流程
    pub asks: Asks,
    pub link: Option<(&'static [u8], Parse)>,
    pub charge: Option<(&'static [u8], Parse)>,
    /// 接收器 PID → 先发出去、不关心回复的请求
    pub wake: &'static [(u16, &'static [&'static [u8]])],
    pub via_feature: bool,
    pub shift: bool,
    pub req: Req,
    pub rid: u8,
    pub seconds_ms: Option<u64>,
    /// 有线连接时的 PID
    pub cable: &'static [u16],
}

impl Profile {
    pub const BASE: Profile = Profile {
        name: "",
        kind: None,
        vid: 0,
        pids: &[],
        page: None,
        usage: None,
        feature: None,
        mi: None,
        col: None,
        min_page: 0,
        min_out: 0,
        frame: &[],
        min_frame: false,
        out: None,
        product: None,
        maker: None,
        when: &[],
        guess: false,
        group: false,
        listen: false,
        set_report: false,
        wired: &[],
        reader: Reader::Query,
        parse: None,
        request: &[],
        header: None,
        expect: &[],
        check: None,
        offline: &[],
        offset: 0,
        state_index: None,
        states: &[],
        strict: false,
        precheck: None,
        follow: None,
        wait_ms: 1000,
        notify: false,
        asks: Asks::Fixed(&[]),
        link: None,
        charge: None,
        wake: &[],
        via_feature: false,
        shift: false,
        req: Req::Fixed(&[]),
        rid: 0,
        seconds_ms: None,
        cable: &[],
    };
}

/// 接口路径里的 (mi, col)。后出现的覆盖先出现的。
pub fn place(path: &str) -> (Option<u8>, Option<u8>) {
    let (mut mi, mut col) = (None, None);
    for (tag, value) in path_tags(path, true) {
        *if tag == "mi" { &mut mi } else { &mut col } = Some(value);
    }
    (mi, col)
}

/// 找出路径里所有 &mi_XX、&colXX；loose 时两种都允许有没有下划线。
pub fn path_tags(path: &str, loose: bool) -> Vec<(&'static str, u8)> {
    let lower = path.to_ascii_lowercase();
    let mut found = Vec::new();
    for (at, _) in lower.match_indices('&') {
        let rest = &lower[at + 1..];
        for (tag, strict_mark) in [("mi", "_"), ("col", "")] {
            let Some(rest) = rest.strip_prefix(tag) else { continue };
            let rest = if loose { rest.strip_prefix('_').unwrap_or(rest) } else {
                match rest.strip_prefix(strict_mark) {
                    Some(r) => r,
                    None => continue,
                }
            };
            let hex = rest.get(..2).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
            if let Some(value) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                found.push((tag, value));
            }
        }
    }
    found
}

fn when_holds(w: When, d: &Iface) -> bool {
    match w {
        When::Guessable => !table::NO_GUESS.contains(&(d.vid, d.pid)),
        When::Size { input, output, feature } => d.input_len >= input && d.output_len >= output && d.feature_len >= feature,
        When::UsagePageIn(pages) => pages.contains(&d.usage_page),
        When::Lt95 => d.usage_page != 0xFF00 || d.output_len >= 64,
        When::FeatureOnly => d.input_len == 0 && d.output_len == 0,
        When::Flydigi1 => d.output_len <= 64 && d.input_len >= 16 && place(&d.path).1 != Some(2),
        When::Flydigi2 => d.output_len <= 65 && d.input_len >= 32 && d.pid >> 8 != 0x28,
    }
}

/// 这个 HID 集合是不是协议要找的那个。
pub fn fits(d: &Iface, p: &Profile) -> bool {
    if p.page.is_some_and(|v| v != d.usage_page)
        || p.usage.is_some_and(|v| v != d.usage)
        || p.feature.is_some_and(|v| v != d.feature_len)
        || d.usage_page < p.min_page
        || d.output_len < p.min_out
    {
        return false;
    }
    if p.product.is_some_and(|re| !pattern::search(re, &d.product))
        || p.maker.is_some_and(|re| !pattern::search(re, &d.manufacturer))
        || !p.when.iter().all(|&w| when_holds(w, d))
    {
        return false;
    }
    let (mi, col) = place(&d.path);
    if p.mi.is_some_and(|v| mi != Some(v)) || p.col.is_some_and(|v| col != Some(v)) {
        return false;
    }
    let same = |length: usize, want: &[usize]| match want {
        [one] if p.min_frame => length >= *one,
        _ => want.contains(&length),
    };
    if p.frame.is_empty() {
        return true;
    }
    let out = p.out.map(|n| [n]);
    let out: &[usize] = out.as_ref().map_or(p.frame, |o| o.as_slice());
    same(d.input_len, p.frame) && (p.listen || same(d.output_len, out))
}

/// 适配这台设备的协议。给出 ifaces 时，还要求有协议要找的 HID 集合。
pub fn lookup(vid: u16, pid: u16, ifaces: Option<&[Iface]>) -> Vec<&'static Profile> {
    let found: Vec<&Profile> =
        PROFILES.iter().filter(|p| p.vid == vid && (p.pids.is_empty() || p.pids.contains(&pid))).collect();
    let exact: Vec<&Profile> = found.iter().copied().filter(|p| !p.pids.is_empty()).collect();
    let Some(ifaces) = ifaces else {
        return if exact.is_empty() { found } else { exact };
    };
    let fit: Vec<&Profile> =
        found.iter().copied().filter(|p| p.group || ifaces.iter().any(|d| fits(d, p))).collect();
    // 有专用协议就不用厂商通用的；但共用 ID 的条目产品名对不上时，说明不是那台设备
    let any_exact = !exact.is_empty();
    if exact.iter().any(|p| p.product.is_none() || fit.iter().any(|f| std::ptr::eq(*f, *p))) {
        return fit.into_iter().filter(|p| !p.pids.is_empty()).collect();
    }
    fit.into_iter().filter(|p| !(any_exact && p.guess)).collect()
}

/// 确定支持。整厂通配只是可能支持，要读到一次才算。
pub fn supported(vid: u16, pid: u16, ifaces: Option<&[Iface]>) -> bool {
    lookup(vid, pid, ifaces).iter().any(|p| !p.guess)
}

/// 有线直连的 (VID, PID) → 对应接收器的 (VID, PID)，按表的顺序。
pub fn wired_aliases() -> Vec<((u16, u16), (u16, u16))> {
    let mut out: Vec<((u16, u16), (u16, u16))> = Vec::new();
    for p in PROFILES {
        for &(from, to) in p.wired {
            match out.iter_mut().find(|(k, _)| *k == (p.vid, from)) {
                Some(entry) => entry.1 = (p.vid, to),
                None => out.push(((p.vid, from), (p.vid, to))),
            }
        }
    }
    out
}

/// 按一条协议读一次。
pub fn read(ctx: Ctx, ifaces: &[Iface], p: &Profile) -> Result<Option<Got>, Fail> {
    if p.group {
        return match p.reader {
            Reader::Zowie => readers::zowie(ctx, ifaces),
            Reader::RogOmni => readers::rog_omni(ctx, ifaces),
            _ => Ok(None),
        };
    }
    for d in ifaces.iter().filter(|d| fits(d, p)) {
        let read_one = || -> Result<Option<Got>, Fail> {
            let mut dev = ctx.host.open(&d.path, !p.listen)?;
            let dev = dev.as_mut();
            match p.reader {
                Reader::Query => readers::query(ctx, d, p, dev),
                Reader::Logitech => readers::logitech(ctx, d, dev),
                Reader::Razer => readers::razer(ctx, dev),
                Reader::MchoseOst => readers::mchose_ost(ctx, d, p, dev),
                Reader::EweadnS9 => readers::eweadn_s9(ctx, dev),
                Reader::EweadnA5 => readers::eweadn_a5(ctx, dev),
                Reader::Keychron => readers::keychron(ctx, d, dev),
                Reader::Aula => readers::aula(ctx, d, dev),
                Reader::Zowie | Reader::RogOmni => Ok(None),
                _ => octans::read(ctx, d, p, dev),
            }
        };
        match read_one() {
            Ok(Some(mut got)) => {
                if got.status == Status::Full {
                    got.level = Some(100);
                }
                return Ok(Some(got));
            }
            Ok(None) | Err(Fail::Io(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}
