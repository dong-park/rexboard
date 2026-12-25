//! ui.toml: how the board looks and which keys it takes, read again whenever the file changes.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ratatui::style::Color;
use serde::de::{self, Deserializer, MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Serialize};

use super::keys::Keymap;
use super::theme::{self, Palette};

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ui {
    #[serde(default)]
    theme: Theme,
    #[serde(default)]
    pub list: List,
    #[serde(default)]
    pub keys: Keymap,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Theme {
    #[serde(default)]
    name: ThemeName,
    #[serde(default)]
    custom: Custom,
}

#[derive(Debug)]
struct ThemeName(Palette);

impl Default for ThemeName {
    fn default() -> Self {
        Self(Palette::TERMINAL)
    }
}

impl<'de> Deserialize<'de> for ThemeName {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        let found = theme::THEMES.iter().find(|(known, _)| *known == name);
        found.map(|(_, palette)| Self(*palette)).ok_or_else(|| {
            let names: Vec<&str> = theme::THEMES.iter().map(|(name, _)| *name).collect();
            de::Error::custom(format!(
                "no theme \"{name}\"; there is {}",
                names.join(", ")
            ))
        })
    }
}

/// `[theme.custom]`: single colours over the named theme's.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Custom {
    #[serde(default, deserialize_with = "colour")]
    text: Option<Color>,
    #[serde(default, deserialize_with = "colour")]
    muted: Option<Color>,
    #[serde(default, deserialize_with = "colour")]
    accent: Option<Color>,
    #[serde(default, deserialize_with = "colour")]
    red: Option<Color>,
    #[serde(default, deserialize_with = "colour")]
    green: Option<Color>,
    #[serde(default, deserialize_with = "colour")]
    yellow: Option<Color>,
    #[serde(default, deserialize_with = "colour")]
    selection_bg: Option<Color>,
    #[serde(default, deserialize_with = "colour")]
    panel_bg: Option<Color>,
}

fn colour<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Color>, D::Error> {
    let text = String::deserialize(d)?;
    theme::colour(&text).map(Some).ok_or_else(|| {
        de::Error::custom(format!(
            "\"{text}\" is no colour; write #RRGGBB, #RGB, a name such as cyan, or reset"
        ))
    })
}

impl Ui {
    pub fn palette(&self) -> Palette {
        let (named, own) = (self.theme.name.0, &self.theme.custom);
        Palette {
            text: own.text.or(named.text),
            muted: own.muted.or(named.muted),
            accent: own.accent.unwrap_or(named.accent),
            red: own.red.unwrap_or(named.red),
            green: own.green.unwrap_or(named.green),
            yellow: own.yellow.unwrap_or(named.yellow),
            selection_bg: own.selection_bg.unwrap_or(named.selection_bg),
            panel_bg: own.panel_bg.or(named.panel_bg),
        }
    }
}

/// `[list]`: each row's lines, as tokens. With no `rows` the board draws its columns.
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
#[serde(try_from = "RawList")]
pub struct List {
    pub rows: Vec<Vec<Token>>,
    /// Whole layouts for one agent, by the word the board shows for it (`claude`).
    pub rows_by_agent: BTreeMap<String, Vec<Vec<Token>>>,
    /// Blank lines under each row.
    pub gap: usize,
    pub separator: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawList {
    #[serde(default)]
    rows: Vec<Vec<Token>>,
    #[serde(default)]
    rows_by_agent: BTreeMap<String, Vec<Vec<Token>>>,
    #[serde(default)]
    gap: usize,
    separator: Option<String>,
}

/// The most lines a row takes, tokens a line holds, and blank lines part two rows.
const MOST_LINES: usize = 8;
const MOST_TOKENS: usize = 24;
const MOST_GAP: usize = 3;

impl TryFrom<RawList> for List {
    type Error = String;

