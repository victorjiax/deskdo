use crate::model::{TaskPriority, TaskQuadrant};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Weekday};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedQuickAdd {
    pub clean_title: String,
    pub due_date: Option<NaiveDate>,
    pub time: Option<NaiveTime>,
    pub list_hint: Option<String>,
    pub priority: Option<TaskPriority>,
    pub quadrant: Option<TaskQuadrant>,
}

/// Go2Do-inspired natural language parser supporting Chinese, English, and numeric
/// dates/times, `#list` selection, `!priority` and `!q1..q4` quadrant tags.
pub fn parse_quick_add(input: &str, today: NaiveDate) -> ParsedQuickAdd {
    let mut text = input.trim().to_string();
    let mut due_date: Option<NaiveDate> = None;
    let mut time: Option<NaiveTime> = None;
    let mut list_hint: Option<String> = None;
    let mut priority: Option<TaskPriority> = None;
    let mut quadrant: Option<TaskQuadrant> = None;

    // 1. Extract #list tag
    if let Some((cleaned, tag)) = extract_hash_tag(&text) {
        text = cleaned;
        list_hint = Some(tag);
    }

    // 2. Extract !q1..q4 quadrant tag
    if let Some((cleaned, q)) = extract_quadrant(&text) {
        text = cleaned;
        quadrant = Some(q);
    }

    // 3. Extract !priority tag
    if let Some((cleaned, prio)) = extract_priority(&text) {
        text = cleaned;
        priority = Some(prio);
    }

    // 4. Extract explicit ISO / slash dates (YYYY-MM-DD, YYYY/MM/DD)
    if due_date.is_none() {
        if let Some((cleaned, d)) = extract_ymd_date(&text) {
            text = cleaned;
            due_date = Some(d);
        }
    }

    // 5. Extract Chinese month-day (e.g., 12月28日 / 12月28号)
    if due_date.is_none() {
        if let Some((cleaned, d)) = extract_cn_month_day(&text, today) {
            text = cleaned;
            due_date = Some(d);
        }
    }

    // 6. Extract Chinese relative & weekday dates
    if due_date.is_none() {
        if let Some((cleaned, d)) = extract_cn_relative_date(&text, today) {
            text = cleaned;
            due_date = Some(d);
        }
    }

    // 7. Extract English relative & weekday dates
    if due_date.is_none() {
        if let Some((cleaned, d)) = extract_en_relative_date(&text, today) {
            text = cleaned;
            due_date = Some(d);
        }
    }

    // 8. Extract Chinese time expressions
    if time.is_none() {
        if let Some((cleaned, t)) = extract_cn_time(&text) {
            text = cleaned;
            time = Some(t);
        }
    }

    // 9. Extract English / 24h time expressions
    if time.is_none() {
        if let Some((cleaned, t)) = extract_en_or_24h_time(&text) {
            text = cleaned;
            time = Some(t);
        }
    }

    if time.is_some() && due_date.is_none() {
        due_date = Some(today);
    }

    let clean_title = collapse_whitespace(&text);
    let clean_title = if clean_title.is_empty() {
        input.trim().to_string()
    } else {
        clean_title
    };

    ParsedQuickAdd {
        clean_title,
        due_date,
        time,
        list_hint,
        priority,
        quadrant,
    }
}

fn collapse_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_hash_tag(input: &str) -> Option<(String, String)> {
    let mut kept = Vec::new();
    let mut found = None;
    for tok in input.split_whitespace() {
        if found.is_none() {
            if let Some(rest) = tok.strip_prefix('#') {
                if !rest.is_empty() {
                    found = Some(rest.to_string());
                    continue;
                }
            }
        }
        kept.push(tok);
    }
    found.map(|tag| (kept.join(" "), tag))
}

