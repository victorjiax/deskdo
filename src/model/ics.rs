use crate::model::CalendarEvent;
use chrono::{
    DateTime, Datelike, Duration, FixedOffset, Local, NaiveDate, NaiveDateTime, NaiveTime,
    TimeZone, Utc, Weekday,
};
use std::collections::HashSet;

/// Normalizes `webcal://` / `webcals://` subscription URLs (common in Outlook & Apple Calendar)
/// into standard `https://` URLs supported by `reqwest`.
pub fn normalize_ics_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("webcal://") {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("webcals://") {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("WEBCAL://") {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("WEBCALS://") {
        format!("https://{rest}")
    } else {
        trimmed.to_string()
    }
}

/// Extracts the first clickable video-meeting link (Microsoft Teams, Zoom, Google Meet,
/// Tencent Meeting, Feishu, DingTalk, Webex) or general HTTPS URL from a `CalendarEvent`.
pub fn extract_meeting_url(ev: &CalendarEvent) -> Option<String> {
    let preferred_hosts = [
        "teams.microsoft.com",
        "teams.live.com",
        "meet.google.com",
        "zoom.us",
        "meeting.tencent.com",
        "wemeet.qq.com",
        "vc.feishu.cn",
        "meetings.dingtalk.com",
        "webex.com",
    ];

    let mut fallback: Option<String> = None;
    let sources: [Option<&str>; 3] = [
        ev.html_link.as_deref(),
        ev.location.as_deref(),
        ev.description.as_deref(),
    ];

    for src in sources.into_iter().flatten() {
        for raw_url in find_urls_in_text(src) {
            let lower = raw_url.to_ascii_lowercase();
            if preferred_hosts.iter().any(|h| lower.contains(h)) {
                return Some(raw_url);
            }
            if fallback.is_none() {
                fallback = Some(raw_url);
            }
        }
    }
    fallback
}

fn find_urls_in_text(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest
        .find("https://")
        .or_else(|| rest.find("http://"))
    {
        let slice = &rest[pos..];
        let end = slice
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | ')' | ']' | '}')
            })
            .unwrap_or(slice.len());
        let candidate = slice[..end].trim_end_matches(['.', ',', ';', ':']);
        if candidate.len() > 10 {
            out.push(candidate.to_string());
        }
        rest = &slice[end..];
    }
    out
}

/// Lightweight, zero-dependency RFC 5545 iCalendar (`.ics`) VEVENT parser with Outlook & Google
/// Calendar compatibility:
/// - Folded lines (`\r\n ` / `\n\t`) and RFC 5545 text unescaping (`\,`, `\;`, `\n`, `\\`)
/// - `VALUE=DATE` all-day events, UTC `Z` datetimes, and Outlook Windows `TZID` offset conversion
/// - `RRULE` recurrence expansion (`DAILY`, `WEEKLY` + `BYDAY`, `MONTHLY`, `YEARLY`, `INTERVAL`,
///   `COUNT`, `UNTIL`) bounded to `[today - 90d, today + 180d]` with `EXDATE` exclusions
/// - `URL` / `SUMMARY` / `DESCRIPTION` / `LOCATION` extraction
pub fn parse_ics_events(
    ics_text: &str,
    calendar_id: &str,
    color_hex: &str,
) -> Vec<CalendarEvent> {
    let today = Local::now().date_naive();
    parse_ics_events_with_anchor(ics_text, calendar_id, color_hex, today)
}