    fn try_from(raw: RawList) -> Result<Self, String> {
        if raw.rows.is_empty() && !raw.rows_by_agent.is_empty() {
            return Err("rows_by_agent needs rows for the other agents".into());
        }
        for (name, rows) in std::iter::once(("rows", &raw.rows))
            .chain(raw.rows_by_agent.iter().map(|(k, v)| (k.as_str(), v)))
        {
            if name != "rows" && rows.is_empty() || rows.iter().any(Vec::is_empty) {
                return Err(format!("{name} has a line with no token"));
            }
            if rows.len() > MOST_LINES || rows.iter().any(|line| line.len() > MOST_TOKENS) {
                return Err(format!(
                    "{name} takes at most {MOST_LINES} lines of {MOST_TOKENS} tokens"
                ));
            }
        }
        if raw.gap > MOST_GAP {
            return Err(format!("gap is at most {MOST_GAP}"));
        }
        Ok(Self {
            rows: raw.rows,
            rows_by_agent: raw.rows_by_agent,
            gap: raw.gap,
            separator: raw.separator.unwrap_or_else(|| " · ".to_owned()),
        })
    }
}

/// What a token shows of a row.
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    Number,
    Mark,
    StateIcon,
    StateText,
    Age,
    Turn,
    Agent,
    Model,
    Effort,
    Ctx,
    Tok,
    Cost,
    Quota,
    Host,
    Session,
    Tab,
    Pane,
    Title,
    Msg,
    /// `$name`: an extension's field, by its name or its id.
    Field(String),
}

const TOKENS: [(&str, What); 19] = [
    ("number", What::Number),
    ("mark", What::Mark),
    ("state_icon", What::StateIcon),
    ("state_text", What::StateText),
    ("age", What::Age),
    ("turn", What::Turn),
    ("agent", What::Agent),
    ("model", What::Model),
    ("effort", What::Effort),
    ("ctx", What::Ctx),
    ("tok", What::Tok),
    ("cost", What::Cost),
    ("5h", What::Quota),
    ("host", What::Host),
    ("session", What::Session),
    ("tab", What::Tab),
    ("pane", What::Pane),
    ("title", What::Title),
    ("msg", What::Msg),
];

