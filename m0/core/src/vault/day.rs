//! The day a note belongs to, as a plain `YYYY-MM-DD` with no time zone.
use chrono::{DateTime, Local, NaiveDate};
use serde_json::Value;

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// Accepts only the exact stored form.
pub(super) fn parse(day: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .ok()
        .filter(|d| d.to_string() == day)
}

/// The chosen day, or the local day the note was created. `None` while a note is blank: it belongs to today.
pub(super) fn of(meta: &Value, body: &str) -> Option<String> {
    if let Some(day) = meta["entryDate"].as_str().and_then(parse) {
        return Some(day.to_string());
    }
    if body.is_empty() && meta["title"].as_str().unwrap_or_default().is_empty() {
        return None;
    }
    Some(
        DateTime::parse_from_rfc3339(meta["createdAt"].as_str().unwrap_or_default())
            .map(|t| t.with_timezone(&Local).date_naive().to_string())
            .unwrap_or_default(),
    )
}

pub fn day_label(day: &str) -> String {
    parse(day).map_or(String::new(), |d| d.format("%a, %-d %b %Y").to_string())
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Turns a typed date into an SQL LIKE pattern over stored days. Numbers are day first.
pub(super) fn pattern(query: &str, today: NaiveDate) -> Option<String> {
    let query = query.trim().to_lowercase();
    match query.as_str() {
        "today" => return Some(today.to_string()),
        "yesterday" => return today.pred_opt().map(|d| d.to_string()),
        _ => {}
    }
    let year = |s: &str| match s.len() {
        4 => s.parse::<i32>().ok(),
        2 => s.parse::<i32>().ok().map(|y| y + 2000),
        _ => None,
    };
    let number = |s: &str| {
        let digits = ["st", "nd", "rd", "th"]
            .iter()
            .find_map(|end| s.strip_suffix(end))
            .unwrap_or(s);
        digits.parse::<u32>().ok()
    };
    let mut parts: Vec<&str> = query
        .split(|c: char| c.is_whitespace() || ",/-".contains(c))
        .filter(|s| !s.is_empty())
        .collect();
    let named = parts.iter().enumerate().find_map(|(i, s)| {
        let month = MONTHS
            .iter()
            .position(|m| s.len() >= 3 && m.starts_with(s))?;
        Some((i, month as u32 + 1))
    });
    let (y, m, d) = if let Some((i, month)) = named {
        parts.remove(i);
        match parts[..] {
            [y] if y.len() == 4 && year(y).is_some() => (year(y), month, None),
            [d] => (None, month, Some(number(d)?)),
            [d, y] => (Some(year(y)?), month, Some(number(d)?)),
            _ => return None,
        }
    } else if query.contains(char::is_whitespace) {
        return None;
    } else {
        match parts[..] {
            [y, m, d] if y.len() == 4 => (Some(year(y)?), number(m)?, Some(number(d)?)),
            [d, m, y] => (Some(year(y)?), number(m)?, Some(number(d)?)),
            [d, m] if query.contains('/') => (None, number(m)?, Some(number(d)?)),
            _ => return None,
        }
    };
    // 2000 is a leap year, so 29 Feb without a year is allowed.
    NaiveDate::from_ymd_opt(y.unwrap_or(2000), m, d.unwrap_or(1))?;
    let y = y.map_or("%".into(), |y| format!("{y:04}"));
    let d = d.map_or("%".into(), |d| format!("{d:02}"));
    Some(format!("{y}-{m:02}-{d}"))
}

#[test]
fn typed_dates_become_patterns() {
    let today = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
    let find = |q| pattern(q, today);
    for (query, expected) in [
        ("Today", "2027-01-01"),
        ("yesterday ", "2026-12-31"),
        ("25 Dec", "%-12-25"),
        ("december 25th", "%-12-25"),
        ("25 Dec 2026", "2026-12-25"),
        ("Dec 25, 2026", "2026-12-25"),
        ("25/12/2026", "2026-12-25"),
        ("5/12/26", "2026-12-05"),
        ("5/12", "%-12-05"),
        ("2026-12-25", "2026-12-25"),
        ("Dec 2026", "2026-12-%"),
        ("29 feb", "%-02-29"),
        // The rest of the examples in README.md.
        ("December 25th 2026", "2026-12-25"),
        ("25/12/26", "2026-12-25"),
        ("25-12-2026", "2026-12-25"),
        ("25 December", "%-12-25"),
        ("Dec 25", "%-12-25"),
        ("25/12", "%-12-25"),
        ("December 2026", "2026-12-%"),
        ("2026 Dec", "2026-12-%"),
    ] {
        assert_eq!(find(query).as_deref(), Some(expected), "{query}");
    }
    for query in [
        "",
        "may",
        "3.5",
        "5 12",
        "3-5",
        "31/02/2026",
        "29 feb 2026",
        "12/25",
        "de 5",
        "may 5 be late",
        "25 dec 2",
    ] {
        assert_eq!(find(query), None, "{query}");
    }
    assert_eq!(day_label("2026-12-25"), "Fri, 25 Dec 2026");
    assert_eq!(day_label("2026-1-5"), "");
}
