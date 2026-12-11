//! The search text of the file [`Picker`](super::Picker): words that must all
//! occur in the [`Fields`] of an entry, or a regular expression on its path.

use std::ops::Range;

use regex::{Regex, RegexBuilder};

use crate::comtrade::Config;

/// What can be searched of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// Path relative to the picker's directory.
    Name,
    /// Station name.
    Station,
    /// Recording device.
    Device,
    /// Start time as shown.
    Date,
    /// Circuits of the channels.
    Circuit,
    /// Channel identifiers.
    Channel,
}

impl Field {
    /// All fields.
    pub const ALL: [Self; 6] = [
        Self::Name,
        Self::Station,
        Self::Device,
        Self::Date,
        Self::Circuit,
        Self::Channel,
    ];

    /// The name of the field, as in `station:north`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Station => "station",
            Self::Device => "device",
            Self::Date => "date",
            Self::Circuit => "circuit",
            Self::Channel => "channel",
        }
    }

    /// Whether the rows of the picker show the field.
    pub fn in_row(self) -> bool {
        matches!(self, Self::Name | Self::Station | Self::Date)
    }
}

/// The searchable text of an entry, as shown and converted once (see
/// [`normalize`]) so that nothing is read or converted while typing.
#[derive(Debug, Clone, Default)]
pub struct Fields {
    /// Text by field; the circuits and channels one per line.
    shown: Box<[String; Field::ALL.len()]>,
    /// The same, converted.
    texts: Box<[String; Field::ALL.len()]>,
}

impl Fields {
    /// The fields of a directory or an unreadable recording: its name only.
    pub fn of_name(name: &str) -> Self {
        let mut fields = Self::default();
        fields.set(Field::Name, [name]);
        fields
    }

    /// The fields of the recording `name` that starts at `date` (as shown).
    pub fn of_recording(name: &str, date: &str, config: &Config) -> Self {
        let mut fields = Self::of_name(name);
        fields.set(Field::Station, [config.station_name.as_str()]);
        fields.set(Field::Device, [config.device_id.as_str()]);
        fields.set(Field::Date, [date]);
        let (analog, binary) = (&config.analog, &config.binary);
        let circuits = analog.iter().map(|c| &c.circuit);
        fields.set(Field::Circuit, circuits.chain(binary.iter().map(|c| &c.circuit)));
        let channels = analog.iter().map(|c| &c.id);
        fields.set(Field::Channel, channels.chain(binary.iter().map(|c| &c.id)));
        fields
    }

    /// Sets `field` to the `values` with each name once.
    fn set(&mut self, field: Field, values: impl IntoIterator<Item = impl AsRef<str>>) {
        let mut shown: Vec<String> = Vec::new();
        let mut lines: Vec<String> = Vec::new();
        for value in values {
            let line = normalize(value.as_ref());
            if !line.is_empty() && !lines.contains(&line) {
                shown.push(value.as_ref().to_owned());
                lines.push(line);
            }
        }
        self.shown[field as usize] = shown.join("\n");
        self.texts[field as usize] = lines.join("\n");
    }

    /// The text of `field` as it is shown.
    pub fn shown(&self, field: Field) -> &str {
        &self.shown[field as usize]
    }

    fn text(&self, field: Field) -> &str {
        &self.texts[field as usize]
    }
}

/// Brings text to the form in which query and fields are compared: lower
/// case without umlauts, one space for separators and between a letter and
/// a digit, so `line4`, `LINE_4` and `Line 4` are the same.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_whitespace() || "_-./\\:".contains(c) {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            continue;
        }
        let boundary = out.chars().next_back().is_some_and(|last| {
            (last.is_alphabetic() && c.is_ascii_digit()) || (last.is_ascii_digit() && c.is_alphabetic())
        });
        if boundary {
            out.push(' ');
        }
        match c {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'ß' => out.push_str("ss"),
            c => out.push(c),
        }
    }
    out.truncate(out.trim_end().len());
    out
}

