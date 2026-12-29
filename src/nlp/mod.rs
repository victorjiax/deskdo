use crate::model::{TaskPriority, TaskQuadrant, TaskRecurrence};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Timelike, Weekday};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedQuickAdd {
    pub clean_title: String,
    pub due_date: Option<NaiveDate>,
    pub time: Option<NaiveTime>,
    pub list_hint: Option<String>,
    pub priority: Option<TaskPriority>,
    pub quadrant: Option<TaskQuadrant>,
    pub recurrence: Option<TaskRecurrence>,
}

/// 100% local, zero-latency natural language parser supporting Chinese, English,
/// no-space dates/times (`明天14:30开会`, `明早`, `明晚8点`, `3天后`, `12-30`),
/// recurrence (`每天`, `每周五`, `工作日`, `每月`), `#list` selection, `!priority`,
/// and `!q1..q4` quadrant tags (with or without leading spaces).
pub fn parse_quick_add(input: &str, today: NaiveDate) -> ParsedQuickAdd {
    let mut text = input.trim().to_string();
    let mut due_date: Option<NaiveDate> = None;
    let mut time: Option<NaiveTime> = None;
    let mut list_hint: Option<String> = None;
    let mut priority: Option<TaskPriority> = None;
    let mut quadrant: Option<TaskQuadrant> = None;
    let mut recurrence: Option<TaskRecurrence> = None;

    // 1. Extract #list tag (supports both ` #工作` and no-space `写周报#工作`)
    if let Some((cleaned, tag)) = extract_hash_tag(&text) {
        text = cleaned;
        list_hint = Some(tag);
    }

    // 2. Extract !q1..q4 quadrant tag (supports `!` / `！`, with or without space)
    if let Some((cleaned, q)) = extract_quadrant(&text) {
        text = cleaned;
        quadrant = Some(q);
    }

    // 3. Extract !priority tag (supports `!` / `！`, with or without space)
    if let Some((cleaned, prio)) = extract_priority(&text) {
        text = cleaned;
        priority = Some(prio);
    }

    // 4. Extract recurrence (`每天`, `工作日`, `每周五`, `每周`, `每月`, `daily`, `weekdays`, `weekly`, `monthly`)
    if let Some((cleaned, rec, rec_date)) = extract_recurrence(&text, today) {
        text = cleaned;
        recurrence = Some(rec);
        if due_date.is_none() {
            due_date = rec_date;
        }
    }

    // 5. Extract colloquial Chinese combined date+period (`明早`/`明晚`/`今早`/`今晚`)
    //    Runs BEFORE separate date/time extractors so `明晚8点聚餐` sets BOTH tomorrow AND 20:00!
    let mut fallback_colloquial_time: Option<NaiveTime> = None;
    let mut force_pm_from_colloquial = false;
    if due_date.is_none() {
        if let Some((cleaned, d, default_t, is_pm)) = extract_cn_colloquial_date_period(&text, today)
        {
            text = cleaned;
            due_date = Some(d);
            fallback_colloquial_time = Some(default_t);
            force_pm_from_colloquial = is_pm;
        }
    }

    // 6. Extract explicit ISO / slash dates (`YYYY-MM-DD`, `YYYY/MM/DD`)
    if due_date.is_none() {
        if let Some((cleaned, d)) = extract_ymd_date(&text) {
            text = cleaned;
            due_date = Some(d);
        }
    }

    // 7. Extract Chinese month-day (`12月28日` / `12月28号` / `12月28`)
    if due_date.is_none() {
        if let Some((cleaned, d)) = extract_cn_month_day(&text, today) {
            text = cleaned;
            due_date = Some(d);
        }
    }

    // 8. Extract `N天后` / `三天后` / `in N days`
    if due_date.is_none() {
        if let Some((cleaned, d)) = extract_relative_days_offset(&text, today) {
            text = cleaned;
            due_date = Some(d);
        }
    }

    // 9. Extract short month-day (`12-30`, `12.30`, `12/30`) without colliding with versions (`0.4.1`)
    if due_date.is_none() {
        if let Some((cleaned, d)) = extract_short_month_day(&text, today) {
            text = cleaned;
            due_date = Some(d);
        }
    }

    // 10. Extract Chinese relative & weekday dates (`今天`, `明天`, `后天`, `大后天`, `下周五`, `周三`)
    if due_date.is_none() {
        if let Some((cleaned, d)) = extract_cn_relative_date(&text, today) {
            text = cleaned;
            due_date = Some(d);
        }
    }

    // 11. Extract English relative & weekday dates (`today`, `tomorrow`, `next fri`)
    if due_date.is_none() {
        if let Some((cleaned, d)) = extract_en_relative_date(&text, today) {
            text = cleaned;
            due_date = Some(d);
        }
    }

    // 12. Extract Chinese time expressions (`下午3点半`, `8点`, `上午9点15分`)
    if time.is_none() {
        if let Some((cleaned, mut t)) = extract_cn_time(&text) {
            if force_pm_from_colloquial && t.hour() < 12 {
                if let Some(pm_t) = NaiveTime::from_hms_opt(t.hour() + 12, t.minute(), 0) {
                    t = pm_t;
                }
            }
            text = cleaned;
            time = Some(t);
        }
    }

    // 13. Extract inline 24h time (`14:30`, `14：30`, even with NO spaces like `明天14:30开会`)
    if time.is_none() {
        if let Some((cleaned, mut t)) = extract_inline_24h_time(&text) {
            if force_pm_from_colloquial && t.hour() < 12 {
                if let Some(pm_t) = NaiveTime::from_hms_opt(t.hour() + 12, t.minute(), 0) {
                    t = pm_t;
                }
            }
            text = cleaned;
            time = Some(t);
        }
    }

    // 14. Extract English am/pm time expressions (`9am`, `3:30pm`, `at 3 pm`)
    if time.is_none() {
        if let Some((cleaned, t)) = extract_en_ampm_time(&text) {
            text = cleaned;
            time = Some(t);
        }
    }

    // Apply default time for `明早`/`明晚`/`今早`/`今晚` if no explicit clock hour was provided
    if time.is_none() {
        if let Some(def_t) = fallback_colloquial_time {
            time = Some(def_t);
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
        recurrence,
    }
}

fn collapse_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_tag_boundary_before(input: &str, byte_idx: usize) -> bool {
    if byte_idx == 0 {
        return true;
    }
    let Some(prev) = input[..byte_idx].chars().next_back() else {
        return true;
    };
    prev.is_whitespace()
        || (!prev.is_ascii_alphanumeric() && !matches!(prev, '/' | '.' | '&' | '=' | '?' | '_'))
}

fn extract_hash_tag(input: &str) -> Option<(String, String)> {
    for (idx, ch) in input.char_indices() {
        if ch != '#' || !is_tag_boundary_before(input, idx) {
            continue;
        }
        let rest = &input[idx + ch.len_utf8()..];
        let mut end_rel = 0usize;
        for (r_idx, r_ch) in rest.char_indices() {
            if r_ch.is_whitespace() || matches!(r_ch, '#' | '!' | '！' | ',' | '，' | '。') {
                break;
            }
            end_rel = r_idx + r_ch.len_utf8();
        }
        if end_rel == 0 {
            continue;
        }
        let tag = rest[..end_rel].to_string();
        let span_end = idx + ch.len_utf8() + end_rel;
        return Some((remove_span(input, idx, span_end - idx), tag));
    }
    None
}

fn extract_quadrant(input: &str) -> Option<(String, TaskQuadrant)> {
    let patterns: &[(&str, TaskQuadrant, bool)] = &[
        ("一象限", TaskQuadrant::Q1UrgentImportant, false),
        ("二象限", TaskQuadrant::Q2NotUrgentImportant, false),
        ("三象限", TaskQuadrant::Q3UrgentNotImportant, false),
        ("四象限", TaskQuadrant::Q4Neither, false),
        ("q1", TaskQuadrant::Q1UrgentImportant, true),
        ("q2", TaskQuadrant::Q2NotUrgentImportant, true),
        ("q3", TaskQuadrant::Q3UrgentNotImportant, true),
        ("q4", TaskQuadrant::Q4Neither, true),
    ];
    extract_bang_tag(input, patterns)
}

fn extract_priority(input: &str) -> Option<(String, TaskPriority)> {
    let patterns: &[(&str, TaskPriority, bool)] = &[
        ("medium", TaskPriority::Medium, true),
        ("high", TaskPriority::High, true),
        ("med", TaskPriority::Medium, true),
        ("low", TaskPriority::Low, true),
        ("p1", TaskPriority::High, true),
        ("p2", TaskPriority::Medium, true),
        ("p3", TaskPriority::Low, true),
        ("紧急", TaskPriority::High, false),
        ("高", TaskPriority::High, false),
        ("中", TaskPriority::Medium, false),
        ("低", TaskPriority::Low, false),
        ("h", TaskPriority::High, true),
        ("m", TaskPriority::Medium, true),
        ("l", TaskPriority::Low, true),
        ("1", TaskPriority::High, true),
        ("2", TaskPriority::Medium, true),
        ("3", TaskPriority::Low, true),
    ];
    extract_bang_tag(input, patterns)
}

fn extract_bang_tag<T: Copy>(input: &str, patterns: &[(&str, T, bool)]) -> Option<(String, T)> {
    for (idx, ch) in input.char_indices() {
        if (ch != '!' && ch != '！') || !is_tag_boundary_before(input, idx) {
            continue;
        }
        let after_start = idx + ch.len_utf8();
        let after = &input[after_start..];
        let after_lower = after.to_lowercase();
        for &(kw, val, ascii_word) in patterns {
            if after_lower.starts_with(kw) {
                let matched_len = if ascii_word {
                    kw.len()
                } else {
                    kw.len()
                };
                let rest = &after[matched_len..];
                if ascii_word {
                    if let Some(next_ch) = rest.chars().next() {
                        if next_ch.is_ascii_alphanumeric() {
                            continue;
                        }
                    }
                }
                let span_len = ch.len_utf8() + matched_len;
                return Some((remove_span(input, idx, span_len), val));
            }
        }
    }
    None
}

fn extract_recurrence(
    input: &str,
    today: NaiveDate,
) -> Option<(String, TaskRecurrence, Option<NaiveDate>)> {
    // 1. Check `每周一..每周日` / `每星期一..每星期日` first so it yields BOTH Weekly recurrence AND target weekday
    let wk_prefixes = ["每星期", "每周"];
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
    for prefix in wk_prefixes {
        for (d_str, wd) in days {
            let pat = format!("{prefix}{d_str}");
            if let Some(pos) = input.find(&pat) {
                return Some((
                    remove_span(input, pos, pat.len()),
                    TaskRecurrence::Weekly,
                    Some(next_weekday(today, wd, false)),
                ));
            }
        }
    }

    // 2. Chinese recurrence phrases
    let cn_patterns = [
        ("每个工作日", TaskRecurrence::Weekdays),
        ("工作日", TaskRecurrence::Weekdays),
        ("每天", TaskRecurrence::Daily),
        ("每日", TaskRecurrence::Daily),
        ("每星期", TaskRecurrence::Weekly),
        ("每周", TaskRecurrence::Weekly),
        ("每月", TaskRecurrence::Monthly),
    ];
    for (kw, rec) in cn_patterns {
        if let Some(pos) = input.find(kw) {
            return Some((remove_span(input, pos, kw.len()), rec, None));
        }
    }

    // 3. English recurrence phrases (word-boundary safe)
    let lower = input.to_lowercase();
    for (phrase, rec) in [
        ("every weekday", TaskRecurrence::Weekdays),
        ("every day", TaskRecurrence::Daily),
        ("every week", TaskRecurrence::Weekly),
        ("every month", TaskRecurrence::Monthly),
        ("weekdays", TaskRecurrence::Weekdays),
        ("daily", TaskRecurrence::Daily),
        ("weekly", TaskRecurrence::Weekly),
        ("monthly", TaskRecurrence::Monthly),
    ] {
        if let Some(pos) = find_ascii_word(&lower, phrase) {
            return Some((remove_span(input, pos, phrase.len()), rec, None));
        }
    }

    None
}

fn find_ascii_word(lower_haystack: &str, needle: &str) -> Option<usize> {
    let mut start = 0;
    while let Some(rel) = lower_haystack[start..].find(needle) {
        let pos = start + rel;
        let end = pos + needle.len();
        let left_ok = pos == 0
            || !lower_haystack[..pos]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric());
        let right_ok = end == lower_haystack.len()
            || !lower_haystack[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric());
        if left_ok && right_ok {
            return Some(pos);
        }
        start = pos + 1;
    }
    None
}

