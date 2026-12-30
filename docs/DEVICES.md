# 支持的设备

VID:PID 是设备的 USB 编号，在程序的设置里能看到。Ctrl+F 搜索型号或编号即可。

读取顺序：**标准 HID → 厂商协议 → XInput → 抓包协议**。前三种是内置的，最后一种是你自己抓包学到的。

标着「实测」的两台由作者用真机验证过。其余按公开的协议资料移植，只用样本报文测试过。读数不对时请[提 issue](https://github.com/Ap0LoG1zE/EZ2.4G/issues)，写上设备型号和 VID:PID。

## 常见型号

### 鼠标

| 设备 | VID:PID | 说明 |
|---|---|---|
| ATK A9 Air | `373B:1278` | 实测 |
| ATK F1 Extreme | `373B:1031` | |
| ATK X1 Ultimate | `373B:101B` `11A7` `103D` | |
| VXE R1 | `373B:10C9` | |
| 达尔优 A950 | `260D:1175` | |
| Imecoo P1 | `3554:FB34` | |
| 迈丛 K7 V2 Ultra+ / V7 Pro | `3837:1014` / `3837:101D` | |
| 迈丛 A5 V3 | `3837:*` | 65 字节 Feature |
| 迈丛 A7 Ultra | `5253:1020`，有线 `5253:0011` | |
| 雷柏 VT3S / VT9 / 组合接收器 | `24AE:1411` / `1414`，有线 `4614` / `1464` | 设备主动上报，只监听 |
| 罗技 HID++ 2.0 | `046D:*` | 支持 `0x1000`、`0x1004` 的型号；只报电压的老型号不支持 |
| 雷蛇 | `1532:*` | 91 字节 Feature |
| EWEADN S9 Pro / A5 Pro | `372E:103D` / `258A:0138` | 充电时不报电量，显示上次的 |
| Keychron M6 | `3434:D030` `D031`，有线 `D03F` | |
| 狼蛛 SC580 SE | `248D:5B5F` | |
| 泰度 TSG809 | `A8A5:*` | |
| CROCIRIS X7 | `36F9:AA20` | |
| AUSDOM G03 Ultra | `363C:FF9F`，有线 `FF9E` | |
| VALKYRIE VK M3 | `249A:5C2F` | |
| ZOWIE EC2-DW | `04A5:800A` | 由电压折算，是估计值 |

### 键盘

| 设备 | VID:PID | 说明 |
|---|---|---|
| 迈丛 Z75S / K99 v2、G75 Pro / G98 V2 | `258A:01BB` / `3554:FA09` / `41E4:2004` | |
| 迈丛 G87 V3 | `3837:1015` | |
| ATK V75 / VGN V98 Pro | `320F:5088`，VGN 有线 `320F:5055` | 共用接收器 ID，自动区分 |
| EWEADN X87 | `0C45:FEFE` | |
| 新盟 M87 | `05AC:024F` | 先确认真实身份再读 |
| ROG Omni 接收器 | `0B05:1ACE` | 同时配了键盘和鼠标时只显示键盘 |

### 耳机

| 设备 | VID:PID | 说明 |
|---|---|---|
| 迈丛 V9 Turbo | `3837:600D` | 实测 |
| 迈丛 V9 Turbo+ / ATK N9V2 | `3837:600A` / `373B:1262` | |
| 西伯利亚 T7 / T7 GT | `36F9:*` | |
| 索尼 INZONE H5 | `054C:0EBF` | |
| ROG Delta II / Pelta | `0B05:1AFA` `1D41` / `1B82` `1B84` | |
| 雷蛇黑鲨 V2 Pro | `1532:0555` | |
| SteelSeries Arctis Nova Pro / Pro X | `1038:12E0` / `12E5` | 只有 8 档 |

### 手柄

| 设备 | VID:PID | 说明 |
|---|---|---|
| 索尼 DualSense / Edge | `054C:0CE6` / `0DF2` | 只支持 USB，每档 10% |
| LEADJOY Saber Plus | `4131:3519` | |
| 飞智 Vader 5 Pro | `37D7:2401` | 只有 6 档；充电时显示上次的 |
| Xbox、8BitDo 等 XInput 手柄 | | 只有四档：5%、20%、50%、100% |

## 从 Octans 移植的型号

雷柏 VT 系列、Scyrox、VXE、CHAOS、RAWM、HECATE、VGN、ROG 键盘、赛睿、HyperX、海盗船、北通、狼蛛、LANGTU、VALKYRIE、飞智等，共 539 个 USB ID，另有 41 个厂商 ID 按整厂通配。都还没有在真机上确认。

### 鼠标

| 设备 | VID | PID |
|---|---|---|
| Rapoo VT0 | `24AE` | `1410`、有线 `4610` |
| Rapoo VT0 MAX | `24AE` | `1420`、有线 `4620` |
| Rapoo VT0 Air MAX | `24AE` | `14A1`、有线 `46A1` |
| Rapoo VT0 MAX Master | `24AE` | `144A`、有线 `464A` |
| Rapoo VT1 | `24AE` | `1415`、有线 `4615` |
| Rapoo VT1 MAX | `24AE` | `1444`、有线 `4644` |
| Rapoo VT1S V2 | `24AE` | `146A`、有线 `466A` |
| Rapoo VT1S MAX V2 | `24AE` | `1B0A`、有线 `4B0A` |
| Rapoo VT2 | `24AE` | `1422`、有线 `4622` |
| Rapoo VT2 V2 | `24AE` | `1468`、有线 `4668` |
| Rapoo VT2 MAX | `24AE` | `1423`、有线 `4623` |
| Rapoo VT2 MAX V2 | `24AE` | `1B09`、有线 `4B09` |
| Rapoo VT2 MAX Master V2 | `24AE` | `1475`、有线 `4675` |
| Rapoo VT2 RT V2 | `24AE` | `1B20`、有线 `4B20` |
| Rapoo VT2K MAX | `24AE` | `14A4`、有线 `46A4` |
| Rapoo VT2 Air MAX V2 | `24AE` | `1B12`、有线 `4B12` |
| Rapoo VT2S Air MAX V2 | `24AE` | `1B13`、有线 `4B13` |
| Rapoo VT2S V2 | `24AE` | `145D`、有线 `465D` |
| Rapoo VT2S MAX V2 | `24AE` | `1B04`、有线 `4B04` |
| Rapoo VT2S MAX Master V2 | `24AE` | `1476`、有线 `4676` |
| Rapoo VT3 | `24AE` | `1412`、有线 `4612` |
| Rapoo VT3 V2 | `24AE` | `1462`、有线 `4662` |
| Rapoo VT3 Pro V2 | `24AE` | `14A5`、有线 `46A5` |
| Rapoo VT3 MAX | `24AE` | `1417`、有线 `4617` |
| Rapoo VT3 MAX V2 | `24AE` | `1B06`、有线 `4B06` |
| Rapoo VT3 MAX Master V2 | `24AE` | `146D`、有线 `466D` |
| Rapoo VT3 Air MAX V2 | `24AE` | `1B0C`、有线 `4B0C` |
| Rapoo VT3S | `24AE` | 有线 `4611` |
| Rapoo VT3S V2 | `24AE` | 有线 `4664` |
| Rapoo VT3S Pro V2 | `24AE` | `14A6`、有线 `46A6` |
| Rapoo VT3S MAX | `24AE` | `1421`、有线 `4621` |
| Rapoo VT3S MAX V2 | `24AE` | `1B07`、有线 `4B07` |
| Rapoo VT3S MAX Master | `24AE` | `144B`、有线 `464B` |
| Rapoo VT3S MAX Master V2 | `24AE` | `146E`、有线 `466E` |
| Rapoo VT3S Air MAX | `24AE` | `14A2`、有线 `46A2` |
| Rapoo VT3S Air MAX V2 | `24AE` | `1B0D`、有线 `4B0D` |
| Rapoo VT4 V2 | `24AE` | `145B`、有线 `465B` |
| Rapoo VT4 MAX V2 | `24AE` | `1B03`、有线 `4B03` |
| Rapoo VT4 MAX Master V2 | `24AE` | `1477`、有线 `4677` |
| Rapoo VT4 Air MAX V2 | `24AE` | `1B14`、有线 `4B14` |
| Rapoo VT6 | `24AE` | `1451`、有线 `4651` |
| Rapoo VT6 MAX | `24AE` | `1452`、有线 `4652` |
| Rapoo VT7 | `24AE` | `1413`、有线 `4613` |
| Rapoo VT7 V2 | `24AE` | `1460`、有线 `4660` |
| Rapoo VT7 Pro V2 | `24AE` | `14A7`、有线 `46A7` |
| Rapoo VT7 MAX | `24AE` | `1416`、有线 `4616` |
| Rapoo VT7 MAX V2 | `24AE` | `1B05`、有线 `4B05` |
| Rapoo VT7 MAX Master V2 | `24AE` | `1470`、有线 `4670` |
| Rapoo VT7 Air MAX V2 | `24AE` | `1B0E`、有线 `4B0E` |
| Rapoo VT7S V2 | `24AE` | `1459`、有线 `4659` |
| Rapoo VT7S Pro V2 | `24AE` | `14A8`、有线 `46A8` |
| Rapoo VT7S MAX V2 | `24AE` | `1B02`、有线 `4B02` |
| Rapoo VT7S MAX Master V2 | `24AE` | `1471`、有线 `4671` |
| Rapoo VT7S Air MAX V2 | `24AE` | `1B0F`、有线 `4B0F` |
| Rapoo VT8 V2 | `24AE` | `146C`、有线 `466C` |
| Rapoo VT8 MAX V2 | `24AE` | `1B0B`、有线 `4B0B` |
| Rapoo VT8 MAX Master V2 | `24AE` | `1478`、有线 `4678` |
| Rapoo VT8 Air MAX V2 | `24AE` | `1B15`、有线 `4B15` |
| Rapoo VT9 V2 | `24AE` | `1466`、有线 `4666` |
| Rapoo VT9 Pro V2 | `24AE` | `14A9`、有线 `46A9` |
| Rapoo VT9 MAX | `24AE` | `1418`、有线 `4618` |
| Rapoo VT9 MAX V2 | `24AE` | `1B08`、有线 `4B08` |
| Rapoo VT9 MAX Master V2 | `24AE` | `1473`、有线 `4673` |
| Rapoo VT9 Air MAX V2 | `24AE` | `1B10`、有线 `4B10` |
| Rapoo VT9S V2 | `24AE` | `1453`、有线 `4653` |
| Rapoo VT9S Pro V2 | `24AE` | `14AA`、有线 `46AA` |
| Rapoo VT9S MAX V2 | `24AE` | `1B01`、有线 `4B01` |
| Rapoo VT9S MAX Master V2 | `24AE` | `1474`、有线 `4674` |
| Rapoo VT9S Air MAX V2 | `24AE` | `1B11`、有线 `4B11` |
| Scyrox | `3554` | `F5F4` `F5F7`、有线 `F5F6` |
| Kysona Chimera V2 | `3554` | `F512` |
| Compx 8K | `3554` | `F527` |
| VXE R1 | `3554` | `F58A` `F58E` |
| VXE R1 4K | `3554` | `F58D` |
| VXE | `3554` | `FB12` |
| VXE R1 Pro / Pro Max | `3554` | 有线 `F58C` |
| VXE R1 / SE / SE+ | `3554` | 有线 `F58F` |
| ATK F1 | `3554` | `F503` `F50B` |
| ATK F1 4K | `3554` | `F505` |
| ATK F1 Pro | `3554` | 有线 `F502` |
| ATK F1 Pro Max / MOBA | `3554` | 有线 `F506` |
| ATK F1S | `3554` | 有线 `F50A` |
| VXE R1 | `373B` | `1085`、有线 `1271` |
| VXE R1 Pro | `373B` | 有线 `1272` |
| VXE R1 Pro Max | `373B` | 有线 `1273` |
| Pulsar X2 / Xlite | `25A7` | `FA7C`、有线 `FA7B` |
| VXE R1 | `3537` | `2106` |
| HECATE G3M Pro | `35BB` | `D3FB`、有线 `D3FC` |
| HECATE G3M Ultra | `35BB` | `D019`、有线 `D018` |
| HECATE G5M Pro | `35BB` | `D013` `D00B`、有线 `D012` |
| HECATE G5M Ultra | `35BB` | `D017`、有线 `D016` |
| HECATE G2M Pro | `35BB` | `D011`、有线 `D010` |
| HECATE | `35BB` | 有线 `D3FA` `D3FD` |
| VGN F1 V2 SE+ | `391D` | `1A32`、有线 `1038` |
| ATK 8K | `373B` | `1303` |
| ATK F1 V3 ※ | `373B` | 有线 `132A` |
| Scyrox V12L | `395A` | `0004`、有线 `0003` |
| Scyrox V12M | `395A` | `0006`、有线 `0005` |
| Scyrox V12L Ultra | `395A` | `0008`、有线 `0007` |
| Scyrox V12M Ultra | `395A` | `000A`、有线 `0009` |
| Scyrox V6S | `395A` | `000C`、有线 `000B` |
| Scyrox V8s | `395A` | `000E`、有线 `000D` |
| Scyrox V10 | `395A` | `0010`、有线 `000F` |
| Scyrox LX08 | `395A` | `0012`、有线 `0011` |
| ATK Phantom | `373B` | `124F` `12F5` |
| ATK 8K L1 | `373B` | `1155` |
| ATK Zero | `373B` | 有线 `1154` |
| CHAOS M1 | `1915` | `520C` `520B`、有线 `521C` |
| CHAOS M1 Pro | `1915` | `530C` `530B`、有线 `531C` |
| CHAOS M2 Pro | `1915` | `540C` `540B`、有线 `541C` |
| CHAOS M3 Pro | `1915` | `550C` `550B`、有线 `551C` |
| RAWM SA-MH01 | `1915` | `232A`、有线 `232C` |
| RAWM | `1915` | `232B` `2328` `2335` `2336` `233B` `233C` `2346` `2347` `234B`、有线 `2348` `2349` `2352` |
| Delux M618XSD | `320F` | `221D` |
| Delux M900 Pro+ | `320F` | `2260`、有线 `226D` |
| Delux M800 / M600 Ultra | `320F` | `225B`、有线 `225A` |
| Delux M700 Pro+ | `320F` | 有线 `2271` |
| Delux M800 Ultra | `320F` | 有线 `2289` |
| Redragon M999 | `320F` | `226F` |
| AULA X9 Ultra | `320F` | `22A0` |
| Delux M618XSD | `248A` | `5B50` |
| Delux M618XSD | `0C45` | `1007` |
| HECATE G3M Pro | `320F` | `7062` `7063` `706A` `706F` |
| HECATE G4M Pro | `320F` | `7064` `7065` `706B` `706E` |
| Akko 8K | `38EE` | `000F` |
| Akko V9 Dash Pro | `38EE` | `000C` |
| VGN Dragonfly 3 SE | `3837` | `4042` |
| EWEADN X23 Pro | `A8A4` | 有线 `2255` |
| VGN F1 V2 Pro | `391D` | `1A14`、有线 `1017` |
| VGN Y2 V2 Pro | `391D` | `1A09`、有线 `100A` |
| VGN Y2 V2 Plus | `391D` | `1A0A`、有线 `100B` |
| Glorious Model O | `258A` | `2022` |
| ThundeRobot X7s Pro | `3973` | `0210` `0211` |
| ThundeRobot X7s Ultra | `3973` | `0214` `0215` |
| LUNA33 EVO | `373E` | `0084`、有线 `0054` |
| LUNA33 | `373E` | `0033`、有线 `0032` |
| Oyrein PONG ZERO | `373E` | `0086`、有线 `0085` |
| VGN Falcon 3 Extreme+ | `391D` | `1A29`、有线 `1037` |
| VGN Falcon 3 Extreme | `391D` | `1A2A`、有线 `102E` |
| VGN F1 V2 Extreme | `391D` | `1A18`、有线 `101B` |
| Machenike L8 MAX | `369B` | `0123` `0044`、有线 `0043` |
| ThundeRobot ML9 mini | `369B` | `00F3` `0114` |
| ThundeRobot ML903 | `369B` | `0024`、有线 `0023` |
| ThundeRobot X7s Pro Max | `3973` | `0212` `0213` |
| CROCIRIS X7 | `36F9` | 有线 `AA10` |
| CROCIRIS X7S | `36F9` | `AA22`、有线 `AA21` |
| CROCIRIS X7 Pro Max | `36F9` | 有线 `AA23` |
| CROCIRIS X7 Ultra Max | `36F9` | 有线 `AA25` |
| EWEADN S9 ※ | `372E` | `1026` `1033` `1055` |
| EWEADN S9 Pro | `372E` | 有线 `1029` |
| EWEADN S9 Ultra | `372E` | 有线 `1027` |
| EWEADN S9 Max | `372E` | 有线 `105E` |
| EWEADN S9 Ultra+ | `372E` | 有线 `108D` |
| SteelSeries Rival 3 Wireless | `1038` | `1830` |
| SteelSeries Rival 3 Gen 2 | `1038` | `1872` |
| HyperX Haste 2 | `03F0` | `0D97` `0F98` |
| Corsair Dark Core Pro SE | `1B1C` | `1B7F` |
| Corsair M75 Wireless | `1B1C` | `1BDC` |
| AULA SC900 Pro ※ | `093A` | `522C` |
| INCOTT ※ | `093A` | `522C`、有线 `622C` |
| INCOTT G24 ※ | `093A` | `522C`、有线 `622C` |
| Lingbao M9 ※ | `093A` | `522C`、有线 `622C` |
| Lingbao M9 | `379A` | `0CF0`、有线 `0CEF` |
| Lingbao M9 | `248A` | `5B4A`、有线 `5B49` |
| Attack Shark G3 Pro ※ | `1D57` | 有线 `212C` |
| Inphic | `1D57` | `FA65` |
| Attack Shark | `1D57` | `FA60` |
| Attack Shark X6 | `1D57` | `FA62`、有线 `FA56` |
| Attack Shark X11 | `1D57` | 有线 `FA55` |
| Attack Shark X3 | `1D57` | 有线 `FA50` |
| Attack Shark R1 | `1D57` | 有线 `FA61` |
| Machenike L7 ※ | `248A` | `FF4C`、有线 `FF4E` |
| Lenovo Legion M6X Pro ※ | `17EF` | `61B7` `61B8` |
| HP Engineer 1 ※ | `276D` | `3507` |
| Arbiter Studio Akitsu | `373E` | `000A`、有线 `0009` |
| Arbiter Studio Akitsu 3950 | `373E` | `0039`、有线 `0038` |
| Arbiter Studio Akitsu Medium | `373E` | `0067`、有线 `0066` |
| Dareu A950 / A955 | `260D` | `1074` |
| Dareu A955 | `260D` | 有线 `1097` |
| Dareu A950 | `260D` | 有线 `1084` |
| Endgame Gear XM2we | `3367` | `1961` |
| Cherry XTRFY | `046A` | `0330` |
| ATK A9 Pro | `373B` | 有线 `112D` |
| ATK U2 Pro | `373B` | 有线 `10EC` |
| ATK X1 | `373B` | 有线 `10D8` |
| ATK A9 Pro Max | `373B` | 有线 `1147` |
| VALKYRIE VK M3 Pro | `374A` | `A316`、有线 `A315` |
| VALKYRIE VK M3 | `374A` | `A313`、有线 `A312` |
| ROG Harpe Ace Mini | `0B05` | 有线 `1B63` |
| VALKYRIE VK M3 Basic | `374A` | `0331` |
| VALKYRIE M1 | `3151` | `4026` |
| VGN F1 V2 Pro Max | `391D` | `1A13`、有线 `1015` |

### 键盘

| 设备 | VID | PID |
|---|---|---|
| AJAZZ AK992 | `320F` | `50C3` |
| VGN N87 | `A8A4` | 有线 `2355` |
| MCHOSE G87 V2 | `3837` | `201B` |
| RK / KZZI | `258A` | `0150` |
| KZZI K75 V2 | `258A` | `0233` |
| VGN V98 Pro V3 | `258A` | `024F` `027F` |
| VGN V87 V2 | `258A` | `027B` |
| Bytech | `379A` | `A002` `A006` `A009` |
| VGN N75 V2 | `391D` | `2A01` |
| VGN V108 | `391D` | `2A02` |
| MCHOSE G87 V3 | `3837` | 有线 `2029` |
| MCHOSE K87 V3 | `3837` | 有线 `2023` |
| MCHOSE G98 V3 | `3837` | 有线 `2025` |
| RK R87 Pro V2 | `19F5` | `8F0B` |
| MCHOSE GLW | `3837` | `3033` |
| MCHOSE K87S | `3837` | 有线 `200E` |
| MCHOSE K99 V3 | `3837` | 有线 `2020` |
| MCHOSE G75 / G87 V2 | `3837` | 有线 `2021` |
| Cherry MX 3.0S | `046A` | `00EA`、有线 `00E3` |
| Cherry MX 8.3 TKL | `046A` | `01DB` `01DA` |
| KZZI | `320F` | `22FB` `22FC` `22FD` `22FE` |
| ATK A87 Ultra | `373B` | `1242`、有线 `1241` |
| ATK A98 Ultra | `373B` | `1244`、有线 `1243` |
| ATK V75X Ultra | `373B` | `124B`、有线 `1247` |
| ROG Strix Scope RX TKL | `0B05` | `1A07` |
| ROG Claymore II | `0B05` | `196B` |
| ROG Strix Scope II 96 | `0B05` | `1AAE` |
| ROG Strix Scope II 96 RX | `0B05` | `1B78` |
| ROG Azoth | `0B05` | `1A85`、有线 `1A83` |
| ROG Azoth Extreme | `0B05` | `1B3F` |
| ROG Azoth Extreme SE | `0B05` | `1CEF` |
| ROG Azoth X | `0B05` | `1C25`、有线 `1C24` |
| ROG Falchion | `0B05` | `193E`、有线 `193C` |
| ROG Falchion RX | `0B05` | `1B04` |
| SteelSeries Apex Pro TKL | `1038` | `1644` |
| SteelSeries Apex Pro Mini | `1038` | `1624` |
| Corsair K65 Plus Wireless | `1B1C` | `2B07` |
| AULA F87 Pro V2 ※ | `0C45` | `FEFE` |
| AULA ※ | `0C45` | `FEFE` |
| GANSS GS3075T ※ | `0C45` | `FEFE` |
| EWEADN Smart875 ※ | `0C45` | `FEFE`、有线 `8006` |
| LANGTU T87 ※ | `0C45` | `FEFE`、有线 `8006` |
| LANGTU T87 Ultra ※ | `0C45` | `FEFC`、有线 `80A1` |
| AULA F75 Master ※ | `0C45` | `FEF9` |
| WEIKAV NUT75 ※ | `0C45` | `FEF9` |
| 1STPLAYER NEO108 V2 ※ | `0C45` | `FEF9` |
| LANGTU LT95 V2 ※ | `0C45` | 有线 `8006` |
| LANGTU T88 ※ | `05AC` | `024F` |
| LANGTU LT95 / LT75 ※ | `05AC` | `024F` |
| LANGTU F88 ※ | `0C45` | `FEFE`、有线 `8006` |
| LANGTU LT75 ※ | `05AC` | 有线 `024F` |
| LANGTU LT95 / LT75 Pro ※ | `0C45` | 有线 `8009` |
| GANSS GS3104T Pro ※ | `05AC` | `024F`、有线 `024F` |
| GANSS GS3108T Pro ※ | `05AC` | `024F` |
| GANSS XS75T / XS98T ※ | `05AC` | `024F` |
| AULA F98 Pro V3 ※ | `05AC` | `024F` |
| AULA F98 Pro V3 ※ | `0C45` | 有线 `800A` |
| VALKYRIE VK75 / VK99 ※ | `05AC` | `024F`、有线 `024F` |
| VALKYRIE ※ | `05AC` | `024F` |
| VALKYRIE VK75 ※ | `0C45` | `FEFE` |
| Red Square Alumix TKL ※ | `342D` | `E411` |
| AULA Neos75 ※ | `6D66` | `8572` |
| AULA Neos75 ※ | `1EA7` | 有线 `4884` |
| 8BitDo Retro 87 ※ | `2DC8` | `202E`、有线 `2028` |
| MelGeek MADE90 ※ | `3854` | `0303` |
| WOB Rainy S1 | `3151` | `5043` |
| ilovbee B75 Pro / VK87 | `3151` | `504E` |
| MonsGeek | `3151` | `4011` |
| Akko Air 01 | `3151` | `5006` |

### 耳机

| 设备 | VID | PID |
|---|---|---|
| MCHOSE X9 | `3837` | `6045` |
| iKF V11 Pro | `38B1` | `3412` |
| iKF V11 Pro | `20F8` | `A962` `A963` `A964` |
| iKF V11 Pro | `046A` | `01ED` |
| FIFINE HT6 | `3142` | `00C3` |
| MCHOSE R9 | `3837` | `6013` |
| MCHOSE V9 Pro 2 | `3837` | `6011` |
| SteelSeries Arctis Nova 5 | `1038` | `2232` |
| SteelSeries Arctis Nova 5X | `1038` | `2253` |
| SteelSeries Arctis Nova 3P | `1038` | `2269` |
| SteelSeries Arctis Nova 3X | `1038` | `226D` |
| SteelSeries Arctis 7+ | `1038` | `220E` `2212` `2216` `2236` |
| SteelSeries Arctis 1 | `1038` | `12B3` `12B6` |
| SteelSeries Arctis 7X | `1038` | `12D7` |
| SteelSeries Arctis 7P | `1038` | `12D5` |
| SteelSeries Arctis 7 | `1038` | `12AD` `1260` |
| SteelSeries Arctis Pro | `1038` | `1252` |
| SteelSeries Arctis 9 | `1038` | `12C2` |
| SteelSeries Arctis Pro Wireless | `1038` | `1290` |
| SteelSeries GameBuds | `1038` | `230A` `2317` |
| SteelSeries Arctis Nova Elite | `1038` | `2244` |
| HyperX Cloud II | `03F0` | `0696` `018B` |
| HyperX Cloud III | `03F0` | `05B7` `0C9D` `0FCC` |
| HyperX Cloud II Core | `03F0` | `0995` `0795` |
| HyperX Cloud III S | `03F0` | `02CC` `06BE` |
| HyperX Cloud Flight 2 | `03F0` | `0AC1` |
| HyperX Cloud Alpha 2 | `03F0` | `08BE` |
| HyperX Cloud Alpha Wireless | `03F0` | `098D` |
| HyperX Cloud II Wireless | `0951` | `1718` |
| HyperX Cloud Flight | `0951` | `16C4` `1723` |
| Corsair Void v2 | `1B1C` | `2A08` |
| Corsair Virtuoso Max | `1B1C` | `2A02` |
| Corsair HS80 Max | `1B1C` | `0A97` |
| Corsair HS80 | `1B1C` | 有线 `0A69` |
| Corsair Virtuoso SE | `1B1C` | `0A40` `0A3E`、有线 `0A3D` |
| Corsair Virtuoso XT | `1B1C` | `0A64`、有线 `0A62` |
| Razer BlackShark V2 Pro | `1532` | `0556` |
| Razer Barracuda Pro | `1532` | `053A` |
| Razer Barracuda X | `1532` | `0536` |
| Razer BlackShark | `1532` | `0583` |
| Razer BlackShark V3 | `1532` | `057A` |
| HECATE G5 MAX | `35BB` | `A00B` `A211` |
| HECATE G5 MAX V2 | `35BB` | `A23F` `A23E` |
| HECATE G5 MAX Dock | `35BB` | `A228` `A229` |
| HECATE G4 MAX Dock | `35BB` | `A22D` `A22C` |
| HECATE G3 MAX | `35BB` | `A226` `A225` |
| HECATE G3 MAX Dock | `35BB` | `A22B` `A22A` |
| HECATE G3 | `35BB` | `A220` `A21F` |
| HECATE G2 MAX | `35BB` | `A239` `A238` |
| HECATE G2 MAX Standard | `35BB` | `A24A` `A249` |
| HECATE V5 MAX Dock | `35BB` | `A233` `A232` |
| HECATE V3 MAX Dock | `35BB` | `A235` `A234` |
| HECATE AIR3 | `35BB` | `A213` |
| Logitech PRO X 2 LIGHTSPEED ※ | `046D` | `0AF7` |
| Dareu A3 ※ | `260D` | `2038` |
| ZhuAudio ZG4 ※ | `3654` | `5055` |
| ROSE FIRST ANGEL ※ | `38FF` | `0001` |
| XIBERIA K03S ※ | `10D6` | `4801` |
| XIBERIA K03S ※ | `36F9` | `F016` |
| XIBERIA K03S 7.1 ※ | `36F9` | `C001` |
| AULA A7 Pro ※ | `38A6` | `0001` |
| MCHOSE V9 / S9 Pro | `291D` | `385D` |
| iKF V11 Pro 2.0 | `38B1` | `3419` |
| Sony INZONE Buds | `054C` | `0EC2` |
| Sony INZONE H9 II | `054C` | `0FA8` |

### 手柄

| 设备 | VID | PID |
|---|---|---|
| Beitong KP40A | `20BC` | `5127` |
| Beitong KP40 | `20BC` | `5146` `5155` `515E` `516A`、有线 `5145` `5154` `515D` `5169` |
| Beitong KP40D | `20BC` | `515C` `5164` `5166`、有线 `515B` `5163` `5165` |
| GameSir Cyclone 2 | `3537` | `100B` `102A`、有线 `1053` `101D` |
| GameSir G7 Pro 8K | `3537` | `10C8` |
| GameSir G7 Pro | `3537` | `6701` |
| DualShock 4 | `054C` | `0BA0`、有线 `05C4` `09CC` |
| Flydigi Apex 5 | `37D7` | `2501` |
| Flydigi Apex 6 | `37D7` | `2502` |
| Flydigi ※ | `04B4` | `2410` `2411` `2412` `2413` `2414` `2415` |
| Flydigi ※ | `04B5` | `2410` `2411` `2412` `2413` `2414` `2415` |

※ 几家共用同一个 ID，产品名对得上才会读。

## 整厂通配

没有专用协议时才用，而且接口要对得上。读到过一次电量之前仍显示“未知设备”，可以照常去学习协议。

| 厂商 | VID | 类别 |
|---|---|---|
| WLmouse | `36A7` | 鼠标 |
| G-Wolves | `33E4` | 鼠标 |
| LAMZU | `373E` `37B0` | 鼠标 |
| MCHOSE A5 Pro Max | `2023` | 鼠标 |
| Pulsar | `3710` | 鼠标 |
| Hitscan Hyperlight | `3770` | 鼠标 |
| Compx | `3554` | 鼠标 |
| Dareu | `260D` | 鼠标 |
| i-Rocks | `14A5` | 鼠标 |
| ATK / VXE | `373B` | 鼠标 |
| Rapoo | `24AE` | 鼠标 |
| Bloody 8K | `1956` | 鼠标 |
| Machenike / ThundeRobot | `369B` | 鼠标 |
| CROCIRIS | `36F9` | 鼠标 |
| VAXEE / ZYGEN | `3057` | 鼠标 |
| VALKYRIE | `374A` | 鼠标 |
| VGN | `391D` | 鼠标 |
| ROG ※ | `0B05` | 鼠标 |
| SteelSeries Aerox ※ | `1038` | 鼠标 |
| Akko / MonsGeek | `3151` `38EE` | 按产品名判断 |
| VALKYRIE | `374A` | 按产品名判断 |
| DURGOD | `25AA` | 键盘 |
| DURGOD ※ | `3151` `342D` `347A` `374A` `3794` `25A7` | 键盘 |
| ROG ※ | `0B05` | 键盘 |
| Cherry | `046A` | 键盘 |
| ATK / VXE | `373B` | 键盘 |
| MCHOSE | `3837` | 键盘 |
| MCHOSE / VGN | `3837` `391D` | 键盘 |
| AULA | `38A6` | 键盘 |
| AULA ※ | `320F` `372E` | 键盘 |
| SteelSeries Arctis Nova 7 ※ | `1038` | 耳机 |
| HyperX | `03F0` `0951` | 耳机 |
| Corsair Void Elite | `1B1C` | 耳机 |
| Corsair | `1B1C` | 按产品名判断 |
| Sony INZONE | `054C` | 耳机 |
| MCHOSE | `3837` `291D` `41E4` | 耳机 |
| iKF | `38B1` | 耳机 |
| Flydigi | `37D7` | 手柄 |
| Beitong | `20BC` | 手柄 |

## 只监听的接收器

`3554:FA09` 是很多键盘共用的接收器。其中厂商名为 CX、SIN 的和惠普 GT98 收到查询会闪灯或断连，所以只监听它们主动上报的电量，不写入。
