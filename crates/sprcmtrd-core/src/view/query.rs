//! The search text of the file [`Picker`](super::Picker): words that must all
//! occur in the [`Fields`] of an entry, or a regular expression on its path.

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
}

/// The searchable text of an entry, converted once (see [`normalize`]) so
/// that nothing is read or converted while typing.
#[derive(Debug, Clone, Default)]
pub struct Fields {
    /// Converted text by field; the circuits and channels one per line.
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
        let mut lines: Vec<String> = Vec::new();
        for value in values {
            let line = normalize(value.as_ref());
            if !line.is_empty() && !lines.contains(&line) {
                lines.push(line);
            }
        }
        self.texts[field as usize] = lines.join("\n");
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

    /// Whether an entry with this `name` and these `fields` matches.
    pub fn matches(&self, name: &str, fields: &Fields) -> bool {
        match &self.0 {
            Kind::Words(words) => words.iter().all(|w| w.matches(fields)),
            Kind::Regex(re) => re.is_match(name),
        }
    }
}

/// One word of a query, or several in quotes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Word {
    /// The converted text, never empty.
    text: String,
    /// The only field to search.
    field: Option<Field>,
}

impl Word {
    /// The fields to search.
    fn fields(&self) -> impl Iterator<Item = Field> + '_ {
        Field::ALL
            .into_iter()
            .filter(|f| self.field.is_none_or(|only| only == *f))
    }

    fn matches(&self, fields: &Fields) -> bool {
        self.fields().any(|f| fields.text(f).contains(&self.text))
    }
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
        let text = normalize(raw);
        if !text.is_empty() {
            out.push(Word { text, field });
        }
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
        Query::parse(query).unwrap().matches(NAME, &fields())
    }

    fn word(text: &str, field: Option<Field>) -> Word {
        let text = text.into();
        Word { text, field }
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
        assert_eq!(words("foo:bar"), [word("foo bar", None)]);
        assert_eq!(words(r#""station:b""#), [word("station b", None)]);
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
    fn names_are_kept_once() {
        assert_eq!(fields().text(Field::Circuit), "line 4");
        assert_eq!(fields().text(Field::Channel), "il 1\ntrip a");
        assert_eq!(Fields::of_name("a/b.cfg").text(Field::Name), "a b cfg");
    }
}
