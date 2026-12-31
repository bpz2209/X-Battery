# ESC66 66 键键盘（HFD801KJC / 05AC:024F）适配

本 fork 在 X-Battery 的同一份源码中加入 ESC66 有线键盘识别、灯光/逐键 RGB/改键控制、中文图形控制台和上游自动同步。

## 已逆向并验证的协议事实

样本：`ESC66 Driver (1).exe`，SHA-256 `508B188FA415ABFFECE9C6FC9B17FA983269EBC4D7D6AE6C48E808A4602375A7`，Inno Setup 6.1.0 安装包。解包后真实配置程序为 `DeviceDriver.exe`（SHA-256 `65982A71…A51EB0`），界面库 `mui.dll`，布局 `KeyboardLayout.xml`（66 个物理键），固件升级工具文件名含 `米乐068_67键_三模_RGB_V1.00_HFD801KJC_20220923`。

- **无线接收器**（拔出数据线时）是另一条枚举路径：`05AC:024F`，Product `USB Dongle`，厂商定义接口 `FFB5:0001`，8 字节输入/输出、无 Feature。它不提供本工具的 65 字节配置 Feature，不能当作配置通道。
- **有线模式**（接 USB 数据线）暴露 `MI_00`：Usage Page `0x0001` / Usage `0x0006`，HID Feature Report 65 字节（Windows 缓冲首字节为 Report ID 0，线上为 64 字节 payload），Product String `USB DEVICE`、Manufacturer `hfd.cn`。配置打开需要 `GENERIC_WRITE`（请求 `GENERIC_READ` 会得到 Win32 错误 5）。
- 配置不是中断 OUT，而是 `IOCTL_HID_SET_FEATURE` (`0xB0191`) + `IOCTL_HID_GET_FEATURE` (`0xB0192`)；每次写入后固件返回 ACK/回显，命令之间需要约 10–20 ms。
- 厂商工具启动握手：`04 18`、`04 17 01 00 00 00 00 00 01`、64 字节 `00…AA55`、`04 02`、`04 13 00 00 00 00 00 00 00 01`、`04 F0`。`04 18/04 02/04 F0` 也可用于恢复正常事务状态。

### 灯光

从厂商有线工具交互抓到的完整 64 字节 payload（去掉 Windows Report ID 0）：

```
[0] mode: 0=关闭背光, 1..19=厂商 UI 顺序的 19 种灯效
[1..3] R,G,B
[8] colorful/随机颜色: 0/1
[9] brightness = UI 值(0..15) + 1
[10] speed = UI 值(0..10) + 1
[11] direction: 0/1
[14..15] AA 55
```

例如静态恒亮、UI 亮度 15、速度 10、随机颜色开、红色：`01 FF 00 00 00 00 00 00 00 01 10 0B 00 00 00 AA 55`。关闭背光时厂商发送 `00 00 00 00 00 00 00 00 00 01 01 00 00 00 AA 55`。该帧是 ESC66 厂商工具实际使用并已在本机测试的路径。

### 逐键 RGB 与改键

ESC66 固件与公开的 HFD801KJC 逆向工作（GMK67、F108 Pro）一致：

- `04 F5 … byte[9]=09` 读取 144 槽 RGB 表；第一次 GET 返回第 0 块，后续裸 GET_FEATURE 自动前进 64 字节，共 9 块 = 576 字节。每槽 `[key_index, R, G, B]`；未使用/当前灯效不支持的槽可能返回全 0 或 `97 97 97`。
- 逐键 RGB 写入：`00×64` → `04 18` → `04 23 … byte[8]=09` → 9×64 字节表（尾两字节 `AA 55`）→ `04 02` → `04 F0`。不额外发送第二个 AA55 包；ESC66 上额外包会使固件事务状态挂起。
- 键位写入：Top 层 `04 11`、Fn 层 `04 27`，同样 9 块 576 字节表，槽 `key_index*4` 为 `[action, p1, p2, p3]`；全 0 表示默认。动作 `0x02 mod usage 0` 为普通键/组合键，`0x03 consumer 0 0` 为多媒体键。
- 公开协议参考：<https://github.com/NgBaoToan/gmk67-linux>、<https://github.com/M0odPP/gmk67_devicesdriver_open>、<https://github.com/parsiya/f108-pro/tree/main/ai-docs>。这些是协议背景，不是 ESC66 实机验证的替代；ESC66 的灯光短帧、65 字节报告和无额外 trailer 的事务序列由本机厂商抓包与设备测试确认。

## 已实现的功能

