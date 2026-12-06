//! bidscan — bid deadline tracker for Copper Consulting Agency.
//!
//! Standard-library-only Rust CLI (no external crates, no network access).
//! It reads bid listings from a CSV file, filters them by status, source,
//! and due-within-N-days, and prints a table plus summary counts.
//!
//! Two modes:
//! * Demo / offline fallback (default): the bundled `data/sample-bids.csv`.
//!   Every row in that file is invented sample data — see README.md.
//!   Output is labelled SAMPLE DATA.
//! * Live mode: `--data PATH` reads a bids file in the ops JSON shape —
//!   a JSON array of objects with agency, due (RFC3339), file, id, kind,
//!   notes, status, title, and optional priority — using a small
//!   hand-rolled standard-library-only JSON reader for this flat schema
//!   (no crates). Output is labelled LIVE DATA with the entry count.
//!   `--file PATH` reads a real bid export in the CSV format instead.
//!   bidscan never logs in to any portal, never fetches listings itself,
//!   and never submits a bid; submission always waits for the owner's
//!   explicit approval for that specific bid.
//!
//! CSV format (header required):
//!   id,source,title,agency,status,due_date,estimated_value,category
//!   due_date is YYYY-MM-DD; estimated_value is a plain number (dollars).

use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fmt;
use std::fs;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_FILE: &str = "data/sample-bids.csv";
const USAGE: &str = "bidscan — bid deadline tracker (Copper Consulting Agency)

Usage:
  bidscan [--file PATH | --data PATH] [--status STATUS] [--source SOURCE]
          [--due-within DAYS] [--as-of YYYY-MM-DD] [--details]

Options:
  --file PATH        CSV file to read (default: data/sample-bids.csv)
  --data PATH        LIVE mode: ops JSON bids file (array of objects with
                     agency, due (RFC3339), file, id, kind, notes, status,
                     title, optional priority). Cannot be combined with --file.
  --status STATUS    Only show bids with this status (e.g. open, target,
                     closed, awarded — live data uses target / no-go / open /
                     sub-only / closed-unknown)
  --source SOURCE    Only show bids from this source (CSV: source column;
                     live JSON: kind, e.g. lapac)
  --due-within DAYS  Only show bids due within DAYS days of the reference date
                     (due today through DAYS days out; overdue bids excluded)
  --as-of DATE       Reference date YYYY-MM-DD (default: today, UTC)
  --details          Also print each shown bid's file reference and notes
  --help, -h         Show this help

Examples:
  bidscan
  bidscan --status open --due-within 14 --as-of 2026-12-06
  bidscan --data bids.json --status target --due-within 7 --as-of 2026-12-06
  bidscan --file live-bids.csv --status open --due-within 7
  bidscan --source LaPAC --status open";

/// A single bid listing.
#[derive(Debug, Clone, PartialEq)]
struct Bid {
    id: String,
    source: String,
    title: String,
    agency: String,
    status: String,
    /// Due date as days since 1970-01-01 (civil-date day number).
    due_days: i64,
    due_date: String,
    /// Dollar estimate when the source lists one; live JSON entries carry
    /// no estimated value, so this is None for them.
    estimated_value: Option<f64>,
    category: String,
    /// Ops-file reference and notes (live JSON only; empty for CSV rows).
    file_ref: String,
    notes: String,
    /// Optional priority flag (live JSON only; false for CSV rows).
    priority: bool,
}

#[derive(Debug)]
struct ParseError(String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl Error for ParseError {}

fn err<T>(msg: &str) -> Result<T, Box<dyn Error>> {
    Err(Box::new(ParseError(msg.to_string())))
}

// ---------------------------------------------------------------------------
// Dates: civil-date <-> day-number conversion (Howard Hinnant's algorithm).
// No external crates, no libc date calls; works for any Gregorian date.
// ---------------------------------------------------------------------------

/// Days from civil date (year, month 1-12, day 1-31) to days since 1970-01-01.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400; // [0, 399]
    let mp = (m + 9) % 12; // Mar=0 .. Feb=11
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Civil date (year, month, day) from days since 1970-01-01.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Parse "YYYY-MM-DD" into a day number, validating the calendar date.
fn parse_date(s: &str) -> Result<i64, Box<dyn Error>> {
    let parts: Vec<&str> = s.trim().split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return err(&format!("invalid date '{s}': expected YYYY-MM-DD"));
    }
    let y: i64 = parts[0].parse().map_err(|_| ParseError(format!("invalid date '{s}'")))?;
    let m: i64 = parts[1].parse().map_err(|_| ParseError(format!("invalid date '{s}'")))?;
    let d: i64 = parts[2].parse().map_err(|_| ParseError(format!("invalid date '{s}'")))?;
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return err(&format!("invalid date '{s}': no such calendar day"));
    }
    Ok(days_from_civil(y, m, d))
}