pub fn parse_ics_events_with_anchor(
    ics_text: &str,
    calendar_id: &str,
    color_hex: &str,
    anchor_today: NaiveDate,
) -> Vec<CalendarEvent> {
    let unfolded = unfold_ics_lines(ics_text);
    let mut events = Vec::new();
    let mut in_vevent = false;

    let mut uid: Option<String> = None;
    let mut summary: Option<String> = None;
    let mut description: Option<String> = None;
    let mut location: Option<String> = None;
    let mut url_prop: Option<String> = None;
    let mut dtstart: Option<(NaiveDate, Option<NaiveTime>, bool)> = None;
    let mut dtend: Option<(NaiveDate, Option<NaiveTime>, bool)> = None;
    let mut rrule: Option<String> = None;
    let mut exdates: HashSet<NaiveDate> = HashSet::new();
    let mut seq_idx: usize = 0;

    let window_start = anchor_today - Duration::days(90);
    let window_end = anchor_today + Duration::days(180);

    for line in unfolded {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_vevent = true;
            uid = None;
            summary = None;
            description = None;
            location = None;
            url_prop = None;
            dtstart = None;
            dtend = None;
            rrule = None;
            exdates.clear();
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") {
            if in_vevent {
                if let (Some(sum), Some((sd, st, all_day))) = (summary.take(), dtstart.take()) {
                    let (ed, et) = match dtend.take() {
                        Some((raw_ed, raw_et, end_all_day)) => {
                            if all_day || end_all_day {
                                let inclusive = if raw_ed > sd {
                                    raw_ed - Duration::days(1)
                                } else {
                                    sd
                                };
                                (inclusive, None)
                            } else {
                                (raw_ed.max(sd), raw_et)
                            }
                        }
                        None => (sd, None),
                    };

                    seq_idx += 1;
                    let is_caldav = calendar_id.starts_with("caldav:");
                    let base_id = uid
                        .take()
                        .filter(|s| !s.is_empty())
                        .map(|u| {
                            if is_caldav {
                                u
                            } else {
                                format!("ics:{calendar_id}:{u}")
                            }
                        })
                        .unwrap_or_else(|| {
                            if is_caldav {
                                format!("caldav-{sd}-{seq_idx}")
                            } else {
                                format!("ics:{calendar_id}:{sd}:{seq_idx}")
                            }
                        });

                    let base_ev = CalendarEvent {
                        id: base_id,
                        calendar_id: calendar_id.to_string(),
                        summary: sum,
                        description: description.take().filter(|s| !s.is_empty()),
                        location: location.take().filter(|s| !s.is_empty()),
                        html_link: url_prop.take().filter(|s| !s.is_empty()),
                        color_hex: color_hex.to_string(),
                        all_day,
                        start_date: sd,
                        end_date: ed,
                        start_time: st,
                        end_time: et,
                        start_rfc3339: None,
                        end_rfc3339: None,
                    };

                    if let Some(rule_str) = rrule.take() {
                        let expanded = expand_rrule_instances(
                            &base_ev,
                            &rule_str,
                            &exdates,
                            window_start,
                            window_end,
                        );
                        if expanded.is_empty() && !exdates.contains(&sd) {
                            let mut fallback_ev = base_ev;
                            if is_caldav {
                                fallback_ev.id =
                                    format!("{}#{}", fallback_ev.id, sd.format("%Y%m%d"));
                            }
                            events.push(fallback_ev);
                        } else {
                            events.extend(expanded);
                        }
                    } else {
                        events.push(base_ev);
                    }
                }
            }
            in_vevent = false;
            continue;
        }

        if !in_vevent {
            continue;
        }

        let Some((raw_key, raw_val)) = line.split_once(':') else {
            continue;
        };
        let key_upper = raw_key.to_ascii_uppercase();
        let prop_name = key_upper.split(';').next().unwrap_or("");
        let val = raw_val.trim();

        match prop_name {
            "UID" => uid = Some(val.to_string()),
            "SUMMARY" => summary = Some(unescape_ics_text(val)),
            "DESCRIPTION" => description = Some(unescape_ics_text(val)),
            "LOCATION" => location = Some(unescape_ics_text(val)),
            "URL" => url_prop = Some(val.to_string()),
            "RRULE" => rrule = Some(val.to_string()),
            "EXDATE" => {
                let tzid = extract_tzid_param(raw_key);
                let is_date = key_upper.contains("VALUE=DATE");
                for part in val.split(',') {
                    if let Some((d, _, _)) = parse_ics_datetime(part.trim(), is_date, tzid.as_deref()) {
                        exdates.insert(d);
                    }
                }
            }
            "DTSTART" => {
                let is_date_param = key_upper.contains("VALUE=DATE");
                let tzid = extract_tzid_param(raw_key);
                dtstart = parse_ics_datetime(val, is_date_param, tzid.as_deref());
            }
            "DTEND" => {
                let is_date_param = key_upper.contains("VALUE=DATE");
                let tzid = extract_tzid_param(raw_key);
                dtend = parse_ics_datetime(val, is_date_param, tzid.as_deref());
            }
            _ => {}
        }
    }

    events
}

