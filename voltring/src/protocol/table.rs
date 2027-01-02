// 由 tools/gen_table.py 从 Python 版的 vendors.py、octans.py 生成，不要手改。
//
// 来源与许可证：
//   vendors.py 的协议主要来自 sdparklab/Voltide（MIT，全文见 THIRD_PARTY_NOTICES.md）；
//   罗技的充电状态、雷蛇的电量换算按 Solaar 和 OpenRazer 公开的字段定义。
//   octans.py 部分的协议格式和型号表来自 s0ng1v/Octans（https://github.com/s0ng1v/Octans，提交 46a5d5d）：
//   Copyright (C) 2026 s0ng1v，SPDX-License-Identifier: GPL-3.0-only。

use super::{Asks, Check, Parse, Profile, Reader, Req, Rule, Status, When};

const S0: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    frame: &[17],
    request: &[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49],
    offset: 6,
    state_index: Some(7),
    states: &[(0, Status::Discharging), (1, Status::Charging)],
    check: Some(Check::Sum4d),
    set_report: true,
    expect: &[(5, 0x02)],
    ..Profile::BASE
};
const S1: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    frame: &[17],
    request: &[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49],
    offset: 6,
    state_index: Some(7),
    states: &[(0, Status::Discharging), (1, Status::Charging), (2, Status::Full)],
    usage: Some(0x2),
    expect: &[(5, 0x02)],
    strict: true,
    precheck: Some(&Rule { request: &[0x08, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4A], expect: &[(6, 0x01)], ..Rule::NONE }),
    ..Profile::BASE
};
const S2: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    frame: &[17],
    request: &[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49],
    offset: 6,
    state_index: Some(7),
    states: &[(0, Status::Discharging), (1, Status::Charging)],
    check: Some(Check::Sum4d),
    expect: &[(2, 0x00)],
    ..Profile::BASE
};
const S3: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF01),
    usage: Some(0x1),
    frame: &[64],
    mi: Some(2),
    request: &[0x4D, 0x01, 0x01, 0x00, 0x00, 0x09, 0x00, 0x00, 0x08],
    header: Some(&[0x4D, 0x01, 0x01, 0x10, 0x00, 0x09]),
    check: Some(Check::XorV2),
    offline: &[(18, 0x00)],
    offset: 20,
    state_index: Some(19),
    states: &[(0, Status::Discharging), (1, Status::Charging), (2, Status::Full)],
    strict: true,
    expect: &[(8, 0x37), (9, 0x38), (10, 0x26), (11, 0x40)],
    ..Profile::BASE
};
const S4: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF01),
    usage: Some(0x1),
    frame: &[64],
    mi: Some(2),
    request: &[0x4D, 0x01, 0x01, 0x00, 0x00, 0x09, 0x00, 0x00, 0x08],
    header: Some(&[0x4D, 0x01, 0x01, 0x10, 0x00, 0x09]),
    check: Some(Check::XorV2),
    offline: &[(18, 0x00)],
    offset: 20,
    state_index: Some(19),
    states: &[(0, Status::Discharging), (1, Status::Charging), (2, Status::Full)],
    strict: true,
    expect: &[(8, 0x37), (9, 0x38), (10, 0x3E), (11, 0x40)],
    ..Profile::BASE
};
const S5: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x2),
    frame: &[19],
    listen: true,
    wait_ms: 4500,
    header: Some(&[0x07]),
    offset: 8,
    state_index: Some(7),
    states: &[(1, Status::Discharging), (2, Status::Charging), (3, Status::Charging)],
    ..Profile::BASE
};
const S6: Profile = Profile {
    page: Some(0xFF00),
    usage: Some(0x2),
    frame: &[19],
    listen: true,
    wait_ms: 4500,
    header: Some(&[0x07]),
    offset: 8,
    state_index: Some(7),
    states: &[(1, Status::Discharging), (2, Status::Charging), (3, Status::Charging)],
    ..Profile::BASE
};
const S7: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF0A),
    frame: &[65],
    min_frame: true,
    request: &[0x00, 0xAA, 0x12],
    header: Some(&[0x00, 0x55, 0x12]),
    offset: 6,
    state_index: Some(5),
    states: &[(0, Status::Discharging), (1, Status::Charging)],
    ..Profile::BASE
};
const S8: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF01),
    usage: Some(0x10),
    frame: &[65],
    request: &[0x00, 0x55, 0x30, 0xA5, 0x0B, 0x2E, 0x01, 0x01, 0x01],
    header: Some(&[0x00, 0xAA, 0x30]),
    offset: 9,
    state_index: Some(10),
    states: &[(0, Status::Discharging), (1, Status::Charging)],
    ..Profile::BASE
};
const S9: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFA0),
    usage: Some(0x2),
    frame: &[64],
    out: Some(256),
    wait_ms: 1400,
    request: &[0x0B, 0x13],
    header: Some(&[0x0A, 0x13]),
    expect: &[(3, 0x00)],
    offset: 18,
    state_index: Some(17),
    states: &[(0, Status::Discharging), (1, Status::Charging)],
    offline: &[(20, 0x00)],
    ..Profile::BASE
};
const S10: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFA0),
    usage: Some(0x2),
    frame: &[64],
    out: Some(256),
    wait_ms: 1400,
    request: &[0x0B, 0x13],
    header: Some(&[0x0A, 0x13]),
    expect: &[(3, 0x00)],
    offset: 18,
    state_index: Some(17),
    states: &[(0, Status::Discharging), (1, Status::Charging)],
    ..Profile::BASE
};
const S11: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0x1),
    usage: Some(0x0),
    frame: &[33],
    min_frame: true,
    wait_ms: 1200,
    request: &[0x00, 0x10],
    offset: 14,
    parse: Some(Parse::ValkyrieM3),
    ..Profile::BASE
};
const S12: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF01),
    usage: Some(0x10),
    frame: &[33],
    min_frame: true,
    wait_ms: 1200,
    request: &[0x00, 0x10],
    offset: 14,
    parse: Some(Parse::ValkyrieM3),
    ..Profile::BASE
};
const S13: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF02),
    frame: &[20],
    set_report: true,
    request: &[0x13, 0x4A, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5E],
    expect: &[(2, 0x01), (3, 0x00), (4, 0x02)],
    check: Some(Check::SumLast(0, 20)),
    offset: 5,
    parse: Some(Parse::MchoseKeys),
    ..Profile::BASE
};
const S14: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF02),
    frame: &[20],
    set_report: true,
    request: &[0x13, 0x4A, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5E],
    expect: &[(2, 0x01), (3, 0x00), (4, 0x02)],
    check: Some(Check::SumLast(0, 20)),
    offset: 5,
    parse: Some(Parse::MchoseKeys),
    maker: Some("^(?!(CX|SIN)$)"),
    product: Some("^(?!.*GT98)"),
    ..Profile::BASE
};
const S15: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF02),
    usage: Some(0x2),
    frame: &[20],
    listen: true,
    wait_ms: 4500,
    header: Some(&[0x13, 0x0A, 0x01, 0x00]),
    expect: &[(5, 0x05)],
    check: Some(Check::SumLast(0, 20)),
    offset: 6,
    parse: Some(Parse::Fa09Event),
    maker: Some("^(CX|SIN)$"),
    ..Profile::BASE
};
const S16: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF02),
    usage: Some(0x2),
    frame: &[20],
    listen: true,
    wait_ms: 4500,
    header: Some(&[0x13, 0x0A, 0x01, 0x00]),
    expect: &[(5, 0x05)],
    check: Some(Check::SumLast(0, 20)),
    offset: 6,
    parse: Some(Parse::Fa09Event),
    maker: Some("^(?!(CX|SIN)$)"),
    product: Some("GT98"),
    ..Profile::BASE
};
const S17: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF80),
    frame: &[64],
    request: &[0x4D, 0x01, 0x01, 0x10, 0x00, 0x09, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x18],
    header: Some(&[0x4D, 0x01]),
    offline: &[(18, 0x00)],
    offset: 20,
    state_index: Some(19),
    states: &[(0, Status::Discharging), (1, Status::Charging), (2, Status::Full)],
    strict: true,
    expect: &[(4, 0x00), (5, 0x09), (8, 0x37), (9, 0x38)],
    ..Profile::BASE
};
const S18: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF1C),
    usage: Some(0x92),
    frame: &[64],
    min_frame: true,
    request: &[0x04, 0x00, 0x00, 0x1A, 0x06],
    header: Some(&[0x04, 0x00, 0x00, 0x1A]),
    offset: 8,
    state_index: Some(9),
    states: &[(0, Status::Discharging), (1, Status::Charging)],
    ..Profile::BASE
};
const S19: Profile = Profile {
    kind: Some("keyboard"),
    col: Some(4),
    frame: &[64],
    request: &[0x04, 0x11, 0x00, 0x1A],
    header: Some(&[0x04, 0x11, 0x00, 0x1A]),
    offset: 8,
    state_index: Some(9),
    states: &[(0, Status::Discharging), (1, Status::Charging), (2, Status::Full)],
    ..Profile::BASE
};
const S20: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF60),
    usage: Some(0x61),
    frame: &[33],
    request: &[0x00, 0xAA, 0x10, 0x18],
    header: Some(&[0x00, 0x55, 0x10, 0x18, 0x00, 0x00]),
    expect: &[(21, 0x02), (22, 0x00), (23, 0x05), (24, 0x00)],
    offset: 26,
    parse: Some(Parse::X87),
    ..Profile::BASE
};
const S21: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF60),
    frame: &[33],
    request: &[0xAA, 0x20],
    header: Some(&[0x00, 0x20]),
    check: Some(Check::SumLast(1, 33)),
    offset: 4,
    precheck: Some(&Rule { request: &[0xAA, 0x02], header: Some(&[0x00, 0x02]), expect: &[(8, 0x45), (9, 0x0C), (10, 0x06), (11, 0x80)], ..Rule::NONE }),
    ..Profile::BASE
};
const S22: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF90),
    frame: &[64],
    request: &[0x55, 0x65, 0x01],
    offset: 2,
    state_index: Some(3),
    states: &[(2, Status::Discharging), (3, Status::Charging), (4, Status::Full)],
    ..Profile::BASE
};
const S23: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF90),
    frame: &[64],
    request: &[0x55, 0x65, 0x01],
    offset: 2,
    state_index: Some(3),
    states: &[(2, Status::Discharging), (3, Status::Charging), (4, Status::Full)],
    strict: true,
    ..Profile::BASE
};
const S24: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF00),
    frame: &[64],
    min_frame: true,
    request: &[0x55, 0x65, 0x01],
    header: Some(&[0x55, 0x65, 0x01]),
    offset: 3,
    ..Profile::BASE
};
const S25: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF04),
    frame: &[64],
    request: &[0x02, 0x0C, 0x01, 0x00, 0xFC, 0x08, 0x96, 0xC3, 0x41, 0x04, 0x01, 0x01, 0x00, 0xA0],
    header: Some(&[0x02]),
    expect: &[(2, 0x04), (3, 0xFF), (8, 0x14), (9, 0x04)],
    check: Some(Check::Inzone),
    offline: &[(14, 0xFF)],
    offset: 14,
    parse: Some(Parse::InzoneH5),
    ..Profile::BASE
};
const S26: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFFC0),
    frame: &[64],
    min_frame: true,
    request: &[0x06, 0xB0],
    offline: &[(15, 0x01)],
    offset: 6,
    parse: Some(Parse::Nova),
    ..Profile::BASE
};
const S27: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF00),
    frame: &[64],
    min_frame: true,
    request: &[0xCC, 0x12, 0x07],
    header: Some(&[0xCC, 0x12, 0x07]),
    offset: 6,
    follow: Some(&Rule { request: &[0xCC, 0x12, 0x08], header: Some(&[0xCC, 0x12, 0x08]), index: 5, ..Rule::NONE }),
    ..Profile::BASE
};
const S28: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF00),
    frame: &[64],
    request: &[0x02, 0x80, 0x09, 0x00, 0x00, 0x50, 0x41, 0x08, 0x00, 0x04, 0x21, 0x00, 0x01, 0x01],
    header: Some(&[0x02]),
    offset: 15,
    expect: &[(2, 0x50), (3, 0x49), (12, 0x21), (13, 0x01), (14, 0x01)],
    follow: Some(&Rule { request: &[0x02, 0x80, 0x09, 0x00, 0x00, 0x50, 0x41, 0x08, 0x00, 0x04, 0x2A, 0x00, 0x01, 0x01], header: Some(&[0x02]), index: 15, expect: &[(2, 0x50), (3, 0x49), (12, 0x2A), (13, 0x01), (14, 0x01)], ..Rule::NONE }),
    ..Profile::BASE
};
const S29: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0x1),
    usage: Some(0x5),
    frame: &[64],
    listen: true,
    wait_ms: 1000,
    header: Some(&[0x01]),
    offset: 53,
    parse: Some(Parse::Dualsense),
    ..Profile::BASE
};
const S30: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0xFF80),
    frame: &[65],
    min_frame: true,
    request: &[0x00, 0xA5, 0x08, 0xCC, 0x81, 0xA1, 0x63, 0x0E, 0x0C],
    header: Some(&[0x00, 0xA5]),
    expect: &[(3, 0xCC)],
    offset: 6,
    parse: Some(Parse::Leadjoy),
    ..Profile::BASE
};
const S31: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0xFFA0),
    frame: &[33],
    min_frame: true,
    request: &[0x00, 0x5A, 0xA5, 0x01, 0x02, 0x03, 0x06],
    header: Some(&[0x00, 0x5A, 0xA5, 0x01]),
    offset: 12,
    parse: Some(Parse::FlydigiVader),
    ..Profile::BASE
};
const S32: Profile = Profile {
    page: Some(0xFF00),
    usage: Some(0x2),
    frame: &[20],
    reader: Reader::Logitech,
    ..Profile::BASE
};
const S33: Profile = Profile {
    feature: Some(91),
    reader: Reader::Razer,
    ..Profile::BASE
};
const S34: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF01),
    feature: Some(65),
    notify: true,
    reader: Reader::MchoseOst,
    ..Profile::BASE
};
const S35: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF01),
    feature: Some(65),
    reader: Reader::MchoseOst,
    ..Profile::BASE
};
const S36: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    feature: Some(64),
    reader: Reader::EweadnS9,
    ..Profile::BASE
};
const S37: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    usage: Some(0x2),
    feature: Some(520),
    reader: Reader::EweadnA5,
    ..Profile::BASE
};
const S38: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0x8C),
    usage: Some(0x1),
    reader: Reader::Keychron,
    ..Profile::BASE
};
const S39: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x1),
    feature: Some(33),
    reader: Reader::Aula,
    ..Profile::BASE
};
const S40: Profile = Profile {
    kind: Some("mouse"),
    group: true,
    reader: Reader::Zowie,
    ..Profile::BASE
};
const S41: Profile = Profile {
    group: true,
    reader: Reader::RogOmni,
    ..Profile::BASE
};
const S42: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    listen: true,
    reader: Reader::Listen,
    rid: 0x07,
    seconds_ms: Some(4500),
    parse: Some(Parse::Rapoo),
    frame: &[19, 64],
    cable: &[0x4610, 0x4611, 0x4612, 0x4613, 0x4615, 0x4616, 0x4617, 0x4618, 0x4620, 0x4621, 0x4622, 0x4623, 0x4644, 0x464A, 0x464B, 0x4651, 0x4652, 0x4653, 0x4659, 0x465B, 0x465D, 0x4660, 0x4662, 0x4664, 0x4666, 0x4668, 0x466A, 0x466C, 0x466D, 0x466E, 0x4670, 0x4671, 0x4673, 0x4674, 0x4675, 0x4676, 0x4677, 0x4678, 0x46A1, 0x46A2, 0x46A4, 0x46A5, 0x46A6, 0x46A7, 0x46A8, 0x46A9, 0x46AA, 0x4B01, 0x4B02, 0x4B03, 0x4B04, 0x4B05, 0x4B06, 0x4B07, 0x4B08, 0x4B09, 0x4B0A, 0x4B0B, 0x4B0C, 0x4B0D, 0x4B0E, 0x4B0F, 0x4B10, 0x4B11, 0x4B12, 0x4B13, 0x4B14, 0x4B15, 0x4B20],
    ..Profile::BASE
};
const S43: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    usage: Some(0x2),
    frame: &[17],
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    set_report: true,
    reader: Reader::Ask,
    cable: &[0x1038, 0x1271, 0x1272, 0x1273, 0xD010, 0xD012, 0xD016, 0xD018, 0xD3FA, 0xD3FC, 0xD3FD, 0xF502, 0xF506, 0xF50A, 0xF58C, 0xF58F, 0xF5F6, 0xFA7B],
    ..Profile::BASE
};
const S44: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF04),
    usage: Some(0x2),
    frame: &[17],
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    set_report: false,
    reader: Reader::Ask,
    cable: &[0x1038, 0x1271, 0x1272, 0x1273, 0xD010, 0xD012, 0xD016, 0xD018, 0xD3FA, 0xD3FC, 0xD3FD, 0xF502, 0xF506, 0xF50A, 0xF58C, 0xF58F, 0xF5F6, 0xFA7B],
    ..Profile::BASE
};
const S45: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    usage: Some(0x2),
    mi: Some(1),
    frame: &[17],
    link: Some((&[0x08, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4A], Parse::CompxLink)),
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S46: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    usage: Some(0x2),
    mi: Some(1),
    frame: &[17],
    product: Some("PIKACHU"),
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    reader: Reader::Ask,
    cable: &[0x132A],
    ..Profile::BASE
};
const S47: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x2),
    mi: Some(2),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x08, 0x2E, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x36]]),
    parse: Some(Parse::Scyrox),
    reader: Reader::Ask,
    cable: &[0x0003, 0x0005, 0x0007, 0x0009, 0x000B, 0x000D, 0x000F, 0x0011],
    ..Profile::BASE
};
const S48: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    usage: Some(0x1),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x08, 0x7D, 0x72, 0x02, 0x00, 0x01, 0x07, 0x01]]),
    parse: Some(Parse::PhantomLevel),
    charge: Some((&[0x08, 0x85, 0x72, 0x02, 0x00, 0x01, 0x0F, 0x01], Parse::PhantomCharge)),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S49: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    usage: Some(0x1),
    mi: Some(3),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x08, 0x7D, 0x72, 0x02, 0x00, 0x01, 0x07, 0x01]]),
    parse: Some(Parse::PhantomLevel),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S50: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    usage: Some(0x1),
    mi: Some(3),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x08, 0x7C, 0x72, 0x02, 0x00, 0x00, 0x07, 0x01]]),
    parse: Some(Parse::PhantomLevel),
    charge: Some((&[0x08, 0x84, 0x72, 0x02, 0x00, 0x00, 0x0F, 0x01], Parse::PhantomCharge)),
    reader: Reader::Ask,
    cable: &[0x1154],
    ..Profile::BASE
};
const S51: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF0A),
    usage: Some(0x1),
    frame: &[33],
    min_frame: true,
    parse: Some(Parse::Chaos),
    asks: Asks::Chaos,
    reader: Reader::Ask,
    cable: &[0x521C, 0x531C, 0x541C, 0x551C],
    ..Profile::BASE
};
const S52: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x1),
    frame: &[33],
    min_frame: true,
    parse: Some(Parse::Chaos),
    asks: Asks::Chaos,
    reader: Reader::Ask,
    cable: &[0x521C, 0x531C, 0x541C, 0x551C],
    ..Profile::BASE
};
const S53: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    reader: Reader::Rawm,
    cable: &[0x232C, 0x2348, 0x2349, 0x2352],
    ..Profile::BASE
};
const S54: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF1C),
    usage: Some(0x92),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x04, 0x20, 0x00, 0x1A, 0x06]]),
    parse: Some(Parse::Delux),
    reader: Reader::Ask,
    cable: &[0x225A, 0x226D, 0x2271, 0x2289],
    ..Profile::BASE
};
const S55: Profile = Profile {
    kind: Some("mouse"),
    min_page: 0xFF00,
    frame: &[64],
    min_frame: true,
    asks: Asks::Fixed(&[&[0x04, 0x20, 0x00, 0x1A, 0x06]]),
    parse: Some(Parse::Delux),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S56: Profile = Profile {
    kind: Some("mouse"),
    min_page: 0xFF00,
    frame: &[64],
    min_frame: true,
    asks: Asks::Fixed(&[&[0x04, 0x20, 0x00, 0x1A, 0x06]]),
    parse: Some(Parse::HecateMouse),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S57: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF1C),
    usage: Some(0x92),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x04, 0x20, 0x00, 0x1A, 0x06]]),
    parse: Some(Parse::HecateMouse),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S58: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF01),
    usage: Some(0x10),
    frame: &[64],
    min_frame: true,
    asks: Asks::Freq,
    parse: Some(Parse::Freq),
    reader: Reader::Ask,
    cable: &[0x100A, 0x100B, 0x1017, 0x2255],
    ..Profile::BASE
};
const S59: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFA0),
    feature: Some(65),
    reader: Reader::Feature,
    parse: Some(Parse::Sino),
    req: Req::Fixed(&[0, 0, 0, 0x02, 0x02, 0, 0x83]),
    ..Profile::BASE
};
const S60: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFFF),
    mi: Some(2),
    feature: Some(65),
    reader: Reader::Feature,
    parse: Some(Parse::Oyrein),
    req: Req::Oyrein,
    cable: &[0x0032, 0x0054, 0x0085],
    ..Profile::BASE
};
const S61: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFA0),
    usage: Some(0x2),
    frame: &[33],
    min_frame: true,
    asks: Asks::Fixed(&[&[0xA0, 0x02, 0x25]]),
    parse: Some(Parse::Ldms),
    charge: Some((&[0xA0, 0x02, 0xB4], Parse::LdmsCharge)),
    reader: Reader::Ask,
    cable: &[0x101B, 0x102E, 0x1037],
    ..Profile::BASE
};
const S62: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFA0),
    usage: Some(0x2),
    min_out: 3,
    parse: Some(Parse::Iton),
    asks: Asks::Iton,
    reader: Reader::Ask,
    cable: &[0x0023, 0x0043],
    ..Profile::BASE
};
const S63: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF0A),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    shift: true,
    asks: Asks::Fixed(&[&[0xAA, 0x12]]),
    parse: Some(Parse::Crociris),
    reader: Reader::Ask,
    cable: &[0xAA10, 0xAA21, 0xAA23, 0xAA25],
    ..Profile::BASE
};
const S64: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x1),
    mi: Some(2),
    feature: Some(64),
    product: Some("EWEADN S9"),
    reader: Reader::S9,
    ..Profile::BASE
};
const S65: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x1),
    feature: Some(64),
    reader: Reader::S9,
    cable: &[0x1027, 0x1029, 0x105E, 0x108D],
    ..Profile::BASE
};
const S66: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFC0),
    min_out: 64,
    set_report: true,
    asks: Asks::Fixed(&[&[0x00, 0xAA, 0x01]]),
    parse: Some(Parse::Rival),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S67: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    mi: Some(2),
    min_out: 52,
    set_report: true,
    asks: Asks::Fixed(&[&[0x50, 0x02]]),
    parse: Some(Parse::Hyperx51),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S68: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF42),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    shift: true,
    asks: Asks::Corsair,
    parse: Some(Parse::Corsair),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S69: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF1C),
    usage: Some(0x92),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x04, 0x20, 0x00, 0x1A, 0x06]]),
    parse: Some(Parse::Delux),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S70: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF01),
    usage: Some(0x10),
    frame: &[64],
    min_frame: true,
    asks: Asks::Freq,
    parse: Some(Parse::Freq),
    reader: Reader::Ask,
    cable: &[0x2355],
    ..Profile::BASE
};
const S71: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF02),
    frame: &[20],
    asks: Asks::Fixed(&[&[0x13, 0x4A, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5E]]),
    parse: Some(Parse::Bytech),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S72: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF80),
    usage: Some(0x1),
    frame: &[32],
    min_frame: true,
    asks: Asks::Fixed(&[&[0x4D, 0x01, 0x03, 0x00, 0x04, 0x09, 0x00, 0x01, 0x0F], &[0x4D, 0x01, 0x03, 0x00, 0x00, 0x09, 0x00, 0x02, 0x08]]),
    parse: Some(Parse::Qhw),
    reader: Reader::Ask,
    cable: &[0x2023, 0x2025, 0x2029],
    ..Profile::BASE
};
const S73: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF31),
    usage: Some(0x74),
    frame: &[64],
    min_frame: true,
    reader: Reader::Glw,
    cable: &[0x200E, 0x2020, 0x2021],
    ..Profile::BASE
};
const S74: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0x1),
    usage: Some(0x0),
    frame: &[64],
    min_frame: true,
    reader: Reader::Glw,
    cable: &[0x200E, 0x2020, 0x2021],
    ..Profile::BASE
};
const S75: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF1C),
    usage: Some(0x92),
    min_out: 8,
    asks: Asks::Fixed(&[&[0x04, 0x72, 0x00, 0x1A, 0x03, 0x00, 0x00, 0x55]]),
    parse: Some(Parse::Cherry),
    reader: Reader::Ask,
    cable: &[0x00E3],
    ..Profile::BASE
};
const S76: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF1C),
    usage: Some(0x92),
    min_out: 32,
    parse: Some(Parse::Evision),
    asks: Asks::Fixed(&[&[0x04, 0x00, 0x00, 0x1A, 0x06], &[0x04, 0x01, 0x00, 0x1A, 0x06]]),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S77: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF60),
    frame: &[33],
    shift: true,
    asks: Asks::Fixed(&[&[0x02, 0x96, 0x24]]),
    parse: Some(Parse::Hfd),
    reader: Reader::Ask,
    cable: &[0x1241, 0x1243, 0x1247],
    ..Profile::BASE
};
const S78: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF00),
    frame: &[33],
    shift: true,
    asks: Asks::Fixed(&[&[0x02, 0x96, 0x24]]),
    parse: Some(Parse::Hfd),
    reader: Reader::Ask,
    cable: &[0x1241, 0x1243, 0x1247],
    ..Profile::BASE
};
const S79: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF00),
    frame: &[64],
    min_frame: true,
    asks: Asks::Fixed(&[&[0x00, 0x12, 0x01]]),
    parse: Some(Parse::RogKeyboard),
    reader: Reader::Ask,
    cable: &[0x193C, 0x1A83, 0x1C24],
    ..Profile::BASE
};
const S80: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFFC0),
    usage: Some(0x1),
    mi: Some(3),
    min_out: 64,
    set_report: true,
    link: Some((&[0x00, 0xBC], Parse::ApexLink)),
    asks: Asks::Fixed(&[&[0x00, 0xD2]]),
    parse: Some(Parse::Apex),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S81: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF42),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    shift: true,
    asks: Asks::Corsair,
    parse: Some(Parse::Corsair),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S82: Profile = Profile {
    kind: Some("headset"),
    min_page: 0xFF00,
    frame: &[64],
    min_frame: true,
    seconds_ms: Some(900),
    parse: Some(Parse::Ch5565),
    asks: Asks::Ch5565,
    reader: Reader::Ask,
    ..Profile::BASE
};
const S83: Profile = Profile {
    kind: Some("headset"),
    min_page: 0xFF00,
    frame: &[64],
    min_frame: true,
    seconds_ms: Some(900),
    parse: Some(Parse::McAudio),
    asks: Asks::Fixed(&[&[0x55, 0xAA, 0x01, 0x00, 0x01, 0x00, 0x01, 0x0B, 0x00]]),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S84: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFFC0),
    usage: Some(0x1),
    mi: Some(3),
    min_out: 64,
    set_report: true,
    asks: Asks::Fixed(&[&[0x00, 0xB0]]),
    parse: Some(Parse::Nova5),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S85: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFFC0),
    usage: Some(0x1),
    mi: Some(3),
    min_out: 64,
    set_report: true,
    asks: Asks::Fixed(&[&[0x00, 0xB0]]),
    parse: Some(Parse::Arctis7Plus),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S86: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF43),
    usage: Some(0x202),
    mi: Some(3),
    min_out: 8,
    set_report: true,
    asks: Asks::Fixed(&[&[0x06, 0x12]]),
    parse: Some(Parse::Arctis1),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S87: Profile = Profile {
    kind: Some("headset"),
    min_page: 0xFF00,
    mi: Some(5),
    min_out: 8,
    set_report: true,
    link: Some((&[0x06, 0x14], Parse::Arctis7Link)),
    asks: Asks::Fixed(&[&[0x06, 0x18]]),
    parse: Some(Parse::Arctis7),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S88: Profile = Profile {
    kind: Some("headset"),
    min_page: 0xFF00,
    mi: Some(5),
    min_out: 8,
    set_report: true,
    asks: Asks::Fixed(&[&[0x06, 0x18]]),
    parse: Some(Parse::Arctis7),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S89: Profile = Profile {
    kind: Some("headset"),
    min_page: 0xFF00,
    mi: Some(0),
    min_out: 8,
    set_report: true,
    asks: Asks::Fixed(&[&[0x00, 0x20]]),
    parse: Some(Parse::Arctis9),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S90: Profile = Profile {
    kind: Some("headset"),
    min_page: 0xFF00,
    mi: Some(0),
    min_out: 31,
    set_report: true,
    link: Some((&[0x41, 0xAA], Parse::ProWirelessLink)),
    asks: Asks::Fixed(&[&[0x40, 0xAA]]),
    parse: Some(Parse::ProWireless),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S91: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFFC0),
    usage: Some(0x1),
    mi: Some(3),
    min_out: 64,
    set_report: true,
    asks: Asks::Fixed(&[&[0x00, 0xB0]]),
    parse: Some(Parse::Gamebuds),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S92: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFFC0),
    mi: Some(3),
    min_out: 64,
    set_report: true,
    asks: Asks::Fixed(&[&[0x01, 0xB0]]),
    parse: Some(Parse::NovaElite),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S93: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF90),
    usage: Some(0x303),
    min_out: 52,
    set_report: true,
    asks: Asks::Fixed(&[&[0x06, 0xFF, 0xBB, 0x02]]),
    parse: Some(Parse::Hyperx { head: &[0x06, 0xFF, 0xBB, 0x02], at: 7, alive: &[] }),
    charge: Some((&[0x06, 0xFF, 0xBB, 0x03], Parse::HyperxCharge { head: &[0x06, 0xFF, 0xBB, 0x03], at: 4 })),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S94: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF13),
    usage: Some(0x1),
    min_out: 52,
    asks: Asks::Fixed(&[&[0x66, 0x89]]),
    parse: Some(Parse::Hyperx { head: &[0x66, 0x89], at: 4, alive: &[2, 3] }),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S95: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF13),
    usage: Some(0x1),
    mi: Some(3),
    frame: &[62],
    asks: Asks::Fixed(&[&[0x66, 0x89]]),
    parse: Some(Parse::Hyperx { head: &[0x66, 0x89], at: 4, alive: &[2, 3] }),
    charge: Some((&[0x66, 0x8A], Parse::HyperxCharge { head: &[0x66, 0x8A], at: 2 })),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S96: Profile = Profile {
    kind: Some("headset"),
    min_page: 0xFF00,
    min_out: 64,
    set_report: true,
    parse: Some(Parse::Cloud3s),
    asks: Asks::Fixed(&[&[0x0C, 0x02, 0x03, 0x01, 0x00, 0x06]]),
    charge: Some((&[0x0C, 0x02, 0x03, 0x01, 0x00, 0x48], Parse::Cloud3sCharge)),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S97: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF90),
    usage: Some(0xFF00),
    mi: Some(3),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x50, 0x02]]),
    parse: Some(Parse::Hyperx51),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S98: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF13),
    usage: Some(0xFF00),
    min_out: 52,
    asks: Asks::Fixed(&[&[0x50, 0x02]]),
    parse: Some(Parse::Hyperx51),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S99: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF43),
    usage: Some(0x202),
    mi: Some(3),
    min_out: 31,
    set_report: true,
    asks: Asks::Fixed(&[&[0x21, 0xBB, 0x0B]]),
    parse: Some(Parse::Hyperx { head: &[0x21, 0xBB, 0x0B], at: 3, alive: &[] }),
    charge: Some((&[0x21, 0xBB, 0x0C], Parse::HyperxCharge { head: &[0x21, 0xBB, 0x0C], at: 3 })),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S100: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF13),
    usage: Some(0x1),
    min_out: 62,
    asks: Asks::Fixed(&[&[0x06, 0x00, 0x02, 0x00, 0x9A, 0x00, 0x00, 0x68, 0x4A, 0x8E, 0x0A, 0x00, 0x00, 0x00, 0xBB, 0x02]]),
    parse: Some(Parse::Kingston(0x02)),
    charge: Some((&[0x06, 0x00, 0x02, 0x00, 0x9A, 0x00, 0x00, 0x68, 0x4A, 0x8E, 0x0A, 0x00, 0x00, 0x00, 0xBB, 0x03], Parse::Kingston(0x03))),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S101: Profile = Profile {
    kind: Some("headset"),
    min_page: 0xFF00,
    min_out: 20,
    seconds_ms: Some(1400),
    asks: Asks::Fixed(&[&[0x21, 0xFF, 0x05]]),
    parse: Some(Parse::CloudFlight),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S102: Profile = Profile {
    kind: Some("headset"),
    min_page: 0xFF00,
    mi: Some(4),
    frame: &[64],
    min_frame: true,
    shift: true,
    wake: &[(0x2A08, &[&[0x02, 0x08, 0x02, 0x13], &[0x02, 0x08, 0x02, 0x12], &[0x02, 0x09, 0x02, 0x12]]), (0x2A02, &[&[0x02, 0x08, 0x02, 0x13], &[0x02, 0x08, 0x02, 0x12], &[0x02, 0x09, 0x02, 0x12]]), (0x0A97, &[&[0x02, 0x08, 0x02, 0x13], &[0x02, 0x08, 0x02, 0x12], &[0x02, 0x09, 0x02, 0x12]])],
    asks: Asks::Corsair,
    parse: Some(Parse::Corsair),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S103: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF42),
    mi: Some(3),
    frame: &[64],
    min_frame: true,
    shift: true,
    asks: Asks::Corsair,
    parse: Some(Parse::Corsair),
    reader: Reader::Ask,
    cable: &[0x0A69],
    ..Profile::BASE
};
const S104: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF42),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    shift: true,
    wake: &[(0x0A40, &[&[0x02, 0x08, 0x02, 0x13], &[0x02, 0x08, 0x02, 0x12], &[0x02, 0x09, 0x02, 0x12]])],
    asks: Asks::Corsair,
    parse: Some(Parse::Corsair),
    charge: Some((&[0x02, 0x09, 0x02, 0x10], Parse::CorsairCharge)),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S105: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF42),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    shift: true,
    wake: &[(0x0A40, &[&[0x02, 0x08, 0x02, 0x13], &[0x02, 0x08, 0x02, 0x12], &[0x02, 0x09, 0x02, 0x12]])],
    asks: Asks::Corsair,
    parse: Some(Parse::Corsair),
    charge: Some((&[0x02, 0x08, 0x02, 0x10], Parse::CorsairCharge)),
    reader: Reader::Ask,
    cable: &[0x0A3D, 0x0A62],
    ..Profile::BASE
};
const S106: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF00),
    frame: &[64],
    set_report: true,
    wake: &[(0x0556, &[&[0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01]]), (0x053A, &[&[0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01]]), (0x0536, &[&[0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01]]), (0x0583, &[&[0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01]]), (0x057A, &[&[0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01]])],
    asks: Asks::Fixed(&[&[0x02, 0x80, 0x08, 0x00, 0x00, 0x50, 0x41, 0x08, 0x00, 0x03, 0x21]]),
    parse: Some(Parse::RazerAudioLevel),
    charge: Some((&[0x02, 0x80, 0x08, 0x00, 0x00, 0x50, 0x41, 0x08, 0x00, 0x03, 0x2A], Parse::RazerAudioCharge)),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S107: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF14),
    frame: &[64],
    set_report: true,
    wake: &[(0x0556, &[&[0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01]]), (0x053A, &[&[0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01]]), (0x0536, &[&[0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01]]), (0x0583, &[&[0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01]]), (0x057A, &[&[0x02, 0x80, 0x07, 0x00, 0x00, 0x50, 0x41, 0x0E, 0x00, 0x02, 0xE1, 0x01]])],
    asks: Asks::Fixed(&[&[0x02, 0x80, 0x08, 0x00, 0x00, 0x50, 0x41, 0x08, 0x00, 0x03, 0x21]]),
    parse: Some(Parse::RazerAudioLevel),
    charge: Some((&[0x02, 0x80, 0x08, 0x00, 0x00, 0x50, 0x41, 0x08, 0x00, 0x03, 0x2A], Parse::RazerAudioCharge)),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S108: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0xFF),
    usage: Some(0x3),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x02, 0xAD, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08]]),
    parse: Some(Parse::Kp40a),
    reader: Reader::Ask,
    cable: &[0x5145, 0x5154, 0x515D, 0x5169],
    ..Profile::BASE
};
const S109: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0xFF),
    usage: Some(0x3),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x02, 0x15]]),
    parse: Some(Parse::Kp40d),
    reader: Reader::Ask,
    cable: &[0x515B, 0x5163, 0x5165],
    ..Profile::BASE
};
const S110: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0xFFF0),
    min_out: 3,
    seconds_ms: Some(800),
    asks: Asks::Fixed(&[&[0x0F, 0xF2]]),
    parse: Some(Parse::Gamesir),
    reader: Reader::Ask,
    cable: &[0x101D, 0x1053],
    ..Profile::BASE
};
const S111: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0x1),
    usage: Some(0x5),
    frame: &[64],
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(1000),
    parse: Some(Parse::Dualshock),
    cable: &[0x05C4, 0x09CC],
    ..Profile::BASE
};
const S112: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF02),
    usage: Some(0x2),
    mi: Some(3),
    col: Some(3),
    frame: &[64],
    min_frame: true,
    asks: Asks::Hecate,
    parse: Some(Parse::Hecate),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S113: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF02),
    usage: Some(0x2),
    mi: Some(3),
    col: Some(2),
    frame: &[64],
    min_frame: true,
    asks: Asks::Hecate,
    parse: Some(Parse::Hecate),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S114: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF02),
    usage: Some(0x2),
    mi: Some(4),
    col: Some(3),
    frame: &[64],
    min_frame: true,
    asks: Asks::Hecate,
    parse: Some(Parse::Hecate),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S115: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 32,
    usage: Some(0x61),
    mi: Some(3),
    frame: &[33],
    product: Some("AULA F87ProV2D"),
    reader: Reader::Hub(&[&[(24, 0, 0), (24, 24, 0), (8, 48, 1)], &[(48, 0, 1)]]),
    parse: Some(Parse::HubLevel),
    ..Profile::BASE
};
const S116: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 32,
    reader: Reader::Hub(&[&[(24, 0, 1)], &[(48, 0, 1)]]),
    parse: Some(Parse::HubLevel),
    product: Some("^(?!.*(F87ProV2D|GS3075T|SMART ?875|Langtu|LT\\d|F88|VK)).*(AULA|F87|F108|NOVA|F75|MINI6|8K Wireless)"),
    when: &[When::UsagePageIn(&[0xFF60, 0xFF67, 0xFF68, 0xFF80])],
    ..Profile::BASE
};
const S117: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 32,
    page: Some(0xFF60),
    usage: Some(0x61),
    product: Some("GS3075T"),
    reader: Reader::Hub(&[&[(24, 0, 0)], &[(24, 0, 0)]]),
    parse: Some(Parse::Gs3075),
    ..Profile::BASE
};
const S118: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 32,
    page: Some(0xFF60),
    usage: Some(0x61),
    product: Some("SMART ?875"),
    reader: Reader::Hub(&[&[(24, 0, 0)], &[(24, 0, 0)]]),
    parse: Some(Parse::Smart875),
    ..Profile::BASE
};
const S119: Profile = Profile {
    kind: Some("keyboard"),
    min_out: 64,
    page: Some(0xFF68),
    usage: Some(0x61),
    product: Some("SMART ?875"),
    reader: Reader::Hub(&[&[(24, 0, 0)], &[(24, 0, 0)]]),
    parse: Some(Parse::Smart875),
    cable: &[0x8006],
    ..Profile::BASE
};
const S120: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF60),
    product: Some("Langtu T87"),
    reader: Reader::Hub(&[&[(24, 0, 0), (8, 24, 1)], &[(56, 0, 1)]]),
    parse: Some(Parse::HubT87),
    frame: &[32, 33],
    ..Profile::BASE
};
const S121: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF80),
    product: Some("T87Ultra"),
    reader: Reader::Hub(&[&[(24, 0, 0), (8, 24, 1)], &[(56, 0, 1)]]),
    parse: Some(Parse::HubT87),
    frame: &[32, 33, 64, 65],
    ..Profile::BASE
};
const S122: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF68),
    product: Some("Langtu T87"),
    reader: Reader::Hub(&[&[(24, 0, 0), (8, 24, 1)], &[(56, 0, 1)]]),
    parse: Some(Parse::HubT87),
    frame: &[64, 65],
    cable: &[0x8006],
    ..Profile::BASE
};
const S123: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF60),
    product: Some("Langtu T87"),
    reader: Reader::Hub(&[&[(24, 0, 0), (8, 24, 1)], &[(56, 0, 1)]]),
    parse: Some(Parse::HubT87),
    frame: &[64, 65],
    cable: &[0x8006],
    ..Profile::BASE
};
const S124: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF68),
    product: Some("T87Ultra"),
    reader: Reader::Hub(&[&[(24, 0, 0), (8, 24, 1)], &[(56, 0, 1)]]),
    parse: Some(Parse::HubT87),
    frame: &[64, 65],
    cable: &[0x80A1],
    ..Profile::BASE
};
const S125: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF60),
    product: Some("T87Ultra"),
    reader: Reader::Hub(&[&[(24, 0, 0), (8, 24, 1)], &[(56, 0, 1)]]),
    parse: Some(Parse::HubT87),
    frame: &[64, 65],
    cable: &[0x80A1],
    ..Profile::BASE
};
const S126: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 32,
    usage: Some(0x61),
    frame: &[33, 65],
    product: Some("^F75 Master Dongle$"),
    reader: Reader::Hub(&[&[(24, 0, 1)], &[(48, 0, 1)]]),
    parse: Some(Parse::HubLevel),
    ..Profile::BASE
};
const S127: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 32,
    page: Some(0xFF60),
    usage: Some(0x61),
    product: Some("NUT75"),
    reader: Reader::Hub(&[&[(24, 0, 1)], &[(48, 0, 1)]]),
    parse: Some(Parse::HubLevel),
    ..Profile::BASE
};
const S128: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF60),
    usage: Some(0x61),
    frame: &[65],
    product: Some("2\\.4G Wireless Receiver"),
    reader: Reader::Hub(&[&[(24, 0, 1)], &[(48, 0, 1)]]),
    parse: Some(Parse::HubLevel),
    ..Profile::BASE
};
const S129: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 32,
    product: Some("LT95"),
    when: &[When::Lt95],
    reader: Reader::Hub(&[&[(24, 0, 1)], &[(48, 0, 1)]]),
    parse: Some(Parse::HubLevel),
    cable: &[0x8006],
    ..Profile::BASE
};
const S130: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    wake: &[(0x024F, &[&[0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02]])],
    mi: Some(3),
    frame: &[33],
    product: Some("^T88-2\\.4G$"),
    parse: Some(Parse::Cmd20 { clamp: false }),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S131: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    mi: Some(3),
    product: Some("LT95|LT75|F88|LANGTU(?! T87)"),
    parse: Some(Parse::Cmd20 { clamp: false }),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S132: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    mi: Some(2),
    product: Some("LT95|LT75|F88|LANGTU(?! T87)"),
    parse: Some(Parse::Cmd20 { clamp: false }),
    reader: Reader::Ask,
    cable: &[0x024F, 0x8006, 0x8009],
    ..Profile::BASE
};
const S133: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    mi: Some(3),
    product: Some("3104"),
    parse: Some(Parse::Cmd20 { clamp: false }),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S134: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    mi: Some(0),
    product: Some("3104"),
    parse: Some(Parse::Cmd20 { clamp: false }),
    reader: Reader::Ask,
    cable: &[0x024F],
    ..Profile::BASE
};
const S135: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    mi: Some(3),
    frame: &[33],
    page: Some(0xFF60),
    product: Some("^GS3108T-PRO 2\\.4G$"),
    parse: Some(Parse::Cmd20 { clamp: false }),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S136: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    wake: &[(0x024F, &[&[0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02]])],
    mi: Some(3),
    frame: &[33],
    product: Some("XS75T|XS98T"),
    parse: Some(Parse::Cmd20 { clamp: true }),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S137: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    mi: Some(3),
    product: Some("F98"),
    parse: Some(Parse::Cmd20 { clamp: false }),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S138: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    mi: Some(0),
    product: Some("F98"),
    parse: Some(Parse::Cmd20 { clamp: false }),
    reader: Reader::Ask,
    cable: &[0x800A],
    ..Profile::BASE
};
const S139: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    wake: &[(0x024F, &[&[0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02]])],
    mi: Some(3),
    page: Some(0xFF60),
    frame: &[33],
    product: Some("^VK( 75|99Pro) Wireless Receiver$"),
    parse: Some(Parse::Cmd20 { clamp: true }),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S140: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    mi: Some(3),
    parse: Some(Parse::Cmd20 { clamp: true }),
    product: Some("^(?!VK( 75|99Pro) Wireless Receiver$).*(Valkyrie|VK)"),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S141: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    mi: Some(3),
    product: Some("Valkyrie|VK"),
    parse: Some(Parse::Cmd20 { clamp: true }),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S142: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 33,
    shift: true,
    asks: Asks::Fixed(&[&[0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21]]),
    mi: Some(2),
    product: Some("Valkyrie|VK"),
    parse: Some(Parse::Cmd20 { clamp: true }),
    reader: Reader::Ask,
    cable: &[0x024F],
    ..Profile::BASE
};
const S143: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF60),
    usage: Some(0x61),
    min_out: 32,
    product: Some("RSQ"),
    parse: Some(Parse::Redsquare),
    asks: Asks::Fixed(&[&[0x07, 0x05, 0x01, 0x01, 0x0A, 0x07, 0x8B]]),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S144: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF60),
    usage: Some(0x61),
    frame: &[33],
    product: Some("^AULA-Neos75( dongle)?$"),
    parse: Some(Parse::Neos75),
    asks: Asks::Fixed(&[&[0x00, 0x51, 0x16, 0x00, 0x00, 0x00, 0x00, 0xB5, 0x38]]),
    reader: Reader::Ask,
    cable: &[0x4884],
    ..Profile::BASE
};
const S145: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFFA0),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    product: Some("^8BitDo Retro 87 (Adapter|Keyboard) X$"),
    link: Some((&[0x81, 0x04, 0x0B], Parse::Retro87Link)),
    asks: Asks::Fixed(&[&[0x81, 0x04, 0x0A]]),
    parse: Some(Parse::Retro87),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S146: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFFA0),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    product: Some("^8BitDo Retro 87 (Adapter|Keyboard) X$"),
    asks: Asks::Fixed(&[&[0x81, 0x04, 0x0A]]),
    parse: Some(Parse::Retro87),
    reader: Reader::Ask,
    cable: &[0x2028],
    ..Profile::BASE
};
const S147: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF60),
    usage: Some(0x61),
    mi: Some(2),
    frame: &[65],
    maker: Some("^MelGeek$"),
    product: Some("^MADE90 PW-2\\.4G$"),
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Made90),
    ..Profile::BASE
};
const S148: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    frame: &[33],
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Sc900),
    usage: Some(0x1),
    mi: Some(3),
    product: Some("^SC900 ?PRO$"),
    ..Profile::BASE
};
const S149: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    frame: &[33],
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Sc900),
    usage: Some(0x1),
    product: Some("^(?!.*G24).*INCOTT"),
    cable: &[0x622C],
    ..Profile::BASE
};
const S150: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    product: Some("INCOTT.*G24|G24.*INCOTT"),
    reader: Reader::Feature,
    rid: 0x09,
    parse: Some(Parse::Incott),
    when: &[When::Size { input: 0, output: 0, feature: 9 }],
    req: Req::Fixed(&[0x09, 0x89]),
    cable: &[0x622C],
    ..Profile::BASE
};
const S151: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    product: Some("INCOTT.*G24|G24.*INCOTT"),
    reader: Reader::Feature,
    rid: 0x09,
    parse: Some(Parse::Incott),
    when: &[When::Size { input: 0, output: 0, feature: 9 }],
    req: Req::Fixed(&[0x09, 0x89]),
    cable: &[0x622C],
    ..Profile::BASE
};
const S152: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    frame: &[33],
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Sc900),
    usage: Some(0x1),
    product: Some("LINGBAO"),
    cable: &[0x622C],
    ..Profile::BASE
};
const S153: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    frame: &[33],
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Sc900),
    usage: Some(0x1),
    cable: &[0x0CEF, 0x5B49],
    ..Profile::BASE
};
const S154: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    frame: &[33],
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Sc900),
    usage: Some(0x4),
    product: Some("LINGBAO"),
    cable: &[0x622C],
    ..Profile::BASE
};
const S155: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    frame: &[33],
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Sc900),
    usage: Some(0x4),
    cable: &[0x0CEF, 0x5B49],
    ..Profile::BASE
};
const S156: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xA),
    usage: Some(0x0),
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Beken),
    mi: Some(2),
    frame: &[5],
    product: Some("^G3PRO Mouse$"),
    cable: &[0x212C],
    ..Profile::BASE
};
const S157: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xA),
    usage: Some(0x0),
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Beken),
    ..Profile::BASE
};
const S158: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xA),
    usage: Some(0x0),
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Beken),
    mi: Some(2),
    cable: &[0xFA50, 0xFA55, 0xFA56, 0xFA61],
    ..Profile::BASE
};
const S159: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0x8C),
    usage: Some(0x1),
    frame: &[33],
    product: Some("^L7 Mix$"),
    when: &[When::Size { input: 0, output: 0, feature: 21 }],
    reader: Reader::Feature,
    rid: 0x51,
    req: Req::Fixed(&[0x51, 0x06]),
    parse: Some(Parse::L7mix),
    cable: &[0xFF4E],
    ..Profile::BASE
};
const S160: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x1),
    mi: Some(1),
    feature: Some(33),
    product: Some("^Legion M6X Pro 2\\.4G$"),
    reader: Reader::Feature,
    rid: 0x0C,
    when: &[When::FeatureOnly],
    req: Req::Fixed(&[0x0C, 0x01, 0x20]),
    parse: Some(Parse::M6xPro),
    ..Profile::BASE
};
const S161: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x1),
    feature: Some(33),
    reader: Reader::Feature,
    rid: 0x0C,
    req: Req::Fixed(&[0x0C, 0x01, 0x20]),
    parse: Some(Parse::M6xPro),
    ..Profile::BASE
};
const S162: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFB5),
    usage: Some(0x1),
    frame: &[8],
    product: Some("^HP Engineer 1 Mouse$"),
    link: Some((&[0xB5, 0x01], Parse::HpLink)),
    asks: Asks::Fixed(&[&[0xB5, 0x05, 0x00, 0x60]]),
    parse: Some(Parse::HpE1),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S163: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFFA0),
    usage: Some(0x1),
    mi: Some(3),
    frame: &[64],
    product: Some("^PRO X 2 LIGHTSPEED$"),
    parse: Some(Parse::ProX2),
    asks: Asks::Fixed(&[&[0x51, 0x08, 0x00, 0x03, 0x11, 0x00, 0x03, 0x00, 0x04, 0x01]]),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S164: Profile = Profile {
    kind: Some("headset"),
    page: Some(0x8C),
    usage: Some(0x1),
    mi: Some(3),
    frame: &[64],
    product: Some("^DAREU-A3$"),
    parse: Some(Parse::DareuA3),
    asks: Asks::Fixed(&[&[0x02, 0x12, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x71, 0x12]]),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S165: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF05),
    usage: Some(0x1),
    mi: Some(4),
    frame: &[64],
    product: Some("^ZhuAudio ZG4$"),
    seconds_ms: Some(1800),
    parse: Some(Parse::Zg4),
    asks: Asks::Fixed(&[&[0xCD, 0xEE, 0x80, 0x00, 0x06, 0x00, 0xFF, 0x01, 0x02, 0xFE, 0x07, 0xAA]]),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S166: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF66),
    usage: Some(0x1),
    mi: Some(3),
    frame: &[64],
    product: Some("^ROSE FIRST ANGEL$"),
    seconds_ms: Some(1000),
    parse: Some(Parse::Rose),
    asks: Asks::Fixed(&[&[0xFF, 0x00, 0x02, 0xFA, 0x0C, 0x07, 0xAA]]),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S167: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF90),
    usage: Some(0x1),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x55, 0x10, 0x01]]),
    mi: Some(0),
    product: Some("^XIBERIA K03S$"),
    parse: Some(Parse::K03s),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S168: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF90),
    usage: Some(0x1),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x55, 0x65, 0x01]]),
    mi: Some(0),
    seconds_ms: Some(1000),
    product: Some("^XIBERIA K03S Wireless 7\\.1$"),
    parse: Some(Parse::K03s71),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S169: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF90),
    usage: Some(0x1),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x55, 0x65, 0x01]]),
    mi: Some(0),
    product: Some("^AULA-A7Pro$"),
    parse: Some(Parse::A7pro),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S170: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF90),
    usage: Some(0x1),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x55, 0x65, 0x01]]),
    seconds_ms: Some(900),
    parse: Some(Parse::Ch5565),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S171: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF00),
    min_out: 64,
    when: &[When::Size { input: 0, output: 0, feature: 12 }],
    reader: Reader::IkfV11,
    ..Profile::BASE
};
const S172: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF04),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    parse: Some(Parse::Inzone),
    seconds_ms: Some(1000),
    asks: Asks::Fixed(&[&[0x02, 0x0C, 0x01, 0x00, 0xFC, 0x08, 0x96, 0xC3, 0x41, 0x04, 0x01, 0x01, 0x00, 0xA0]]),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S173: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFFF),
    feature: Some(65),
    reader: Reader::Feature,
    parse: Some(Parse::Sino),
    req: Req::Fixed(&[0, 0, 0, 0x02, 0x02, 0, 0x83]),
    cable: &[0x0009, 0x0038, 0x0066],
    ..Profile::BASE
};
const S174: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFFF),
    feature: Some(65),
    reader: Reader::Feature,
    parse: Some(Parse::Sino),
    req: Req::Fixed(&[0, 0, 0, 0x02, 0x02, 0, 0x83]),
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S175: Profile = Profile {
    kind: Some("mouse"),
    mi: Some(2),
    page: Some(0xFFFF),
    feature: Some(65),
    reader: Reader::Feature,
    parse: Some(Parse::Sino),
    req: Req::Fixed(&[0, 0, 0, 0x02, 0x02, 0, 0x83]),
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S176: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    usage: Some(0x2),
    frame: &[17],
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S177: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF04),
    usage: Some(0x2),
    frame: &[17],
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S178: Profile = Profile {
    kind: Some("mouse"),
    feature: Some(17),
    via_feature: true,
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    reader: Reader::Ask,
    cable: &[0x1084, 0x1097],
    ..Profile::BASE
};
const S179: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    usage: Some(0x2),
    feature: Some(17),
    via_feature: true,
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    reader: Reader::Ask,
    ..Profile::BASE
};
const S180: Profile = Profile {
    kind: Some("mouse"),
    feature: Some(17),
    via_feature: true,
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S181: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    usage: Some(0x2),
    feature: Some(17),
    via_feature: true,
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S182: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF02),
    frame: &[17],
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S183: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF04),
    frame: &[17],
    asks: Asks::Fixed(&[&[0x08, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49]]),
    parse: Some(Parse::Compx),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S184: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    frame: &[64],
    parse: Some(Parse::PhantomLevel),
    asks: Asks::Fixed(&[&[0x08, 0x7D, 0x72, 0x02, 0x00, 0x01, 0x07, 0x01]]),
    charge: Some((&[0x08, 0x85, 0x72, 0x02, 0x00, 0x01, 0x0F, 0x01], Parse::PhantomCharge)),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S185: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF10),
    usage: Some(0x1),
    when: &[When::Size { input: 0, output: 0, feature: 8 }],
    reader: Reader::Holtek,
    cable: &[0x10D8, 0x10EC, 0x112D],
    ..Profile::BASE
};
const S186: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF10),
    usage: Some(0x1),
    when: &[When::Guessable, When::Size { input: 0, output: 0, feature: 8 }],
    reader: Reader::Holtek,
    guess: true,
    ..Profile::BASE
};
const S187: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFA0),
    usage: Some(0x2),
    min_out: 64,
    asks: Asks::Fixed(&[&[0x0B, 0x13], &[0x08, 0x13], &[0x06, 0x13]]),
    parse: Some(Parse::MouseInfo),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S188: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF88),
    usage: Some(0x88),
    min_out: 64,
    asks: Asks::Fixed(&[&[0x0B, 0x13], &[0x08, 0x13], &[0x06, 0x13]]),
    parse: Some(Parse::MouseInfo),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S189: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF04),
    min_out: 64,
    asks: Asks::Fixed(&[&[0x0B, 0x13], &[0x08, 0x13], &[0x06, 0x13]]),
    parse: Some(Parse::MouseInfo),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S190: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFA0),
    usage: Some(0x2),
    min_out: 64,
    asks: Asks::Fixed(&[&[0x0B, 0x13], &[0x08, 0x13], &[0x06, 0x13]]),
    parse: Some(Parse::MouseInfo),
    reader: Reader::Ask,
    cable: &[0x1147],
    ..Profile::BASE
};
const S191: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x2),
    frame: &[19, 64],
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Rapoo),
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S192: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0xE),
    frame: &[19, 64],
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Rapoo),
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S193: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF01),
    usage: Some(0x1),
    listen: true,
    reader: Reader::Listen,
    seconds_ms: Some(4500),
    parse: Some(Parse::Bloody),
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S194: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFA0),
    usage: Some(0x2),
    min_out: 3,
    asks: Asks::Fixed(&[&[0xA0, 0x02], &[0xA0, 0x50]]),
    parse: Some(Parse::Iton),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S195: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF0A),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    shift: true,
    asks: Asks::Fixed(&[&[0xAA, 0x12]]),
    parse: Some(Parse::Crociris),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S196: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF05),
    reader: Reader::Feature,
    rid: 0x0E,
    when: &[When::Guessable, When::Size { input: 0, output: 0, feature: 64 }],
    req: Req::Fixed(&[0x0E, 0xA5, 0x0B, 0x01, 0x01]),
    parse: Some(Parse::Vaxee),
    guess: true,
    ..Profile::BASE
};
const S197: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x1),
    reader: Reader::Feature,
    rid: 0x03,
    parse: Some(Parse::Valkyrie),
    when: &[When::Size { input: 0, output: 0, feature: 64 }],
    req: Req::Fixed(&[0x03, 0x22, 0x50, 0x00, 0x02, 0x4F, 0x81]),
    cable: &[0xA312, 0xA315],
    ..Profile::BASE
};
const S198: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    usage: Some(0x1),
    reader: Reader::Feature,
    rid: 0x03,
    parse: Some(Parse::Valkyrie),
    when: &[When::Guessable, When::Size { input: 0, output: 0, feature: 64 }],
    req: Req::Fixed(&[0x03, 0x22, 0x50, 0x00, 0x02, 0x4F, 0x81]),
    guess: true,
    ..Profile::BASE
};
const S199: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF01),
    usage: Some(0x10),
    frame: &[64],
    min_frame: true,
    asks: Asks::Freq,
    parse: Some(Parse::Freq),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S200: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFA0),
    usage: Some(0x2),
    frame: &[33],
    min_frame: true,
    asks: Asks::Fixed(&[&[0xA0, 0x02, 0x25]]),
    parse: Some(Parse::Ldms),
    charge: Some((&[0xA0, 0x02, 0xB4], Parse::LdmsCharge)),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S201: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    mi: Some(0),
    frame: &[64],
    min_frame: true,
    asks: Asks::Fixed(&[&[0x00, 0x12, 0x07]]),
    parse: Some(Parse::RogMouse),
    reader: Reader::Ask,
    cable: &[0x1B63],
    ..Profile::BASE
};
const S202: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFF00),
    mi: Some(0),
    frame: &[64],
    min_frame: true,
    product: Some("gladius|harpe|keris|chakram|spatha|pugio|strix (impact|carry)|TUF gaming m\\d|mouse"),
    asks: Asks::Fixed(&[&[0x00, 0x12, 0x07]]),
    parse: Some(Parse::RogMouse),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S203: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFC0),
    min_out: 64,
    set_report: true,
    asks: Asks::Fixed(&[&[0x00, 0xD2]]),
    parse: Some(Parse::Apex),
    product: Some("^(?!.*(arctis|nova|gamebuds|apex))"),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S204: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFFFF),
    usage: Some(0x2),
    reader: Reader::Rongyuan,
    when: &[When::Size { input: 0, output: 0, feature: 64 }],
    ..Profile::BASE
};
const S205: Profile = Profile {
    kind: Some("mouse"),
    mi: Some(2),
    page: Some(0xFFFF),
    usage: Some(0x2),
    reader: Reader::Rongyuan,
    when: &[When::Size { input: 0, output: 0, feature: 64 }],
    ..Profile::BASE
};
const S206: Profile = Profile {
    kind: Some("mouse"),
    page: Some(0xFFFF),
    usage: Some(0x2),
    reader: Reader::Rongyuan,
    when: &[When::Size { input: 0, output: 0, feature: 64 }],
    cable: &[0x1015],
    ..Profile::BASE
};
const S207: Profile = Profile {
    kind: Some("keyboard"),
    mi: Some(2),
    page: Some(0xFFFF),
    usage: Some(0x2),
    reader: Reader::Rongyuan,
    when: &[When::Size { input: 0, output: 0, feature: 64 }],
    ..Profile::BASE
};
const S208: Profile = Profile {
    mi: Some(2),
    page: Some(0xFFFF),
    usage: Some(0x2),
    reader: Reader::Rongyuan,
    when: &[When::Guessable, When::Size { input: 0, output: 0, feature: 64 }],
    guess: true,
    ..Profile::BASE
};
const S209: Profile = Profile {
    kind: Some("keyboard"),
    reader: Reader::Feature,
    parse: Some(Parse::Durgod),
    when: &[When::Guessable, When::Size { input: 0, output: 0, feature: 8 }],
    req: Req::Durgod,
    min_page: 0xFF00,
    guess: true,
    ..Profile::BASE
};
const S210: Profile = Profile {
    kind: Some("keyboard"),
    reader: Reader::Feature,
    parse: Some(Parse::Durgod),
    when: &[When::Guessable, When::Size { input: 0, output: 0, feature: 8 }],
    req: Req::Durgod,
    min_page: 0xFF00,
    product: Some("DURGOD"),
    guess: true,
    ..Profile::BASE
};
const S211: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF00),
    frame: &[64],
    min_frame: true,
    product: Some("azoth|falchion|claymore|strix (scope|flare)|keyboard"),
    asks: Asks::Fixed(&[&[0x00, 0x12, 0x01]]),
    parse: Some(Parse::RogKeyboard),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S212: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF1C),
    usage: Some(0x92),
    min_out: 8,
    asks: Asks::Fixed(&[&[0x04, 0x72, 0x00, 0x1A, 0x03, 0x00, 0x00, 0x55]]),
    parse: Some(Parse::Cherry),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S213: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF1C),
    usage: Some(0x92),
    min_out: 32,
    asks: Asks::Fixed(&[&[0x04, 0x00, 0x00, 0x1A, 0x06], &[0x04, 0x01, 0x00, 0x1A, 0x06]]),
    parse: Some(Parse::Evision),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S214: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF80),
    usage: Some(0x1),
    frame: &[32],
    min_frame: true,
    asks: Asks::Fixed(&[&[0x4D, 0x01, 0x03, 0x00, 0x04, 0x09, 0x00, 0x01, 0x0F], &[0x4D, 0x01, 0x03, 0x00, 0x00, 0x09, 0x00, 0x02, 0x08]]),
    parse: Some(Parse::Qhw),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S215: Profile = Profile {
    kind: Some("keyboard"),
    page: Some(0xFF02),
    frame: &[20],
    asks: Asks::Fixed(&[&[0x13, 0x4A, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5E]]),
    parse: Some(Parse::Bytech),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S216: Profile = Profile {
    kind: Some("keyboard"),
    min_page: 0xFF00,
    min_out: 32,
    usage: Some(0x61),
    reader: Reader::Hub(&[&[(24, 0, 1)], &[(48, 0, 1)]]),
    parse: Some(Parse::HubLevel),
    when: &[When::Guessable, When::UsagePageIn(&[0xFF60, 0xFF67, 0xFF68])],
    guess: true,
    ..Profile::BASE
};
const S217: Profile = Profile {
    kind: Some("keyboard"),
    min_out: 32,
    page: Some(0xFFE7),
    product: Some("AULA"),
    reader: Reader::Hub(&[&[(24, 0, 1)], &[(48, 0, 1)]]),
    parse: Some(Parse::HubLevel),
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S218: Profile = Profile {
    kind: Some("keyboard"),
    min_out: 32,
    page: Some(0xFF00),
    product: Some("AULA"),
    reader: Reader::Hub(&[&[(24, 0, 1)], &[(48, 0, 1)]]),
    parse: Some(Parse::HubLevel),
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S219: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFFC0),
    min_out: 64,
    set_report: true,
    mi: Some(3),
    asks: Asks::Fixed(&[&[0x00, 0xB0]]),
    parse: Some(Parse::Nova7),
    product: Some("^(?!.*(aerox|rival|prime|sensei|apex|mouse))"),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S220: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF13),
    min_out: 8,
    seconds_ms: Some(800),
    asks: Asks::Fixed(&[&[0x05, 0x5A, 0x03, 0x00, 0xD6, 0x0C], &[0x05, 0x5A, 0x02, 0x00, 0xCF, 0x30]]),
    shift: true,
    parse: Some(Parse::Airoha),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S221: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFFC5),
    usage: Some(0x1),
    min_out: 2,
    set_report: true,
    asks: Asks::Fixed(&[&[0xC9, 0x64]]),
    parse: Some(Parse::VoidElite),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S222: Profile = Profile {
    page: Some(0xFF42),
    frame: &[64],
    min_frame: true,
    shift: true,
    asks: Asks::Fixed(&[&[0x09, 0x02, 0x0F], &[0x02, 0x09, 0x02, 0x0F]]),
    parse: Some(Parse::Corsair),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S223: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF04),
    usage: Some(0x1),
    frame: &[64],
    min_frame: true,
    seconds_ms: Some(1000),
    parse: Some(Parse::Inzone),
    asks: Asks::Fixed(&[&[0x02, 0x0C, 0x01, 0x00, 0xFC, 0x08, 0x96, 0xC3, 0x41, 0x04, 0x01, 0x01, 0x00, 0xA0]]),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S224: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF90),
    frame: &[64],
    min_frame: true,
    seconds_ms: Some(900),
    asks: Asks::Fixed(&[&[0x55, 0x65, 0x01]]),
    parse: Some(Parse::Ch5565),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S225: Profile = Profile {
    kind: Some("headset"),
    page: Some(0xFF00),
    usage: Some(0x1),
    min_out: 12,
    seconds_ms: Some(1000),
    asks: Asks::Fixed(&[&[0x02, 0x55, 0x80, 0x00, 0x06, 0x00, 0xFF, 0x00, 0x02, 0xFA, 0x0C, 0xAA]]),
    parse: Some(Parse::Ikf),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};
