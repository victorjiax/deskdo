//! Ultra-lightweight pure-Rust Chinese Lunar Calendar, Traditional Festivals & 24 Solar Terms
//! (1900–2100, ~1 KB lookup table, 0 heap allocations in hot loops, 0 network calls).

use chrono::{Datelike, NaiveDate};

/// Standard 1900–2100 Chinese Lunisolar bit-packed table:
/// - Bits 0..=3: leap month (1..=12, or 0 if no leap month)
/// - Bits 4..=15: regular months 1..=12 (bit `16 - m`: 1 = 30 days, 0 = 29 days)
/// - Bit 16: leap month length (1 = 30 days, 0 = 29 days)
const LUNAR_INFO: [u32; 201] = [
    0x04bd8, 0x04ae0, 0x0a570, 0x054d5, 0x0d260, 0x0d950, 0x16554, 0x056a0, 0x09ad0, 0x055d2,
    0x04ae0, 0x0a5b6, 0x0a4d0, 0x0d250, 0x1d255, 0x0b540, 0x0d6a0, 0x0ada2, 0x095b0, 0x14977,
    0x04970, 0x0a4b0, 0x0b4b5, 0x06a50, 0x06d40, 0x1ab54, 0x02b60, 0x09570, 0x052f2, 0x04970,
    0x06566, 0x0d4a0, 0x0ea50, 0x06e95, 0x05ad0, 0x02b60, 0x186e3, 0x092e0, 0x1c8d7, 0x0c950,
    0x0d4a0, 0x1d8a6, 0x0b550, 0x056a0, 0x1a5b4, 0x025d0, 0x092d0, 0x0d2b2, 0x0a950, 0x0b557,
    0x06ca0, 0x0b550, 0x15355, 0x04da0, 0x0a5b0, 0x14573, 0x052b0, 0x0a9a8, 0x0e950, 0x06aa0,
    0x0aea6, 0x0ab50, 0x04b60, 0x0aae4, 0x0a570, 0x05260, 0x0f263, 0x0d950, 0x05b57, 0x056a0,
    0x096d0, 0x04dd5, 0x04ad0, 0x0a4d0, 0x0d4d4, 0x0d250, 0x0d558, 0x0b540, 0x0b6a0, 0x195a6,
    0x095b0, 0x049b0, 0x0a974, 0x0a4b0, 0x0b27a, 0x06a50, 0x06d40, 0x0af46, 0x0ab60, 0x09570,
    0x04af5, 0x04970, 0x064b0, 0x074a3, 0x0ea50, 0x06b58, 0x055c0, 0x0ab60, 0x096d5, 0x092e0,
    0x0c960, 0x0d954, 0x0d4a0, 0x0da50, 0x07552, 0x056a0, 0x0abb7, 0x025d0, 0x092d0, 0x0cab5,
    0x0a950, 0x0b4a0, 0x0baa4, 0x0ad50, 0x055d9, 0x04ba0, 0x0a5b0, 0x15176, 0x052b0, 0x0a930,
    0x07954, 0x06aa0, 0x0ad50, 0x05b52, 0x04b60, 0x0a6e6, 0x0a4e0, 0x0d260, 0x0ea65, 0x0d530,
    0x05aa0, 0x076a3, 0x096d0, 0x04afb, 0x04ad0, 0x0a4d0, 0x1d0b6, 0x0d250, 0x0d520, 0x0dd45,
    0x0b5a0, 0x056d0, 0x055b2, 0x049b0, 0x0a577, 0x0a4b0, 0x0aa50, 0x1b255, 0x06d20, 0x0ada0,
    0x14b63, 0x09370, 0x049f8, 0x04970, 0x064b0, 0x168a6, 0x0ea50, 0x06b20, 0x1a6c4, 0x0aae0,
    0x0a2e0, 0x0d2e3, 0x0c960, 0x0d557, 0x0d4a0, 0x0da50, 0x05d55, 0x056a0, 0x0a6d0, 0x055d4,
    0x052d0, 0x0a9b8, 0x0a950, 0x0b4a0, 0x0b6a6, 0x0ad50, 0x055a0, 0x0aba4, 0x0a5b0, 0x052b0,
    0x0b273, 0x06930, 0x07337, 0x06aa0, 0x0ad50, 0x14b55, 0x04b60, 0x0a570, 0x054e4, 0x0d160,
    0x0e968, 0x0d520, 0x0daa0, 0x16aa6, 0x056d0, 0x04ae0, 0x0a9d4, 0x0a2d0, 0x0d150, 0x0f252,
    0x0d520,
];

const LUNAR_MONTHS: [&str; 12] = [
    "正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月", "腊月",
];

const LUNAR_DAYS: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十",
    "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十",
    "廿一", "廿二", "廿三", "廿四", "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];

/// Solar term minute offsets from 1900-01-06 02:05 UTC (standard astronomical constants).
const SOLAR_TERM_INFO: [u32; 24] = [
    0, 21208, 42467, 63836, 85337, 107014, 128867, 150921, 173149, 195551, 218072, 240693,
    263343, 285989, 308563, 331033, 353350, 375494, 397447, 419210, 440795, 462224, 483532,
    504758,
];