/// How well an entry matches, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// At the start of a word in the name, station or device.
    Start,
    /// Elsewhere in these, or in the start time.
    Inside,
    /// In a circuit or channel.
    Channels,
}

/// A parsed search text.
#[derive(Debug, Clone)]
pub struct Query(Kind);

#[derive(Debug, Clone)]
enum Kind {
    /// All of these must match; none matches everything.
    Words(Vec<Word>),
    /// On the path.
    Regex(Regex),
}

impl Default for Query {
    /// The empty query, which matches everything.
    fn default() -> Self {
        Self(Kind::Words(Vec::new()))
    }
}

impl Query {
    /// Parses a search text. The error says what is wrong with a regular
    /// expression; words are always valid.
    pub fn parse(text: &str) -> Result<Self, String> {
        let Some(re) = text.strip_prefix('/') else {
            return Ok(Self(Kind::Words(words(text))));
        };
        match RegexBuilder::new(re).case_insensitive(true).build() {
            Ok(re) => Ok(Self(Kind::Regex(re))),
            Err(e) => Err(format!("invalid regex: {}", e.to_string().lines().last().unwrap_or(""))),
        }
    }

    /// The query that also finds names one letter off, for typing errors.
    /// `None` when that finds nothing more.
    pub fn similar(&self) -> Option<Self> {
        let Kind::Words(words) = &self.0 else {
            return None;
        };
        let mut words = words.clone();
        for w in &mut words {
            w.similar = w.text.split(' ').any(allows_typo);
        }
        words.iter().any(|w| w.similar).then_some(Self(Kind::Words(words)))
    }

    /// How well an entry with these `fields` matches: as well as the worst
    /// word. `None` when it doesn't.
    pub fn rank(&self, fields: &Fields) -> Option<Rank> {
        match &self.0 {
            Kind::Words(words) => words
                .iter()
                .try_fold(Rank::Start, |worst, w| Some(worst.max(w.rank(fields)?))),
            Kind::Regex(re) => re.is_match(fields.shown(Field::Name)).then_some(Rank::Start),
        }
    }

    /// The parts of [`Fields::shown`] of a one-line `field` that match, as
    /// byte ranges in order.
    pub fn highlights(&self, fields: &Fields, field: Field) -> Vec<Range<usize>> {
        let shown = fields.shown(field);
        let mut found: Vec<Range<usize>> = match &self.0 {
            Kind::Words(words) => words.iter().flat_map(|w| w.highlights(fields, field)).collect(),
            Kind::Regex(re) if field == Field::Name => re.find_iter(shown).map(|m| m.range()).collect(),
            Kind::Regex(_) => Vec::new(),
        };
        found.retain(|r| !r.is_empty());
        found.sort_by_key(|r| r.start);
        let mut merged: Vec<Range<usize>> = Vec::new();
        for r in found {
            match merged.last_mut() {
                Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
                _ => merged.push(r),
            }
        }
        merged
    }

    /// What matched where [`Field::in_row`] doesn't show it: each field with
    /// the device, circuit or channel found.
    pub fn reasons<'a>(&self, fields: &'a Fields) -> Vec<(Field, &'a str)> {
        let Kind::Words(words) = &self.0 else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for reason in words.iter().filter_map(|w| w.reason(fields)) {
            if !out.contains(&reason) {
                out.push(reason);
            }
        }
        out
    }
}

/// One word of a query, or several in quotes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Word {
    /// The text as typed, in lower case.
    typed: String,
    /// The converted text, never empty.
    text: String,
    /// The same with a space before, as it occurs after another word.
    spaced: String,
    /// The only field to search.
    field: Option<Field>,
    /// Similar names match too.
    similar: bool,
}