const S226: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0xFFA0),
    usage: Some(0x1),
    min_out: 32,
    seconds_ms: Some(500),
    parse: Some(Parse::FlydigiV2),
    when: &[When::Flydigi2],
    asks: Asks::Flydigi,
    reader: Reader::Ask,
    ..Profile::BASE
};
const S227: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0xFFA0),
    min_out: 32,
    seconds_ms: Some(500),
    parse: Some(Parse::FlydigiV2),
    when: &[When::Guessable, When::Flydigi2],
    asks: Asks::Flydigi,
    reader: Reader::Ask,
    guess: true,
    ..Profile::BASE
};
const S228: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0xA0FF),
    min_out: 32,
    seconds_ms: Some(500),
    parse: Some(Parse::FlydigiV2),
    when: &[When::Guessable, When::Flydigi2],
    asks: Asks::Flydigi,
    reader: Reader::Ask,
    guess: true,
    ..Profile::BASE
};
const S229: Profile = Profile {
    kind: Some("gamepad"),
    min_page: 0xFF00,
    min_out: 12,
    parse: Some(Parse::FlydigiV1),
    product: Some("^(?!.*Direwolf 3)"),
    asks: Asks::Fixed(&[&[0x05, 0xEC]]),
    when: &[When::Flydigi1],
    reader: Reader::Ask,
    ..Profile::BASE
};
const S230: Profile = Profile {
    kind: Some("gamepad"),
    page: Some(0xFF),
    usage: Some(0x3),
    mi: Some(1),
    frame: &[64],
    asks: Asks::Fixed(&[&[0x02, 0x15]]),
    parse: Some(Parse::Kp40d),
    reader: Reader::Ask,
    when: &[When::Guessable],
    guess: true,
    ..Profile::BASE
};