fn format_date(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Today's date (UTC) as a day number, from the system clock only.
fn today_days() -> i64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    secs.div_euclid(86_400)
}

// ---------------------------------------------------------------------------
// CSV parsing: handles quoted fields (commas and "" escapes) per RFC 4180.
// ---------------------------------------------------------------------------

/// Split one CSV record into fields. Returns an error on an unterminated quote.
fn parse_csv_record(line: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            }
            '"' if field.is_empty() => in_quotes = true,
            ',' if !in_quotes => {
                fields.push(std::mem::take(&mut field));
            }
            _ => field.push(c),
        }
    }
    if in_quotes {
        return err("unterminated quoted field in CSV record");
    }
    fields.push(field);
    Ok(fields)
}

/// Parse the whole CSV text into bids. `line_offset` is only used in errors.
fn parse_bids(text: &str) -> Result<Vec<Bid>, Box<dyn Error>> {
    let mut bids = Vec::new();
    for (i, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim_end_matches('\r');
        if i == 0 {
            // Header row: validate it so a wrong-format file fails loudly.
            let header = parse_csv_record(line)?;
            let expected = [
                "id", "source", "title", "agency", "status", "due_date", "estimated_value",
                "category",
            ];
            if header.len() != expected.len()
                || header
                    .iter()
                    .zip(expected.iter())
                    .any(|(a, b)| a.trim().to_lowercase() != *b)
            {
                return err(&format!(
                    "line 1: unexpected CSV header; expected {}",
                    expected.join(",")
                ));
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        let fields = parse_csv_record(line)?;
        if fields.len() != 8 {
            return err(&format!(
                "line {}: expected 8 fields, found {}",
                i + 1,
                fields.len()
            ));
        }
        let due_days = parse_date(&fields[5]).map_err(|e| {
            ParseError(format!("line {}: {}", i + 1, e))
        })?;
        let estimated_value: f64 = fields[6].trim().parse().map_err(|_| {
            ParseError(format!(
                "line {}: invalid estimated_value '{}'",
                i + 1,
                fields[6]
            ))
        })?;
        bids.push(Bid {
            id: fields[0].trim().to_string(),
            source: fields[1].trim().to_string(),
            title: fields[2].trim().to_string(),
            agency: fields[3].trim().to_string(),
            status: fields[4].trim().to_string(),
            due_days,
            due_date: fields[5].trim().to_string(),
            estimated_value: Some(estimated_value),
            category: fields[7].trim().to_string(),
            file_ref: String::new(),
            notes: String::new(),
            priority: false,
        });
    }
    Ok(bids)
}

// ---------------------------------------------------------------------------
// Filtering / summary
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
struct Filters {
    status: Option<String>,
    source: Option<String>,
    due_within: Option<i64>,
    as_of_days: i64,
}

fn bid_matches(bid: &Bid, f: &Filters) -> bool {
    if let Some(status) = &f.status {
        if bid.status.to_lowercase() != status.to_lowercase() {
            return false;
        }
    }
    if let Some(source) = &f.source {
        if bid.source.to_lowercase() != source.to_lowercase() {
            return false;
        }
    }
    if let Some(n) = f.due_within {
        let delta = bid.due_days - f.as_of_days;
        if delta < 0 || delta > n {
            return false;
        }
    }
    true
}

fn filter_bids(bids: &[Bid], f: &Filters) -> Vec<Bid> {
    let mut out: Vec<Bid> = bids.iter().filter(|b| bid_matches(b, f)).cloned().collect();
    out.sort_by(|a, b| a.due_days.cmp(&b.due_days).then(a.id.cmp(&b.id)));
    out
}

fn count_by_status(bids: &[Bid]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for b in bids {
        *counts.entry(b.status.to_lowercase()).or_insert(0) += 1;
    }
    counts
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max - 1).collect();
        t.push('…');
        t
    }
}