impl Word {
    /// `None` without a letter or digit to search for.
    fn new(typed: &str, field: Option<Field>) -> Option<Self> {
        let text = normalize(typed);
        (!text.is_empty()).then(|| Self {
            typed: typed.to_lowercase(),
            spaced: format!(" {text}"),
            text,
            field,
            similar: false,
        })
    }

    /// The fields to search.
    fn fields(&self) -> impl Iterator<Item = Field> + '_ {
        Field::ALL
            .into_iter()
            .filter(|f| self.field.is_none_or(|only| only == *f))
    }

    fn is_in(&self, fields: &Fields, field: Field) -> bool {
        self.matches(fields.text(field), field)
    }

    /// Whether the converted `text` of `field`, or a line of it, matches.
    fn matches(&self, text: &str, field: Field) -> bool {
        text.contains(&self.text) || (self.similar && self.resembles(text, field))
    }

    /// Whether the words of a line of `text` differ from this one's by no
    /// more than typing errors.
    fn resembles(&self, text: &str, field: Field) -> bool {
        // Channel lists are long and their names short: too much would match.
        if matches!(field, Field::Date | Field::Channel) {
            return false;
        }
        text.split('\n').any(|line| {
            let mut from = line.split(' ');
            loop {
                let mut names = from.clone();
                if self
                    .text
                    .split(' ')
                    .all(|w| names.next().is_some_and(|n| is_similar(w, n)))
                {
                    return true;
                }
                if from.next().is_none() {
                    return false;
                }
            }
        })
    }

    /// The best rank in any field.
    fn rank(&self, fields: &Fields) -> Option<Rank> {
        self.fields().filter_map(|f| self.rank_in(fields, f)).min()
    }

    fn rank_in(&self, fields: &Fields, field: Field) -> Option<Rank> {
        if !self.is_in(fields, field) {
            return None;
        }
        let text = fields.text(field);
        Some(match field {
            Field::Circuit | Field::Channel => Rank::Channels,
            Field::Date => Rank::Inside,
            _ if text.starts_with(&self.text) || text.contains(&self.spaced) => Rank::Start,
            _ => Rank::Inside,
        })
    }

    /// Where the word is in the text of `field` as shown; all of it when it
    /// matches only after the conversion.
    fn highlights(&self, fields: &Fields, field: Field) -> Vec<Range<usize>> {
        if !self.fields().any(|f| f == field) || !self.is_in(fields, field) {
            return Vec::new();
        }
        let shown = fields.shown(field);
        let found = find_ignoring_case(shown, &self.typed);
        if found.is_empty() {
            return std::iter::once(0..shown.len()).collect();
        }
        found
    }

    /// The field and text that match if the row doesn't show it.
    fn reason<'a>(&self, fields: &'a Fields) -> Option<(Field, &'a str)> {
        if self.fields().any(|f| f.in_row() && self.is_in(fields, f)) {
            return None;
        }
        self.fields().find_map(|f| {
            let line = fields.text(f).split('\n').position(|l| self.matches(l, f))?;
            Some((f, fields.shown(f).split('\n').nth(line)?))
        })
    }
}

/// Whether a word is long enough that one letter may be wrong.
fn allows_typo(word: &str) -> bool {
    word.chars().filter(|c| c.is_alphabetic()).count() >= 5
}

/// Whether `name` is the `word`, or a typing error away from it.
fn is_similar(word: &str, name: &str) -> bool {
    word == name || (allows_typo(word) && one_letter_apart(word, name))
}

/// Whether one letter is wrong, missing or extra, or two neighbors are
/// swapped.
fn one_letter_apart(a: &str, b: &str) -> bool {
    let same = a.chars().zip(b.chars()).take_while(|(x, y)| x == y);
    let start: usize = same.map(|(x, _)| x.len_utf8()).sum();
    let (a, b) = (&a[start..], &b[start..]);
    let same = a.chars().rev().zip(b.chars().rev()).take_while(|(x, y)| x == y);
    let end: usize = same.map(|(x, _)| x.len_utf8()).sum();
    let (mut a, mut b) = (a[..a.len() - end].chars(), b[..b.len() - end].chars());
    match (a.next(), a.next(), b.next(), b.next()) {
        (Some(_), None, Some(_), None) | (Some(_), None, None, _) | (None, _, Some(_), None) => true,
        (Some(a1), Some(a2), Some(b1), Some(b2)) => (a1, a2) == (b2, b1) && a.next().is_none() && b.next().is_none(),
        _ => false,
    }
}