#[rustfmt::skip]
pub static PROFILES: &[Profile] = &[
    Profile { name: "ATK A9 Air", vid: 0x373B, pids: &[0x1278], ..S0 },
    Profile { name: "ATK F1 Extreme", vid: 0x373B, pids: &[0x1031], ..S0 },
    Profile { name: "ATK X1 Ultimate", vid: 0x373B, pids: &[0x101B, 0x11A7, 0x103D], ..S0 },
    Profile { name: "VXE", vid: 0x373B, pids: &[0x10C9], ..S0 },
    Profile { name: "Dareu A950", vid: 0x260D, pids: &[0x1175], ..S1 },
    Profile { name: "Imecoo", vid: 0x3554, pids: &[0xFB34], ..S2 },
    Profile { name: "MCHOSE K7 V2 Ultra+", vid: 0x3837, pids: &[0x1014], ..S3 },
    Profile { name: "MCHOSE V7 Pro", vid: 0x3837, pids: &[0x101D], ..S4 },
    Profile { name: "Rapoo", vid: 0x24AE, pids: &[0x1411, 0x1414, 0x4614], wired: &[(0x4614, 0x1414)], ..S5 },
    Profile { name: "Rapoo", vid: 0x24AE, pids: &[0x1464], ..S6 },
    Profile { name: "CROCIRIS X7", vid: 0x36F9, pids: &[0xAA20], ..S7 },
    Profile { name: "TAIDU", vid: 0xA8A5, ..S8 },
    Profile { name: "AUSDOM G03 Ultra", vid: 0x363C, pids: &[0xFF9F], ..S9 },
    Profile { name: "AUSDOM G03 Ultra", vid: 0x363C, pids: &[0xFF9E], wired: &[(0xFF9E, 0xFF9F)], ..S10 },
    Profile { name: "VALKYRIE VK M3", vid: 0x249A, pids: &[0x5C2F], ..S11 },
    Profile { name: "VALKYRIE VK M3", vid: 0x249A, pids: &[0x5C2F], ..S12 },
    Profile { name: "MCHOSE Z75S", vid: 0x258A, pids: &[0x01BB], ..S13 },
    Profile { name: "MCHOSE K99 / G75", vid: 0x3554, pids: &[0xFA09], ..S14 },
    Profile { name: "FA09", vid: 0x3554, pids: &[0xFA09], ..S15 },
    Profile { name: "FA09", vid: 0x3554, pids: &[0xFA09], ..S16 },
    Profile { name: "MCHOSE G98 V2", vid: 0x41E4, pids: &[0x2004], ..S13 },
    Profile { name: "MCHOSE G87 V3", vid: 0x3837, pids: &[0x1015], ..S17 },
    Profile { name: "VGN V98 Pro", vid: 0x320F, pids: &[0x5088, 0x5055], wired: &[(0x5055, 0x5088)], ..S18 },
    Profile { name: "ATK V75", vid: 0x320F, pids: &[0x5088], ..S19 },
    Profile { name: "EWEADN X87", vid: 0x0C45, pids: &[0xFEFE], ..S20 },
    Profile { name: "XINMENG", vid: 0x05AC, pids: &[0x024F], ..S21 },
    Profile { name: "ATK N9V2", vid: 0x373B, pids: &[0x1262], ..S22 },
    Profile { name: "MCHOSE V9 Turbo+", vid: 0x3837, pids: &[0x600A], ..S23 },
    Profile { name: "MCHOSE V9 Turbo", vid: 0x3837, pids: &[0x600D], ..S23 },
    Profile { name: "XIBERIA T7", vid: 0x36F9, ..S24 },
    Profile { name: "Sony INZONE H5", vid: 0x054C, pids: &[0x0EBF], ..S25 },
    Profile { name: "SteelSeries Nova Pro", vid: 0x1038, pids: &[0x12E0, 0x12E5], ..S26 },
    Profile { name: "ROG Delta II / Pelta", vid: 0x0B05, pids: &[0x1AFA, 0x1D41, 0x1B82, 0x1B84], ..S27 },
    Profile { name: "Razer BlackShark V2 Pro", vid: 0x1532, pids: &[0x0555], ..S28 },
    Profile { name: "Sony DualSense", vid: 0x054C, pids: &[0x0CE6, 0x0DF2], ..S29 },
    Profile { name: "LEADJOY Saber Plus", vid: 0x4131, pids: &[0x3519], ..S30 },
    Profile { name: "Flydigi Vader 5 Pro", vid: 0x37D7, pids: &[0x2401], ..S31 },
    Profile { name: "Logitech HID++", vid: 0x046D, ..S32 },
    Profile { name: "Razer", vid: 0x1532, ..S33 },
    Profile { name: "MCHOSE A5 V3", vid: 0x3837, ..S34 },
    Profile { name: "MCHOSE A7 Ultra", vid: 0x5253, pids: &[0x1020, 0x0011], wired: &[(0x0011, 0x1020)], ..S35 },
    Profile { name: "EWEADN S9 Pro", vid: 0x372E, pids: &[0x103D], ..S36 },
    Profile { name: "EWEADN A5 Pro", vid: 0x258A, pids: &[0x0138], ..S37 },
    Profile { name: "Keychron M6", vid: 0x3434, pids: &[0xD03F, 0xD030, 0xD031], wired: &[(0xD03F, 0xD030)], ..S38 },
    Profile { name: "AULA SC580 SE", vid: 0x248D, pids: &[0x5B5F], ..S39 },
    Profile { name: "ZOWIE DW", vid: 0x04A5, pids: &[0x800A], ..S40 },
    Profile { name: "ROG Omni", vid: 0x0B05, pids: &[0x1ACE], ..S41 },
    Profile { name: "Rapoo VT0", vid: 0x24AE, pids: &[0x1410, 0x4610], wired: &[(0x4610, 0x1410)], ..S42 },
    Profile { name: "Rapoo VT0 MAX", vid: 0x24AE, pids: &[0x1420, 0x4620], wired: &[(0x4620, 0x1420)], ..S42 },
    Profile { name: "Rapoo VT0 Air MAX", vid: 0x24AE, pids: &[0x14A1, 0x46A1], wired: &[(0x46A1, 0x14A1)], ..S42 },
    Profile { name: "Rapoo VT0 MAX Master", vid: 0x24AE, pids: &[0x144A, 0x464A], wired: &[(0x464A, 0x144A)], ..S42 },
    Profile { name: "Rapoo VT1", vid: 0x24AE, pids: &[0x1415, 0x4615], wired: &[(0x4615, 0x1415)], ..S42 },
    Profile { name: "Rapoo VT1 MAX", vid: 0x24AE, pids: &[0x1444, 0x4644], wired: &[(0x4644, 0x1444)], ..S42 },
    Profile { name: "Rapoo VT1S V2", vid: 0x24AE, pids: &[0x146A, 0x466A], wired: &[(0x466A, 0x146A)], ..S42 },
    Profile { name: "Rapoo VT1S MAX V2", vid: 0x24AE, pids: &[0x1B0A, 0x4B0A], wired: &[(0x4B0A, 0x1B0A)], ..S42 },
    Profile { name: "Rapoo VT2", vid: 0x24AE, pids: &[0x1422, 0x4622], wired: &[(0x4622, 0x1422)], ..S42 },
    Profile { name: "Rapoo VT2 V2", vid: 0x24AE, pids: &[0x1468, 0x4668], wired: &[(0x4668, 0x1468)], ..S42 },
    Profile { name: "Rapoo VT2 MAX", vid: 0x24AE, pids: &[0x1423, 0x4623], wired: &[(0x4623, 0x1423)], ..S42 },
    Profile { name: "Rapoo VT2 MAX V2", vid: 0x24AE, pids: &[0x1B09, 0x4B09], wired: &[(0x4B09, 0x1B09)], ..S42 },
    Profile { name: "Rapoo VT2 MAX Master V2", vid: 0x24AE, pids: &[0x1475, 0x4675], wired: &[(0x4675, 0x1475)], ..S42 },
    Profile { name: "Rapoo VT2 RT V2", vid: 0x24AE, pids: &[0x1B20, 0x4B20], wired: &[(0x4B20, 0x1B20)], ..S42 },
    Profile { name: "Rapoo VT2K MAX", vid: 0x24AE, pids: &[0x14A4, 0x46A4], wired: &[(0x46A4, 0x14A4)], ..S42 },
    Profile { name: "Rapoo VT2 Air MAX V2", vid: 0x24AE, pids: &[0x1B12, 0x4B12], wired: &[(0x4B12, 0x1B12)], ..S42 },
    Profile { name: "Rapoo VT2S Air MAX V2", vid: 0x24AE, pids: &[0x1B13, 0x4B13], wired: &[(0x4B13, 0x1B13)], ..S42 },
    Profile { name: "Rapoo VT2S V2", vid: 0x24AE, pids: &[0x145D, 0x465D], wired: &[(0x465D, 0x145D)], ..S42 },
    Profile { name: "Rapoo VT2S MAX V2", vid: 0x24AE, pids: &[0x1B04, 0x4B04], wired: &[(0x4B04, 0x1B04)], ..S42 },
    Profile { name: "Rapoo VT2S MAX Master V2", vid: 0x24AE, pids: &[0x1476, 0x4676], wired: &[(0x4676, 0x1476)], ..S42 },
    Profile { name: "Rapoo VT3", vid: 0x24AE, pids: &[0x1412, 0x4612], wired: &[(0x4612, 0x1412)], ..S42 },
    Profile { name: "Rapoo VT3 V2", vid: 0x24AE, pids: &[0x1462, 0x4662], wired: &[(0x4662, 0x1462)], ..S42 },
    Profile { name: "Rapoo VT3 Pro V2", vid: 0x24AE, pids: &[0x14A5, 0x46A5], wired: &[(0x46A5, 0x14A5)], ..S42 },
    Profile { name: "Rapoo VT3 MAX", vid: 0x24AE, pids: &[0x1417, 0x4617], wired: &[(0x4617, 0x1417)], ..S42 },
    Profile { name: "Rapoo VT3 MAX V2", vid: 0x24AE, pids: &[0x1B06, 0x4B06], wired: &[(0x4B06, 0x1B06)], ..S42 },
    Profile { name: "Rapoo VT3 MAX Master V2", vid: 0x24AE, pids: &[0x146D, 0x466D], wired: &[(0x466D, 0x146D)], ..S42 },
    Profile { name: "Rapoo VT3 Air MAX V2", vid: 0x24AE, pids: &[0x1B0C, 0x4B0C], wired: &[(0x4B0C, 0x1B0C)], ..S42 },
    Profile { name: "Rapoo VT3S", vid: 0x24AE, pids: &[0x4611], wired: &[(0x4611, 0x1411)], ..S42 },
    Profile { name: "Rapoo VT3S V2", vid: 0x24AE, pids: &[0x4664], wired: &[(0x4664, 0x1464)], ..S42 },
    Profile { name: "Rapoo VT3S Pro V2", vid: 0x24AE, pids: &[0x14A6, 0x46A6], wired: &[(0x46A6, 0x14A6)], ..S42 },
    Profile { name: "Rapoo VT3S MAX", vid: 0x24AE, pids: &[0x1421, 0x4621], wired: &[(0x4621, 0x1421)], ..S42 },
    Profile { name: "Rapoo VT3S MAX V2", vid: 0x24AE, pids: &[0x1B07, 0x4B07], wired: &[(0x4B07, 0x1B07)], ..S42 },
    Profile { name: "Rapoo VT3S MAX Master", vid: 0x24AE, pids: &[0x144B, 0x464B], wired: &[(0x464B, 0x144B)], ..S42 },
    Profile { name: "Rapoo VT3S MAX Master V2", vid: 0x24AE, pids: &[0x146E, 0x466E], wired: &[(0x466E, 0x146E)], ..S42 },
    Profile { name: "Rapoo VT3S Air MAX", vid: 0x24AE, pids: &[0x14A2, 0x46A2], wired: &[(0x46A2, 0x14A2)], ..S42 },
    Profile { name: "Rapoo VT3S Air MAX V2", vid: 0x24AE, pids: &[0x1B0D, 0x4B0D], wired: &[(0x4B0D, 0x1B0D)], ..S42 },
    Profile { name: "Rapoo VT4 V2", vid: 0x24AE, pids: &[0x145B, 0x465B], wired: &[(0x465B, 0x145B)], ..S42 },
    Profile { name: "Rapoo VT4 MAX V2", vid: 0x24AE, pids: &[0x1B03, 0x4B03], wired: &[(0x4B03, 0x1B03)], ..S42 },
    Profile { name: "Rapoo VT4 MAX Master V2", vid: 0x24AE, pids: &[0x1477, 0x4677], wired: &[(0x4677, 0x1477)], ..S42 },
    Profile { name: "Rapoo VT4 Air MAX V2", vid: 0x24AE, pids: &[0x1B14, 0x4B14], wired: &[(0x4B14, 0x1B14)], ..S42 },
    Profile { name: "Rapoo VT6", vid: 0x24AE, pids: &[0x1451, 0x4651], wired: &[(0x4651, 0x1451)], ..S42 },
    Profile { name: "Rapoo VT6 MAX", vid: 0x24AE, pids: &[0x1452, 0x4652], wired: &[(0x4652, 0x1452)], ..S42 },
    Profile { name: "Rapoo VT7", vid: 0x24AE, pids: &[0x1413, 0x4613], wired: &[(0x4613, 0x1413)], ..S42 },
    Profile { name: "Rapoo VT7 V2", vid: 0x24AE, pids: &[0x1460, 0x4660], wired: &[(0x4660, 0x1460)], ..S42 },
    Profile { name: "Rapoo VT7 Pro V2", vid: 0x24AE, pids: &[0x14A7, 0x46A7], wired: &[(0x46A7, 0x14A7)], ..S42 },
    Profile { name: "Rapoo VT7 MAX", vid: 0x24AE, pids: &[0x1416, 0x4616], wired: &[(0x4616, 0x1416)], ..S42 },
    Profile { name: "Rapoo VT7 MAX V2", vid: 0x24AE, pids: &[0x1B05, 0x4B05], wired: &[(0x4B05, 0x1B05)], ..S42 },
    Profile { name: "Rapoo VT7 MAX Master V2", vid: 0x24AE, pids: &[0x1470, 0x4670], wired: &[(0x4670, 0x1470)], ..S42 },
    Profile { name: "Rapoo VT7 Air MAX V2", vid: 0x24AE, pids: &[0x1B0E, 0x4B0E], wired: &[(0x4B0E, 0x1B0E)], ..S42 },
    Profile { name: "Rapoo VT7S V2", vid: 0x24AE, pids: &[0x1459, 0x4659], wired: &[(0x4659, 0x1459)], ..S42 },
    Profile { name: "Rapoo VT7S Pro V2", vid: 0x24AE, pids: &[0x14A8, 0x46A8], wired: &[(0x46A8, 0x14A8)], ..S42 },
    Profile { name: "Rapoo VT7S MAX V2", vid: 0x24AE, pids: &[0x1B02, 0x4B02], wired: &[(0x4B02, 0x1B02)], ..S42 },
    Profile { name: "Rapoo VT7S MAX Master V2", vid: 0x24AE, pids: &[0x1471, 0x4671], wired: &[(0x4671, 0x1471)], ..S42 },
    Profile { name: "Rapoo VT7S Air MAX V2", vid: 0x24AE, pids: &[0x1B0F, 0x4B0F], wired: &[(0x4B0F, 0x1B0F)], ..S42 },
    Profile { name: "Rapoo VT8 V2", vid: 0x24AE, pids: &[0x146C, 0x466C], wired: &[(0x466C, 0x146C)], ..S42 },
    Profile { name: "Rapoo VT8 MAX V2", vid: 0x24AE, pids: &[0x1B0B, 0x4B0B], wired: &[(0x4B0B, 0x1B0B)], ..S42 },
    Profile { name: "Rapoo VT8 MAX Master V2", vid: 0x24AE, pids: &[0x1478, 0x4678], wired: &[(0x4678, 0x1478)], ..S42 },
    Profile { name: "Rapoo VT8 Air MAX V2", vid: 0x24AE, pids: &[0x1B15, 0x4B15], wired: &[(0x4B15, 0x1B15)], ..S42 },
    Profile { name: "Rapoo VT9 V2", vid: 0x24AE, pids: &[0x1466, 0x4666], wired: &[(0x4666, 0x1466)], ..S42 },
    Profile { name: "Rapoo VT9 Pro V2", vid: 0x24AE, pids: &[0x14A9, 0x46A9], wired: &[(0x46A9, 0x14A9)], ..S42 },
    Profile { name: "Rapoo VT9 MAX", vid: 0x24AE, pids: &[0x1418, 0x4618], wired: &[(0x4618, 0x1418)], ..S42 },
    Profile { name: "Rapoo VT9 MAX V2", vid: 0x24AE, pids: &[0x1B08, 0x4B08], wired: &[(0x4B08, 0x1B08)], ..S42 },
    Profile { name: "Rapoo VT9 MAX Master V2", vid: 0x24AE, pids: &[0x1473, 0x4673], wired: &[(0x4673, 0x1473)], ..S42 },
    Profile { name: "Rapoo VT9 Air MAX V2", vid: 0x24AE, pids: &[0x1B10, 0x4B10], wired: &[(0x4B10, 0x1B10)], ..S42 },
    Profile { name: "Rapoo VT9S V2", vid: 0x24AE, pids: &[0x1453, 0x4653], wired: &[(0x4653, 0x1453)], ..S42 },
    Profile { name: "Rapoo VT9S Pro V2", vid: 0x24AE, pids: &[0x14AA, 0x46AA], wired: &[(0x46AA, 0x14AA)], ..S42 },
    Profile { name: "Rapoo VT9S MAX V2", vid: 0x24AE, pids: &[0x1B01, 0x4B01], wired: &[(0x4B01, 0x1B01)], ..S42 },
    Profile { name: "Rapoo VT9S MAX Master V2", vid: 0x24AE, pids: &[0x1474, 0x4674], wired: &[(0x4674, 0x1474)], ..S42 },
    Profile { name: "Rapoo VT9S Air MAX V2", vid: 0x24AE, pids: &[0x1B11, 0x4B11], wired: &[(0x4B11, 0x1B11)], ..S42 },
    Profile { name: "Scyrox", vid: 0x3554, pids: &[0xF5F4], ..S43 },
    Profile { name: "Scyrox", vid: 0x3554, pids: &[0xF5F7], ..S43 },
    Profile { name: "Scyrox", vid: 0x3554, pids: &[0xF5F6], ..S43 },
    Profile { name: "Kysona Chimera V2", vid: 0x3554, pids: &[0xF512], ..S43 },
    Profile { name: "Compx 8K", vid: 0x3554, pids: &[0xF527], ..S43 },
    Profile { name: "VXE R1", vid: 0x3554, pids: &[0xF58A], ..S43 },
    Profile { name: "VXE R1", vid: 0x3554, pids: &[0xF58E], ..S43 },
    Profile { name: "VXE R1 4K", vid: 0x3554, pids: &[0xF58D], ..S43 },
    Profile { name: "VXE", vid: 0x3554, pids: &[0xFB12], ..S43 },
    Profile { name: "VXE R1 Pro / Pro Max", vid: 0x3554, pids: &[0xF58C], ..S43 },
    Profile { name: "VXE R1 / SE / SE+", vid: 0x3554, pids: &[0xF58F], ..S43 },
    Profile { name: "ATK F1", vid: 0x3554, pids: &[0xF503], ..S43 },
    Profile { name: "ATK F1", vid: 0x3554, pids: &[0xF50B], ..S43 },
    Profile { name: "ATK F1 4K", vid: 0x3554, pids: &[0xF505], ..S43 },
    Profile { name: "ATK F1 Pro", vid: 0x3554, pids: &[0xF502], ..S43 },
    Profile { name: "ATK F1 Pro Max / MOBA", vid: 0x3554, pids: &[0xF506], ..S43 },
    Profile { name: "ATK F1S", vid: 0x3554, pids: &[0xF50A], ..S43 },
    Profile { name: "VXE R1", vid: 0x373B, pids: &[0x1085, 0x1271], wired: &[(0x1271, 0x1085)], ..S43 },
    Profile { name: "VXE R1 Pro", vid: 0x373B, pids: &[0x1272], ..S43 },
    Profile { name: "VXE R1 Pro Max", vid: 0x373B, pids: &[0x1273], ..S43 },
    Profile { name: "Pulsar X2 / Xlite", vid: 0x25A7, pids: &[0xFA7C, 0xFA7B], wired: &[(0xFA7B, 0xFA7C)], ..S43 },
    Profile { name: "VXE R1", vid: 0x3537, pids: &[0x2106], ..S43 },
    Profile { name: "HECATE G3M Pro", vid: 0x35BB, pids: &[0xD3FB, 0xD3FC], wired: &[(0xD3FC, 0xD3FB)], ..S43 },
    Profile { name: "HECATE G3M Ultra", vid: 0x35BB, pids: &[0xD019, 0xD018], wired: &[(0xD018, 0xD019)], ..S43 },
    Profile { name: "HECATE G5M Pro", vid: 0x35BB, pids: &[0xD013, 0xD012], wired: &[(0xD012, 0xD013)], ..S43 },
    Profile { name: "HECATE G5M Ultra", vid: 0x35BB, pids: &[0xD017, 0xD016], wired: &[(0xD016, 0xD017)], ..S43 },
    Profile { name: "HECATE G2M Pro", vid: 0x35BB, pids: &[0xD011, 0xD010], wired: &[(0xD010, 0xD011)], ..S43 },
    Profile { name: "HECATE", vid: 0x35BB, pids: &[0xD3FA], ..S43 },
    Profile { name: "HECATE", vid: 0x35BB, pids: &[0xD3FD], ..S43 },
    Profile { name: "VGN F1 V2 SE+", vid: 0x391D, pids: &[0x1A32, 0x1038], wired: &[(0x1038, 0x1A32)], ..S43 },
    Profile { name: "Scyrox", vid: 0x3554, pids: &[0xF5F4], ..S44 },
    Profile { name: "Scyrox", vid: 0x3554, pids: &[0xF5F7], ..S44 },
    Profile { name: "Scyrox", vid: 0x3554, pids: &[0xF5F6], ..S44 },
    Profile { name: "Kysona Chimera V2", vid: 0x3554, pids: &[0xF512], ..S44 },
    Profile { name: "Compx 8K", vid: 0x3554, pids: &[0xF527], ..S44 },
    Profile { name: "VXE R1", vid: 0x3554, pids: &[0xF58A], ..S44 },
    Profile { name: "VXE R1", vid: 0x3554, pids: &[0xF58E], ..S44 },
    Profile { name: "VXE R1 4K", vid: 0x3554, pids: &[0xF58D], ..S44 },
    Profile { name: "VXE", vid: 0x3554, pids: &[0xFB12], ..S44 },
    Profile { name: "VXE R1 Pro / Pro Max", vid: 0x3554, pids: &[0xF58C], ..S44 },
    Profile { name: "VXE R1 / SE / SE+", vid: 0x3554, pids: &[0xF58F], ..S44 },
    Profile { name: "ATK F1", vid: 0x3554, pids: &[0xF503], ..S44 },
    Profile { name: "ATK F1", vid: 0x3554, pids: &[0xF50B], ..S44 },
    Profile { name: "ATK F1 4K", vid: 0x3554, pids: &[0xF505], ..S44 },
    Profile { name: "ATK F1 Pro", vid: 0x3554, pids: &[0xF502], ..S44 },
    Profile { name: "ATK F1 Pro Max / MOBA", vid: 0x3554, pids: &[0xF506], ..S44 },
    Profile { name: "ATK F1S", vid: 0x3554, pids: &[0xF50A], ..S44 },
    Profile { name: "VXE R1", vid: 0x373B, pids: &[0x1085, 0x1271], wired: &[(0x1271, 0x1085)], ..S44 },
    Profile { name: "VXE R1 Pro", vid: 0x373B, pids: &[0x1272], ..S44 },
    Profile { name: "VXE R1 Pro Max", vid: 0x373B, pids: &[0x1273], ..S44 },
    Profile { name: "Pulsar X2 / Xlite", vid: 0x25A7, pids: &[0xFA7C, 0xFA7B], wired: &[(0xFA7B, 0xFA7C)], ..S44 },
    Profile { name: "VXE R1", vid: 0x3537, pids: &[0x2106], ..S44 },
    Profile { name: "HECATE G3M Pro", vid: 0x35BB, pids: &[0xD3FB, 0xD3FC], wired: &[(0xD3FC, 0xD3FB)], ..S44 },
    Profile { name: "HECATE G3M Ultra", vid: 0x35BB, pids: &[0xD019, 0xD018], wired: &[(0xD018, 0xD019)], ..S44 },
    Profile { name: "HECATE G5M Pro", vid: 0x35BB, pids: &[0xD013, 0xD012], wired: &[(0xD012, 0xD013)], ..S44 },
    Profile { name: "HECATE G5M Ultra", vid: 0x35BB, pids: &[0xD017, 0xD016], wired: &[(0xD016, 0xD017)], ..S44 },
    Profile { name: "HECATE G2M Pro", vid: 0x35BB, pids: &[0xD011, 0xD010], wired: &[(0xD010, 0xD011)], ..S44 },
    Profile { name: "HECATE", vid: 0x35BB, pids: &[0xD3FA], ..S44 },
    Profile { name: "HECATE", vid: 0x35BB, pids: &[0xD3FD], ..S44 },
    Profile { name: "VGN F1 V2 SE+", vid: 0x391D, pids: &[0x1A32, 0x1038], wired: &[(0x1038, 0x1A32)], ..S44 },
    Profile { name: "ATK 8K", vid: 0x373B, pids: &[0x1303], ..S45 },
    Profile { name: "ATK F1 V3", vid: 0x373B, pids: &[0x132A], ..S46 },
    Profile { name: "Scyrox V12L", vid: 0x395A, pids: &[0x0004, 0x0003], wired: &[(0x0003, 0x0004)], ..S47 },
    Profile { name: "Scyrox V12M", vid: 0x395A, pids: &[0x0006, 0x0005], wired: &[(0x0005, 0x0006)], ..S47 },
    Profile { name: "Scyrox V12L Ultra", vid: 0x395A, pids: &[0x0008, 0x0007], wired: &[(0x0007, 0x0008)], ..S47 },
    Profile { name: "Scyrox V12M Ultra", vid: 0x395A, pids: &[0x000A, 0x0009], wired: &[(0x0009, 0x000A)], ..S47 },
    Profile { name: "Scyrox V6S", vid: 0x395A, pids: &[0x000C, 0x000B], wired: &[(0x000B, 0x000C)], ..S47 },
    Profile { name: "Scyrox V8s", vid: 0x395A, pids: &[0x000E, 0x000D], wired: &[(0x000D, 0x000E)], ..S47 },
    Profile { name: "Scyrox V10", vid: 0x395A, pids: &[0x0010, 0x000F], wired: &[(0x000F, 0x0010)], ..S47 },
    Profile { name: "Scyrox LX08", vid: 0x395A, pids: &[0x0012, 0x0011], wired: &[(0x0011, 0x0012)], ..S47 },
    Profile { name: "ATK Phantom", vid: 0x373B, pids: &[0x124F], ..S48 },
    Profile { name: "ATK Phantom", vid: 0x373B, pids: &[0x12F5], ..S48 },
    Profile { name: "ATK 8K L1", vid: 0x373B, pids: &[0x1155], ..S49 },
    Profile { name: "ATK Zero", vid: 0x373B, pids: &[0x1154], ..S50 },
    Profile { name: "CHAOS M1", vid: 0x1915, pids: &[0x520C, 0x521C], wired: &[(0x521C, 0x520C)], ..S51 },
    Profile { name: "CHAOS M1", vid: 0x1915, pids: &[0x520B], ..S51 },
    Profile { name: "CHAOS M1 Pro", vid: 0x1915, pids: &[0x530C, 0x531C], wired: &[(0x531C, 0x530C)], ..S51 },
    Profile { name: "CHAOS M1 Pro", vid: 0x1915, pids: &[0x530B], ..S51 },
    Profile { name: "CHAOS M2 Pro", vid: 0x1915, pids: &[0x540C, 0x541C], wired: &[(0x541C, 0x540C)], ..S51 },
    Profile { name: "CHAOS M2 Pro", vid: 0x1915, pids: &[0x540B], ..S51 },
    Profile { name: "CHAOS M3 Pro", vid: 0x1915, pids: &[0x550C, 0x551C], wired: &[(0x551C, 0x550C)], ..S51 },
    Profile { name: "CHAOS M3 Pro", vid: 0x1915, pids: &[0x550B], ..S51 },
    Profile { name: "CHAOS M1", vid: 0x1915, pids: &[0x520C, 0x521C], wired: &[(0x521C, 0x520C)], ..S52 },
    Profile { name: "CHAOS M1", vid: 0x1915, pids: &[0x520B], ..S52 },
    Profile { name: "CHAOS M1 Pro", vid: 0x1915, pids: &[0x530C, 0x531C], wired: &[(0x531C, 0x530C)], ..S52 },
    Profile { name: "CHAOS M1 Pro", vid: 0x1915, pids: &[0x530B], ..S52 },
    Profile { name: "CHAOS M2 Pro", vid: 0x1915, pids: &[0x540C, 0x541C], wired: &[(0x541C, 0x540C)], ..S52 },
    Profile { name: "CHAOS M2 Pro", vid: 0x1915, pids: &[0x540B], ..S52 },
    Profile { name: "CHAOS M3 Pro", vid: 0x1915, pids: &[0x550C, 0x551C], wired: &[(0x551C, 0x550C)], ..S52 },
    Profile { name: "CHAOS M3 Pro", vid: 0x1915, pids: &[0x550B], ..S52 },
    Profile { name: "RAWM SA-MH01", vid: 0x1915, pids: &[0x232A, 0x232C], wired: &[(0x232C, 0x232A)], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x232B], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x2328], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x2335], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x2336], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x233B], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x233C], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x2346], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x2347], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x234B], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x2348], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x2349], ..S53 },
    Profile { name: "RAWM", vid: 0x1915, pids: &[0x2352], ..S53 },
    Profile { name: "Delux M618XSD", vid: 0x320F, pids: &[0x221D], ..S54 },
    Profile { name: "Delux M900 Pro+", vid: 0x320F, pids: &[0x2260, 0x226D], wired: &[(0x226D, 0x2260)], ..S54 },
    Profile { name: "Delux M800 / M600 Ultra", vid: 0x320F, pids: &[0x225B, 0x225A], wired: &[(0x225A, 0x225B)], ..S54 },
    Profile { name: "Delux M700 Pro+", vid: 0x320F, pids: &[0x2271], ..S54 },
    Profile { name: "Delux M800 Ultra", vid: 0x320F, pids: &[0x2289], ..S54 },
    Profile { name: "Redragon M999", vid: 0x320F, pids: &[0x226F], ..S54 },
    Profile { name: "AULA X9 Ultra", vid: 0x320F, pids: &[0x22A0], ..S54 },
    Profile { name: "Delux M618XSD", vid: 0x248A, pids: &[0x5B50], ..S55 },
    Profile { name: "Delux M618XSD", vid: 0x0C45, pids: &[0x1007], ..S55 },
    Profile { name: "HECATE G3M Pro", vid: 0x320F, pids: &[0x7062], ..S56 },
    Profile { name: "HECATE G3M Pro", vid: 0x320F, pids: &[0x7063], ..S56 },
    Profile { name: "HECATE G3M Pro", vid: 0x320F, pids: &[0x706A], ..S56 },
    Profile { name: "HECATE G3M Pro", vid: 0x320F, pids: &[0x706F], ..S56 },
    Profile { name: "HECATE G4M Pro", vid: 0x320F, pids: &[0x7064], ..S56 },
    Profile { name: "HECATE G4M Pro", vid: 0x320F, pids: &[0x7065], ..S56 },
    Profile { name: "HECATE G4M Pro", vid: 0x320F, pids: &[0x706B], ..S56 },
    Profile { name: "HECATE G4M Pro", vid: 0x320F, pids: &[0x706E], ..S56 },
    Profile { name: "HECATE G5M Pro", vid: 0x35BB, pids: &[0xD00B], ..S57 },
    Profile { name: "Akko 8K", vid: 0x38EE, pids: &[0x000F], ..S57 },
    Profile { name: "Akko V9 Dash Pro", vid: 0x38EE, pids: &[0x000C], ..S57 },
    Profile { name: "VGN Dragonfly 3 SE", vid: 0x3837, pids: &[0x4042], ..S58 },
    Profile { name: "EWEADN X23 Pro", vid: 0xA8A4, pids: &[0x2255], ..S58 },
    Profile { name: "VGN F1 V2 Pro", vid: 0x391D, pids: &[0x1A14, 0x1017], wired: &[(0x1017, 0x1A14)], ..S58 },
    Profile { name: "VGN Y2 V2 Pro", vid: 0x391D, pids: &[0x1A09, 0x100A], wired: &[(0x100A, 0x1A09)], ..S58 },
    Profile { name: "VGN Y2 V2 Plus", vid: 0x391D, pids: &[0x1A0A, 0x100B], wired: &[(0x100B, 0x1A0A)], ..S58 },
    Profile { name: "Glorious Model O", vid: 0x258A, pids: &[0x2022], ..S59 },
    Profile { name: "ThundeRobot X7s Pro", vid: 0x3973, pids: &[0x0210], ..S59 },
    Profile { name: "ThundeRobot X7s Pro", vid: 0x3973, pids: &[0x0211], ..S59 },
    Profile { name: "ThundeRobot X7s Ultra", vid: 0x3973, pids: &[0x0214], ..S59 },
    Profile { name: "ThundeRobot X7s Ultra", vid: 0x3973, pids: &[0x0215], ..S59 },
    Profile { name: "LUNA33 EVO", vid: 0x373E, pids: &[0x0084, 0x0054], wired: &[(0x0054, 0x0084)], ..S60 },
    Profile { name: "LUNA33", vid: 0x373E, pids: &[0x0033, 0x0032], wired: &[(0x0032, 0x0033)], ..S60 },
    Profile { name: "Oyrein PONG ZERO", vid: 0x373E, pids: &[0x0086, 0x0085], wired: &[(0x0085, 0x0086)], ..S60 },
    Profile { name: "VGN Falcon 3 Extreme+", vid: 0x391D, pids: &[0x1A29, 0x1037], wired: &[(0x1037, 0x1A29)], ..S61 },
    Profile { name: "VGN Falcon 3 Extreme", vid: 0x391D, pids: &[0x1A2A, 0x102E], wired: &[(0x102E, 0x1A2A)], ..S61 },
    Profile { name: "VGN F1 V2 Extreme", vid: 0x391D, pids: &[0x1A18, 0x101B], wired: &[(0x101B, 0x1A18)], ..S61 },
    Profile { name: "Machenike L8 MAX", vid: 0x369B, pids: &[0x0123], ..S62 },
    Profile { name: "Machenike L8 MAX", vid: 0x369B, pids: &[0x0044, 0x0043], wired: &[(0x0043, 0x0044)], ..S62 },
    Profile { name: "ThundeRobot ML9 mini", vid: 0x369B, pids: &[0x00F3], ..S62 },
    Profile { name: "ThundeRobot ML9 mini", vid: 0x369B, pids: &[0x0114], ..S62 },
    Profile { name: "ThundeRobot ML903", vid: 0x369B, pids: &[0x0024, 0x0023], wired: &[(0x0023, 0x0024)], ..S62 },
    Profile { name: "ThundeRobot X7s Pro Max", vid: 0x3973, pids: &[0x0212], ..S62 },
    Profile { name: "ThundeRobot X7s Pro Max", vid: 0x3973, pids: &[0x0213], ..S62 },
    Profile { name: "CROCIRIS X7", vid: 0x36F9, pids: &[0xAA10], wired: &[(0xAA10, 0xAA20)], ..S63 },
    Profile { name: "CROCIRIS X7S", vid: 0x36F9, pids: &[0xAA22, 0xAA21], wired: &[(0xAA21, 0xAA22)], ..S63 },
    Profile { name: "CROCIRIS X7 Pro Max", vid: 0x36F9, pids: &[0xAA23], ..S63 },
    Profile { name: "CROCIRIS X7 Ultra Max", vid: 0x36F9, pids: &[0xAA25], ..S63 },
    Profile { name: "EWEADN S9", vid: 0x372E, pids: &[0x1026], ..S64 },
    Profile { name: "EWEADN S9", vid: 0x372E, pids: &[0x1033], ..S65 },
    Profile { name: "EWEADN S9", vid: 0x372E, pids: &[0x1055], ..S65 },
    Profile { name: "EWEADN S9 Pro", vid: 0x372E, pids: &[0x1029], ..S65 },
    Profile { name: "EWEADN S9 Ultra", vid: 0x372E, pids: &[0x1027], ..S65 },
    Profile { name: "EWEADN S9 Max", vid: 0x372E, pids: &[0x105E], ..S65 },
    Profile { name: "EWEADN S9 Ultra+", vid: 0x372E, pids: &[0x108D], ..S65 },
    Profile { name: "SteelSeries Rival 3 Wireless", vid: 0x1038, pids: &[0x1830], ..S66 },
    Profile { name: "SteelSeries Rival 3 Gen 2", vid: 0x1038, pids: &[0x1872], ..S66 },
    Profile { name: "HyperX Haste 2", vid: 0x03F0, pids: &[0x0D97], ..S67 },
    Profile { name: "HyperX Haste 2", vid: 0x03F0, pids: &[0x0F98], ..S67 },
    Profile { name: "Corsair Dark Core Pro SE", vid: 0x1B1C, pids: &[0x1B7F], ..S68 },
    Profile { name: "Corsair M75 Wireless", vid: 0x1B1C, pids: &[0x1BDC], ..S68 },
    Profile { name: "AJAZZ AK992", vid: 0x320F, pids: &[0x50C3], ..S69 },
    Profile { name: "VGN N87", vid: 0xA8A4, pids: &[0x2355], ..S70 },
    Profile { name: "MCHOSE G87 V2", vid: 0x3837, pids: &[0x201B], ..S71 },
    Profile { name: "RK / KZZI", vid: 0x258A, pids: &[0x0150], ..S71 },
    Profile { name: "KZZI K75 V2", vid: 0x258A, pids: &[0x0233], ..S71 },
    Profile { name: "VGN V98 Pro V3", vid: 0x258A, pids: &[0x024F], ..S71 },
    Profile { name: "VGN V98 Pro V3", vid: 0x258A, pids: &[0x027F], ..S71 },
    Profile { name: "VGN V87 V2", vid: 0x258A, pids: &[0x027B], ..S71 },
    Profile { name: "Bytech", vid: 0x379A, pids: &[0xA002], ..S71 },
    Profile { name: "Bytech", vid: 0x379A, pids: &[0xA006], ..S71 },
    Profile { name: "Bytech", vid: 0x379A, pids: &[0xA009], ..S71 },
    Profile { name: "VGN N75 V2", vid: 0x391D, pids: &[0x2A01], ..S71 },
    Profile { name: "VGN V108", vid: 0x391D, pids: &[0x2A02], ..S71 },
    Profile { name: "MCHOSE G87 V3", vid: 0x3837, pids: &[0x2029], wired: &[(0x2029, 0x1015)], ..S72 },
    Profile { name: "MCHOSE K87 V3", vid: 0x3837, pids: &[0x2023], wired: &[(0x2023, 0x1015)], ..S72 },
    Profile { name: "MCHOSE G98 V3", vid: 0x3837, pids: &[0x2025], wired: &[(0x2025, 0x1015)], ..S72 },
    Profile { name: "RK R87 Pro V2", vid: 0x19F5, pids: &[0x8F0B], ..S73 },
    Profile { name: "MCHOSE GLW", vid: 0x3837, pids: &[0x3033], ..S73 },
    Profile { name: "MCHOSE K87S", vid: 0x3837, pids: &[0x200E], ..S73 },
    Profile { name: "MCHOSE K99 V3", vid: 0x3837, pids: &[0x2020], ..S73 },
    Profile { name: "MCHOSE G75 / G87 V2", vid: 0x3837, pids: &[0x2021], ..S73 },
    Profile { name: "RK R87 Pro V2", vid: 0x19F5, pids: &[0x8F0B], ..S74 },
    Profile { name: "MCHOSE GLW", vid: 0x3837, pids: &[0x3033], ..S74 },
    Profile { name: "MCHOSE K87S", vid: 0x3837, pids: &[0x200E], ..S74 },
    Profile { name: "MCHOSE K99 V3", vid: 0x3837, pids: &[0x2020], ..S74 },
    Profile { name: "MCHOSE G75 / G87 V2", vid: 0x3837, pids: &[0x2021], ..S74 },
    Profile { name: "Cherry MX 3.0S", vid: 0x046A, pids: &[0x00EA, 0x00E3], wired: &[(0x00E3, 0x00EA)], ..S75 },
    Profile { name: "Cherry MX 8.3 TKL", vid: 0x046A, pids: &[0x01DB], ..S75 },
    Profile { name: "Cherry MX 8.3 TKL", vid: 0x046A, pids: &[0x01DA], ..S75 },
    Profile { name: "KZZI", vid: 0x320F, pids: &[0x22FB], ..S76 },
    Profile { name: "KZZI", vid: 0x320F, pids: &[0x22FC], ..S76 },
    Profile { name: "KZZI", vid: 0x320F, pids: &[0x22FD], ..S76 },
    Profile { name: "KZZI", vid: 0x320F, pids: &[0x22FE], ..S76 },
    Profile { name: "ATK A87 Ultra", vid: 0x373B, pids: &[0x1242, 0x1241], wired: &[(0x1241, 0x1242)], ..S77 },
    Profile { name: "ATK A98 Ultra", vid: 0x373B, pids: &[0x1244, 0x1243], wired: &[(0x1243, 0x1244)], ..S77 },
    Profile { name: "ATK V75X Ultra", vid: 0x373B, pids: &[0x124B, 0x1247], wired: &[(0x1247, 0x124B)], ..S77 },
    Profile { name: "ATK A87 Ultra", vid: 0x373B, pids: &[0x1242, 0x1241], wired: &[(0x1241, 0x1242)], ..S78 },
    Profile { name: "ATK A98 Ultra", vid: 0x373B, pids: &[0x1244, 0x1243], wired: &[(0x1243, 0x1244)], ..S78 },
    Profile { name: "ATK V75X Ultra", vid: 0x373B, pids: &[0x124B, 0x1247], wired: &[(0x1247, 0x124B)], ..S78 },
    Profile { name: "ROG Strix Scope RX TKL", vid: 0x0B05, pids: &[0x1A07], ..S79 },
    Profile { name: "ROG Claymore II", vid: 0x0B05, pids: &[0x196B], ..S79 },
    Profile { name: "ROG Strix Scope II 96", vid: 0x0B05, pids: &[0x1AAE], ..S79 },
    Profile { name: "ROG Strix Scope II 96 RX", vid: 0x0B05, pids: &[0x1B78], ..S79 },
    Profile { name: "ROG Azoth", vid: 0x0B05, pids: &[0x1A85, 0x1A83], wired: &[(0x1A83, 0x1A85)], ..S79 },
    Profile { name: "ROG Azoth Extreme", vid: 0x0B05, pids: &[0x1B3F], ..S79 },
    Profile { name: "ROG Azoth Extreme SE", vid: 0x0B05, pids: &[0x1CEF], ..S79 },
    Profile { name: "ROG Azoth X", vid: 0x0B05, pids: &[0x1C25, 0x1C24], wired: &[(0x1C24, 0x1C25)], ..S79 },
    Profile { name: "ROG Falchion", vid: 0x0B05, pids: &[0x193E, 0x193C], wired: &[(0x193C, 0x193E)], ..S79 },
    Profile { name: "ROG Falchion RX", vid: 0x0B05, pids: &[0x1B04], ..S79 },
    Profile { name: "SteelSeries Apex Pro TKL", vid: 0x1038, pids: &[0x1644], ..S80 },
    Profile { name: "SteelSeries Apex Pro Mini", vid: 0x1038, pids: &[0x1624], ..S80 },
    Profile { name: "Corsair K65 Plus Wireless", vid: 0x1B1C, pids: &[0x2B07], ..S81 },
    Profile { name: "MCHOSE X9", vid: 0x3837, pids: &[0x6045], ..S82 },
    Profile { name: "iKF V11 Pro", vid: 0x38B1, pids: &[0x3412], ..S82 },
    Profile { name: "iKF V11 Pro", vid: 0x20F8, pids: &[0xA962], ..S82 },
    Profile { name: "iKF V11 Pro", vid: 0x20F8, pids: &[0xA963], ..S82 },
    Profile { name: "iKF V11 Pro", vid: 0x20F8, pids: &[0xA964], ..S82 },
    Profile { name: "iKF V11 Pro", vid: 0x046A, pids: &[0x01ED], ..S82 },
    Profile { name: "FIFINE HT6", vid: 0x3142, pids: &[0x00C3], ..S82 },
    Profile { name: "MCHOSE R9", vid: 0x3837, pids: &[0x6013], ..S83 },
    Profile { name: "MCHOSE V9 Pro 2", vid: 0x3837, pids: &[0x6011], ..S83 },
    Profile { name: "SteelSeries Arctis Nova 5", vid: 0x1038, pids: &[0x2232], ..S84 },
    Profile { name: "SteelSeries Arctis Nova 5X", vid: 0x1038, pids: &[0x2253], ..S84 },
    Profile { name: "SteelSeries Arctis Nova 3P", vid: 0x1038, pids: &[0x2269], ..S84 },
    Profile { name: "SteelSeries Arctis Nova 3X", vid: 0x1038, pids: &[0x226D], ..S84 },
    Profile { name: "SteelSeries Arctis 7+", vid: 0x1038, pids: &[0x220E], ..S85 },
    Profile { name: "SteelSeries Arctis 7+", vid: 0x1038, pids: &[0x2212], ..S85 },
    Profile { name: "SteelSeries Arctis 7+", vid: 0x1038, pids: &[0x2216], ..S85 },
    Profile { name: "SteelSeries Arctis 7+", vid: 0x1038, pids: &[0x2236], ..S85 },
    Profile { name: "SteelSeries Arctis 1", vid: 0x1038, pids: &[0x12B3], ..S86 },
    Profile { name: "SteelSeries Arctis 1", vid: 0x1038, pids: &[0x12B6], ..S86 },
    Profile { name: "SteelSeries Arctis 7X", vid: 0x1038, pids: &[0x12D7], ..S86 },
    Profile { name: "SteelSeries Arctis 7P", vid: 0x1038, pids: &[0x12D5], ..S86 },
    Profile { name: "SteelSeries Arctis 7", vid: 0x1038, pids: &[0x12AD], ..S87 },
    Profile { name: "SteelSeries Arctis 7", vid: 0x1038, pids: &[0x1260], ..S88 },
    Profile { name: "SteelSeries Arctis Pro", vid: 0x1038, pids: &[0x1252], ..S88 },
    Profile { name: "SteelSeries Arctis 9", vid: 0x1038, pids: &[0x12C2], ..S89 },
    Profile { name: "SteelSeries Arctis Pro Wireless", vid: 0x1038, pids: &[0x1290], ..S90 },
    Profile { name: "SteelSeries GameBuds", vid: 0x1038, pids: &[0x230A], ..S91 },
    Profile { name: "SteelSeries GameBuds", vid: 0x1038, pids: &[0x2317], ..S91 },
    Profile { name: "SteelSeries Arctis Nova Elite", vid: 0x1038, pids: &[0x2244], ..S92 },
    Profile { name: "HyperX Cloud II", vid: 0x03F0, pids: &[0x0696], ..S93 },
    Profile { name: "HyperX Cloud II", vid: 0x03F0, pids: &[0x018B], ..S93 },
    Profile { name: "HyperX Cloud III", vid: 0x03F0, pids: &[0x05B7], ..S94 },
    Profile { name: "HyperX Cloud III", vid: 0x03F0, pids: &[0x0C9D], ..S94 },
    Profile { name: "HyperX Cloud II Core", vid: 0x03F0, pids: &[0x0995], ..S94 },
    Profile { name: "HyperX Cloud II Core", vid: 0x03F0, pids: &[0x0795], ..S94 },
    Profile { name: "HyperX Cloud III", vid: 0x03F0, pids: &[0x0FCC], ..S95 },
    Profile { name: "HyperX Cloud III S", vid: 0x03F0, pids: &[0x02CC], ..S96 },
    Profile { name: "HyperX Cloud III S", vid: 0x03F0, pids: &[0x06BE], ..S96 },
    Profile { name: "HyperX Cloud Flight 2", vid: 0x03F0, pids: &[0x0AC1], ..S97 },
    Profile { name: "HyperX Cloud Alpha 2", vid: 0x03F0, pids: &[0x08BE], ..S98 },
    Profile { name: "HyperX Cloud Alpha Wireless", vid: 0x03F0, pids: &[0x098D], ..S99 },
    Profile { name: "HyperX Cloud II Wireless", vid: 0x0951, pids: &[0x1718], ..S100 },
    Profile { name: "HyperX Cloud Flight", vid: 0x0951, pids: &[0x16C4], ..S101 },
    Profile { name: "HyperX Cloud Flight", vid: 0x0951, pids: &[0x1723], ..S101 },
    Profile { name: "Corsair Void v2", vid: 0x1B1C, pids: &[0x2A08], ..S102 },
    Profile { name: "Corsair Virtuoso Max", vid: 0x1B1C, pids: &[0x2A02], ..S102 },
    Profile { name: "Corsair HS80 Max", vid: 0x1B1C, pids: &[0x0A97], ..S102 },
    Profile { name: "Corsair HS80", vid: 0x1B1C, pids: &[0x0A69], ..S103 },
    Profile { name: "Corsair Virtuoso SE", vid: 0x1B1C, pids: &[0x0A40], ..S104 },
    Profile { name: "Corsair Virtuoso SE", vid: 0x1B1C, pids: &[0x0A3E], ..S104 },
    Profile { name: "Corsair Virtuoso XT", vid: 0x1B1C, pids: &[0x0A64], ..S104 },
    Profile { name: "Corsair Virtuoso SE", vid: 0x1B1C, pids: &[0x0A3D], ..S105 },
    Profile { name: "Corsair Virtuoso XT", vid: 0x1B1C, pids: &[0x0A62], wired: &[(0x0A62, 0x0A64)], ..S105 },
    Profile { name: "Razer BlackShark V2 Pro", vid: 0x1532, pids: &[0x0556], ..S106 },
    Profile { name: "Razer Barracuda Pro", vid: 0x1532, pids: &[0x053A], ..S106 },
    Profile { name: "Razer Barracuda X", vid: 0x1532, pids: &[0x0536], ..S106 },
    Profile { name: "Razer BlackShark", vid: 0x1532, pids: &[0x0583], ..S106 },
    Profile { name: "Razer BlackShark V3", vid: 0x1532, pids: &[0x057A], ..S107 },
    Profile { name: "Beitong KP40A", vid: 0x20BC, pids: &[0x5127], ..S108 },
    Profile { name: "Beitong KP40", vid: 0x20BC, pids: &[0x5146, 0x5145], wired: &[(0x5145, 0x5146)], ..S108 },
    Profile { name: "Beitong KP40", vid: 0x20BC, pids: &[0x5155, 0x5154], wired: &[(0x5154, 0x5155)], ..S108 },
    Profile { name: "Beitong KP40", vid: 0x20BC, pids: &[0x515E, 0x515D], wired: &[(0x515D, 0x515E)], ..S108 },
    Profile { name: "Beitong KP40", vid: 0x20BC, pids: &[0x516A, 0x5169], wired: &[(0x5169, 0x516A)], ..S108 },
    Profile { name: "Beitong KP40D", vid: 0x20BC, pids: &[0x515C, 0x515B], wired: &[(0x515B, 0x515C)], ..S109 },
    Profile { name: "Beitong KP40D", vid: 0x20BC, pids: &[0x5164, 0x5163], wired: &[(0x5163, 0x5164)], ..S109 },
    Profile { name: "Beitong KP40D", vid: 0x20BC, pids: &[0x5166, 0x5165], wired: &[(0x5165, 0x5166)], ..S109 },
    Profile { name: "GameSir Cyclone 2", vid: 0x3537, pids: &[0x100B, 0x1053], wired: &[(0x1053, 0x100B)], ..S110 },
    Profile { name: "GameSir Cyclone 2", vid: 0x3537, pids: &[0x102A, 0x101D], wired: &[(0x101D, 0x102A)], ..S110 },
    Profile { name: "GameSir G7 Pro 8K", vid: 0x3537, pids: &[0x10C8], ..S110 },
    Profile { name: "GameSir G7 Pro", vid: 0x3537, pids: &[0x6701], ..S110 },
    Profile { name: "DualShock 4", vid: 0x054C, pids: &[0x0BA0], ..S111 },
    Profile { name: "DualShock 4", vid: 0x054C, pids: &[0x05C4], ..S111 },
    Profile { name: "DualShock 4", vid: 0x054C, pids: &[0x09CC], ..S111 },
    Profile { name: "HECATE G5 MAX", vid: 0x35BB, pids: &[0xA00B], ..S112 },
    Profile { name: "HECATE G5 MAX", vid: 0x35BB, pids: &[0xA211], wired: &[(0xA211, 0xA00B)], ..S113 },
    Profile { name: "HECATE G5 MAX V2", vid: 0x35BB, pids: &[0xA23F], ..S114 },
    Profile { name: "HECATE G5 MAX V2", vid: 0x35BB, pids: &[0xA23E], wired: &[(0xA23E, 0xA23F)], ..S113 },
    Profile { name: "HECATE G5 MAX Dock", vid: 0x35BB, pids: &[0xA228], ..S114 },
    Profile { name: "HECATE G5 MAX Dock", vid: 0x35BB, pids: &[0xA229], wired: &[(0xA229, 0xA228)], ..S113 },
    Profile { name: "HECATE G4 MAX Dock", vid: 0x35BB, pids: &[0xA22D], ..S113 },
    Profile { name: "HECATE G4 MAX Dock", vid: 0x35BB, pids: &[0xA22C], wired: &[(0xA22C, 0xA22D)], ..S113 },
    Profile { name: "HECATE G3 MAX", vid: 0x35BB, pids: &[0xA226], ..S112 },
    Profile { name: "HECATE G3 MAX", vid: 0x35BB, pids: &[0xA225], wired: &[(0xA225, 0xA226)], ..S113 },
    Profile { name: "HECATE G3 MAX Dock", vid: 0x35BB, pids: &[0xA22B], ..S112 },
    Profile { name: "HECATE G3 MAX Dock", vid: 0x35BB, pids: &[0xA22A], wired: &[(0xA22A, 0xA22B)], ..S113 },
    Profile { name: "HECATE G3", vid: 0x35BB, pids: &[0xA220], ..S112 },
    Profile { name: "HECATE G3", vid: 0x35BB, pids: &[0xA21F], wired: &[(0xA21F, 0xA220)], ..S113 },
    Profile { name: "HECATE G2 MAX", vid: 0x35BB, pids: &[0xA239], ..S113 },
    Profile { name: "HECATE G2 MAX", vid: 0x35BB, pids: &[0xA238], wired: &[(0xA238, 0xA239)], ..S112 },
    Profile { name: "HECATE G2 MAX Standard", vid: 0x35BB, pids: &[0xA24A], ..S113 },
    Profile { name: "HECATE G2 MAX Standard", vid: 0x35BB, pids: &[0xA249], wired: &[(0xA249, 0xA24A)], ..S112 },
    Profile { name: "HECATE V5 MAX Dock", vid: 0x35BB, pids: &[0xA233], ..S114 },
    Profile { name: "HECATE V5 MAX Dock", vid: 0x35BB, pids: &[0xA232], wired: &[(0xA232, 0xA233)], ..S113 },
    Profile { name: "HECATE V3 MAX Dock", vid: 0x35BB, pids: &[0xA235], ..S112 },
    Profile { name: "HECATE V3 MAX Dock", vid: 0x35BB, pids: &[0xA234], wired: &[(0xA234, 0xA235)], ..S113 },
    Profile { name: "HECATE AIR3", vid: 0x35BB, pids: &[0xA213], ..S112 },
    Profile { name: "AULA F87 Pro V2", vid: 0x0C45, pids: &[0xFEFE], ..S115 },
    Profile { name: "AULA", vid: 0x0C45, pids: &[0xFEFE], ..S116 },
    Profile { name: "GANSS GS3075T", vid: 0x0C45, pids: &[0xFEFE], ..S117 },
    Profile { name: "EWEADN Smart875", vid: 0x0C45, pids: &[0xFEFE], ..S118 },
    Profile { name: "EWEADN Smart875", vid: 0x0C45, pids: &[0x8006], ..S119 },
    Profile { name: "LANGTU T87", vid: 0x0C45, pids: &[0xFEFE], ..S120 },
    Profile { name: "LANGTU T87 Ultra", vid: 0x0C45, pids: &[0xFEFC], ..S121 },
    Profile { name: "LANGTU T87", vid: 0x0C45, pids: &[0x8006], ..S122 },
    Profile { name: "LANGTU T87", vid: 0x0C45, pids: &[0x8006], ..S123 },
    Profile { name: "LANGTU T87 Ultra", vid: 0x0C45, pids: &[0x80A1], ..S124 },
    Profile { name: "LANGTU T87 Ultra", vid: 0x0C45, pids: &[0x80A1], ..S125 },
    Profile { name: "AULA F75 Master", vid: 0x0C45, pids: &[0xFEF9], ..S126 },
    Profile { name: "WEIKAV NUT75", vid: 0x0C45, pids: &[0xFEF9], ..S127 },
    Profile { name: "1STPLAYER NEO108 V2", vid: 0x0C45, pids: &[0xFEF9], ..S128 },
    Profile { name: "LANGTU LT95 V2", vid: 0x0C45, pids: &[0x8006], ..S129 },
    Profile { name: "LANGTU T88", vid: 0x05AC, pids: &[0x024F], ..S130 },
    Profile { name: "LANGTU LT95 / LT75", vid: 0x05AC, pids: &[0x024F], ..S131 },
    Profile { name: "LANGTU F88", vid: 0x0C45, pids: &[0xFEFE], ..S131 },
    Profile { name: "LANGTU LT75", vid: 0x05AC, pids: &[0x024F], ..S132 },
    Profile { name: "LANGTU LT95 / LT75 Pro", vid: 0x0C45, pids: &[0x8009], ..S132 },
    Profile { name: "LANGTU F88", vid: 0x0C45, pids: &[0x8006], ..S132 },
    Profile { name: "GANSS GS3104T Pro", vid: 0x05AC, pids: &[0x024F], ..S133 },
    Profile { name: "GANSS GS3104T Pro", vid: 0x05AC, pids: &[0x024F], ..S134 },
    Profile { name: "GANSS GS3108T Pro", vid: 0x05AC, pids: &[0x024F], ..S135 },
    Profile { name: "GANSS XS75T / XS98T", vid: 0x05AC, pids: &[0x024F], ..S136 },
    Profile { name: "AULA F98 Pro V3", vid: 0x05AC, pids: &[0x024F], ..S137 },
    Profile { name: "AULA F98 Pro V3", vid: 0x0C45, pids: &[0x800A], ..S138 },
    Profile { name: "VALKYRIE VK75 / VK99", vid: 0x05AC, pids: &[0x024F], ..S139 },
    Profile { name: "VALKYRIE", vid: 0x05AC, pids: &[0x024F], ..S140 },
    Profile { name: "VALKYRIE VK75", vid: 0x0C45, pids: &[0xFEFE], ..S141 },
    Profile { name: "VALKYRIE VK75 / VK99", vid: 0x05AC, pids: &[0x024F], ..S142 },
    Profile { name: "Red Square Alumix TKL", vid: 0x342D, pids: &[0xE411], ..S143 },
    Profile { name: "AULA Neos75", vid: 0x6D66, pids: &[0x8572], ..S144 },
    Profile { name: "AULA Neos75", vid: 0x1EA7, pids: &[0x4884], ..S144 },
    Profile { name: "8BitDo Retro 87", vid: 0x2DC8, pids: &[0x202E], ..S145 },
    Profile { name: "8BitDo Retro 87", vid: 0x2DC8, pids: &[0x2028], ..S146 },
    Profile { name: "MelGeek MADE90", vid: 0x3854, pids: &[0x0303], ..S147 },
    Profile { name: "AULA SC900 Pro", vid: 0x093A, pids: &[0x522C], ..S148 },
    Profile { name: "INCOTT", vid: 0x093A, pids: &[0x522C], ..S149 },
    Profile { name: "INCOTT", vid: 0x093A, pids: &[0x622C], ..S149 },
    Profile { name: "INCOTT G24", vid: 0x093A, pids: &[0x522C], ..S150 },
    Profile { name: "INCOTT G24", vid: 0x093A, pids: &[0x622C], ..S150 },
    Profile { name: "INCOTT G24", vid: 0x093A, pids: &[0x522C], ..S151 },
    Profile { name: "INCOTT G24", vid: 0x093A, pids: &[0x622C], ..S151 },
    Profile { name: "Lingbao M9", vid: 0x093A, pids: &[0x522C], ..S152 },
    Profile { name: "Lingbao M9", vid: 0x093A, pids: &[0x622C], ..S152 },
    Profile { name: "Lingbao M9", vid: 0x379A, pids: &[0x0CF0, 0x0CEF], wired: &[(0x0CEF, 0x0CF0)], ..S153 },
    Profile { name: "Lingbao M9", vid: 0x248A, pids: &[0x5B4A, 0x5B49], wired: &[(0x5B49, 0x5B4A)], ..S153 },
    Profile { name: "Lingbao M9", vid: 0x093A, pids: &[0x522C], ..S154 },
    Profile { name: "Lingbao M9", vid: 0x093A, pids: &[0x622C], ..S154 },
    Profile { name: "Lingbao M9", vid: 0x379A, pids: &[0x0CF0, 0x0CEF], wired: &[(0x0CEF, 0x0CF0)], ..S155 },
    Profile { name: "Lingbao M9", vid: 0x248A, pids: &[0x5B4A, 0x5B49], wired: &[(0x5B49, 0x5B4A)], ..S155 },
    Profile { name: "Attack Shark G3 Pro", vid: 0x1D57, pids: &[0x212C], ..S156 },
    Profile { name: "Inphic", vid: 0x1D57, pids: &[0xFA65], ..S157 },
    Profile { name: "Attack Shark", vid: 0x1D57, pids: &[0xFA60], ..S158 },
    Profile { name: "Attack Shark X6", vid: 0x1D57, pids: &[0xFA62], ..S158 },
    Profile { name: "Attack Shark X11", vid: 0x1D57, pids: &[0xFA55], ..S158 },
    Profile { name: "Attack Shark X3", vid: 0x1D57, pids: &[0xFA50], ..S158 },
    Profile { name: "Attack Shark X6", vid: 0x1D57, pids: &[0xFA56], ..S158 },
    Profile { name: "Attack Shark R1", vid: 0x1D57, pids: &[0xFA61], ..S158 },
    Profile { name: "Machenike L7", vid: 0x248A, pids: &[0xFF4C, 0xFF4E], wired: &[(0xFF4E, 0xFF4C)], ..S159 },
    Profile { name: "Lenovo Legion M6X Pro", vid: 0x17EF, pids: &[0x61B7], ..S160 },
    Profile { name: "Lenovo Legion M6X Pro", vid: 0x17EF, pids: &[0x61B8], ..S161 },
    Profile { name: "HP Engineer 1", vid: 0x276D, pids: &[0x3507], ..S162 },
    Profile { name: "Logitech PRO X 2 LIGHTSPEED", vid: 0x046D, pids: &[0x0AF7], ..S163 },
    Profile { name: "Dareu A3", vid: 0x260D, pids: &[0x2038], ..S164 },
    Profile { name: "ZhuAudio ZG4", vid: 0x3654, pids: &[0x5055], ..S165 },
    Profile { name: "ROSE FIRST ANGEL", vid: 0x38FF, pids: &[0x0001], ..S166 },
    Profile { name: "XIBERIA K03S", vid: 0x10D6, pids: &[0x4801], ..S167 },
    Profile { name: "XIBERIA K03S", vid: 0x36F9, pids: &[0xF016], ..S167 },
    Profile { name: "XIBERIA K03S 7.1", vid: 0x36F9, pids: &[0xC001], ..S168 },
    Profile { name: "AULA A7 Pro", vid: 0x38A6, pids: &[0x0001], ..S169 },
    Profile { name: "MCHOSE V9 / S9 Pro", vid: 0x291D, pids: &[0x385D], ..S170 },
    Profile { name: "iKF V11 Pro 2.0", vid: 0x38B1, pids: &[0x3419], ..S171 },
    Profile { name: "Sony INZONE Buds", vid: 0x054C, pids: &[0x0EC2], ..S172 },
    Profile { name: "Sony INZONE H9 II", vid: 0x054C, pids: &[0x0FA8], ..S172 },
    Profile { name: "Arbiter Studio Akitsu", vid: 0x373E, pids: &[0x000A, 0x0009], wired: &[(0x0009, 0x000A)], ..S173 },
    Profile { name: "Arbiter Studio Akitsu 3950", vid: 0x373E, pids: &[0x0039, 0x0038], wired: &[(0x0038, 0x0039)], ..S173 },
    Profile { name: "Arbiter Studio Akitsu Medium", vid: 0x373E, pids: &[0x0067, 0x0066], wired: &[(0x0066, 0x0067)], ..S173 },
    Profile { name: "WLmouse", vid: 0x36A7, ..S174 },
    Profile { name: "G-Wolves", vid: 0x33E4, ..S174 },
    Profile { name: "LAMZU", vid: 0x373E, ..S175 },
    Profile { name: "LAMZU", vid: 0x37B0, ..S175 },
    Profile { name: "MCHOSE A5 Pro Max", vid: 0x2023, ..S174 },
    Profile { name: "Pulsar", vid: 0x3710, ..S176 },
    Profile { name: "Hitscan Hyperlight", vid: 0x3770, ..S176 },
    Profile { name: "Compx", vid: 0x3554, ..S176 },
    Profile { name: "Compx", vid: 0x3554, ..S177 },
    Profile { name: "Dareu A950 / A955", vid: 0x260D, pids: &[0x1074], ..S178 },
    Profile { name: "Dareu A955", vid: 0x260D, pids: &[0x1097], ..S178 },
    Profile { name: "Dareu A950", vid: 0x260D, pids: &[0x1084], ..S178 },
    Profile { name: "Endgame Gear XM2we", vid: 0x3367, pids: &[0x1961], ..S179 },
    Profile { name: "Cherry XTRFY", vid: 0x046A, pids: &[0x0330], ..S179 },
    Profile { name: "Dareu", vid: 0x260D, ..S180 },
    Profile { name: "i-Rocks", vid: 0x14A5, ..S181 },
    Profile { name: "ATK / VXE", vid: 0x373B, ..S182 },
    Profile { name: "ATK / VXE", vid: 0x373B, ..S183 },
    Profile { name: "ATK / VXE", vid: 0x373B, ..S184 },
    Profile { name: "ATK A9 Pro", vid: 0x373B, pids: &[0x112D], ..S185 },
    Profile { name: "ATK U2 Pro", vid: 0x373B, pids: &[0x10EC], ..S185 },
    Profile { name: "ATK X1", vid: 0x373B, pids: &[0x10D8], ..S185 },
    Profile { name: "ATK / VXE", vid: 0x373B, ..S186 },
    Profile { name: "ATK / VXE", vid: 0x373B, ..S187 },
    Profile { name: "ATK / VXE", vid: 0x373B, ..S188 },
    Profile { name: "ATK / VXE", vid: 0x373B, ..S189 },
    Profile { name: "ATK A9 Pro Max", vid: 0x373B, pids: &[0x1147], ..S190 },
    Profile { name: "Rapoo", vid: 0x24AE, ..S191 },
    Profile { name: "Rapoo", vid: 0x24AE, ..S192 },
    Profile { name: "Bloody 8K", vid: 0x1956, ..S193 },
    Profile { name: "Machenike / ThundeRobot", vid: 0x369B, ..S194 },
    Profile { name: "CROCIRIS", vid: 0x36F9, ..S195 },
    Profile { name: "VAXEE / ZYGEN", vid: 0x3057, ..S196 },
    Profile { name: "VALKYRIE VK M3 Pro", vid: 0x374A, pids: &[0xA316, 0xA315], wired: &[(0xA315, 0xA316)], ..S197 },
    Profile { name: "VALKYRIE VK M3", vid: 0x374A, pids: &[0xA313, 0xA312], wired: &[(0xA312, 0xA313)], ..S197 },
    Profile { name: "VALKYRIE", vid: 0x374A, ..S198 },
    Profile { name: "VGN", vid: 0x391D, ..S199 },
    Profile { name: "VGN", vid: 0x391D, ..S200 },
    Profile { name: "VGN", vid: 0x391D, ..S176 },
    Profile { name: "ROG Harpe Ace Mini", vid: 0x0B05, pids: &[0x1B63], ..S201 },
    Profile { name: "ROG", vid: 0x0B05, ..S202 },
    Profile { name: "SteelSeries Aerox", vid: 0x1038, ..S203 },
    Profile { name: "WOB Rainy S1", vid: 0x3151, pids: &[0x5043], ..S204 },
    Profile { name: "VALKYRIE VK M3 Basic", vid: 0x374A, pids: &[0x0331], ..S205 },
    Profile { name: "VALKYRIE M1", vid: 0x3151, pids: &[0x4026], ..S205 },
    Profile { name: "VGN F1 V2 Pro Max", vid: 0x391D, pids: &[0x1A13, 0x1015], wired: &[(0x1015, 0x1A13)], ..S206 },
    Profile { name: "ilovbee B75 Pro / VK87", vid: 0x3151, pids: &[0x504E], ..S207 },
    Profile { name: "MonsGeek", vid: 0x3151, pids: &[0x4011], ..S207 },
    Profile { name: "Akko Air 01", vid: 0x3151, pids: &[0x5006], ..S207 },
    Profile { name: "Akko / MonsGeek", vid: 0x3151, ..S208 },
    Profile { name: "Akko / MonsGeek", vid: 0x38EE, ..S208 },
    Profile { name: "VALKYRIE", vid: 0x374A, ..S208 },
    Profile { name: "DURGOD", vid: 0x25AA, ..S209 },
    Profile { name: "DURGOD", vid: 0x3151, ..S210 },
    Profile { name: "DURGOD", vid: 0x342D, ..S210 },
    Profile { name: "DURGOD", vid: 0x347A, ..S210 },
    Profile { name: "DURGOD", vid: 0x374A, ..S210 },
    Profile { name: "DURGOD", vid: 0x3794, ..S210 },
    Profile { name: "DURGOD", vid: 0x25A7, ..S210 },
    Profile { name: "ROG", vid: 0x0B05, ..S211 },
    Profile { name: "Cherry", vid: 0x046A, ..S212 },
    Profile { name: "ATK / VXE", vid: 0x373B, ..S213 },
    Profile { name: "MCHOSE", vid: 0x3837, ..S214 },
    Profile { name: "MCHOSE / VGN", vid: 0x3837, ..S215 },
    Profile { name: "MCHOSE / VGN", vid: 0x391D, ..S215 },
    Profile { name: "AULA", vid: 0x38A6, ..S216 },
    Profile { name: "AULA", vid: 0x320F, ..S217 },
    Profile { name: "AULA", vid: 0x372E, ..S217 },
    Profile { name: "AULA", vid: 0x320F, ..S218 },
    Profile { name: "AULA", vid: 0x372E, ..S218 },
    Profile { name: "SteelSeries Arctis Nova 7", vid: 0x1038, ..S219 },
    Profile { name: "HyperX", vid: 0x03F0, ..S220 },
    Profile { name: "HyperX", vid: 0x0951, ..S220 },
    Profile { name: "Corsair Void Elite", vid: 0x1B1C, ..S221 },
    Profile { name: "Corsair", vid: 0x1B1C, ..S222 },
    Profile { name: "Sony INZONE", vid: 0x054C, ..S223 },
    Profile { name: "MCHOSE", vid: 0x3837, ..S224 },
    Profile { name: "MCHOSE", vid: 0x291D, ..S224 },
    Profile { name: "MCHOSE", vid: 0x41E4, ..S224 },
    Profile { name: "iKF", vid: 0x38B1, ..S225 },
    Profile { name: "Flydigi Apex 5", vid: 0x37D7, pids: &[0x2501], ..S226 },
    Profile { name: "Flydigi Apex 6", vid: 0x37D7, pids: &[0x2502], ..S226 },
    Profile { name: "Flydigi", vid: 0x37D7, ..S227 },
    Profile { name: "Flydigi", vid: 0x37D7, ..S228 },
    Profile { name: "Flydigi", vid: 0x04B4, pids: &[0x2410], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B4, pids: &[0x2411], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B4, pids: &[0x2412], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B4, pids: &[0x2413], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B4, pids: &[0x2414], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B4, pids: &[0x2415], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B5, pids: &[0x2410], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B5, pids: &[0x2411], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B5, pids: &[0x2412], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B5, pids: &[0x2413], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B5, pids: &[0x2414], ..S229 },
    Profile { name: "Flydigi", vid: 0x04B5, pids: &[0x2415], ..S229 },
    Profile { name: "Beitong", vid: 0x20BC, ..S230 },
];

