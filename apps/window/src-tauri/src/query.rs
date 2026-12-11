//! Turning what people type into filters ("chips") plus the words left over.
//!
//! "pdf invoice last month" → Type: PDF · When: last month · words "invoice".
//! Everything runs on the PC with simple rules; nothing here guesses.

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone};
use ferret_store::kind;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Chip {
    /// "Kind", "Type" or "When".
    pub k: String,
    /// What the user sees: "Pictures", "PDF", "Last month".
    pub v: String,
    /// The words in the query that made this chip; removing the chip removes them.
    pub text: String,
}

#[derive(Debug, Default)]
pub struct Parsed {
    /// Words still to match against file names.
    pub words: String,
    pub chips: Vec<Chip>,
    pub kind: Option<u8>,
    /// Lower-case extensions without the dot; any of them matches.
    pub exts: Vec<&'static str>,
    /// Modified between these Unix milliseconds (inclusive start, exclusive end).
    pub after: Option<i64>,
    pub before: Option<i64>,
}

fn kind_word(w: &str) -> Option<(u8, &'static str)> {
    Some(match w {
        "photo" | "photos" | "picture" | "pictures" | "image" | "images" | "pic" | "pics" => (kind::IMAGE, "Pictures"),
        "video" | "videos" | "movie" | "movies" => (kind::VIDEO, "Videos"),
        "music" | "song" | "songs" | "audio" => (kind::AUDIO, "Music and audio"),
        "document" | "documents" | "doc" | "docs" => (kind::DOCUMENT, "Documents"),
        "archive" | "archives" => (kind::ARCHIVE, "Archives"),
        "installer" | "installers" => (kind::INSTALLER, "Installers"),
        _ => return None,
    })
}

fn type_word(w: &str) -> Option<(&'static [&'static str], &'static str)> {
    Some(match w {
        "pdf" | "pdfs" => (&["pdf"], "PDF"),
        "word" | "docx" => (&["doc", "docx"], "Word"),
        "excel" | "spreadsheet" | "spreadsheets" | "xlsx" => (&["xls", "xlsx", "csv"], "Excel"),
        "powerpoint" | "slides" | "pptx" => (&["ppt", "pptx"], "PowerPoint"),
        "jpg" | "jpeg" => (&["jpg", "jpeg"], "JPG"),
        "png" => (&["png"], "PNG"),
        "mp4" => (&["mp4"], "MP4"),
        "mp3" => (&["mp3"], "MP3"),
        "zip" | "zips" => (&["zip", "rar", "7z"], "ZIP"),
        "exe" => (&["exe"], "EXE"),
        "msi" => (&["msi"], "MSI"),
        "csv" => (&["csv"], "CSV"),
        "txt" => (&["txt"], "Text"),
        _ => return None,
    })
}

fn ms(date: NaiveDate) -> i64 {
    Local
        .from_local_datetime(&date.and_hms_opt(0, 0, 0).expect("midnight exists"))
        .earliest()
        .map(|d| d.timestamp_millis())
        .unwrap_or(0)
}

fn month_start(y: i32, m: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, 1).expect("valid month")
}

fn next_month(d: NaiveDate) -> NaiveDate {
    if d.month() == 12 {
        month_start(d.year() + 1, 1)
    } else {
        month_start(d.year(), d.month() + 1)
    }
}