fn extract_quadrant(input: &str) -> Option<(String, TaskQuadrant)> {
    let mut kept = Vec::new();
    let mut found = None;
    for tok in input.split_whitespace() {
        if found.is_none() {
            if let Some(rest) = tok.strip_prefix('!').or_else(|| tok.strip_prefix('！')) {
                let lower = rest.to_lowercase();
                let q = match lower.as_str() {
                    "q1" | "一象限" => Some(TaskQuadrant::Q1UrgentImportant),
                    "q2" | "二象限" => Some(TaskQuadrant::Q2NotUrgentImportant),
                    "q3" | "三象限" => Some(TaskQuadrant::Q3UrgentNotImportant),
                    "q4" | "四象限" => Some(TaskQuadrant::Q4Neither),
                    _ => None,
                };
                if let Some(quad) = q {
                    found = Some(quad);
                    continue;
                }
            }
        }
        kept.push(tok);
    }
    found.map(|q| (kept.join(" "), q))
}

fn extract_priority(input: &str) -> Option<(String, TaskPriority)> {
    let mut kept = Vec::new();
    let mut found = None;
    for tok in input.split_whitespace() {
        if found.is_none() {
            if let Some(rest) = tok.strip_prefix('!').or_else(|| tok.strip_prefix('！')) {
                let lower = rest.to_lowercase();
                let p = match lower.as_str() {
                    "high" | "h" | "1" | "p1" | "高" | "紧急" => Some(TaskPriority::High),
                    "medium" | "med" | "m" | "2" | "p2" | "中" => Some(TaskPriority::Medium),
                    "low" | "l" | "3" | "p3" | "低" => Some(TaskPriority::Low),
                    _ => None,
                };
                if let Some(prio) = p {
                    found = Some(prio);
                    continue;
                }
            }
        }
        kept.push(tok);
    }
    found.map(|p| (kept.join(" "), p))
}

fn extract_ymd_date(input: &str) -> Option<(String, NaiveDate)> {
    for tok in input.split_whitespace() {
        let norm = tok.replace('/', "-");
        let parts: Vec<&str> = norm.split('-').collect();
        if parts.len() == 3 && parts[0].len() == 4 {
            if let (Ok(y), Ok(m), Ok(d)) = (
                parts[0].parse::<i32>(),
                parts[1].parse::<u32>(),
                parts[2].parse::<u32>(),
            ) {
                if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                    let cleaned = input.replacen(tok, "", 1);
                    return Some((cleaned, date));
                }
            }
        }
    }
    None
}

fn extract_cn_month_day(input: &str, today: NaiveDate) -> Option<(String, NaiveDate)> {
    let chars: Vec<(usize, char)> = input.char_indices().collect();
    for (idx, &(byte_pos, ch)) in chars.iter().enumerate() {
        if ch == '月' && idx > 0 {
            // Walk backwards for 1-2 ASCII digits
            let mut start_idx = idx;
            while start_idx > 0 && chars[start_idx - 1].1.is_ascii_digit() {
                start_idx -= 1;
            }
            if start_idx == idx {
                continue;
            }
            let m_start = chars[start_idx].0;
            let month: u32 = input[m_start..byte_pos].parse().ok()?;

            // Walk forwards for 1-2 ASCII digits
            let mut end_idx = idx + 1;
            let day_start = chars.get(end_idx)?.0;
            while end_idx < chars.len() && chars[end_idx].1.is_ascii_digit() {
                end_idx += 1;
            }
            if end_idx == idx + 1 {
                continue;
            }
            let day_end = if end_idx < chars.len() {
                chars[end_idx].0
            } else {
                input.len()
            };
            let day: u32 = input[day_start..day_end].parse().ok()?;

            let mut span_end = day_end;
            if let Some(&(pos, suffix)) = chars.get(end_idx) {
                if suffix == '日' || suffix == '号' {
                    span_end = pos + suffix.len_utf8();
                }
            }

            let mut year = today.year();
            if let Some(candidate) = NaiveDate::from_ymd_opt(year, month, day) {
                let date = if candidate < today - Duration::days(30) {
                    year += 1;
                    NaiveDate::from_ymd_opt(year, month, day).unwrap_or(candidate)
                } else {
                    candidate
                };
                let mut cleaned = String::with_capacity(input.len());
                cleaned.push_str(&input[..m_start]);
                cleaned.push(' ');
                cleaned.push_str(&input[span_end..]);
                return Some((cleaned, date));
            }
        }
    }
    None
}

