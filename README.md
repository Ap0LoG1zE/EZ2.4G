# EZ2.4G

在 Windows 托盘里显示 2.4G 无线鼠标、键盘、耳机和手柄的电量，不用开着厂商软件。

![浮层：每台设备一个电量圆环](docs/flyout.png)

托盘里每台设备也有一个小圆环：

![托盘圆环](docs/tray.png)

## 下载

到 [Releases](https://github.com/Ap0LoG1zE/EZ2.4G/releases/latest) 下载 `EZ2.4G-v1.2.0.zip`，解压后运行 `2.4G.exe`。旁边的 `_internal` 文件夹要一起保留。

- 需要 Windows 10/11 x64
- 程序没有签名，SmartScreen 拦截时点「更多信息 → 仍要运行」

### Rust 版：Voltring

同一个工具的 Rust 重写版，单个 exe，约 1 MB，只有托盘时约占 2.4 MB 内存。到 [voltring-v0.1.0](https://github.com/Ap0LoG1zE/EZ2.4G/releases/tag/voltring-v0.1.0) 下载 `Voltring.exe`，说明见 [voltring/README.md](voltring/README.md)。它没有抓包学习功能；两个版本不要同时运行。

## 使用

1. 运行后插入无线接收器，浮层会询问是否添加。接收器已经插着的话，拔插一次。
2. 左键点托盘圆环刷新，右键打开浮层。
3. 浮层右侧的「⋯」是设置：开机自启、刷新间隔、改名、改图标、删除设备、退出。

| 看到的样子 | 含义 |
|---|---|
| 圆环变淡 | 设备在休眠或没连上，显示的是上次的电量 |
| 名字前有闪电 | 正在充电 |
| 蓝色的名字 | 还不认识这台设备，点名字可以[教它读电量](#教它读新设备) |

鼠标停在圆环上可以看到完整名字、电量数字和更新时间。

## 支持哪些设备

内置了 ATK、迈丛、VXE、VGN、雷柏、罗技、雷蛇、赛睿、HyperX、海盗船、ROG、狼蛛、达尔优、西伯利亚等品牌的协议，也支持标准 HID 电量和 XInput 手柄。

**完整型号见 [docs/DEVICES.md](docs/DEVICES.md)。**

作者只有 ATK A9 Air 和迈丛 V9 Turbo，其余型号按公开资料移植，还没有在真机上确认。能用或读数不对，都欢迎[提 issue](https://github.com/Ap0LoG1zE/EZ2.4G/issues) 告诉我。

## 教它读新设备

需要先装 [USBPcap](https://desowin.org/usbpcap/) 并重启电脑。

1. 彻底退出厂商软件，包括托盘图标
2. 在浮层里点蓝色的设备名，再点「开始抓包」，允许管理员权限
3. 打开厂商软件，等它显示电量
4. 点「停止」，填入那个电量

程序会找出哪个字节是电量，再向设备重新问一次，读回同样的数字才保存。如果有不止一个可能，会请你等电量变化后再抓一次。

| 提示 | 处理 |
|---|---|
| 驱动还没有生效 | 装完 USBPcap 要重启一次电脑 |
| 没有找到这个接收器 | 直接插在电脑上，抓包时拔插一次 |
| 没有抓到通信 | 先彻底退出厂商软件，开始抓包后再打开 |
| 设备没有应答 | 动一下设备唤醒它，再点「确定」 |

还是不行，就点「导出诊断」，把文件附在 issue 里。加密的协议学不会。

抓包时只留下这台设备的请求和回复。鼠标移动、按键、声音和其他设备的数据不会写入硬盘，抓到的内容用完即删。

## 从源码运行

需要 Python 3.10 以上。

```bat
pip install -r requirements.txt
python my_devices.py
```

| 参数 | 作用 |
|---|---|
| （无） | 常驻托盘 |
| `--once` | 读一次电量并打印 |
| `--list` | 列出 HID 接口 |
| `--panel` | 只打开浮层 |
| `--startup` | 开机自启用：先只跑托盘，系统空闲后再加载界面 |
| `--install` | 创建开机自启和桌面入口 |

打包：

```bat
pip install pyinstaller
pyinstaller 2.4G.spec
```

结果在 `dist\2.4G`。

## 代码结构

| 文件 | 内容 |
|---|---|
| `my_devices.py` | 入口 |
| `ez24/app.py` | 刷新、热插拔、启动流程、命令行 |
| `ez24/backend.py` | HID 读取、配置、开机自启 |
| `ez24/vendors.py` | 厂商协议和读取流程 |
| `ez24/octans.py` | 从 Octans 移植的协议 |
| `ez24/capture.py` `usbcap.py` `learn.py` | 抓包、过滤、找出电量字节 |
| `ez24/tray.py` | 托盘图标（Win32） |
| `ez24/ui.py` `acrylic.py` | 浮层界面（Qt）和亚克力背景 |

配置在 `%APPDATA%\BatteryTray\config.json`。

## 许可证和致谢

以 [GPL-3.0](LICENSE) 发布。v1.1.0 及更早的版本仍是 MIT。

协议主要来自 [Octans](https://github.com/s0ng1v/Octans) 和 [Voltide](https://github.com/sdparklab/Voltide)，部分字段定义参照 [Solaar](https://github.com/pwr-Solaar/Solaar) 和 [OpenRazer](https://github.com/openrazer/openrazer)。各项目的许可证见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