fn print_table(bids: &[Bid], as_of_days: i64) {
    println!(
        "{:<12} {:<10} {:>5}  {:<9} {:<14} {:<32} {:>12}",
        "ID", "DUE", "DAYS", "STATUS", "SOURCE", "TITLE", "EST. VALUE"
    );
    println!("{}", "-".repeat(100));
    for b in bids {
        let value = match b.estimated_value {
            Some(v) => format!("${v:>11.2}"),
            None => "            —".to_string(),
        };
        let title = if b.priority {
            format!("★ {}", b.title)
        } else {
            b.title.clone()
        };
        println!(
            "{:<12} {:<10} {:>5}  {:<9} {:<14} {:<32} {}",
            truncate(&b.id, 12),
            b.due_date,
            b.due_days - as_of_days,
            truncate(&b.status, 9),
            truncate(&b.source, 14),
            truncate(&title, 32),
            value
        );
    }
    if bids.is_empty() {
        println!("(no bids match the current filters)");
    }
}

fn print_summary(all: &[Bid], shown: &[Bid], as_of_days: i64) {
    let total_value: f64 = shown.iter().filter_map(|b| b.estimated_value).sum();
    let without_value = shown.iter().filter(|b| b.estimated_value.is_none()).count();
    let priority_shown = shown.iter().filter(|b| b.priority).count();
    println!();
    println!("Summary (reference date: {})", format_date(as_of_days));
    println!("  Total bids loaded: {}", all.len());
    println!("  Bids shown:        {}", shown.len());
    for (status, count) in count_by_status(all) {
        println!("  Status {status:<14} {count}");
    }
    if shown.is_empty() {
        println!("  Total est. value of shown bids: $0.00");
    } else if without_value == shown.len() {
        println!("  Total est. value of shown bids: (no listed values)");
    } else if without_value == 0 {
        println!("  Total est. value of shown bids: ${total_value:.2}");
    } else {
        println!("  Total est. value of shown bids: ${total_value:.2} ({without_value} shown without a listed value)");
    }
    if priority_shown > 0 {
        println!("  Priority bids shown: {priority_shown} (marked ★)");
    }
    if let Some(first) = shown.first() {
        println!(
            "  Earliest due among shown: {} ({} days out)",
            first.due_date,
            first.due_days - as_of_days
        );
    }
}

fn print_details(shown: &[Bid]) {
    println!();
    println!("Details:");
    for b in shown {
        println!("  {} — {}", b.id, b.title);
        if !b.file_ref.is_empty() {
            println!("    file: {}", b.file_ref);
        }
        if !b.notes.is_empty() {
            println!("    notes: {}", b.notes);
        }
    }
}

/// One-line banner naming the data source. Live mode always says LIVE DATA
/// with the entry count; the bundled sample always says SAMPLE DATA.
fn source_label(live: bool, path: &str, count: usize) -> String {
    if live {
        format!("LIVE DATA — {count} entries from {path}")
    } else {
        format!("SAMPLE DATA — {count} entries from {path} (invented sample data; see README.md)")
    }
}