const SOLAR_TERM_NAMES: [&str; 24] = [
    "小寒", "大寒", "立春", "雨水", "惊蛰", "春分", "清明", "谷雨", "立夏", "小满", "芒种", "夏至",
    "小暑", "大暑", "立秋", "处暑", "白露", "秋分", "寒露", "霜降", "立冬", "小雪", "大雪", "冬至",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub is_leap: bool,
    pub month_days: u8,
}

fn leap_month(year: i32) -> u8 {
    (LUNAR_INFO[(year - 1900) as usize] & 0x0f) as u8
}

fn leap_days(year: i32) -> u8 {
    if leap_month(year) != 0 {
        if (LUNAR_INFO[(year - 1900) as usize] & 0x10000) != 0 {
            30
        } else {
            29
        }
    } else {
        0
    }
}

fn month_days(year: i32, month: u8) -> u8 {
    if (LUNAR_INFO[(year - 1900) as usize] & (0x10000 >> month)) != 0 {
        30
    } else {
        29
    }
}

fn year_days(year: i32) -> i64 {
    let info = LUNAR_INFO[(year - 1900) as usize];
    let mut sum: i64 = 348; // 12 * 29
    let mut mask = 0x8000_u32;
    while mask > 0x08 {
        if (info & mask) != 0 {
            sum += 1;
        }
        mask >>= 1;
    }
    sum + leap_days(year) as i64
}

/// Converts a Gregorian `NaiveDate` (1900-01-31 ..= 2100-12-31) to its Chinese `LunarDate`.
pub fn gregorian_to_lunar(date: NaiveDate) -> Option<LunarDate> {
    let base = NaiveDate::from_ymd_opt(1900, 1, 31)?;
    let mut offset = date.signed_duration_since(base).num_days();
    if offset < 0 {
        return None;
    }

    let mut year = 1900_i32;
    while year <= 2100 {
        let yd = year_days(year);
        if offset < yd {
            break;
        }
        offset -= yd;
        year += 1;
    }
    if year > 2100 {
        return None;
    }

    let leap = leap_month(year);
    let mut is_leap = false;
    let mut month: u8 = 1;
    let mut m_days: u8 = 29;

    while month <= 12 {
        m_days = if leap > 0 && month == leap + 1 && !is_leap {
            month -= 1;
            is_leap = true;
            leap_days(year)
        } else {
            month_days(year, month)
        };

        if offset < m_days as i64 {
            break;
        }
        offset -= m_days as i64;

        if is_leap && month == leap {
            is_leap = false;
        }
        month += 1;
    }

    Some(LunarDate {
        year,
        month,
        day: (offset as u8) + 1,
        is_leap,
        month_days: m_days,
    })
}

/// Returns the 24 Solar Term name if `date` falls on one (accurate for 1900–2100).
pub fn solar_term(date: NaiveDate) -> Option<&'static str> {
    let y = date.year();
    if !(1900..=2100).contains(&y) {
        return None;
    }
    let m = date.month(); // 1..=12
    let d = date.day();
    // Base UTC epoch ms for 1900-01-06 02:05 UTC + 8h CST = -2208549300_000 + 28800_000
    let base_cst_secs: f64 = -2_208_549_300.0 + 8.0 * 3600.0;
    let year_len_secs: f64 = 31_556_925.974_7;
    let base_date = NaiveDate::from_ymd_opt(1970, 1, 1)?;

    for idx in [(m - 1) * 2, (m - 1) * 2 + 1] {
        let secs = base_cst_secs
            + year_len_secs * (y - 1900) as f64
            + (SOLAR_TERM_INFO[idx as usize] as f64) * 60.0;
        let days_since_epoch = (secs / 86_400.0).floor() as i64;
        if let Some(term_date) = base_date.checked_add_signed(chrono::Duration::days(days_since_epoch)) {
            if term_date.month() == m && term_date.day() == d {
                return Some(SOLAR_TERM_NAMES[idx as usize]);
            }
        }
    }
    None
}

/// Returns a short festival name (lunar or Gregorian) if `date` is a well-known holiday.
pub fn festival_label(date: NaiveDate, lunar: Option<LunarDate>) -> Option<&'static str> {
    if let Some(l) = lunar {
        if !l.is_leap {
            if l.month == 12 && l.day == l.month_days {
                return Some("除夕");
            }
            match (l.month, l.day) {
                (1, 1) => return Some("春节"),
                (1, 15) => return Some("元宵"),
                (5, 5) => return Some("端午"),
                (7, 7) => return Some("七夕"),
                (8, 15) => return Some("中秋"),
                (9, 9) => return Some("重阳"),
                (12, 8) => return Some("腊八"),
                _ => {}
            }
        }
    }
    match (date.month(), date.day()) {
        (1, 1) => Some("元旦"),
        (5, 1) => Some("劳动"),
        (6, 1) => Some("儿童"),
        (10, 1) => Some("国庆"),
        (12, 25) => Some("圣诞"),
        _ => None,
    }
}

