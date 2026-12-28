use crate::model::CalendarEvent;
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};

/// Lightweight, zero-dependency RFC 5545 iCalendar (`.ics`) VEVENT parser.
/// Supports folded lines (`\r\n ` / `\n\t`), `VALUE=DATE` all-day events, local/TZID
/// datetimes, UTC `Z` datetimes (converted to local timezone), `SUMMARY`, `DESCRIPTION`,
/// `LOCATION`, and escaped RFC 5545 text sequences (`\,`, `\;`, `\n`, `\\`).
pub fn parse_ics_events(
    ics_text: &str,
    calendar_id: &str,
    color_hex: &str,
) -> Vec<CalendarEvent> {
    let unfolded = unfold_ics_lines(ics_text);
    let mut events = Vec::new();
    let mut in_vevent = false;

    let mut uid: Option<String> = None;
    let mut summary: Option<String> = None;
    let mut description: Option<String> = None;
    let mut location: Option<String> = None;
    let mut dtstart: Option<(NaiveDate, Option<NaiveTime>, bool)> = None;
    let mut dtend: Option<(NaiveDate, Option<NaiveTime>, bool)> = None;
    let mut seq_idx: usize = 0;

    for line in unfolded {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_vevent = true;
            uid = None;
            summary = None;
            description = None;
            location = None;
            dtstart = None;
            dtend = None;
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") {
            if in_vevent {
                if let (Some(sum), Some((sd, st, all_day))) = (summary.take(), dtstart.take()) {
                    let (ed, et) = match dtend.take() {
                        Some((raw_ed, raw_et, end_all_day)) => {
                            if all_day || end_all_day {
                                // RFC 5545 DTEND for DATE is exclusive -> convert to inclusive end_date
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
                    let id = uid
                        .take()
                        .filter(|s| !s.is_empty())
                        .map(|u| format!("ics:{calendar_id}:{u}"))
                        .unwrap_or_else(|| format!("ics:{calendar_id}:{sd}:{seq_idx}"));

                    events.push(CalendarEvent {
                        id,
                        calendar_id: calendar_id.to_string(),
                        summary: sum,
                        description: description.take().filter(|s| !s.is_empty()),
                        location: location.take().filter(|s| !s.is_empty()),
                        html_link: None,
                        color_hex: color_hex.to_string(),
                        all_day,
                        start_date: sd,
                        end_date: ed,
                        start_time: st,
                        end_time: et,
                        start_rfc3339: None,
                        end_rfc3339: None,
                    });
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
            "DTSTART" => {
                let is_date_param = key_upper.contains("VALUE=DATE");
                dtstart = parse_ics_datetime(val, is_date_param);
            }
            "DTEND" => {
                let is_date_param = key_upper.contains("VALUE=DATE");
                dtend = parse_ics_datetime(val, is_date_param);
            }
            _ => {}
        }
    }

    events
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

fn parse_ics_datetime(raw: &str, force_date_only: bool) -> Option<(NaiveDate, Option<NaiveTime>, bool)> {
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
DTSTART;TZID=Asia/Shanghai:20261229T093000\r\n\
DTEND;TZID=Asia/Shanghai:20261229T100000\r\n\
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
