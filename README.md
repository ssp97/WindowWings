# SplitSpace

SplitSpace 是一个用 Rust 开发的 Windows 桌面工具。它计划把显示器划分成多个区域，让窗口最大化或进入兼容的全屏模式时留在所属区域。用户也可以用拖动或快捷键摆放窗口，并把单个区域作为独立窗口共享给会议和直播软件。

项目目前处于初始化阶段。程序入口可运行并输出版本，桌面功能按[开发路线图](docs/roadmap.md)推进。

## 本地构建

使用 Rust 1.84 或更新版本的 Windows MSVC 工具链，并安装 MSVC 链接器和 Windows SDK。

```powershell
cargo build --release
.\target\release\SplitSpace.exe
```

首发目标是 Windows 10 和 11 x64，采用原生 Win32 界面，提供普通用户可运行的便携单 EXE。项目独立实现 VirtualZones 公开描述的桌面工作流，使用 SplitSpace 自己的界面和视觉设计。参考资料见 [VirtualZones 官方文档](https://virtualzones.cc/docs/)。
