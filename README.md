# WindowWings

WindowWings 是一个用 Rust 开发的 Windows 桌面工具。它把显示器划分成多个区域，让窗口最大化或进入兼容的无边框全屏时留在所属区域。可以用 Shift 拖动或快捷键摆放窗口，也可以将区域输出为独立的镜像窗口。

首次启动时，每个显示器使用 `100%` 布局。打开系统托盘中的 WindowWings，选择 `50/50` 或其他分区布局。双击常规窗口的标题栏会在分区内最大化，再次双击还原原来的位置和尺寸。默认用 `Ctrl+Alt+W/A/S/D` 移动前台窗口，或按住 Shift 拖动窗口标题栏。点击布局预览中的区域可以启动或停止共享。配置和诊断日志保存在 `%APPDATA%\WindowWings`。

从 SplitSpace 升级时，WindowWings 会在首次启动时导入旧设置。若已启用随 Windows 登录启动，把新版放在旧版同一目录可自动替换旧启动项。

完整的 Windows 版本、浏览器全屏和会议软件兼容性验收项见[开发路线图](docs/roadmap.md)。

如需分区管理任务管理器或其他以管理员身份运行的应用，请右键单击 WindowWings 托盘图标，选择「以管理员身份重启」，并确认 Windows 提示。

也可以在「设置 → 常规」开启「启动时以管理员身份运行」。后续启动时会请求 Windows 权限，取消提示后仍可用普通权限运行。

## 本地构建

使用 Rust 1.84 或更新版本的 Windows MSVC 工具链，并安装 MSVC 链接器和 Windows SDK。

```powershell
cargo build --release
.\target\release\WindowWings.exe
```

首发目标是 Windows 10 和 11 x64，采用原生 Win32 界面，提供普通用户可运行的便携单 EXE。项目独立实现 VirtualZones 公开描述的桌面工作流，使用 WindowWings 自己的界面和视觉设计。参考资料见 [VirtualZones 官方文档](https://virtualzones.cc/docs/)。

## 持续集成

向 `main` 推送或提交以 `main` 为目标的 PR 时，GitHub Actions 会在 Windows x64 上按 `Cargo.lock` 运行测试并构建 Release 版。向 `main` 推送触发的构建通过后，可在对应运行的 Artifacts 区下载 `WindowWings-windows-x64`，解压后运行 `WindowWings.exe`。
