<div align="center">

# WindowWings

**原生 Windows 桌面分区工具 —— 虚拟区域管理、快速窗口吸附与 GPU 区域共享。**

[![Windows CI](https://github.com/ssp97/WindowWings/actions/workflows/ci.yml/badge.svg)](https://github.com/ssp97/WindowWings/actions/workflows/ci.yml)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20x64-0078D4)
![Rust](https://img.shields.io/badge/rust-1.84%2B-orange)

[English](README.md) · **简体中文**

</div>

---

**WindowWings** 是一款使用 Rust 开发的轻量级原生 Windows 桌面工具（基于 Win32 与 Direct2D）。无需安装虚拟显示驱动，即可将显示器划分为自定义区域，让窗口最大化或进入兼容的无边框全屏时留在所属区域内，并支持快捷吸附与独立区域共享。

<p align="center">
  <img src="docs/images/flyout-zh.png" alt="WindowWings 托盘控制卡片（浅色与深色主题）" width="760">
</p>

## 核心特性

- **区域内最大化与全屏限制** — 双击常规窗口标题栏最大化或进入兼容的无边框全屏时，窗口自动限制在所属区域内；再次双击或退出后干净还原原有位置与尺寸。
- **二维可视化布局编辑器** — 内置 `100%`、`50 / 50`、等宽三栏与 `25 / 50 / 25` 预设；支持左右/上下拆分、合并相邻区域、快捷模板、共享分隔线拖动以及桌面实时预览。
- **Shift 拖放吸附与全局快捷键** — 按住 `Shift` 拖动窗口标题栏即可高亮并吸附至目标区域，也可通过可自定义的全局快捷键在区域与多屏间快速移动窗口。
- **区域共享（独立镜像窗口）** — 将任意一个或多个区域（支持跨显示器）通过 GPU 裁切输出为独立镜像窗口（支持 Windows Graphics Capture 与 DXGI Desktop Duplication），可直接被 Zoom、Microsoft Teams、Google Meet 与 OBS 选中共享，本地共享标记与区域边框不会进入共享画面。
- **多显示器与混合 DPI 支持** — 每台显示器独立配置启停状态、区域布局与是否覆盖任务栏，自动适配显示器热插拔与 DPI 缩放变化。
- **轻量原生体验** — 提供无需安装的便携单 EXE，支持浅色 / 深色 / 跟随系统主题、6 种强调色、自定义区域边框样式、系统托盘快捷控制与中英文界面切换。

## 界面预览

### 二维布局编辑器

支持左右/上下拆分、合并区域与共享分隔线拖动，实时显示像素与比例尺寸并支持桌面实时预览。

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/editor-zh-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/images/editor-zh-light.png">
    <img src="docs/images/editor-zh-light.png" alt="WindowWings 二维布局编辑器" width="840">
  </picture>
</p>

### 多显示器设置

可视化查看多屏物理拓扑，按显示器独立配置分区开关、区域布局与是否覆盖任务栏。

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-monitors-zh-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/images/settings-monitors-zh-light.png">
    <img src="docs/images/settings-monitors-zh-light.png" alt="WindowWings 多显示器设置" width="800">
  </picture>
</p>

## 获取与安装

### 下载预构建版本

正式版适用于 Windows 10 或 11（x64），可在 [GitHub Releases](https://github.com/ssp97/WindowWings/releases/latest) 下载。

- **安装版**（发布资产中有 `WindowWings-Setup-x64.exe` 时可用）为当前用户安装，并创建开始菜单入口。升级时运行新版安装包即可，也可以在 Windows 设置的「应用」中卸载。卸载会保留 WindowWings 配置。
- **便携版**（`WindowWings.exe`）下载后直接运行。

如需开发版，打开 `main` 分支最新通过的构建，在 **Artifacts** 区域下载 `WindowWings-setup-windows-x64` 或 `WindowWings-windows-x64`。 [Windows CI 工作流](https://github.com/ssp97/WindowWings/actions/workflows/ci.yml)

### 从源码构建

**环境要求：** Windows 10 或 11（x64）、Rust 1.84 及以上版本（`x86_64-pc-windows-msvc` 工具链）、MSVC 链接器及 Windows SDK。

```powershell
git clone https://github.com/ssp97/WindowWings.git
cd WindowWings
cargo build --release
.\target\release\WindowWings.exe
```

如需构建安装包，请安装 Inno Setup 6.3 或更高版本，在仓库根目录运行以下命令。

```powershell
cargo build --locked --release --target x86_64-pc-windows-msvc
.\installer\build.ps1
```

安装包输出到 `target/installer/WindowWings-Setup-x64.exe`。推送与 Cargo 版本一致的 `vX.Y.Z` 标签后，CI 验证通过即会把安装版和便携版一同发布到 GitHub Releases。

## 快速上手

1. **选择布局** — 首次启动时，每台显示器默认使用 `100%` 布局，不会打扰现有窗口。点击系统托盘中的 WindowWings 图标，选择 `50 / 50` 等预设布局，或打开**布局编辑器**自定义分区。
2. **摆放窗口** — 按住 `Shift` 拖动窗口标题栏即可吸附至高亮区域，或使用默认快捷键 `Ctrl + Alt + W/A/S/D` 在分区与显示器之间移动前台窗口。
3. **区内最大化** — 双击常规窗口的标题栏即可在当前分区内最大化，再次双击还原到原来的位置和尺寸。
4. **共享区域** — 在托盘面板的布局预览中点击任意区域（或按 `Ctrl + Alt + 1`–`3`）即可开启或停止该区域的镜像窗口，随后在会议或直播软件中选择对应镜像窗口共享。

界面默认跟随 Windows 显示语言。可在 **设置 → 外观与语言 → 界面语言** 即时切换简体中文和英语。

## 默认快捷键

所有快捷键均可在 **设置 → 快捷键** 中重新绑定或解除绑定（内置冲突检测）。

| 快捷键 | 功能说明 |
| --- | --- |
| `Shift` + 拖动 | 拖动窗口时高亮目标区域并在释放时吸附 |
| `Ctrl + Alt + W / A / S / D` | 向上 / 左 / 下 / 右移动前台窗口（支持跨显示器） |
| `Ctrl + Alt + R` | 切换分区限制启停状态（运行中 / 已暂停） |
| `Ctrl + Alt + Z` | 显示或隐藏桌面区域边框 |
| `Ctrl + Alt + C` | 循环切换当前显示器的区域布局 |
| `Ctrl + Alt + 1 / 2 / 3` | 开启或停止前台窗口所在显示器区域 1 / 2 / 3 的共享 |

## 管理管理员权限窗口

受 Windows 权限隔离（UIPI）限制，若需对任务管理器或其他以管理员身份运行的应用进行分区管理，需要提升 WindowWings 的运行权限：

- **临时提权：** 右键单击系统托盘中的 WindowWings 图标，选择「以管理员身份重启」并确认 Windows UAC 提示。
- **启动时自动提权：** 在 **设置 → 常规** 中开启「启动时以管理员身份运行」。若后续启动时取消 UAC 提示，程序仍会以普通用户权限正常运行。

## 配置与升级迁移

- **数据路径：** 配置文件（`settings.json`）与诊断日志保存在 `%APPDATA%\WindowWings`。
- **从 SplitSpace 升级：** 首次启动时会自动导入旧版 SplitSpace 的配置。如先前已开启「随 Windows 登录启动」，将新版 `WindowWings.exe` 放在旧版同一目录下即可自动替换旧启动项。

## 兼容性与开发路线

WindowWings 采用无驱动方案，直接管理窗口几何位置而不改动 Windows 原始显示拓扑；DirectX 独占全屏不在本方案的兼容范围内。

完整的 Windows 版本、浏览器全屏与会议软件兼容性验收项及里程碑规划，请参阅[开发路线图](docs/roadmap.md)。

## 致谢与参考

本项目独立实现了 [VirtualZones 官方文档](https://virtualzones.cc/docs/) 公开描述的桌面分区工作流，并采用 WindowWings 自主设计的原生 Win32 / Direct2D 界面与视觉风格。
