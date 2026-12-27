//! Calendar files (RFC 5545) for follow-ups and appointments.

use chrono::{NaiveDate, NaiveDateTime, Utc};
use std::hash::{DefaultHasher, Hash, Hasher};

pub enum When {
    Day(NaiveDate),
    /// Wall clock time in Europe/Berlin, shown for one hour.
    Hour(NaiveDateTime),
}

pub struct Event<'a> {
    /// Same id, same calendar entry: importing again updates it.
    pub id: u64,
    pub when: When,
    pub title: String,
    pub place: &'a str,
    pub text: String,
}

const BERLIN: &str = "BEGIN:VTIMEZONE
TZID:Europe/Berlin
BEGIN:DAYLIGHT
TZOFFSETFROM:+0100
TZOFFSETTO:+0200
TZNAME:CEST
DTSTART:19810329T020000
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU
END:DAYLIGHT
BEGIN:STANDARD
TZOFFSETFROM:+0200
TZOFFSETTO:+0100
TZNAME:CET
DTSTART:19961027T030000
RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU
END:STANDARD
END:VTIMEZONE";

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace(['\r', '\n'], "\\n")
}

/// Keep the same ID as earlier versions for existing appointments without a stored ID.
pub fn legacy_id(key: &str) -> u64 {
    let mut uid = DefaultHasher::new();
    key.hash(&mut uid);
    uid.finish()
}

pub fn ics(event: &Event) -> String {
    let mut lines: Vec<String> = ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//JobFINDER//DE"]
        .map(str::to_owned)
        .into();
    if matches!(event.when, When::Hour(_)) {
        lines.extend(BERLIN.lines().map(str::to_owned));
    }
    lines.extend([
        "BEGIN:VEVENT".into(),
        format!("UID:{:016x}@jobfinder", event.id),
        format!("DTSTAMP:{}", Utc::now().format("%Y%m%dT%H%M%SZ")),
    ]);
    match event.when {
        When::Day(day) => lines.push(format!("DTSTART;VALUE=DATE:{}", day.format("%Y%m%d"))),
        When::Hour(time) => lines.extend([
            format!(
                "DTSTART;TZID=Europe/Berlin:{}",
                time.format("%Y%m%dT%H%M%S")
            ),
            "DURATION:PT1H".into(),
        ]),
    }
    lines.push(format!("SUMMARY:{}", escape(&event.title)));
    if !event.place.trim().is_empty() {
        lines.push(format!("LOCATION:{}", escape(event.place.trim())));
    }
    lines.extend([
        format!("DESCRIPTION:{}", escape(&event.text)),
        "END:VEVENT".into(),
        "END:VCALENDAR".into(),
    ]);
    let mut out = String::new();
    for line in lines {
        // RFC 5545 limits a line to 75 octets, continuation lines start with a space.
        let mut width = 0;
        for c in line.chars() {
            if width + c.len_utf8() > 75 {
                out.push_str("\r\n ");
                width = 1;
            }
            out.push(c);
            width += c.len_utf8();
        }
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_files_are_escaped_and_folded() {
        let day = NaiveDate::from_ymd_opt(2027, 1, 15).unwrap();
        let mut event = Event {
            id: legacy_id("k"),
            when: When::Day(day),
            title: "Pflege; Büro, Außendienst mit einem ausgesprochen langen Titel für Umlaute äöü"
                .into(),
            place: "",
            text: "Status: Beworben\nhttps://example.org/1".into(),
        };
        let text = ics(&event);
        assert!(
            text.split("\r\n")
                .all(|line| line.len() <= 75 && !line.contains('\n'))
        );
        let joined = text.replace("\r\n ", "");
        assert!(joined.contains("\r\nDTSTART;VALUE=DATE:20270115\r\n"));
        assert!(joined.contains("Pflege\\; Büro\\, Außendienst"));
        assert!(joined.contains("Status: Beworben\\nhttps://example.org/1\r\n"));
        assert!(!joined.contains("LOCATION") && !joined.contains("VTIMEZONE"));
        assert!(text.ends_with("END:VEVENT\r\nEND:VCALENDAR\r\n"));

        event.when = When::Hour(day.and_hms_opt(10, 30, 0).unwrap());
        event.place = "Beispielweg 1, Köln";
        let text = ics(&event);
        assert!(text.contains("\r\nDTSTART;TZID=Europe/Berlin:20270115T103000\r\n"));
        assert!(text.contains("\r\nDURATION:PT1H\r\n"));
        assert!(text.contains("\r\nLOCATION:Beispielweg 1\\, Köln\r\n"));
        // The zone must be defined before the event refers to it.
        assert!(text.find("END:VTIMEZONE").unwrap() < text.find("BEGIN:VEVENT").unwrap());
        assert!(text.split("\r\n").all(|line| !line.contains('\n')));
    }
}
