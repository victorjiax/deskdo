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
        self.pick("已逾期", "Overdue")
    }

    pub fn all_tasks(&self) -> &'static str {
        self.pick("全部任务", "All Tasks")
    }

    pub fn archive(&self) -> &'static str {
        self.pick("已完成 / 归档", "Archive / Trash")
    }

    pub fn lists_header(&self) -> &'static str {
        self.pick("任务清单", "Task Lists")
    }

    pub fn tab_list(&self) -> &'static str {
        self.pick("清单视图", "List")
    }

    pub fn tab_board(&self) -> &'static str {
        self.pick("优先级看板", "Priority Board")
    }

    pub fn tab_calendar(&self) -> &'static str {
        self.pick("日历视图", "Calendar")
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
        self.pick("桌面插件", "Desktop Widget")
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
            ThemePreset::Dark => self.pick("深色 (Dark)", "Dark"),
            ThemePreset::Light => self.pick("浅色 (Light)", "Light"),
            ThemePreset::Midnight => self.pick("午夜蓝 (Midnight)", "Midnight"),
            ThemePreset::Forest => self.pick("森林绿 (Forest)", "Forest"),
            ThemePreset::Rose => self.pick("玫瑰暗 (Rose)", "Rose"),
            ThemePreset::Paper => self.pick("暖纸白 (Paper)", "Paper"),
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

    pub fn demo_banner(&self) -> &'static str {
        self.pick(
            "演示模式：当前显示示例数据。前往「设置 → 账号与同步」连接你的 Google 日历与 Tasks。",
            "Demo Mode: Showing sample data. Connect Google Calendar & Tasks in Settings → Account & Sync.",
        )
    }
}
