# 第三方代码和资料

EZ2.4G 以 GPL-3.0 发布，全文见 [LICENSE](LICENSE)。下面是用到的其他项目。

## Octans

- 项目：<https://github.com/s0ng1v/Octans>
- 版权：Copyright (C) 2026 s0ng1v
- 许可证：GPL-3.0-only，全文与本项目的 [LICENSE](LICENSE) 相同
- 用在：`ez24/octans.py` 的协议格式和型号表；`ez24/vendors.py` 里 `3554:FA09` 接收器只监听不写入的判断
- 改动：2026 年 12 月从 C（提交 `46a5d5d`）改写成 Python，只选了一部分型号，改用本项目的读取流程和休眠判断

Octans 的名称和图标归原作者所有。本项目与 Octans 没有隶属关系，也没有使用它的图标或素材。

## Voltide

- 项目：<https://github.com/sdparklab/Voltide>
- 许可证：MIT，全文如下
- 用在：`ez24/vendors.py` 的大部分协议

```text
MIT License

Copyright (c) 2026 Joko

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Solaar、OpenRazer

罗技的充电状态、雷蛇的电量换算参照 [Solaar](https://github.com/pwr-Solaar/Solaar) 和 [OpenRazer](https://github.com/openrazer/openrazer) 公开的字段定义，没有复制代码。

## Qt for Python（PySide6）

打包版附带 [PySide6](https://doc.qt.io/qtforpython-6/)，以 LGPL-3.0 使用，动态库在 `_internal\PySide6`，可以替换。

## Rust 版（voltring/）

`voltring/src/protocol/` 里的协议由上面的 Python 代码改写成 Rust（2027 年 1 月），来源和许可证不变。

程序里静态链接了 [windows-rs](https://github.com/microsoft/windows-rs)（Microsoft）、[serde_json](https://github.com/serde-rs/json) 及其依赖，均可按 MIT 许可证使用，版权归各自作者，完整列表见 `voltring/Cargo.lock`。