fn extract_cn_relative_date(input: &str, today: NaiveDate) -> Option<(String, NaiveDate)> {
    let simple = [
        ("大后天", 3),
        ("后天", 2),
        ("明天", 1),
        ("明日", 1),
        ("今天", 0),
        ("今日", 0),
    ];
    for (kw, offset) in simple {
        if let Some(pos) = input.find(kw) {
            let mut cleaned = String::with_capacity(input.len());
            cleaned.push_str(&input[..pos]);
            cleaned.push(' ');
            cleaned.push_str(&input[pos + kw.len()..]);
            return Some((cleaned, today + Duration::days(offset)));
        }
    }

    let prefixes = [
        ("下星期", true),
        ("下周", true),
        ("本星期", false),
        ("本周", false),
        ("星期", false),
        ("周", false),
    ];
    let days = [
        ("一", Weekday::Mon),
        ("二", Weekday::Tue),
        ("三", Weekday::Wed),
        ("四", Weekday::Thu),
        ("五", Weekday::Fri),
        ("六", Weekday::Sat),
        ("日", Weekday::Sun),
        ("天", Weekday::Sun),
    ];
    for (prefix, force_next_week) in prefixes {
        for (d_str, wd) in days {
            let pat = format!("{prefix}{d_str}");
            if let Some(pos) = input.find(&pat) {
                let date = next_weekday(today, wd, force_next_week);
                let mut cleaned = String::with_capacity(input.len());
                cleaned.push_str(&input[..pos]);
                cleaned.push(' ');
                cleaned.push_str(&input[pos + pat.len()..]);
                return Some((cleaned, date));
            }
        }
    }
    None
}

fn extract_en_relative_date(input: &str, today: NaiveDate) -> Option<(String, NaiveDate)> {
    let lower = input.to_lowercase();
    if let Some(pos) = lower.find("day after tomorrow") {
        return Some((
            remove_span(input, pos, "day after tomorrow".len()),
            today + Duration::days(2),
        ));
    }

    let tokens: Vec<&str> = input.split_whitespace().collect();
    let lower_tokens: Vec<String> = tokens.iter().map(|t| t.to_lowercase()).collect();

    for i in 0..tokens.len() {
        let w = lower_tokens[i].trim_matches(|c: char| !c.is_alphanumeric());
        if matches!(w, "today") {
            return Some((remove_token_range(input, i, i + 1), today));
        }
        if matches!(w, "tomorrow" | "tmr") {
            return Some((
                remove_token_range(input, i, i + 1),
                today + Duration::days(1),
            ));
        }
        if w == "next" && i + 1 < tokens.len() {
            let next_w = lower_tokens[i + 1].trim_matches(|c: char| !c.is_alphanumeric());
            if let Some(wd) = parse_en_weekday(next_w) {
                return Some((
                    remove_token_range(input, i, i + 2),
                    next_weekday(today, wd, true),
                ));
            }
        }
        if let Some(wd) = parse_en_weekday(w) {
            return Some((
                remove_token_range(input, i, i + 1),
                next_weekday(today, wd, false),
            ));
        }
    }
    None
}

fn parse_en_weekday(w: &str) -> Option<Weekday> {
    match w {
        "mon" | "monday" => Some(Weekday::Mon),
        "tue" | "tues" | "tuesday" => Some(Weekday::Tue),
        "wed" | "wednesday" => Some(Weekday::Wed),
        "thu" | "thur" | "thurs" | "thursday" => Some(Weekday::Thu),
        "fri" | "friday" => Some(Weekday::Fri),
        "sat" | "saturday" => Some(Weekday::Sat),
        "sun" | "sunday" => Some(Weekday::Sun),
        _ => None,
    }
}