| 功能 | 入口 | 状态 |
| --- | --- | --- |
| 主程序识别 ESC66 有线键盘 | `x-battery.exe devices` | 已在本机枚举，显示 `ESC66 66键键盘`；有线模式不伪造电量 |
| 19 种灯效 + 关闭背光 | `esc66 lighting` / 图形“灯光”页 | 厂商真实短帧；已在本机读写 |
| 亮度 0–15、速度 0–10、方向、RGB、随机颜色 | 同上 | 写入字段来自厂商抓包 |
| 逐键 RGB（66 物理键 / 144 槽表） | `esc66 colors` / 图形“逐键 RGB”页 | 读取已在实机验证；写入使用 HFD 表协议并保留未选槽 |
| Top / Fn 改键：普通键、修饰键、多媒体键 | `esc66 remap` / 图形“改键”页 | 整表提交并本地留档；写入序列按已公开的 HFD 硬件验证路径，并针对 ESC66 去掉了额外 trailer |
| 清空单键 / 清空整层 | `esc66 remap --to default`、`esc66 remap-reset` | 同上 |
| 预设导出 / 导入并应用 | `esc66 profile save|apply` / 图形“档案”页 | JSON 含灯效、两层改键、逐键颜色覆盖 |
| 原始协议调试 | `esc66 raw <HEX>` | 64 字节 payload，用于继续扩展 |
| 宏表 | `esc66 macros` | **未开放写入**：公开协议存在，但 ESC66 固件版本未实机验证；避免写入不可恢复宏表 |

键盘不提供灯效/键位寄存器的通用读回（`04 F5` 是 LED 表实时窗口，且当前非自定义灯效时可能为全 0）。因此工具以本地档案记录灯效与改键；`04 F5` 可读回当前逐键颜色。换电脑或清除本地档案后，用“导入并应用”重新提交。固件升级与恢复出厂设置不包含在本工具中。

## 使用

```powershell
# 先用 USB 数据线直连，并退出会占用 HID 的厂商 ESC66 Driver
.\target\release\x-battery.exe esc66 status
.\target\release\x-battery.exe esc66 keys
.\target\release\x-battery.exe esc66 lighting --mode ripple --brightness 10 --speed 7 --color 00A0FF --colorful off
.\target\release\x-battery.exe esc66 colors --all 112233
.\target\release\x-battery.exe esc66 colors --set esc=FF0000 --set space=00FF00
.\target\release\x-battery.exe esc66 remap --layer top --key caps --to left_ctrl
.\target\release\x-battery.exe esc66 remap --layer fn --key j --to left
.\target\release\x-battery.exe esc66 remap-reset --layer all
.\target\release\x-battery.exe esc66 profile save .\my-esc66.json
.\target\release\x-battery.exe esc66 profile apply .\my-esc66.json
```

图形控制台（中文 WinForms，无需额外运行时，操作前请退出厂商驱动）：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -STA -File .\tools\esc66-panel.ps1
# 或双击 tools\esc66-panel.cmd
```

- 灯光页：模式、亮度、速度、方向、RRGGBB、随机颜色、关闭背光。
- 逐键 RGB 页：选择 66 个物理键之一、设置单键/全键盘颜色、读取当前灯色表。
- 改键页：Top/Fn 层、物理键、目标键、修饰键、清空与重置。
- 档案/诊断页：导出、导入应用、刷新状态、恢复安全默认灯光。
- 本地档案默认 `%LOCALAPPDATA%\rog-mouse-ctl\esc66-profile.json`；可用环境变量 `ESC66_PROFILE_PATH` 指向隔离路径。

## 上游同步

Fork：<https://github.com/bpz2209/X-Battery>；上游：<https://github.com/youmikk/X-Battery>。

- `.github/workflows/sync-upstream.yml` 每 6 小时及手动触发：抓取 `youmikk/X-Battery` 的 `main`，把本 fork 的 ESC66 提交 rebase 到上游最新提交后推送。真实冲突时工作流失败且不推送，不会覆盖任一侧。
- 本地：`powershell -File tools\sync-upstream.ps1`（先保证工作区干净；冲突时按 Git 提示解决后 `git rebase --continue` 再推送）。
- 本 fork 不修改上游版本号；合并上游 `Cargo.toml` 更新时无需重放 ESC66 提交。

## 验证边界

- 已验证：Inno 解包与 SHA-256；厂商驱动 HID 调用/65 字节报文抓取；有线 `MI_00` 枚举；直接 Feature 握手与灯色表读取；灯效写入；主程序设备枚举；CLI 状态/灯光/颜色读取。
- 硬件写入后行为：逐键 RGB 写入在厂商“自定义灯光”模式之外无法通过 `04 F5` 看到效果；键位表无读回，需以实际按键行为确认。两项协议均采用公开 HFD801KJC 实机验证的帧格式，ESC66 上已确认命令可提交且设备保持可响应。
- 未开放：宏表写入、固件升级、恢复出厂、蓝牙/2.4G 配置。蓝牙与 2.4G 接收器不是同一配置通道。