/// Returns `true` when `id` carries the `#YYYYMMDD` suffix emitted for `RRULE`-expanded
/// occurrences, so CalDAV write/delete UI can keep recurring series read-only and safe.
pub fn is_rrule_expanded_event_id(id: &str) -> bool {
    if let Some((_, suffix)) = id.rsplit_once('#') {
        suffix.len() == 8 && suffix.bytes().all(|b| b.is_ascii_digit())
    } else {
        false
    }
}

fn expand_rrule_instances(
    base: &CalendarEvent,
    rule: &str,
    exdates: &HashSet<NaiveDate>,
    window_start: NaiveDate,
    window_end: NaiveDate,
) -> Vec<CalendarEvent> {
    let mut freq = "";
    let mut interval: i64 = 1;
    let mut count: Option<usize> = None;
    let mut until: Option<NaiveDate> = None;
    let mut bydays: Vec<Weekday> = Vec::new();

    for part in rule.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let ku = k.trim().to_ascii_uppercase();
        let vu = v.trim().to_ascii_uppercase();
        match ku.as_str() {
            "FREQ" => {
                freq = match vu.as_str() {
                    "DAILY" => "DAILY",
                    "WEEKLY" => "WEEKLY",
                    "MONTHLY" => "MONTHLY",
                    "YEARLY" => "YEARLY",
                    _ => "",
                };
            }
            "INTERVAL" => {
                if let Ok(n) = vu.parse::<i64>() {
                    interval = n.clamp(1, 366);
                }
            }
            "COUNT" => {
                if let Ok(n) = vu.parse::<usize>() {
                    count = Some(n.min(500));
                }
            }
            "UNTIL" => {
                if let Some((d, _, _)) = parse_ics_datetime(&vu, false, None) {
                    until = Some(d);
                }
            }
            "BYDAY" => {
                for tok in vu.split(',') {
                    let t = tok.trim();
                    let code = if t.len() >= 2 { &t[t.len() - 2..] } else { t };
                    if let Some(wd) = parse_ics_weekday(code) {
                        if !bydays.contains(&wd) {
                            bydays.push(wd);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if freq.is_empty() {
        return Vec::new();
    }

    let span_days = (base.end_date - base.start_date).num_days().max(0);
    let effective_end = until.map(|u| u.min(window_end)).unwrap_or(window_end);
    if base.start_date > effective_end {
        return Vec::new();
    }

    let mut out = Vec::new();
    let max_emitted = 120usize;
    let mut generated_total = 0usize;

    let mut push_date = |d: NaiveDate| -> bool {
        if d < base.start_date {
            return true;
        }
        if let Some(u) = until {
            if d > u {
                return false;
            }
        }
        if d > window_end {
            return false;
        }
        generated_total += 1;
        if let Some(c) = count {
            if generated_total > c {
                return false;
            }
        }
        let end_d = d + Duration::days(span_days);
        if end_d >= window_start && !exdates.contains(&d) {
            let mut inst = base.clone();
            inst.id = format!("{}#{}", base.id, d.format("%Y%m%d"));
            inst.start_date = d;
            inst.end_date = end_d;
            out.push(inst);
        }
        out.len() < max_emitted
    };

    match freq {
        "DAILY" => {
            let mut cur = base.start_date;
            // Fast-forward only when COUNT is not set so COUNT remains exact
            if count.is_none() && cur < window_start {
                let delta = (window_start - cur).num_days();
                let steps = (delta / interval).saturating_sub(1);
                cur += Duration::days(steps * interval);
            }
            let mut safety = 0;
            while cur <= effective_end && safety < 2000 {
                safety += 1;
                if !push_date(cur) {
                    break;
                }
                cur += Duration::days(interval);
            }
        }
        "WEEKLY" => {
            let days = if bydays.is_empty() {
                vec![base.start_date.weekday()]
            } else {
                bydays
            };
            // Anchor Monday of start_date's week
            let start_mon = base.start_date
                - Duration::days(base.start_date.weekday().num_days_from_monday() as i64);
            let mut week_mon = start_mon;
            if count.is_none() && week_mon + Duration::days(6) < window_start {
                let delta_weeks = (window_start - week_mon).num_days() / 7;
                let steps = (delta_weeks / interval).saturating_sub(1);
                week_mon += Duration::days(steps * interval * 7);
            }
            let mut safety = 0;
            'outer: while week_mon <= effective_end && safety < 600 {
                safety += 1;
                for offset in 0..7i64 {
                    let d = week_mon + Duration::days(offset);
                    if days.contains(&d.weekday()) && d >= base.start_date && !push_date(d) {
                        break 'outer;
                    }
                }
                week_mon += Duration::days(interval * 7);
            }
        }
        "MONTHLY" => {
            let anchor_day = base.start_date.day();
            let mut year = base.start_date.year();
            let mut month = base.start_date.month() as i32;
            let mut safety = 0;
            while safety < 240 {
                safety += 1;
                if let Some(d) = clamp_ymd(year, month as u32, anchor_day) {
                    if d > effective_end || !push_date(d) {
                        break;
                    }
                }
                month += interval as i32;
                while month > 12 {
                    month -= 12;
                    year += 1;
                }
            }
        }
        "YEARLY" => {
            let mut year = base.start_date.year();
            let month = base.start_date.month();
            let day = base.start_date.day();
            let mut safety = 0;
            while safety < 40 {
                safety += 1;
                if let Some(d) = clamp_ymd(year, month, day) {
                    if d > effective_end || !push_date(d) {
                        break;
                    }
                }
                year += interval as i32;
            }
        }
        _ => {}
    }

    out
}

fn clamp_ymd(year: i32, month: u32, day: u32) -> Option<NaiveDate> {
    let mut d = day.min(31);
    while d >= 28 {
        if let Some(date) = NaiveDate::from_ymd_opt(year, month, d) {
            return Some(date);
        }
        d -= 1;
    }
    NaiveDate::from_ymd_opt(year, month, d)
}

fn parse_ics_weekday(code: &str) -> Option<Weekday> {
    match code {
        "MO" => Some(Weekday::Mon),
        "TU" => Some(Weekday::Tue),
        "WE" => Some(Weekday::Wed),
        "TH" => Some(Weekday::Thu),
        "FR" => Some(Weekday::Fri),
        "SA" => Some(Weekday::Sat),
        "SU" => Some(Weekday::Sun),
        _ => None,
    }
}

fn extract_tzid_param(raw_key: &str) -> Option<String> {
    for param in raw_key.split(';').skip(1) {
        if let Some((k, v)) = param.split_once('=') {
            if k.trim().eq_ignore_ascii_case("TZID") {
                return Some(v.trim().trim_matches('"').to_string());
            }
        }
    }
    None
}

/// Maps common Microsoft Windows TZIDs (used by Outlook `.ics` exports) and IANA names
/// to standard UTC fixed offsets (in minutes) so timed Outlook meetings convert accurately
/// to the user's local timezone without bloating binary size with a full tzdata DB.
fn tzid_to_utc_offset_minutes(tzid: &str) -> Option<i32> {
    let norm = tzid.trim().trim_matches('"').to_ascii_lowercase();
    match norm.as_str() {
        "utc" | "etc/utc" | "gmt" | "gmt standard time" | "greenwich standard time" => Some(0),
        "china standard time"
        | "asia/shanghai"
        | "asia/chongqing"
        | "asia/hong_kong"
        | "asia/taipei"
        | "taipei standard time"
        | "singapore standard time"
        | "asia/singapore" => Some(8 * 60),
        "tokyo standard time" | "asia/tokyo" | "korea standard time" | "asia/seoul" => Some(9 * 60),
        "india standard time" | "asia/kolkata" => Some(5 * 60 + 30),
        "w. europe standard time"
        | "central europe standard time"
        | "romance standard time"
        | "europe/berlin"
        | "europe/paris" => Some(60),
        "eastern standard time" | "america/new_york" => Some(-5 * 60),
        "central standard time" | "america/chicago" => Some(-6 * 60),
        "mountain standard time" | "america/denver" => Some(-7 * 60),
        "pacific standard time" | "america/los_angeles" => Some(-8 * 60),
        "aus eastern standard time" | "australia/sydney" => Some(10 * 60),
        _ => None,
    }
}

fn unfold_ics_lines(input: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in input.lines() {
        let line = raw.trim_end_matches('\r');
        if (line.starts_with(' ') || line.starts_with('\t')) && !out.is_empty() {
            if let Some(last) = out.last_mut() {
                last.push_str(&line[1..]);
            }
        } else {
            out.push(line.to_string());
        }
    }
    out
}

fn unescape_ics_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(',') => out.push(','),
                Some(';') => out.push(';'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_ics_datetime(
    raw: &str,
    force_date_only: bool,
    tzid: Option<&str>,
) -> Option<(NaiveDate, Option<NaiveTime>, bool)> {
    let v = raw.trim();
    if force_date_only || v.len() == 8 {
        let d = NaiveDate::parse_from_str(v.get(0..8)?, "%Y%m%d").ok()?;
        return Some((d, None, true));
    }

    if let Some(utc_str) = v.strip_suffix('Z').or_else(|| v.strip_suffix('z')) {
        let ndt = NaiveDateTime::parse_from_str(utc_str, "%Y%m%dT%H%M%S").ok()?;
        let utc_dt: DateTime<Utc> = Utc.from_utc_datetime(&ndt);
        let local_dt = utc_dt.with_timezone(&Local);
        return Some((local_dt.date_naive(), Some(local_dt.time()), false));
    }

    if let Ok(ndt) = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S") {
        if let Some(tz_name) = tzid {
            if let Some(mins) = tzid_to_utc_offset_minutes(tz_name) {
                if let Some(offset) = FixedOffset::east_opt(mins * 60) {
                    if let Some(dt_fixed) = offset.from_local_datetime(&ndt).single() {
                        let local_dt = dt_fixed.with_timezone(&Local);
                        return Some((local_dt.date_naive(), Some(local_dt.time()), false));
                    }
                }
            }
        }
        return Some((ndt.date(), Some(ndt.time()), false));
    }

    if let Ok(d) = NaiveDate::parse_from_str(v, "%Y-%m-%d") {
        return Some((d, None, true));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_webcal_urls() {
        assert_eq!(
            normalize_ics_url("webcal://outlook.live.com/owa/calendar/abc/calendar.ics"),
            "https://outlook.live.com/owa/calendar/abc/calendar.ics"
        );
        assert_eq!(
            normalize_ics_url("https://calendar.google.com/calendar/ical/test/basic.ics"),
            "https://calendar.google.com/calendar/ical/test/basic.ics"
        );
    }

    #[test]
    fn extracts_teams_and_zoom_meeting_links() {
        let ev = CalendarEvent {
            id: "1".into(),
            calendar_id: "ics:outlook".into(),
            summary: "Weekly Sync".into(),
            description: Some(
                "Join Microsoft Teams Meeting: https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc123\nNotes: see https://example.com"
                    .into(),
            ),
            location: Some("Online".into()),
            html_link: None,
            color_hex: "#0078D4".into(),
            all_day: false,
            start_date: NaiveDate::from_ymd_opt(2026, 12, 29).unwrap(),
            end_date: NaiveDate::from_ymd_opt(2026, 12, 29).unwrap(),
            start_time: NaiveTime::from_hms_opt(10, 0, 0),
            end_time: NaiveTime::from_hms_opt(10, 30, 0),
            start_rfc3339: None,
            end_rfc3339: None,
        };
        assert_eq!(
            extract_meeting_url(&ev).as_deref(),
            Some("https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc123")
        );
    }

    #[test]
    fn expands_outlook_weekly_rrule_with_exdate() {
        let sample = "BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VEVENT\r\n\
UID:outlook-standup\r\n\
DTSTART:20261228T093000\r\n\
DTEND:20261228T100000\r\n\
RRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR;COUNT=5\r\n\
EXDATE:20261230T093000\r\n\
SUMMARY:团队晨会\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

        let anchor = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let events = parse_ics_events_with_anchor(sample, "ics-outlook", "#0078D4", anchor);
        // 5 occurrences: Mon Dec 28, Wed Dec 30 (EXDATE skipped), Fri Jan 1, Mon Jan 4, Wed Jan 6 -> 4 emitted
        assert_eq!(events.len(), 4);
        assert_eq!(events[0].start_date, NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
        assert_eq!(events[1].start_date, NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        assert_eq!(events[2].start_date, NaiveDate::from_ymd_opt(2027, 1, 4).unwrap());
        assert_eq!(events[3].start_date, NaiveDate::from_ymd_opt(2027, 1, 6).unwrap());
    }

    #[test]
    fn parses_all_day_and_timed_vevents_with_line_folding() {
        let sample = "BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VEVENT\r\n\
UID:holiday-2027-01-01\r\n\
DTSTART;VALUE=DATE:20270101\r\n\
DTEND;VALUE=DATE:20270104\r\n\
SUMMARY:元旦\r\n 假期\\, 法定节假日\r\n\
DESCRIPTION:第一行\\n第二行\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:standup-1\r\n\
DTSTART:20261229T093000\r\n\
DTEND:20261229T100000\r\n\
SUMMARY:团队晨会\r\n\
LOCATION:3F 会议室\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

        let events = parse_ics_events(sample, "ics-holidays", "#F59E0B");
        assert_eq!(events.len(), 2);

        let e0 = &events[0];
        assert!(e0.all_day);
        assert_eq!(e0.summary, "元旦假期, 法定节假日");
        assert_eq!(e0.description.as_deref(), Some("第一行\n第二行"));
        assert_eq!(e0.start_date, NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        assert_eq!(e0.end_date, NaiveDate::from_ymd_opt(2027, 1, 3).unwrap());
        assert!(e0.occurs_on(NaiveDate::from_ymd_opt(2027, 1, 2).unwrap()));
        assert!(!e0.occurs_on(NaiveDate::from_ymd_opt(2027, 1, 4).unwrap()));

        let e1 = &events[1];
        assert!(!e1.all_day);
        assert_eq!(e1.summary, "团队晨会");
        assert_eq!(e1.location.as_deref(), Some("3F 会议室"));
        assert_eq!(e1.start_time, NaiveTime::from_hms_opt(9, 30, 0));
        assert_eq!(e1.end_time, NaiveTime::from_hms_opt(10, 0, 0));
    }
}
