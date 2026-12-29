use crate::config::{Language, ThemePreset};
use crate::model::TaskPriority;

pub struct I18n {
    lang: Language,
}

impl I18n {
    pub fn new(lang: Language) -> Self {
        Self { lang }
    }

    pub fn is_zh(&self) -> bool {
        self.lang == Language::ZhCn
    }

    pub fn pick<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        if self.is_zh() {
            zh
        } else {
            en
        }
    }

    pub fn app_title(&self) -> &'static str {
        "DeskDo"
    }

    pub fn today(&self) -> &'static str {
        self.pick("今天", "Today")
    }

    pub fn tomorrow(&self) -> &'static str {
        self.pick("明天", "Tomorrow")
    }

    pub fn overdue(&self) -> &'static str {
        self.pick("逾期", "Overdue")
    }

    pub fn all_tasks(&self) -> &'static str {
        self.pick("全部", "All")
    }

    pub fn archive(&self) -> &'static str {
        self.pick("已完成 / 归档", "Archive")
    }

    pub fn lists_header(&self) -> &'static str {
        self.pick("任务清单", "Task Lists")
    }

    pub fn tab_list(&self) -> &'static str {
        self.pick("清单", "List")
    }

    pub fn tab_matrix(&self) -> &'static str {
        self.pick("四象限", "Matrix")
    }

    pub fn tab_board(&self) -> &'static str {
        self.pick("看板", "Board")
    }

    pub fn tab_calendar(&self) -> &'static str {
        self.pick("日历", "Calendar")
    }

    pub fn tab_focus(&self) -> &'static str {
        self.pick("专注", "Focus")
    }

    pub fn quadrant_title(&self, q: crate::model::TaskQuadrant) -> &'static str {
        use crate::model::TaskQuadrant::*;
        match q {
            Q1UrgentImportant => self.pick("Q1 重要且紧急", "Q1 Urgent & Important"),
            Q2NotUrgentImportant => self.pick("Q2 重要不紧急", "Q2 Important"),
            Q3UrgentNotImportant => self.pick("Q3 紧急不重要", "Q3 Urgent"),
            Q4Neither => self.pick("Q4 不重要不紧急", "Q4 Later"),
        }
    }

    pub fn quadrant_subtitle(&self, q: crate::model::TaskQuadrant) -> &'static str {
        use crate::model::TaskQuadrant::*;
        match q {
            Q1UrgentImportant => self.pick("立即去做", "Do First"),
            Q2NotUrgentImportant => self.pick("计划专注", "Schedule"),
            Q3UrgentNotImportant => self.pick("快速处理", "Delegate"),
            Q4Neither => self.pick("稍后安排", "Eliminate"),
        }
    }

    pub fn quick_add(&self) -> &'static str {
        self.pick("快速添加", "Quick Add")
    }

    pub fn sync_now(&self) -> &'static str {
        self.pick("同步", "Sync")
    }

    pub fn settings(&self) -> &'static str {
        self.pick("设置", "Settings")
    }

    pub fn desktop_widget(&self) -> &'static str {
        self.pick("日历插件", "Calendar Widget")
    }

    pub fn quadrant_widget(&self) -> &'static str {
        self.pick("四象限插件", "Quadrant Widget")
    }

    pub fn search_placeholder(&self) -> &'static str {
        self.pick("搜索当前视图任务 (Ctrl+F)...", "Search tasks (Ctrl+F)...")
    }

    pub fn priority_label(&self, p: TaskPriority) -> &'static str {
        match p {
            TaskPriority::High => self.pick("高优先级", "High Priority"),
            TaskPriority::Medium => self.pick("中优先级", "Medium Priority"),
            TaskPriority::Low => self.pick("低优先级", "Low Priority"),
        }
    }

    pub fn theme_label(&self, t: ThemePreset) -> &'static str {
        match t {
            ThemePreset::System => self.pick("跟随系统", "System"),
            ThemePreset::Dark => self.pick("柔暗深色", "Soft Dark"),
            ThemePreset::Light => self.pick("柔雾浅色", "Soft Light"),
            ThemePreset::Midnight => self.pick("午夜蓝", "Midnight"),
            ThemePreset::Forest => self.pick("森林绿", "Forest"),
            ThemePreset::Rose => self.pick("玫瑰暗", "Rose"),
            ThemePreset::Paper => self.pick("暖纸白", "Paper"),
        }
    }

    pub fn accent_label(&self, a: crate::config::AccentPreset) -> &'static str {
        use crate::config::AccentPreset;
        match a {
            AccentPreset::Emerald => self.pick("翡翠绿", "Emerald"),
            AccentPreset::Ocean => self.pick("晴空蓝", "Ocean"),
            AccentPreset::Amber => self.pick("琥珀橙", "Amber"),
            AccentPreset::Coral => self.pick("珊瑚粉", "Coral"),
            AccentPreset::Violet => self.pick("星夜紫", "Violet"),
            AccentPreset::Slate => self.pick("静谧灰", "Slate"),
            AccentPreset::Wallpaper => self.pick("壁纸跟随", "Wallpaper"),
        }
    }

    pub fn weekdays_short(&self, monday_first: bool) -> [&'static str; 7] {
        match (self.is_zh(), monday_first) {
            (true, true) => ["一", "二", "三", "四", "五", "六", "日"],
            (true, false) => ["日", "一", "二", "三", "四", "五", "六"],
            (false, true) => ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
            (false, false) => ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
        }
    }

    pub fn weekday_cn_or_en(&self, wd: chrono::Weekday) -> &'static str {
        if self.is_zh() {
            match wd {
                chrono::Weekday::Mon => "周一",
                chrono::Weekday::Tue => "周二",
                chrono::Weekday::Wed => "周三",
                chrono::Weekday::Thu => "周四",
                chrono::Weekday::Fri => "周五",
                chrono::Weekday::Sat => "周六",
                chrono::Weekday::Sun => "周日",
            }
        } else {
            match wd {
                chrono::Weekday::Mon => "Mon",
                chrono::Weekday::Tue => "Tue",
                chrono::Weekday::Wed => "Wed",
                chrono::Weekday::Thu => "Thu",
                chrono::Weekday::Fri => "Fri",
                chrono::Weekday::Sat => "Sat",
                chrono::Weekday::Sun => "Sun",
            }
        }
    }

    pub fn demo_banner(&self) -> &'static str {
        self.pick(
            "演示模式：当前显示示例数据。前往「设置 → 账号与同步」连接 Google / Outlook，或切换到本地模式。",
            "Demo Mode: Showing sample data. Connect Google / Outlook in Settings, or switch to Local Mode.",
        )
    }
}
