#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Language {
    ZhCn,
    EnUs,
}

impl Language {
    pub fn label(&self) -> &'static str {
        match self {
            Language::ZhCn => "简体中文",
            Language::EnUs => "English",
        }
    }
}

pub struct Strings {
    pub lang: Language,
}

impl Strings {
    pub const fn new(lang: Language) -> Self {
        Self { lang }
    }

    pub const fn pick<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        match self.lang {
            Language::ZhCn => zh,
            Language::EnUs => en,
        }
    }

    pub const fn app_name(&self) -> &'static str {
        "SplitSpace"
    }

    pub const fn status_active(&self) -> &'static str {
        self.pick("限制运行中", "Active")
    }

    pub const fn status_paused(&self) -> &'static str {
        self.pick("已暂停", "Paused")
    }

    pub const fn sharing_badge(&self) -> &'static str {
        self.pick("共享中", "LIVE")
    }

    pub const fn pin_window(&self) -> &'static str {
        self.pick("固定", "Pin")
    }

    pub const fn pinned(&self) -> &'static str {
        self.pick("已固定", "Pinned")
    }

    pub const fn monitor_enabled(&self) -> &'static str {
        self.pick("本屏启用", "Monitor On")
    }

    pub const fn show_borders(&self) -> &'static str {
        self.pick("区域边框", "Borders")
    }

    pub const fn cover_taskbar(&self) -> &'static str {
        self.pick("覆盖任务栏", "Cover Taskbar")
    }

    pub const fn layout_section(&self) -> &'static str {
        self.pick("区域布局", "Zone Layout")
    }

    pub const fn sharing_section(&self) -> &'static str {
        self.pick("区域共享（点击画布或下方区域切换）", "Region Sharing (Click preview or zone)")
    }

    pub const fn stop_all(&self) -> &'static str {
        self.pick("全部停止", "Stop All")
    }

    pub const fn edit_layout(&self) -> &'static str {
        self.pick("布局编辑器", "Layout Editor")
    }

    pub const fn settings(&self) -> &'static str {
        self.pick("设置", "Settings")
    }

    pub const fn exit(&self) -> &'static str {
        self.pick("退出", "Exit")
    }

    pub const fn shift_drag_hint(&self) -> &'static str {
        self.pick("Shift + 拖动吸附窗口", "Shift + Drag to snap")
    }

    pub const fn primary_tag(&self) -> &'static str {
        self.pick("主屏", "Primary")
    }

    // Settings Navigation
    pub const fn nav_general(&self) -> &'static str {
        self.pick("常规", "General")
    }

    pub const fn nav_monitors(&self) -> &'static str {
        self.pick("显示器", "Monitors")
    }

    pub const fn nav_hotkeys(&self) -> &'static str {
        self.pick("快捷键", "Hotkeys")
    }

    pub const fn nav_sharing(&self) -> &'static str {
        self.pick("区域共享", "Sharing")
    }

    pub const fn nav_appearance(&self) -> &'static str {
        self.pick("外观与语言", "Appearance")
    }

    pub const fn nav_about(&self) -> &'static str {
        self.pick("关于与更新", "About")
    }

    // Editor
    pub const fn editor_title(&self) -> &'static str {
        self.pick("SplitSpace · 二维布局编辑器", "SplitSpace · 2D Layout Editor")
    }

    pub const fn settings_title(&self) -> &'static str {
        self.pick("SplitSpace · 设置", "SplitSpace · Settings")
    }

    pub const fn new_layout(&self) -> &'static str {
        self.pick("+ 新建", "+ New")
    }

    pub const fn duplicate(&self) -> &'static str {
        self.pick("复制", "Copy")
    }

    pub const fn delete(&self) -> &'static str {
        self.pick("删除", "Delete")
    }

    pub const fn restore_defaults(&self) -> &'static str {
        self.pick("恢复默认预设", "Restore Defaults")
    }

    pub const fn split_v(&self) -> &'static str {
        self.pick("左右拆分", "Split Left/Right")
    }

    pub const fn split_h(&self) -> &'static str {
        self.pick("上下拆分", "Split Top/Bottom")
    }

    pub const fn merge(&self) -> &'static str {
        self.pick("合并相邻", "Merge")
    }

    pub const fn live_preview(&self) -> &'static str {
        self.pick("桌面实时预览", "Live Desktop Preview")
    }

    pub const fn cancel(&self) -> &'static str {
        self.pick("取消", "Cancel")
    }

    pub const fn save_apply(&self) -> &'static str {
        self.pick("保存并应用", "Save & Apply")
    }
}