/// The occurrences of `needle` (lower case) in `text`, which may have any
/// case.
fn find_ignoring_case(text: &str, needle: &str) -> Vec<Range<usize>> {
    let end_of_match = |start: usize| {
        let mut rest = needle.chars();
        for (i, c) in text[start..].char_indices() {
            if rest.as_str().is_empty() {
                return Some(start + i);
            }
            if !c.to_lowercase().all(|l| rest.next() == Some(l)) {
                return None;
            }
        }
        rest.as_str().is_empty().then_some(text.len())
    };
    let mut out: Vec<Range<usize>> = Vec::new();
    for (start, _) in text.char_indices() {
        if out.last().is_none_or(|last| start >= last.end)
            && let Some(end) = end_of_match(start)
        {
            out.push(start..end);
        }
    }
    out
}

/// Splits a search text into words. Those without a letter or digit to
/// search for are left out, such as a prefix still being typed.
fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        // A prefix counts only before the quotes: `"station:x"` is text.
        let field = Field::ALL.into_iter().find(|f| {
            let n = f.label().len();
            rest.get(..n).is_some_and(|p| p.eq_ignore_ascii_case(f.label())) && rest[n..].starts_with(':')
        });
        if let Some(f) = field {
            rest = &rest[f.label().len() + 1..];
        }
        let raw;
        (raw, rest) = match rest.strip_prefix('"') {
            // A missing closing quote: up to the end.
            Some(quoted) => quoted.split_once('"').unwrap_or((quoted, "")),
            None => rest.split_at(rest.find(char::is_whitespace).unwrap_or(rest.len())),
        };
        out.extend(Word::new(raw, field));
        rest = rest.trim_start();
    }
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A configuration with an analog and a binary channel.
    pub fn config(station: &str, device: &str, circuit: &str, binary: &str) -> Config {
        Config::parse(&format!(
            "{station},{device},1999\n2,1A,1D\n1,IL1,A,{circuit},A,1,0,0,-1,1,1,1,P\n1,{binary},,{circuit},0\n50\n1\n\
             1000,10\n20/10/2026,14:00:00.000000\n20/10/2026,14:00:00.000000\nASCII\n1\n"
        ))
        .unwrap()
    }

    const NAME: &str = "2026/REC00417.cfg";

    fn fields() -> Fields {
        let config = config("SUBSTATION B", "RELAY 21", "LINE 4", "TRIP_A");
        Fields::of_recording(NAME, "2026-10-20 14:00:00", &config)
    }

    fn matches(query: &str) -> bool {
        Query::parse(query).unwrap().rank(&fields()).is_some()
    }

    fn word(text: &str, field: Option<Field>) -> Word {
        Word::new(text, field).unwrap()
    }

    #[test]
    fn normalize_makes_spellings_the_same() {
        for s in [
            "line4",
            "LINE 4",
            "Line_4",
            " line -- 4 ",
            "line.4",
            "line/4",
            "line\\4",
            "line:4",
        ] {
            assert_eq!(normalize(s), "line 4", "{s}");
        }
        assert_eq!(normalize("Süd-Österstraße"), "sued oesterstrasse");
        assert_eq!(normalize("110kV"), "110 kv");
        assert_eq!(normalize("2026-10-20 14:00:00"), "2026 10 20 14 00 00");
        assert_eq!(normalize("_-"), "");
    }

    #[test]
    fn words_quotes_and_prefixes() {
        assert_eq!(words(""), []);
        assert_eq!(words(" a  b "), [word("a", None), word("b", None)]);
        assert_eq!(words(r#""line 4" b"#), [word("line 4", None), word("b", None)]);
        // Still typing: no closing quote, no word after the prefix.
        assert_eq!(words(r#"a "line 4"#), [word("a", None), word("line 4", None)]);
        assert_eq!(words("station: b"), [word("b", None)]);
        assert_eq!(words(r#"station:"" - ""#), []);
        assert_eq!(words("station:north"), [word("north", Some(Field::Station))]);
        assert_eq!(
            words(r#"Circuit:"line 4" x"#),
            [word("line 4", Some(Field::Circuit)), word("x", None)]
        );
        // Not prefixes.
        assert_eq!(words("foo:bar"), [word("foo:bar", None)]);
        assert_eq!(words(r#""station:b""#), [word("station:b", None)]);
        assert_eq!(words("stations:b äöüß:x").len(), 2);
    }

    #[test]
    fn every_field_is_found() {
        for q in [
            "",
            "rec00417",
            "substation b",
            "b SUBSTATION",
            "relay21",
            "2026-10-20",
            "14:00",
            "line4 2026-10",
            "relay 21 trip",
            "il1",
            "station:sub device:relay date:2026 circuit:line channel:trip name:rec",
            r#""line 4""#,
            "/^2026.*\\.cfg",
        ] {
            assert!(matches(q), "{q}");
        }
        for q in [
            "substation x",
            "station:relay",
            "name:substation",
            "date:line",
            "circuit:trip",
            "channel:line",
            "device:il1",
            r#""4 line""#,
            // From the end of one channel to the start of the next.
            r#""1 trip""#,
            "/substation",
        ] {
            assert!(!matches(q), "{q}");
        }
    }

    #[test]
    fn an_invalid_regex_is_an_error() {
        assert!(Query::parse("/(").unwrap_err().starts_with("invalid regex"));
    }

    #[test]
    fn rank_of_the_worst_word() {
        for (query, rank) in [
            ("", Rank::Start),
            ("sub", Rank::Start),
            ("417", Rank::Inside),
            ("00417", Rank::Start),
            ("relay", Rank::Start),
            ("station", Rank::Inside),
            ("14:00", Rank::Inside),
            ("line", Rank::Channels),
            ("sub 14:00", Rank::Inside),
            ("trip sub 14:00", Rank::Channels),
            ("device:21", Rank::Start),
            ("/cfg", Rank::Start),
        ] {
            assert_eq!(Query::parse(query).unwrap().rank(&fields()), Some(rank), "{query}");
        }
    }

    #[test]
    fn highlights_what_is_shown() {
        let parts = |query: &str, field: Field| -> Vec<String> {
            let fields = fields();
            let ranges = Query::parse(query).unwrap().highlights(&fields, field);
            ranges.into_iter().map(|r| fields.shown(field)[r].to_owned()).collect()
        };
        assert_eq!(parts("sta", Field::Station), ["STA"]);
        assert_eq!(parts("rec 2026", Field::Name), ["2026", "REC"]);
        // Overlapping words are one part.
        assert_eq!(parts("substa station", Field::Station), ["SUBSTATION"]);
        // Only after the conversion: the whole text.
        assert_eq!(parts("substation_b", Field::Station), ["SUBSTATION B"]);
        assert_eq!(parts("2026.10", Field::Date), ["2026-10-20 14:00:00"]);
        // Not in this field.
        assert!(parts("station:sub", Field::Name).is_empty());
        assert!(parts("line4", Field::Station).is_empty());
        assert!(parts("", Field::Name).is_empty());
        assert_eq!(parts("/rec|x*", Field::Name), ["REC"]);
        assert!(parts("/sub", Field::Station).is_empty());
    }

    #[test]
    fn find_ignoring_case_handles_any_text() {
        assert_eq!(find_ignoring_case("ÄaÄA", "äa"), [0..3, 3..6]);
        assert_eq!(find_ignoring_case("aaaaa", "aa"), [0..2, 2..4]);
        assert!(find_ignoring_case("a", "ab").is_empty());
        // Lower case of İ is two characters.
        assert_eq!(find_ignoring_case("xİxİ", "i\u{307}"), [1..3, 4..6]);
        assert!(find_ignoring_case("", "a").is_empty());
    }

    #[test]
    fn reasons_name_what_the_row_does_not_show() {
        let reasons = |query: &str| {
            let fields = fields();
            let reasons = Query::parse(query).unwrap().reasons(&fields).into_iter();
            reasons
                .map(|(f, text)| format!("{}: {text}", f.label()))
                .collect::<Vec<_>>()
        };
        assert_eq!(reasons("line4"), ["circuit: LINE 4"]);
        assert_eq!(reasons("trip relay trip_a"), ["channel: TRIP_A", "device: RELAY 21"]);
        // The row shows it.
        assert!(reasons("substation 2026 cfg").is_empty());
        assert!(reasons("/rec").is_empty());
        // 4 is in the name too; asked for by field it counts.
        assert!(reasons("4").is_empty());
        assert_eq!(reasons("circuit:4"), ["circuit: LINE 4"]);
    }

    #[test]
    fn one_letter_may_differ() {
        for (a, b) in [
            ("sustation", "substation"),
            ("subbstation", "substation"),
            ("ubstation", "substation"),
            ("substatio", "substation"),
            ("substatian", "substation"),
            ("subtsation", "substation"),
            ("usbstation", "substation"),
        ] {
            assert!(is_similar(a, b) && is_similar(b, a), "{a} {b}");
        }
        for (a, b) in [
            ("sutation", "substation"),
            ("sbustatoin", "substation"),
            ("tubstatian", "substation"),
            ("substa", "substation"),
            // Three letters in another order.
            ("northen", "nrotehn"),
            // Too short.
            ("line", "lime"),
            ("trip", "tripp"),
        ] {
            assert!(!is_similar(a, b), "{a} {b}");
        }
    }

    #[test]
    fn similar_names_are_found() {
        let similar = |query: &str| {
            let query = Query::parse(query).unwrap().similar();
            query.is_some_and(|q| q.rank(&fields()).is_some())
        };
        for q in [
            "sustation",
            "sustation 2026 trip",
            "sustation_b",
            r#""sustation b""#,
            "station:sustation",
            "realy",
            "device:relai21",
        ] {
            assert!(similar(q), "{q}");
            assert!(!matches(q), "{q}");
        }
        for q in [
            "",
            "2026",
            "lime",
            // The other words as usual.
            "sustation nothing",
            "sustation 2027",
            "sustation_c",
            // Not in this field, not in channels.
            "device:sustation",
            "name:sustation",
            "channel:tripp_a",
            "/sustation",
        ] {
            assert!(!similar(q), "{q}");
        }
        // Circuits too, and the whole column is highlighted.
        let config = config("S", "R", "NORTHERN 4", "T");
        let f = Fields::of_recording("northern/a.cfg", "", &config);
        let query = Query::parse("circuit:northen").unwrap().similar().unwrap();
        assert_eq!(query.reasons(&f), [(Field::Circuit, "NORTHERN 4")]);
        assert!(query.highlights(&f, Field::Name).is_empty());
        let query = Query::parse("northen").unwrap().similar().unwrap();
        assert_eq!(query.highlights(&f, Field::Name), vec![0..f.shown(Field::Name).len()]);
        assert!(query.reasons(&f).is_empty());
    }

    #[test]
    fn names_are_kept_once() {
        assert_eq!(fields().text(Field::Circuit), "line 4");
        assert_eq!(fields().text(Field::Channel), "il 1\ntrip a");
        assert_eq!(Fields::of_name("a/b.cfg").text(Field::Name), "a b cfg");
    }
}