/// 漫步者耳机接收器和有线 PID：(PID, 是有线那一头)。
pub const HECATE: &[(u16, bool)] = &[
    (0xA00B, false),
    (0xA211, true),
    (0xA23F, false),
    (0xA23E, true),
    (0xA228, false),
    (0xA229, true),
    (0xA22D, false),
    (0xA22C, true),
    (0xA226, false),
    (0xA225, true),
    (0xA22B, false),
    (0xA22A, true),
    (0xA220, false),
    (0xA21F, true),
    (0xA239, false),
    (0xA238, true),
    (0xA24A, false),
    (0xA249, true),
    (0xA233, false),
    (0xA232, true),
    (0xA235, false),
    (0xA234, true),
    (0xA213, false),
];
/// 报文里带着鼠标自己 PID 的雷柏型号。
pub const RAPOO_TAGGED: &[u16] = &[
    0x4611, 0x4613, 0x4614, 0x4615, 0x4621, 0x4622, 0x4623, 0x4644,
    0x464B, 0x4651, 0x4652, 0x4653, 0x4659, 0x465D, 0x4664, 0x4666,
    0x4668, 0x466A, 0x466C, 0x466E, 0x4671, 0x4674, 0x4675, 0x4676,
    0x4677, 0x4678, 0x46A2, 0x46A4, 0x46A6, 0x46A9, 0x46AA, 0x4B01,
    0x4B03, 0x4B04, 0x4B09, 0x4B0A, 0x4B0B, 0x4B0C, 0x4B0D, 0x4B10,
    0x4B11, 0x4B12, 0x4B14, 0x4B15, 0x4B20,
];
/// 只能等主动上报的雷柏型号。
pub const RAPOO_PUSHED: &[u16] = &[
    0x4611, 0x4613, 0x4614, 0x4615, 0x4621, 0x4622, 0x4623, 0x4644,
    0x464B, 0x4651, 0x4652, 0x4653, 0x4659, 0x465B, 0x465D, 0x4664,
    0x4666, 0x4668, 0x466A, 0x466C, 0x466E, 0x4671, 0x4674, 0x4675,
    0x4676, 0x4677, 0x4678, 0x46A2, 0x46A4, 0x46A6, 0x46A9, 0x46AA,
    0x4B01, 0x4B03, 0x4B04, 0x4B09, 0x4B0A, 0x4B0B, 0x4B0C, 0x4B0D,
    0x4B0F, 0x4B10, 0x4B11, 0x4B12, 0x4B13, 0x4B14, 0x4B15, 0x4B20,
];
/// 整厂通配不去试探的 (VID, PID)。
pub const NO_GUESS: &[(u16, u16)] = &[
    (0x03F0, 0x01CD), (0x03F0, 0x0AC1), (0x03F0, 0x0FCC), (0x0B05, 0x1B84), (0x0B05, 0x1CAC), (0x24AE, 0x1460),
    (0x24AE, 0x14A7), (0x24AE, 0x1914), (0x24AE, 0x4660), (0x24AE, 0x46A7), (0x36F9, 0xF016), (0x372E, 0x10BB),
    (0x37D7, 0x1001), (0x37D7, 0x1002), (0x37D7, 0x1003), (0x37D7, 0x1004), (0x37D7, 0x1005), (0x37D7, 0x1101),
    (0x37D7, 0x1105), (0x37D7, 0x2503), (0x37D7, 0x2F05), (0x37D7, 0x6001), (0x3837, 0x6003), (0x3837, 0x6008),
    (0x3837, 0x60C4), (0x38A6, 0x28F9), (0x38A6, 0x2915), (0x38A6, 0x2F1A), (0x38B1, 0x3419), (0x391D, 0x1019),
    (0x391D, 0x1A16),
];
pub const BEKEN_MODELS: &[u8] = &[
    0x07, 0x10, 0x41, 0x42, 0x4D, 0x4E, 0x55, 0x71, 0x72, 0x73, 0x74, 0x85,
    0x90, 0x92, 0x93, 0x95, 0x98, 0x99, 0xBE,
];
pub const KP40_NIBBLE: &[u8] = &[
    0, 4, 6, 9, 12, 14, 2, 10, 15, 7, 1, 13, 5, 11, 8, 3,
];
pub const FLIGHT_HIGH: &[(u16, i64)] = &[
    (20, 70), (50, 75), (70, 80), (100, 85), (120, 90), (130, 95), (256, 100),
];
pub const FLIGHT_LOW: &[(u16, i64)] = &[
    (90, 10), (120, 15), (149, 20), (160, 25), (170, 30), (180, 35), (190, 40), (200, 45), (210, 50), (220, 55), (240, 60), (256, 65),
];
