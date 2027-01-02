# Voltring

[EZ2.4G](../README.md) 的 Rust 重写版：在 Windows 托盘用小圆环显示 2.4G 无线外设的电量。

- 单个 exe，约 1 MB；只有托盘时约占 2.4 MB 内存，打开过界面后约十几 MB
- 内置和 Python 版相同的 603 条协议，用对照测试核对过读数和发给设备的每个字节
- 可以改名、换图标、删除设备、调整刷新间隔、开机自启
- 没有抓包学习功能；读不到的新设备可以用 Python 版学习

## 使用

1. 把 `Voltring.exe` 放到一个固定位置后运行。需要 64 位 Windows 10/11，只在 Windows 11 上测试过。
2. 拔插一次无线接收器，按提示添加设备。
3. 左键点托盘圆环刷新，右键打开界面，「⋯」是设置。

配置在 `%APPDATA%\Voltring\config.json`。用过 Python 版的话，第一次运行会复制一份它的配置，不改动原文件。

`--once` 读一次电量并打印，`--list` 列出 HID 接口。

## 编译

需要 Rust 的 `x86_64-pc-windows-gnu` 工具链：

```
cargo build --release
cargo test --release
```

`tests/golden.json` 由 `tools/golden.py` 用 Python 版生成。

以 [GPL-3.0](../LICENSE) 发布，协议来源见 [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md)。