// ---------------------------------------------------------------------------
// JSON reading (ops shape): a small hand-rolled standard-library-only
// reader for this flat schema — no crates. Supports objects, arrays,
// strings (with \" \\ \/ \b \f \n \r \t and \uXXXX escapes), numbers,
// true/false/null. Anything else is a parse error, not a silent skip.
// Expected shape: array of objects with string fields agency, due
// (RFC3339, e.g. 2026-12-08T14:00:00-06:00), file, id, kind, notes,
// status, title, and optional boolean priority.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn new(text: &str) -> Self {
        JsonParser {
            chars: text.chars().collect(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, c: char) -> Result<(), Box<dyn Error>> {
        self.skip_ws();
        if self.next() == Some(c) {
            Ok(())
        } else {
            err(&format!("JSON: expected '{c}' at position {}", self.pos))
        }
    }

    fn parse_value(&mut self) -> Result<Json, Box<dyn Error>> {
        self.skip_ws();
        match self.peek() {
            Some('{') => self.parse_object(),
            Some('[') => self.parse_array(),
            Some('"') => Ok(Json::Str(self.parse_string()?)),
            Some('t') => self.parse_literal("true", Json::Bool(true)),
            Some('f') => self.parse_literal("false", Json::Bool(false)),
            Some('n') => self.parse_literal("null", Json::Null),
            Some(c) if c == '-' || c.is_ascii_digit() => self.parse_number(),
            Some(c) => err(&format!("JSON: unexpected character '{c}' at position {}", self.pos)),
            None => err("JSON: unexpected end of input"),
        }
    }

    fn parse_literal(&mut self, word: &str, value: Json) -> Result<Json, Box<dyn Error>> {
        for expected in word.chars() {
            if self.next() != Some(expected) {
                return err(&format!("JSON: expected literal '{word}'"));
            }
        }
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<Json, Box<dyn Error>> {
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c == '-' || c == '+' || c == '.' || c == 'e' || c == 'E' || c.is_ascii_digit())
        {
            self.pos += 1;
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        text.parse::<f64>()
            .map(Json::Num)
            .map_err(|_| ParseError(format!("JSON: invalid number '{text}'")).into())
    }

    fn parse_string(&mut self) -> Result<String, Box<dyn Error>> {
        if self.next() != Some('"') {
            return err("JSON: expected string");
        }
        let mut out = String::new();
        loop {
            match self.next() {
                None => return err("JSON: unterminated string"),
                Some('"') => return Ok(out),
                Some('\\') => match self.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\u{0008}'),
                    Some('f') => out.push('\u{000C}'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let mut code = 0u32;
                        for _ in 0..4 {
                            let h = self.next().ok_or_else(|| {
                                ParseError("JSON: truncated \\u escape".to_string())
                            })?;
                            code = code * 16
                                + h.to_digit(16).ok_or_else(|| {
                                    ParseError(format!("JSON: bad hex digit '{h}' in \\u escape"))
                                })?;
                        }
                        out.push(char::from_u32(code).ok_or_else(|| {
                            ParseError(format!("JSON: invalid unicode escape \\u{code:04X}"))
                        })?);
                    }
                    Some(c) => {
                        return err(&format!("JSON: invalid escape '\\{c}'"));
                    }
                    None => return err("JSON: unterminated escape"),
                },
                Some(c) => out.push(c),
            }
        }
    }

    fn parse_array(&mut self) -> Result<Json, Box<dyn Error>> {
        self.expect('[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.next() {
                Some(',') => continue,
                Some(']') => return Ok(Json::Arr(items)),
                _ => return err("JSON: expected ',' or ']' in array"),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Json, Box<dyn Error>> {
        self.expect('{')?;
        let mut fields = Vec::new();
        self.skip_ws();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(Json::Obj(fields));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.expect(':')?;
            let value = self.parse_value()?;
            fields.push((key, value));
            self.skip_ws();
            match self.next() {
                Some(',') => continue,
                Some('}') => return Ok(Json::Obj(fields)),
                _ => return err("JSON: expected ',' or '}' in object"),
            }
        }
    }
}

fn parse_json(text: &str) -> Result<Json, Box<dyn Error>> {
    let mut p = JsonParser::new(text);
    let v = p.parse_value()?;
    p.skip_ws();
    if p.peek().is_some() {
        return err("JSON: trailing characters after top-level value");
    }
    Ok(v)
}

fn obj_get<'a>(obj: &'a [(String, Json)], key: &str) -> Option<&'a Json> {
    obj.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// Take the calendar date (first 10 chars, YYYY-MM-DD) from an RFC3339
/// timestamp such as 2026-12-08T14:00:00-06:00. The time and offset are
/// not used: the due date is the date as listed in the ops file.
fn parse_rfc3339_date(s: &str) -> Result<i64, Box<dyn Error>> {
    if s.len() < 10 {
        return err(&format!("invalid due timestamp '{s}': expected RFC3339"));
    }
    parse_date(&s[..10]).map_err(|_| {
        ParseError(format!("invalid due timestamp '{s}': expected RFC3339")).into()
    })
}