impl What {
    fn named(name: &str) -> Result<What, String> {
        if let Some(field) = name.strip_prefix('$').filter(|field| !field.is_empty()) {
            return Ok(What::Field(field.to_owned()));
        }
        let found = TOKENS.iter().find(|(known, _)| *known == name);
        found.map(|(_, what)| what.clone()).ok_or_else(|| {
            let names: Vec<&str> = TOKENS.iter().map(|(name, _)| *name).collect();
            format!(
                "no token \"{name}\"; there is {} and $field",
                names.join(", ")
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub what: What,
    pub look: Over,
    /// Cut or padded to this many cells.
    pub width: Option<usize>,
    /// The first that matches the whole value wins.
    pub rules: Vec<Rule>,
}

/// What a token or a rule changes of the usual look.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Over {
    pub fg: Option<Color>,
    pub bold: Option<bool>,
    pub dim: Option<bool>,
}

impl Over {
    /// `self`, with `above` winning where it says something.
    pub fn under(self, above: Over) -> Over {
        Over {
            fg: above.fg.or(self.fg),
            bold: above.bold.or(self.bold),
            dim: above.dim.or(self.dim),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawToken {
    token: String,
    #[serde(default, deserialize_with = "colour")]
    fg: Option<Color>,
    bold: Option<bool>,
    dim: Option<bool>,
    width: Option<usize>,
    #[serde(default)]
    rules: Vec<Rule>,
}

impl<'de> Deserialize<'de> for Token {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Either;
        impl<'de> Visitor<'de> for Either {
            type Value = Token;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a token name or { token = \"…\", … }")
            }
            fn visit_str<E: de::Error>(self, name: &str) -> Result<Token, E> {
                Ok(Token {
                    what: What::named(name).map_err(E::custom)?,
                    look: Over::default(),
                    width: None,
                    rules: Vec::new(),
                })
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Token, A::Error> {
                let raw = RawToken::deserialize(MapAccessDeserializer::new(map))?;
                if raw.width.is_some_and(|width| !(1..=500).contains(&width)) {
                    return Err(de::Error::custom("width is from 1 to 500"));
                }
                Ok(Token {
                    what: What::named(&raw.token).map_err(de::Error::custom)?,
                    look: Over {
                        fg: raw.fg,
                        bold: raw.bold,
                        dim: raw.dim,
                    },
                    width: raw.width,
                    rules: raw.rules,
                })
            }
        }
        d.deserialize_any(Either)
    }
}

#[derive(Debug, Clone, PartialEq)]
enum When {
    Equals(String),
    Contains(String),
    StartsWith(String),
    Gt(f64),
    Lt(f64),
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "RawRule")]
pub struct Rule {
    when: When,
    ignore_case: bool,
    pub hide: bool,
    pub look: Over,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRule {
    equals: Option<String>,
    contains: Option<String>,
    starts_with: Option<String>,
    gt: Option<f64>,
    lt: Option<f64>,
    #[serde(default)]
    ignore_case: bool,
    #[serde(default)]
    hide: bool,
    #[serde(default, deserialize_with = "colour")]
    fg: Option<Color>,
    bold: Option<bool>,
    dim: Option<bool>,
}

impl TryFrom<RawRule> for Rule {
    type Error = &'static str;

    fn try_from(raw: RawRule) -> Result<Self, Self::Error> {
        let mut when: Vec<When> = [
            raw.equals.map(When::Equals),
            raw.contains.map(When::Contains),
            raw.starts_with.map(When::StartsWith),
            raw.gt.map(When::Gt),
            raw.lt.map(When::Lt),
        ]
        .into_iter()
        .flatten()
        .collect();
        match (when.pop(), when.is_empty()) {
            (Some(when), true) => Ok(Self {
                when,
                ignore_case: raw.ignore_case,
                hide: raw.hide,
                look: Over {
                    fg: raw.fg,
                    bold: raw.bold,
                    dim: raw.dim,
                },
            }),
            _ => Err("a rule takes one of equals, contains, starts_with, gt or lt"),
        }
    }
}

impl Rule {
    /// `number` is the value behind the text, where there is one: seconds for an age.
    pub fn matches(&self, text: &str, number: Option<f64>) -> bool {
        let fold = |s: &str| {
            if self.ignore_case {
                s.to_lowercase()
            } else {
                s.to_owned()
            }
        };
        let number = number.or_else(|| text.parse().ok());
        match &self.when {
            When::Equals(want) => fold(text) == fold(want),
            When::Contains(want) => fold(text).contains(&fold(want)),
            When::StartsWith(want) => fold(text).starts_with(&fold(want)),
            When::Gt(than) => number.is_some_and(|n| n > *than),
            When::Lt(than) => number.is_some_and(|n| n < *than),
        }
    }
}

/// Why ui.toml could not be used.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bad {
    /// For the top bar, as long as the file is bad.
    pub short: String,
    pub why: String,
}

pub fn parse(text: &str) -> Result<Ui, Bad> {
    toml::from_str(text).map_err(|err| {
        let line = err
            .span()
            .map(|span| text[..span.start.min(text.len())].matches('\n').count() + 1);
        let short = line.map_or("ui.toml bad".to_owned(), |line| {
            format!("ui.toml bad: line {line}")
        });
        Bad {
            why: format!("{short}: {}", err.message().replace('\n', " ")),
            short,
        }
    })
}

/// The file, and what it held when it was last read.
pub struct Watch {
    path: Option<PathBuf>,
    text: Option<String>,
    looked: Instant,
}

/// Often enough to feel at once, and one small read each time.
const LOOK_EVERY: Duration = Duration::from_millis(400);

impl Watch {
    /// The file beside config.toml, and what it says now.
    pub fn start() -> (Watch, Result<Ui, Bad>) {
        Self::on(crate::config::path().map(|path| path.with_file_name("ui.toml")))
    }

    fn on(path: Option<PathBuf>) -> (Watch, Result<Ui, Bad>) {
        let mut watch = Watch {
            path,
            text: None,
            looked: Instant::now(),
        };
        let ui = watch.read().unwrap_or_else(|| Ok(Ui::default()));
        (watch, ui)
    }

    /// What the file says, when that changed since the last look.
    pub fn poll(&mut self, now: Instant) -> Option<Result<Ui, Bad>> {
        if now.duration_since(self.looked) < LOOK_EVERY {
            return None;
        }
        self.looked = now;
        self.read()
    }

    fn read(&mut self) -> Option<Result<Ui, Bad>> {
        let text = match std::fs::read_to_string(self.path.as_ref()?) {
            Ok(text) => Some(text),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(err) => {
                // Said once, and again only after the file was read in between.
                let mark = format!("\0{err}");
                if self.text.as_ref() == Some(&mark) {
                    return None;
                }
                self.text = Some(mark);
                return Some(Err(Bad {
                    short: "ui.toml unreadable".into(),
                    why: format!("ui.toml: {err}"),
                }));
            }
        };
        if text == self.text {
            return None;
        }
        self.text = text;
        Some(parse(self.text.as_deref().unwrap_or_default()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why(text: &str) -> String {
        parse(text).unwrap_err().why
    }

    #[test]
    fn a_theme_is_a_name_and_single_colours_over_it() {
        let ui =
            parse("[theme]\nname = \"catppuccin-latte\"\ncustom = { accent = \"#f80\" }").unwrap();
        let latte = theme::THEMES
            .iter()
            .find(|(n, _)| *n == "catppuccin-latte")
            .unwrap()
            .1;
        assert_eq!(ui.palette().accent, theme::colour("#ff8800").unwrap());
        assert_eq!(ui.palette().red, latte.red);
        assert_eq!(parse("").unwrap().palette(), Palette::TERMINAL);
    }

    #[test]
    fn a_bad_file_names_the_line_and_what_is_wrong() {
        for (text, line, says) in [
            ("[theme]\nname = \"latte\"", 2, "no theme \"latte\""),
            ("\n[theme.custom]\naccent = \"#12\"", 3, "is no colour"),
            (
                "[list]\nrows = [\n  [\"state_icon\"],\n  [\"sesion\"],\n]",
                4,
                "no token \"sesion\"",
            ),
            (
                "[list]\nrows = [\n  [{ token = \"msg\", rules = [{ hide = true }] }],\n]",
                3,
                "a rule takes one of",
            ),
            ("[thme]\n", 1, "unknown field"),
            ("[keys]\nquitt = \"q\"", 2, "no action \"quitt\""),
        ] {
            let said = why(text);
            assert!(
                said.starts_with(&format!("ui.toml bad: line {line}: ")) && said.contains(says),
                "{text:?}: {said}"
            );
        }
    }

    #[test]
    fn a_rule_reads_text_or_the_number_behind_it() {
        let rule = |text: &str| {
            let ui = parse(&format!(
                "[list]\nrows = [[{{ token = \"age\", rules = [{{ {text} }}] }}]]"
            ));
            ui.unwrap().list.rows[0][0].rules[0].clone()
        };
        assert!(rule("gt = 600").matches("12m", Some(720.0)));
        assert!(!rule("gt = 720").matches("12m", Some(720.0)), "strictly");
        assert!(rule("lt = 5").matches("4.5", None));
        assert!(!rule("lt = 5").matches("4x", None));
        assert!(rule("equals = \"API\", ignore_case = true").matches("api", None));
        assert!(!rule("contains = \"P\"").matches("api", None));
    }

    #[test]
    fn the_file_is_read_again_only_when_it_changed_and_going_away_is_a_change() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ui.toml");
        let (mut watch, ui) = Watch::on(Some(path.clone()));
        assert!(ui.is_ok(), "no file is the defaults");
        let mut now = Instant::now();
        let mut look = |watch: &mut Watch| {
            now += LOOK_EVERY * 2;
            watch.poll(now)
        };
        assert!(look(&mut watch).is_none());
        std::fs::write(&path, "[theme]\nname = \"nord\"").unwrap();
        assert!(matches!(look(&mut watch), Some(Ok(ui)) if ui.palette() != Palette::TERMINAL));
        assert!(look(&mut watch).is_none());
        std::fs::write(&path, "[theme").unwrap();
        assert!(matches!(look(&mut watch), Some(Err(_))));
        assert!(look(&mut watch).is_none(), "a bad file is said once");
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(look(&mut watch), Some(Ok(ui)) if ui.palette() == Palette::TERMINAL));
    }
}