fn next_weekday(today: NaiveDate, target: Weekday, force_next_week: bool) -> NaiveDate {
    let today_num = today.weekday().num_days_from_monday() as i64;
    let target_num = target.num_days_from_monday() as i64;
    if force_next_week {
        let days_to_next_monday = 7 - today_num;
        today + Duration::days(days_to_next_monday + target_num)
    } else {
        let mut delta = target_num - today_num;
        if delta < 0 {
            delta += 7;
        }
        today + Duration::days(delta)
    }
}

fn extract_cn_time(input: &str) -> Option<(String, NaiveTime)> {
    let periods = [
        ("凌晨", 0u32, false),
        ("早上", 0, false),
        ("上午", 0, false),
        ("中午", 12, true),
        ("下午", 12, true),
        ("傍晚", 12, true),
        ("晚上", 12, true),
        ("今晚", 12, true),
    ];

    // Check for "<period>?<hour>点(<min>分?|半)?"
    let dot_pos = input.find('点')?;
    let before = &input[..dot_pos];
    let after = &input[dot_pos + '点'.len_utf8()..];

    let (hour_raw, hour_byte_len) = parse_trailing_cn_or_ascii_num(before)?;
    let num_start = dot_pos - hour_byte_len;
    let prefix_slice = &input[..num_start];

    let mut span_start = num_start;
    let mut pm = false;
    for (p, _, is_pm) in periods {
        if let Some(stripped) = prefix_slice.strip_suffix(p) {
            span_start = stripped.len();
            pm = is_pm;
            break;
        }
    }

    let mut minute = 0u32;
    let mut span_end = dot_pos + '点'.len_utf8();
    if after.starts_with('半') {
        minute = 30;
        span_end += '半'.len_utf8();
    } else if after.starts_with('整') {
        span_end += '整'.len_utf8();
    } else if let Some((m_val, m_len)) = parse_leading_cn_or_ascii_num(after) {
        if m_val < 60 {
            minute = m_val;
            span_end += m_len;
            if input[span_end..].starts_with('分') {
                span_end += '分'.len_utf8();
            }
        }
    }

    let mut hour = hour_raw;
    if pm && hour < 12 {
        hour += 12;
    }
    let time = NaiveTime::from_hms_opt(hour, minute, 0)?;

    let mut cleaned = String::with_capacity(input.len());
    cleaned.push_str(&input[..span_start]);
    cleaned.push(' ');
    cleaned.push_str(&input[span_end..]);
    Some((cleaned, time))
}