fn bids_from_json(text: &str) -> Result<Vec<Bid>, Box<dyn Error>> {
    let root = parse_json(text)?;
    let items = match root {
        Json::Arr(items) => items,
        _ => return err("JSON: top-level value must be an array of bid objects"),
    };
    let mut bids = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let obj = match item {
            Json::Obj(fields) => fields,
            _ => {
                return err(&format!("JSON: entry {i} is not an object"));
            }
        };
        let req_str = |key: &str| -> Result<String, Box<dyn Error>> {
            match obj_get(obj, key) {
                Some(Json::Str(s)) => Ok(s.clone()),
                Some(_) => err(&format!("JSON: entry {i}: field '{key}' must be a string")),
                None => err(&format!("JSON: entry {i}: missing field '{key}'")),
            }
        };
        let due_raw = req_str("due")?;
        let due_days = parse_rfc3339_date(&due_raw)
            .map_err(|e| ParseError(format!("JSON: entry {i}: {e}")))?;
        let priority = match obj_get(obj, "priority") {
            Some(Json::Bool(b)) => *b,
            Some(_) => {
                return err(&format!("JSON: entry {i}: field 'priority' must be a boolean"));
            }
            None => false,
        };
        bids.push(Bid {
            id: req_str("id")?,
            // The ops file has no per-entry portal field; `kind` is the
            // closest thing (lapac, services-sub, equipment-resell, ...),
            // so it fills the source column and --source matches it.
            source: req_str("kind")?,
            title: req_str("title")?,
            agency: req_str("agency")?,
            status: req_str("status")?,
            due_days,
            due_date: due_raw[..10].to_string(),
            estimated_value: None,
            category: req_str("kind")?,
            file_ref: req_str("file")?,
            notes: match obj_get(obj, "notes") {
                Some(Json::Str(s)) => s.clone(),
                _ => String::new(),
            },
            priority,
        });
    }
    Ok(bids)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn parse_args(
    args: &[String],
) -> Result<(Option<String>, Option<String>, Filters, bool), Box<dyn Error>> {
    let mut file: Option<String> = None;
    let mut data: Option<String> = None;
    let mut details = false;
    let mut filters = Filters {
        as_of_days: today_days(),
        ..Default::default()
    };
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let value = |i: &mut usize| -> Result<String, Box<dyn Error>> {
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| ParseError(format!("missing value after {arg}")).into())
        };
        match arg.as_str() {
            "--help" | "-h" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            "--file" => file = Some(value(&mut i)?),
            "--data" => data = Some(value(&mut i)?),
            "--details" => details = true,
            "--status" => filters.status = Some(value(&mut i)?),
            "--source" => filters.source = Some(value(&mut i)?),
            "--due-within" => {
                let v = value(&mut i)?;
                let n: i64 = v
                    .parse()
                    .map_err(|_| ParseError(format!("--due-within needs a whole number, got '{v}'")))?;
                if n < 0 {
                    return err("--due-within cannot be negative");
                }
                filters.due_within = Some(n);
            }
            "--as-of" => {
                let v = value(&mut i)?;
                filters.as_of_days = parse_date(&v)?;
            }
            other => {
                return err(&format!("unknown argument '{other}'\n\n{USAGE}"));
            }
        }
        i += 1;
    }
    if file.is_some() && data.is_some() {
        return err("--file and --data cannot be combined; use one input");
    }
    Ok((file, data, filters, details))
}

/// Resolve the CSV path: explicit --file wins; otherwise the bundled sample,
/// first relative to the working directory, then relative to the executable.
fn resolve_file(explicit: Option<String>) -> String {
    if let Some(p) = explicit {
        return p;
    }
    if fs::metadata(DEFAULT_FILE).is_ok() {
        return DEFAULT_FILE.to_string();
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let alt = dir.join("..").join(DEFAULT_FILE);
            if fs::metadata(&alt).is_ok() {
                return alt.to_string_lossy().to_string();
            }
        }
    }
    DEFAULT_FILE.to_string()
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let (file_arg, data_arg, filters, details) = parse_args(&args)?;
    // Live mode (--data): the ops JSON file is read by path only — it is
    // never copied into this project. Sample mode: the bundled CSV.
    let (path, live) = match &data_arg {
        Some(p) => (p.clone(), true),
        None => (resolve_file(file_arg), false),
    };
    let text = fs::read_to_string(&path)
        .map_err(|e| ParseError(format!("cannot read '{path}': {e}")))?;
    let all = if live {
        bids_from_json(&text)?
    } else {
        parse_bids(&text)?
    };
    println!("{}", source_label(live, &path, all.len()));
    println!();
    let shown = filter_bids(&all, &filters);
    print_table(&shown, filters.as_of_days);
    print_summary(&all, &shown, filters.as_of_days);
    if details {
        print_details(&shown);
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bidscan: error: {e}");
            ExitCode::from(1)
        }
    }
}