/// Handles Chinese colloquial combined date+time-of-day phrases (`明早`, `明晚`, `今早`, `今晚`, `明晨`, `今晨`).
fn extract_cn_colloquial_date_period(
    input: &str,
    today: NaiveDate,
) -> Option<(String, NaiveDate, NaiveTime, bool)> {
    let phrases: &[(&str, i64, u32, bool)] = &[
        ("明早", 1, 8, false),
        ("明晨", 1, 8, false),
        ("明晚", 1, 20, true),
        ("今早", 0, 8, false),
        ("今晨", 0, 8, false),
        ("今晚", 0, 20, true),
    ];
    for &(kw, day_offset, default_hour, is_pm) in phrases {
        if let Some(pos) = input.find(kw) {
            let date = today + Duration::days(day_offset);
            let default_time = NaiveTime::from_hms_opt(default_hour, 0, 0)?;
            return Some((remove_span(input, pos, kw.len()), date, default_time, is_pm));
        }
    }
    None
}

fn extract_ymd_date(input: &str) -> Option<(String, NaiveDate)> {
    let bytes = input.as_bytes();
    let mut i = 0;
    while i + 8 <= bytes.len() {
        if bytes[i].is_ascii_digit()
            && (i == 0 || !bytes[i - 1].is_ascii_digit())
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3].is_ascii_digit()
            && (bytes[i + 4] == b'-' || bytes[i + 4] == b'/')
        {
            let sep = bytes[i + 4];
            let m_start = i + 5;
            let mut m_end = m_start;
            while m_end < bytes.len() && bytes[m_end].is_ascii_digit() && m_end - m_start < 2 {
                m_end += 1;
            }
            if m_end > m_start && m_end < bytes.len() && bytes[m_end] == sep {
                let d_start = m_end + 1;
                let mut d_end = d_start;
                while d_end < bytes.len() && bytes[d_end].is_ascii_digit() && d_end - d_start < 2 {
                    d_end += 1;
                }
                let trailing_ok = d_end == bytes.len() || !bytes[d_end].is_ascii_digit();
                if d_end > d_start && trailing_ok {
                    if let (Ok(y), Ok(m), Ok(d)) = (
                        input[i..i + 4].parse::<i32>(),
                        input[m_start..m_end].parse::<u32>(),
                        input[d_start..d_end].parse::<u32>(),
                    ) {
                        if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                            return Some((remove_span(input, i, d_end - i), date));
                        }
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn extract_cn_month_day(input: &str, today: NaiveDate) -> Option<(String, NaiveDate)> {
    let chars: Vec<(usize, char)> = input.char_indices().collect();
    for (idx, &(byte_pos, ch)) in chars.iter().enumerate() {
        if ch == '月' && idx > 0 {
            let mut start_idx = idx;
            while start_idx > 0 && chars[start_idx - 1].1.is_ascii_digit() {
                start_idx -= 1;
            }
            if start_idx == idx {
                continue;
            }
            let m_start = chars[start_idx].0;
            let month: u32 = input[m_start..byte_pos].parse().ok()?;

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

            if let Some(date) = resolve_month_day(today, month, day) {
                return Some((remove_span(input, m_start, span_end - m_start), date));
            }
        }
    }
    None
}

/// Extracts `3天后` / `三天后` / `in 3 days` relative offsets.
fn extract_relative_days_offset(input: &str, today: NaiveDate) -> Option<(String, NaiveDate)> {
    if let Some(pos) = input.find("天后") {
        let before = input[..pos].trim_end();
        if let Some((days, num_len)) = parse_trailing_day_count(before) {
            if (1..=365).contains(&days) {
                let num_start = before.len() - num_len;
                let span_end = pos + "天后".len();
                return Some((
                    remove_span(input, num_start, span_end - num_start),
                    today + Duration::days(days as i64),
                ));
            }
        }
    }
    // English: `in 3 days` / `in 1 day`
    let tokens: Vec<&str> = input.split_whitespace().collect();
    let lower: Vec<String> = tokens.iter().map(|t| t.to_lowercase()).collect();
    for i in 0..tokens.len().saturating_sub(2) {
        if lower[i] == "in" && matches!(lower[i + 2].as_str(), "day" | "days") {
            if let Ok(days) = lower[i + 1].parse::<i64>() {
                if (1..=365).contains(&days) {
                    return Some((remove_token_range(input, i, i + 3), today + Duration::days(days)));
                }
            }
        }
    }
    None
}

fn parse_trailing_day_count(s: &str) -> Option<(u32, usize)> {
    let bytes = s.as_bytes();
    let mut i = bytes.len();
    while i > 0 && bytes[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i < bytes.len() {
        let v: u32 = s[i..].parse().ok()?;
        return Some((v, bytes.len() - i));
    }
    let cn_nums = [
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

/// Extracts short month-day dates such as `12-30`, `12.30`, `12/30` (guards against `v0.4.1`, `1.2.3`, or decimals inside words).
fn extract_short_month_day(input: &str, today: NaiveDate) -> Option<(String, NaiveDate)> {
    let bytes = input.as_bytes();
    let mut i = 0;
    while i + 3 <= bytes.len() {
        if bytes[i].is_ascii_digit() {
            let prev_bad = i > 0
                && (bytes[i - 1].is_ascii_alphanumeric()
                    || matches!(bytes[i - 1], b'.' | b'-' | b'/' | b':'));
            if prev_bad {
                i += 1;
                continue;
            }
            let mut m_end = i;
            while m_end < bytes.len() && bytes[m_end].is_ascii_digit() && m_end - i < 2 {
                m_end += 1;
            }
            if m_end < bytes.len() && matches!(bytes[m_end], b'-' | b'.' | b'/') {
                let sep = bytes[m_end];
                let d_start = m_end + 1;
                let mut d_end = d_start;
                while d_end < bytes.len() && bytes[d_end].is_ascii_digit() && d_end - d_start < 2 {
                    d_end += 1;
                }
                let next_bad = d_end < bytes.len()
                    && (bytes[d_end].is_ascii_alphanumeric()
                        || matches!(bytes[d_end], b'.' | b'-' | b'/' | b':'));
                if d_end > d_start && !next_bad {
                    if let (Ok(m), Ok(d)) = (
                        input[i..m_end].parse::<u32>(),
                        input[d_start..d_end].parse::<u32>(),
                    ) {
                        // For `.` separator require realistic month (1..=12) and day (1..=31)
                        // and avoid `1.5` style decimals where day is 1 digit unless sep is `-` or `/`
                        let ok_dot = sep != b'.' || (d_end - d_start == 2) || d >= 10;
                        if ok_dot && (1..=12).contains(&m) && (1..=31).contains(&d) {
                            if let Some(date) = resolve_month_day(today, m, d) {
                                return Some((remove_span(input, i, d_end - i), date));
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn resolve_month_day(today: NaiveDate, month: u32, day: u32) -> Option<NaiveDate> {
    let mut year = today.year();
    let candidate = NaiveDate::from_ymd_opt(year, month, day)?;
    if candidate < today - Duration::days(30) {
        year += 1;
        Some(NaiveDate::from_ymd_opt(year, month, day).unwrap_or(candidate))
    } else {
        Some(candidate)
    }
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
            return Some((
                remove_span(input, pos, kw.len()),
                today + Duration::days(offset),
            ));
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
                return Some((remove_span(input, pos, pat.len()), date));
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

    Some((remove_span(input, span_start, span_end - span_start), time))
}

/// Extracts `HH:MM` or fullwidth `HH：MM` anywhere in the string, even with NO surrounding spaces
/// (e.g. `明天14:30开会`, `9:00晨会`, `下午3:30评审`).
fn extract_inline_24h_time(input: &str) -> Option<(String, NaiveTime)> {
    let periods = [
        ("凌晨", false),
        ("早上", false),
        ("上午", false),
        ("中午", true),
        ("下午", true),
        ("傍晚", true),
        ("晚上", true),
    ];

    for (colon_pos, ch) in input.char_indices() {
        if ch != ':' && ch != '：' {
            continue;
        }
        let before = &input[..colon_pos];
        let after = &input[colon_pos + ch.len_utf8()..];

        // Extract 1-2 digits before colon
        let b_bytes = before.as_bytes();
        let mut h_start = b_bytes.len();
        while h_start > 0 && b_bytes[h_start - 1].is_ascii_digit() {
            h_start -= 1;
        }
        let h_len = b_bytes.len() - h_start;
        if !(1..=2).contains(&h_len) {
            continue;
        }
        // Guard against URLs like `http://` or timestamps `12:30:45`
        if h_start > 0 && matches!(b_bytes[h_start - 1], b':' | b'/') {
            continue;
        }

        // Extract exact 2 digits after colon
        let a_bytes = after.as_bytes();
        if a_bytes.len() < 2 || !a_bytes[0].is_ascii_digit() || !a_bytes[1].is_ascii_digit() {
            continue;
        }
        if a_bytes.len() > 2 && (a_bytes[2].is_ascii_digit() || a_bytes[2] == b':') {
            continue;
        }

        let Ok(mut hour) = before[h_start..].parse::<u32>() else {
            continue;
        };
        let Ok(minute) = after[..2].parse::<u32>() else {
            continue;
        };
        if hour > 23 || minute >= 60 {
            continue;
        }

        let mut span_start = h_start;
        let mut span_end = colon_pos + ch.len_utf8() + 2;

        // Consume optional trailing `am`/`pm`
        let tail_lower = input[span_end..].to_lowercase();
        if tail_lower.starts_with("am") || tail_lower.starts_with("pm") {
            let is_pm = tail_lower.starts_with("pm");
            if (1..=12).contains(&hour) {
                if is_pm && hour < 12 {
                    hour += 12;
                } else if !is_pm && hour == 12 {
                    hour = 0;
                }
                span_end += 2;
            }
        } else {
            // Consume optional Chinese period prefix immediately before hour (`下午3:30`)
            let prefix_slice = &input[..h_start];
            for (p, is_pm) in periods {
                if let Some(stripped) = prefix_slice.strip_suffix(p) {
                    span_start = stripped.len();
                    if is_pm && hour < 12 {
                        hour += 12;
                    }
                    break;
                }
            }
        }

        // Consume optional English `at ` prefix
        if input[..span_start].to_lowercase().ends_with("at ") {
            let candidate = span_start - 3;
            if candidate == 0
                || input[..candidate]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_whitespace())
            {
                span_start = candidate;
            }
        }

        if let Some(t) = NaiveTime::from_hms_opt(hour, minute, 0) {
            return Some((remove_span(input, span_start, span_end - span_start), t));
        }
    }
    None
}

fn parse_trailing_cn_or_ascii_num(s: &str) -> Option<(u32, usize)> {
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

fn extract_en_ampm_time(input: &str) -> Option<(String, NaiveTime)> {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    let lower: Vec<String> = tokens.iter().map(|t| t.to_lowercase()).collect();

    for i in 0..tokens.len() {
        let tok = &lower[i];
        if let Some(t) = parse_single_ampm_token(tok) {
            let start = if i > 0 && lower[i - 1] == "at" {
                i - 1
            } else {
                i
            };
            return Some((remove_token_range(input, start, i + 1), t));
        }
        if i + 1 < tokens.len() && matches!(lower[i + 1].as_str(), "am" | "pm") {
            let combined = format!("{}{}", tok, lower[i + 1]);
            if let Some(t) = parse_single_ampm_token(&combined) {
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

fn parse_single_ampm_token(tok: &str) -> Option<NaiveTime> {
    let tok = tok.trim_matches(|c: char| c == ',' || c == '.');
    let stripped = tok.strip_suffix("am").or_else(|| tok.strip_suffix("pm"))?;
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
    NaiveTime::from_hms_opt(h, m, 0)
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
    fn parses_no_space_chinese_time_and_tags() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let res = parse_quick_add("明天14:30开会#工作!高", today);
        assert_eq!(res.clean_title, "开会");
        assert_eq!(res.due_date, NaiveDate::from_ymd_opt(2026, 12, 26));
        assert_eq!(res.time, NaiveTime::from_hms_opt(14, 30, 0));
        assert_eq!(res.list_hint.as_deref(), Some("工作"));
        assert_eq!(res.priority, Some(TaskPriority::High));

        let res2 = parse_quick_add("后天9：15体检！q1", today);
        assert_eq!(res2.clean_title, "体检");
        assert_eq!(res2.due_date, NaiveDate::from_ymd_opt(2026, 12, 27));
        assert_eq!(res2.time, NaiveTime::from_hms_opt(9, 15, 0));
        assert_eq!(res2.quadrant, Some(TaskQuadrant::Q1UrgentImportant));
    }

    #[test]
    fn parses_colloquial_periods_offsets_short_dates_and_recurrence() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap(); // Friday

        let r1 = parse_quick_add("明晚8点聚餐", today);
        assert_eq!(r1.clean_title, "聚餐");
        assert_eq!(r1.due_date, NaiveDate::from_ymd_opt(2026, 12, 26));
        assert_eq!(r1.time, NaiveTime::from_hms_opt(20, 0, 0));

        let r2 = parse_quick_add("明早提交设计稿", today);
        assert_eq!(r2.clean_title, "提交设计稿");
        assert_eq!(r2.due_date, NaiveDate::from_ymd_opt(2026, 12, 26));
        assert_eq!(r2.time, NaiveTime::from_hms_opt(8, 0, 0));

        let r3 = parse_quick_add("3天后复查", today);
        assert_eq!(r3.clean_title, "复查");
        assert_eq!(r3.due_date, NaiveDate::from_ymd_opt(2026, 12, 28));

        let r4 = parse_quick_add("12-30 年终总结", today);
        assert_eq!(r4.clean_title, "年终总结");
        assert_eq!(r4.due_date, NaiveDate::from_ymd_opt(2026, 12, 30));

        let r5 = parse_quick_add("每天早上9点站会", today);
        assert_eq!(r5.clean_title, "站会");
        assert_eq!(r5.recurrence, Some(TaskRecurrence::Daily));
        assert_eq!(r5.time, NaiveTime::from_hms_opt(9, 0, 0));

        let r6 = parse_quick_add("工作日 18:00 写日报", today);
        assert_eq!(r6.clean_title, "写日报");
        assert_eq!(r6.recurrence, Some(TaskRecurrence::Weekdays));
        assert_eq!(r6.time, NaiveTime::from_hms_opt(18, 0, 0));

        let r7 = parse_quick_add("每周一 10:00 周会", today);
        assert_eq!(r7.clean_title, "周会");
        assert_eq!(r7.recurrence, Some(TaskRecurrence::Weekly));
        assert_eq!(r7.due_date, NaiveDate::from_ymd_opt(2026, 12, 28)); // next Monday
        assert_eq!(r7.time, NaiveTime::from_hms_opt(10, 0, 0));

        // Guard: version string must NOT be misparsed as a date
        let r8 = parse_quick_add("发布 DeskDo v0.4.1", today);
        assert_eq!(r8.clean_title, "发布 DeskDo v0.4.1");
        assert_eq!(r8.due_date, None);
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