fn parse_trailing_cn_or_ascii_num(s: &str) -> Option<(u32, usize)> {
    // Try trailing ASCII digits (1-2 chars)
    let bytes = s.as_bytes();
    let mut i = bytes.len();
    while i > 0 && bytes[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i < bytes.len() {
        let v: u32 = s[i..].parse().ok()?;
        if v <= 23 {
            return Some((v, bytes.len() - i));
        }
    }

    // Try Chinese numerals (一..十二, 两)
    let cn_nums = [
        ("十二", 12),
        ("十一", 11),
        ("十", 10),
        ("九", 9),
        ("八", 8),
        ("七", 7),
        ("六", 6),
        ("五", 5),
        ("四", 4),
        ("三", 3),
        ("两", 2),
        ("二", 2),
        ("一", 1),
    ];
    for (kw, val) in cn_nums {
        if s.ends_with(kw) {
            return Some((val, kw.len()));
        }
    }
    None
}

fn parse_leading_cn_or_ascii_num(s: &str) -> Option<(u32, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() && i < 2 {
        i += 1;
    }
    if i > 0 {
        let v: u32 = s[..i].parse().ok()?;
        return Some((v, i));
    }
    None
}

fn extract_en_or_24h_time(input: &str) -> Option<(String, NaiveTime)> {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    let lower: Vec<String> = tokens.iter().map(|t| t.to_lowercase()).collect();

    for i in 0..tokens.len() {
        let tok = &lower[i];
        // Handle "9am", "3:30pm", "14:30"
        if let Some(t) = parse_single_time_token(tok) {
            let start = if i > 0 && lower[i - 1] == "at" {
                i - 1
            } else {
                i
            };
            return Some((remove_token_range(input, start, i + 1), t));
        }
        // Handle "3 pm", "9:30 am"
        if i + 1 < tokens.len() && matches!(lower[i + 1].as_str(), "am" | "pm") {
            let combined = format!("{}{}", tok, lower[i + 1]);
            if let Some(t) = parse_single_time_token(&combined) {
                let start = if i > 0 && lower[i - 1] == "at" {
                    i - 1
                } else {
                    i
                };
                return Some((remove_token_range(input, start, i + 2), t));
            }
        }
    }
    None
}

fn parse_single_time_token(tok: &str) -> Option<NaiveTime> {
    let tok = tok.trim_matches(|c: char| c == ',' || c == '.');
    if let Some(stripped) = tok.strip_suffix("am").or_else(|| tok.strip_suffix("pm")) {
        let is_pm = tok.ends_with("pm");
        let (mut h, m) = if let Some((hs, ms)) = stripped.split_once(':') {
            (hs.parse::<u32>().ok()?, ms.parse::<u32>().ok()?)
        } else {
            (stripped.parse::<u32>().ok()?, 0)
        };
        if h == 0 || h > 12 || m >= 60 {
            return None;
        }
        if is_pm && h < 12 {
            h += 12;
        } else if !is_pm && h == 12 {
            h = 0;
        }
        return NaiveTime::from_hms_opt(h, m, 0);
    }

    if let Some((hs, ms)) = tok.split_once(':') {
        if hs.len() <= 2 && ms.len() == 2 {
            let h: u32 = hs.parse().ok()?;
            let m: u32 = ms.parse().ok()?;
            return NaiveTime::from_hms_opt(h, m, 0);
        }
    }
    None
}

fn remove_span(input: &str, start: usize, len: usize) -> String {
    let mut out = String::with_capacity(input.len());
    out.push_str(&input[..start]);
    out.push(' ');
    out.push_str(&input[start + len..]);
    out
}

fn remove_token_range(input: &str, start_tok: usize, end_tok: usize) -> String {
    input
        .split_whitespace()
        .enumerate()
        .filter(|(idx, _)| *idx < start_tok || *idx >= end_tok)
        .map(|(_, t)| t)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chinese_natural_language() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let res = parse_quick_add("明天下午三点半开会 #工作 !高", today);
        assert_eq!(res.clean_title, "开会");
        assert_eq!(res.due_date, NaiveDate::from_ymd_opt(2026, 12, 26));
        assert_eq!(res.time, NaiveTime::from_hms_opt(15, 30, 0));
        assert_eq!(res.list_hint.as_deref(), Some("工作"));
        assert_eq!(res.priority, Some(TaskPriority::High));
    }

    #[test]
    fn parses_english_natural_language() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let res = parse_quick_add("Send the proposal tomorrow at 9 am #Work !p2", today);
        assert_eq!(res.clean_title, "Send the proposal");
        assert_eq!(res.due_date, NaiveDate::from_ymd_opt(2026, 12, 26));
        assert_eq!(res.time, NaiveTime::from_hms_opt(9, 0, 0));
        assert_eq!(res.list_hint.as_deref(), Some("Work"));
        assert_eq!(res.priority, Some(TaskPriority::Medium));
    }

    #[test]
    fn parses_iso_and_cn_dates() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let res = parse_quick_add("2026-12-31 18:00 跨年晚饭", today);
        assert_eq!(res.clean_title, "跨年晚饭");
        assert_eq!(res.due_date, NaiveDate::from_ymd_opt(2026, 12, 31));
        assert_eq!(res.time, NaiveTime::from_hms_opt(18, 0, 0));

        let res2 = parse_quick_add("12月28日 提交报销", today);
        assert_eq!(res2.clean_title, "提交报销");
        assert_eq!(res2.due_date, NaiveDate::from_ymd_opt(2026, 12, 28));
    }
}