// ---------------------------------------------------------------------------
// Tests — run with: cargo test
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "id,source,title,agency,status,due_date,estimated_value,category\n\
        A1,LaPAC,Alpha,Agency One,open,2026-12-07,1000,IT Services\n\
        A2,BidNet Direct,Beta,Agency Two,OPEN,2026-12-20,2000,Facilities\n\
        A3,LaPAC,Gamma,Agency Three,closed,2026-12-01,3000,Supplies\n";

    fn test_filters(as_of: &str) -> Filters {
        Filters {
            as_of_days: parse_date(as_of).unwrap(),
            ..Default::default()
        }
    }

    #[test]
    fn date_roundtrip() {
        for (y, m, d) in [(1970, 1, 1), (2026, 12, 6), (2024, 2, 29), (2000, 2, 29)] {
            let days = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(days), (y, m, d));
        }
        assert_eq!(format_date(days_from_civil(2026, 12, 6)), "2026-12-06");
    }

    #[test]
    fn parse_date_rejects_bad_dates() {
        assert!(parse_date("2026-02-29").is_err()); // 2026 is not a leap year
        assert!(parse_date("2026-13-01").is_err());
        assert!(parse_date("2026-12-32").is_err());
        assert!(parse_date("12/06/2026").is_err());
        assert!(parse_date("2024-02-29").is_ok()); // leap year
    }

    #[test]
    fn csv_quoted_fields() {
        let fields = parse_csv_record("X1,LaPAC,\"Title, with comma\",Agency,open,2026-12-07,100,IT").unwrap();
        assert_eq!(fields[2], "Title, with comma");
        let fields = parse_csv_record("X1,LaPAC,\"Say \"\"hi\"\"\",Agency,open,2026-12-07,100,IT").unwrap();
        assert_eq!(fields[2], "Say \"hi\"");
        assert!(parse_csv_record("\"unterminated,open").is_err());
    }

    #[test]
    fn parse_bids_loads_sample() {
        let bids = parse_bids(SAMPLE).unwrap();
        assert_eq!(bids.len(), 3);
        assert_eq!(bids[0].id, "A1");
        assert_eq!(bids[0].due_date, "2026-12-07");
        assert_eq!(bids[0].estimated_value, Some(1000.0));
    }

    #[test]
    fn parse_bids_rejects_bad_header_and_rows() {
        assert!(parse_bids("wrong,header\nA1,x\n").is_err());
        assert!(parse_bids("id,source,title,agency,status,due_date,estimated_value,category\nA1,LaPAC,Only,3,fields\n").is_err());
        assert!(parse_bids("id,source,title,agency,status,due_date,estimated_value,category\nA1,LaPAC,T,Ag,open,2026-02-29,100,IT\n").is_err());
    }

    #[test]
    fn filter_by_status_is_case_insensitive() {
        let bids = parse_bids(SAMPLE).unwrap();
        let mut f = test_filters("2026-12-06");
        f.status = Some("open".into());
        let shown = filter_bids(&bids, &f);
        assert_eq!(shown.len(), 2);
        assert!(shown.iter().all(|b| b.status.to_lowercase() == "open"));
    }

    #[test]
    fn filter_by_source() {
        let bids = parse_bids(SAMPLE).unwrap();
        let mut f = test_filters("2026-12-06");
        f.source = Some("lapac".into());
        let shown = filter_bids(&bids, &f);
        assert_eq!(shown.len(), 2);
    }

    #[test]
    fn due_within_boundaries_are_inclusive_and_exclude_overdue() {
        let bids = parse_bids(SAMPLE).unwrap();
        let mut f = test_filters("2026-12-06");
        f.status = Some("open".into());
        f.due_within = Some(14);
        let shown = filter_bids(&bids, &f);
        // A1 due in 1 day: in. A2 due in 14 days: in (boundary). A3 overdue + closed: out.
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0].id, "A1"); // sorted by due date
        assert_eq!(shown[1].id, "A2");

        f.due_within = Some(13);
        assert_eq!(filter_bids(&bids, &f).len(), 1);

        f.due_within = Some(0);
        assert_eq!(filter_bids(&bids, &f).len(), 0); // nothing due exactly 2026-12-06
    }

    #[test]
    fn counts_by_status() {
        let bids = parse_bids(SAMPLE).unwrap();
        let counts = count_by_status(&bids);
        assert_eq!(counts.get("open"), Some(&2));
        assert_eq!(counts.get("closed"), Some(&1));
    }

    #[test]
    fn rfc3339_date_takes_the_listed_calendar_date() {
        assert_eq!(
            parse_rfc3339_date("2026-12-08T14:00:00-06:00").unwrap(),
            parse_date("2026-12-08").unwrap()
        );
        assert_eq!(
            parse_rfc3339_date("2026-12-08T00:00:00Z").unwrap(),
            parse_date("2026-12-08").unwrap()
        );
        assert_eq!(
            parse_rfc3339_date("2026-12-08").unwrap(),
            parse_date("2026-12-08").unwrap()
        );
        assert!(parse_rfc3339_date("2026-02-29T10:00:00-06:00").is_err());
        assert!(parse_rfc3339_date("not-a-date").is_err());
    }

    #[test]
    fn json_string_escapes() {
        let v = parse_json(r#""Say \"hi\" A""#).unwrap();
        assert_eq!(v, Json::Str("Say \"hi\" A".to_string()));
        let v = parse_json(r#""\u0041\n""#).unwrap();
        assert_eq!(v, Json::Str("A\n".to_string()));
        assert!(parse_json(r#"{"a": }"#).is_err());
        assert!(parse_json(r#"[1, 2,] "#).is_err());
        assert!(parse_json(r#"{"a": 1} extra"#).is_err());
    }

    const LIVE_SAMPLE: &str = r#"[
      {"agency": "State Transport Dept / State Procurement Office", "due": "2026-12-09T14:00:00-06:00",
       "file": "bids/1000000002-sample-aluminum/README.md", "id": "1000000002",
       "kind": "lapac", "notes": "Sample note.", "status": "target",
       "title": "Sample Aluminum Sheets", "priority": true},
      {"agency": "State Corrections Dept / State Procurement Office", "due": "2026-12-18T10:00:00-06:00",
       "file": "bids/1000000001-sample-packaging/README.md", "id": "1000000001",
       "kind": "supplies-resell", "notes": "", "status": "no-go",
       "title": "Sample Packaging Supplies"}
    ]"#;

    #[test]
    fn json_live_shape_parses() {
        let bids = bids_from_json(LIVE_SAMPLE).unwrap();
        assert_eq!(bids.len(), 2);
        assert_eq!(bids[0].id, "1000000002");
        assert_eq!(bids[0].source, "lapac"); // kind fills the source column
        assert_eq!(bids[0].due_date, "2026-12-09");
        assert_eq!(bids[0].due_days, parse_date("2026-12-09").unwrap());
        assert_eq!(bids[0].estimated_value, None); // live entries carry no value
        assert!(bids[0].priority);
        assert_eq!(bids[0].notes, "Sample note.");
        assert_eq!(bids[0].file_ref, "bids/1000000002-sample-aluminum/README.md");
        assert!(!bids[1].priority); // priority is optional
        assert_eq!(bids[1].source, "supplies-resell");
    }

    #[test]
    fn json_live_shape_rejects_bad_entries() {
        assert!(bids_from_json(r#"{"not": "an array"}"#).is_err());
        assert!(bids_from_json(r#"[{"id": "x"}]"#).is_err()); // missing fields
        assert!(bids_from_json(r#"[{"agency": "A", "due": "2026-02-29T10:00:00-06:00", "file": "f", "id": "x", "kind": "lapac", "notes": "", "status": "target", "title": "T"}]"#).is_err());
    }

    #[test]
    fn json_live_filtering_matches_csv_semantics() {
        let bids = bids_from_json(LIVE_SAMPLE).unwrap();
        let mut f = test_filters("2026-12-06");
        f.status = Some("target".into());
        f.due_within = Some(7);
        let shown = filter_bids(&bids, &f);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].id, "1000000002");
        // Priority is counted in the summary path, not the filter.
        assert_eq!(count_by_status(&bids).get("target"), Some(&1));
    }

    #[test]
    fn source_label_names_the_mode() {
        assert_eq!(
            source_label(true, "bids.json", 3),
            "LIVE DATA — 3 entries from bids.json"
        );
        assert!(source_label(false, "data/sample-bids.csv", 10).starts_with("SAMPLE DATA — 10 entries"));
    }

    #[test]
    fn sorted_by_due_date() {
        let bids = parse_bids(SAMPLE).unwrap();
        let shown = filter_bids(&bids, &test_filters("2026-12-06"));
        assert_eq!(shown[0].id, "A3"); // 2026-12-01 first
        assert_eq!(shown[1].id, "A1");
        assert_eq!(shown[2].id, "A2");
    }
}