/// A date phrase starting at `tokens[0]`: (words used, label, start, end).
fn date_phrase(tokens: &[&str], today: NaiveDate) -> Option<(usize, String, NaiveDate, NaiveDate)> {
    let one = tokens.first().copied()?;
    let two = tokens.get(1).copied();
    let week_start = today - Duration::days(today.weekday().num_days_from_monday() as i64);
    match (one, two) {
        ("today", _) => Some((1, "Today".into(), today, today + Duration::days(1))),
        ("yesterday", _) => Some((1, "Yesterday".into(), today - Duration::days(1), today)),
        ("this", Some("week")) => Some((2, "This week".into(), week_start, today + Duration::days(1))),
        ("last", Some("week")) => Some((2, "Last week".into(), week_start - Duration::days(7), week_start)),
        ("this", Some("month")) => {
            let s = month_start(today.year(), today.month());
            Some((2, "This month".into(), s, next_month(s)))
        }
        ("last", Some("month")) => {
            let this = month_start(today.year(), today.month());
            let s = if this.month() == 1 { month_start(this.year() - 1, 12) } else { month_start(this.year(), this.month() - 1) };
            Some((2, s.format("%B %Y").to_string(), s, this))
        }
        ("this", Some("year")) => {
            let s = month_start(today.year(), 1);
            Some((2, format!("{}", today.year()), s, month_start(today.year() + 1, 1)))
        }
        ("last", Some("year")) => {
            let y = today.year() - 1;
            Some((2, format!("{y}"), month_start(y, 1), month_start(y + 1, 1)))
        }
        (w, _) if w.len() == 4 && w.chars().all(|c| c.is_ascii_digit()) => {
            let y: i32 = w.parse().ok()?;
            if !(1990..=2100).contains(&y) {
                return None;
            }
            Some((1, format!("{y}"), month_start(y, 1), month_start(y + 1, 1)))
        }
        _ => None,
    }
}

pub fn parse(query: &str) -> Parsed {
    parse_at(query, Local::now().date_naive())
}

pub fn parse_at(query: &str, today: NaiveDate) -> Parsed {
    let lower = query.to_lowercase();
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    let originals: Vec<&str> = query.split_whitespace().collect();
    let mut out = Parsed::default();
    let mut words: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i];
        if out.kind.is_none() && out.exts.is_empty() {
            if let Some((k, label)) = kind_word(t) {
                out.kind = Some(k);
                out.chips.push(Chip { k: "Kind".into(), v: label.into(), text: originals[i].into() });
                i += 1;
                continue;
            }
            if let Some((exts, label)) = type_word(t) {
                out.exts = exts.to_vec();
                out.chips.push(Chip { k: "Type".into(), v: label.into(), text: originals[i].into() });
                i += 1;
                continue;
            }
        }
        if out.after.is_none() {
            if let Some((used, label, start, end)) = date_phrase(&tokens[i..], today) {
                out.after = Some(ms(start));
                out.before = Some(ms(end));
                out.chips.push(Chip { k: "When".into(), v: label, text: originals[i..i + used].join(" ") });
                i += used;
                continue;
            }
        }
        words.push(originals[i]);
        i += 1;
    }
    out.words = words.join(" ");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn plain_words_stay_words() {
        let p = parse_at("invoice 4471", day(2026, 12, 10));
        assert_eq!(p.words, "invoice 4471");
        assert!(p.chips.is_empty());
    }

    #[test]
    fn kind_type_and_date() {
        let p = parse_at("PDF invoice last month", day(2026, 12, 10));
        assert_eq!(p.words, "invoice");
        assert_eq!(p.exts, vec!["pdf"]);
        let chips: Vec<(&str, &str, &str)> = p.chips.iter().map(|c| (c.k.as_str(), c.v.as_str(), c.text.as_str())).collect();
        assert_eq!(chips, vec![("Type", "PDF", "PDF"), ("When", "November 2026", "last month")]);
        assert_eq!(p.after, Some(ms(day(2026, 11, 1))));
        assert_eq!(p.before, Some(ms(day(2026, 12, 1))));
    }

    #[test]
    fn last_month_in_january_is_december() {
        let p = parse_at("last month", day(2027, 1, 5));
        assert_eq!(p.chips[0].v, "December 2026");
    }

    #[test]
    fn photos_from_a_year() {
        let p = parse_at("photos 2024 nepal", day(2026, 12, 10));
        assert_eq!(p.kind, Some(kind::IMAGE));
        assert_eq!(p.words, "nepal");
        assert_eq!(p.chips[1].v, "2024");
    }

    #[test]
    fn only_one_kind_filter() {
        let p = parse_at("pdf photos", day(2026, 12, 10));
        assert_eq!(p.exts, vec!["pdf"]);
        assert_eq!(p.words, "photos");
    }
}