/// Returns `(short_label, is_highlight)` for compact calendar cells:
/// - Festivals & Solar Terms return `is_highlight = true`
/// - First day of a lunar month displays `"正月"`, `"二月"`, `"闰六"` etc.
/// - Other days display `"初二"`..`"三十"`
pub fn lunar_cell_label(date: NaiveDate) -> Option<(String, bool)> {
    let lunar = gregorian_to_lunar(date);
    if let Some(fest) = festival_label(date, lunar) {
        return Some((fest.to_string(), true));
    }
    if let Some(term) = solar_term(date) {
        return Some((term.to_string(), true));
    }
    let l = lunar?;
    if l.day == 1 {
        let m_str = LUNAR_MONTHS.get((l.month.saturating_sub(1)) as usize)?;
        let txt = if l.is_leap {
            format!("闰{}", m_str.trim_end_matches('月'))
        } else {
            (*m_str).to_string()
        };
        return Some((txt, false));
    }
    let d_str = LUNAR_DAYS.get((l.day.saturating_sub(1)) as usize)?;
    Some(((*d_str).to_string(), false))
}

/// Returns a human-readable full lunar date such as `"农历冬月廿二 · 冬至"` for day headers.
pub fn lunar_header_label(date: NaiveDate) -> Option<String> {
    let l = gregorian_to_lunar(date)?;
    let m_str = LUNAR_MONTHS.get((l.month.saturating_sub(1)) as usize)?;
    let d_str = LUNAR_DAYS.get((l.day.saturating_sub(1)) as usize)?;
    let leap = if l.is_leap { "闰" } else { "" };
    let mut out = format!("农历{leap}{m_str}{d_str}");
    if let Some(fest) = festival_label(date, Some(l)) {
        out.push_str(" · ");
        out.push_str(fest);
    } else if let Some(term) = solar_term(date) {
        out.push_str(" · ");
        out.push_str(term);
    }
    Some(out)
}

/// Offline China State Council statutory holiday / makeup workday marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HolidayKind {
    /// Statutory public holiday rest day ("休")
    Rest,
    /// Weekend makeup workday ("班")
    Work,
}

impl HolidayKind {
    pub fn short_label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (HolidayKind::Rest, true) => "休",
            (HolidayKind::Work, true) => "班",
            (HolidayKind::Rest, false) => "Off",
            (HolidayKind::Work, false) => "Work",
        }
    }
}

/// Offline 2026–2027 China statutory holiday & makeup workday schedule (zero network, ~300 bytes).
pub fn legal_holiday_badge(date: NaiveDate) -> Option<HolidayKind> {
    let key = (date.year(), date.month(), date.day());
    match key {
        // ── 2026 Statutory Holidays (Official State Council Schedule) ──
        // New Year: Jan 1–3 rest; Jan 4 (Sun) work
        (2026, 1, 1..=3) => Some(HolidayKind::Rest),
        (2026, 1, 4) => Some(HolidayKind::Work),
        // Spring Festival: Feb 15–23 rest; Feb 14 (Sat) & Feb 28 (Sat) work
        (2026, 2, 15..=23) => Some(HolidayKind::Rest),
        (2026, 2, 14) | (2026, 2, 28) => Some(HolidayKind::Work),
        // Qingming: Apr 4–6 rest
        (2026, 4, 4..=6) => Some(HolidayKind::Rest),
        // Labor Day: May 1–5 rest; May 9 (Sat) work
        (2026, 5, 1..=5) => Some(HolidayKind::Rest),
        (2026, 5, 9) => Some(HolidayKind::Work),
        // Dragon Boat: Jun 19–21 rest
        (2026, 6, 19..=21) => Some(HolidayKind::Rest),
        // Mid-Autumn: Sep 25–27 rest
        (2026, 9, 25..=27) => Some(HolidayKind::Rest),
        // National Day: Oct 1–7 rest; Sep 20 (Sun) & Oct 10 (Sat) work
        (2026, 10, 1..=7) => Some(HolidayKind::Rest),
        (2026, 9, 20) | (2026, 10, 10) => Some(HolidayKind::Work),

        // ── 2027 Statutory Holidays ──
        // New Year: Jan 1–3 rest
        (2027, 1, 1..=3) => Some(HolidayKind::Rest),
        // Spring Festival (CNY Feb 6): Feb 5–11 rest; Feb 14 (Sun) work
        (2027, 2, 5..=11) => Some(HolidayKind::Rest),
        (2027, 2, 14) => Some(HolidayKind::Work),
        // Qingming: Apr 3–5 rest
        (2027, 4, 3..=5) => Some(HolidayKind::Rest),
        // Labor Day: May 1–5 rest
        (2027, 5, 1..=5) => Some(HolidayKind::Rest),
        // Dragon Boat (Jun 9): Jun 9 rest
        (2027, 6, 9) => Some(HolidayKind::Rest),
        // Mid-Autumn (Sep 15): Sep 15 rest
        (2027, 9, 15) => Some(HolidayKind::Rest),
        // National Day: Oct 1–7 rest
        (2027, 10, 1..=7) => Some(HolidayKind::Rest),
        _ => None,
    }
}
