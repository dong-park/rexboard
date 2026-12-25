//! The keymap: one table per layer that the key handling, the `?` table and the footers all
//! read, so a key cannot say one thing and do another. Plain keys and vim's own ctrl chords
//! only: Rex passes an unbound key to the pane, and its defaults are all cmd chords.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, Visitor};

use super::prefs::Digits;

/// What a key does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Down,
    Up,
    First,
    Last,
    Top,
    Middle,
    Bottom,
    HalfDown,
    HalfUp,
    PageDown,
    PageUp,
    NextGroup,
    PrevGroup,
    NextNeeds,
    PrevNeeds,
    /// `'`: go to the first marked row, and again within 2 s the next.
    Marked,
    /// `*`: make the selected pane a favorite, or not.
    Favorite,
    /// `"`, then a letter a-z, or `-`: give the selected pane that letter, or take its letter away.
    Letter,
    /// `+`: keep the row's group, or drop it.
    Keep,
    /// `1`-`9`, then maybe another: the row with that number on screen, selected or jumped to as
    /// tui.json's `digits` says.
    Nth,
    /// `g`, then `1`-`9` and maybe another: the same, doing the other one.
    NthOther,
    Jump,
    Back,
    Filter,
    /// `f`, then a status letter.
    Status,
    Command,
    NextView,
    PrevView,
    /// `o`, then a column's letter.
    Sort,
    /// `x`, then an extension action's key.
    Actions,
    FoldToggle,
    FoldOpen,
    FoldClose,
    OpenAll,
    FoldAll,
    Card,
    CardDown,
    CardUp,
    Full,
    Answer,
    Seen,
    Close,
    CopyMsg,
    CopyPlace,
    Reconnect,
    Keys,
    Cancel,
    Quit,
    /// The full view's way back to the board.
    Leave,
    /// A command of ui.toml's `[[keys.command]]`, by its place in the file.
    User(usize),
}

/// A key as the table names it: its code, and whether ctrl is held. Shift is in the character.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct K(pub KeyCode, pub bool);

impl K {
    /// None for alt, cmd and other chords, which the board never binds.
    pub fn of(key: KeyEvent) -> Option<K> {
        let others = key.modifiers - KeyModifiers::SHIFT - KeyModifiers::CONTROL;
        others
            .is_empty()
            .then(|| K(key.code, key.modifiers.contains(KeyModifiers::CONTROL)))
    }

    pub fn char(self) -> Option<char> {
        match self {
            K(KeyCode::Char(c), false) => Some(c),
            _ => None,
        }
    }
}

const fn c(ch: char) -> K {
    K(KeyCode::Char(ch), false)
}

const fn ctrl(ch: char) -> K {
    K(KeyCode::Char(ch), true)
}

const fn code(code: KeyCode) -> K {
    K(code, false)
}

pub struct Entry {
    pub act: Act,
    /// What `?` says and the footer calls it when tui.json has `"digits": "jump"`.
    pub jump: Option<(&'static str, &'static str)>,
    /// Every key sequence that does it: one key, or a prefix and a key.
    pub seqs: &'static [&'static [K]],
    /// How `?` lists the keys; empty when another row lists them.
    pub keys: &'static str,
    pub help: &'static str,
    /// The footer's word for it, and a prefix's word for its second key.
    pub word: &'static str,
}

const fn e(
    act: Act,
    seqs: &'static [&'static [K]],
    keys: &'static str,
    help: &'static str,
    word: &'static str,
) -> Entry {
    Entry {
        act,
        jump: None,
        seqs,
        keys,
        help,
        word,
    }
}

/// An entry whose `?` help and footer word change with tui.json's `digits`.
const fn digits(
    act: Act,
    seqs: &'static [&'static [K]],
    keys: &'static str,
    select: (&'static str, &'static str),
    jump: (&'static str, &'static str),
) -> Entry {
    Entry {
        jump: Some(jump),
        ..e(act, seqs, keys, select.0, select.1)
    }
}

/// The board, in the order `?` lists it.
pub const BOARD: &[Entry] = &[
    e(
        Act::Down,
        &[&[c('j')], &[code(KeyCode::Down)]],
        "j/k",
        "move; the ends wrap",
        "move",
    ),
    e(Act::Up, &[&[c('k')], &[code(KeyCode::Up)]], "", "", "up"),
    e(
        Act::First,
        &[&[c('g'), c('g')], &[code(KeyCode::Home)]],
        "gg G",
        "first, last row",
        "top",
    ),
    e(
        Act::Last,
        &[&[c('G')], &[code(KeyCode::End)]],
        "",
        "",
        "last",
    ),
    e(
        Act::Top,
        &[&[c('H')]],
        "H M L",
        "screen top, middle, bottom",
        "top",
    ),
    e(Act::Middle, &[&[c('M')]], "", "", "middle"),
    e(Act::Bottom, &[&[c('L')]], "", "", "bottom"),
    e(
        Act::HalfDown,
        &[&[ctrl('d')]],
        "ctrl-d/u",
        "half a page down, up",
        "half page",
    ),
    e(Act::HalfUp, &[&[ctrl('u')]], "", "", "half page up"),
    e(
        Act::PageDown,
        &[&[ctrl('f')]],
        "ctrl-f/b",
        "a page down, up",
        "page",
    ),
    e(Act::PageUp, &[&[ctrl('b')]], "", "", "page up"),
    e(
        Act::NextGroup,
        &[&[c(']')]],
        "] [",
        "next, previous group",
        "group",
    ),
    e(Act::PrevGroup, &[&[c('[')]], "", "", "previous group"),
    e(
        Act::NextNeeds,
        &[&[c('n')], &[code(KeyCode::Tab)]],
        "n N tab",
        "next, previous needing you",
        "needs you",
    ),
    e(Act::PrevNeeds, &[&[c('N')]], "", "", "previous"),
    e(
        Act::Marked,
        &[&[c('\'')]],
        "'",
        "jump to marked; again, next",
        "marked",
    ),
    e(
        Act::Favorite,
        &[&[c('*')]],
        "*",
        "favorite or unfavorite the row",
        "favorite",
    ),
    e(
        Act::Letter,
        &[&[c('"')]],
        "\"",
        "mark with a letter; \"- clears",
        "letter",
    ),
    e(
        Act::Keep,
        &[&[c('+')]],
        "+",
        "keep the group; f+ only kept",
        "keep",
    ),
    digits(
        Act::Nth,
        &[
            &[c('1')],
            &[c('2')],
            &[c('3')],
            &[c('4')],
            &[c('5')],
            &[c('6')],
            &[c('7')],
            &[c('8')],
            &[c('9')],
        ],
        "1-99",
        ("select row; 2 digits wait", "select"),
        ("jump to row; 2 digits wait", "jump"),
    ),
    digits(
        Act::NthOther,
        &[
            &[c('g'), c('1')],
            &[c('g'), c('2')],
            &[c('g'), c('3')],
            &[c('g'), c('4')],
            &[c('g'), c('5')],
            &[c('g'), c('6')],
            &[c('g'), c('7')],
            &[c('g'), c('8')],
            &[c('g'), c('9')],
        ],
        "g1-99",
        ("jump to a row by number", "jump"),
        ("select a row by number", "select"),
    ),
    e(
        Act::Jump,
        &[&[code(KeyCode::Enter)]],
        "enter",
        "go to the pane",
        "jump",
    ),
    e(
        Act::Back,
        &[&[c('-')], &[ctrl('o')]],
        "- ctrl-o",
        "back and forth, like cd -",
        "back",
    ),
    e(
        Act::Filter,
        &[&[c('/')]],
        "/",
        "filter: text or key:value",
        "filter",
    ),
    e(
        Act::Status,
        &[&[c('f')]],
        "f",
        "status, * marked, + kept",
        "status",
    ),
    e(
        Act::Command,
        &[&[c(':')]],
        ":",
        "a view, :seen, :unkeep, :q",
        "command",
    ),
    e(
        Act::NextView,
        &[&[c('v')], &[c('g'), c('t')]],
        "v V",
        "next, previous view (gt gT)",
        "next view",
    ),
    e(
        Act::PrevView,
        &[&[c('V')], &[c('g'), c('T')]],
        "",
        "",
        "previous view",
    ),
    e(
        Act::Sort,
        &[&[c('o')]],
        "o",
        "sort by a column's letter",
        "sort",
    ),
    e(
        Act::Actions,
        &[&[c('x')]],
        "x",
        "extension actions, e.g. send",
        "action",
    ),
    e(
        Act::FoldToggle,
        &[&[c('z'), c('a')]],
        "za zo zc",
        "fold: toggle, open, close",
        "toggle",
    ),
    e(Act::FoldOpen, &[&[c('z'), c('o')]], "", "", "open"),
    e(Act::FoldClose, &[&[c('z'), c('c')]], "", "", "fold"),
    e(
        Act::OpenAll,
        &[&[c('z'), c('R')]],
        "zR zM",
        "open all, fold all",
        "open all",
    ),
    e(Act::FoldAll, &[&[c('z'), c('M')]], "", "", "fold all"),
    e(
        Act::Card,
        &[&[c('c')]],
        "c",
        "show or hide the card",
        "card",
    ),
    e(
        Act::CardDown,
        &[&[ctrl('e')]],
        "ctrl-e/y",
        "scroll the card down, up",
        "scroll card",
    ),
    e(Act::CardUp, &[&[ctrl('y')]], "", "", "card up"),
    e(
        Act::Full,
        &[&[c(' ')]],
        "space",
        "full view of the pane, live",
        "full",
    ),
    e(
        Act::Answer,
        &[&[c('a')], &[c('i')]],
        "a i",
        "answer: pick an option, reply",
        "answer",
    ),
    e(Act::Seen, &[&[c('m')]], "m", "mark seen", "seen"),
    e(
        Act::Close,
        &[&[c('d'), c('d')]],
        "dd",
        "close the pane; y confirms",
        "close",
    ),
    e(
        Act::CopyMsg,
        &[&[c('y'), c('y')]],
        "yy yp",
        "copy the message, the place",
        "message",
    ),
    e(Act::CopyPlace, &[&[c('y'), c('p')]], "", "", "place"),
    e(
        Act::Reconnect,
        &[&[c('R')]],
        "R",
        "reconnect to serve",
        "reconnect",
    ),
    e(
        Act::Keys,
        &[&[c('?')]],
        "?",
        "this table; q or esc closes it",
        "keys",
    ),
    e(
        Act::Cancel,
        &[&[code(KeyCode::Esc)]],
        "esc",
        "cancel a key, clear filters",
        "clear",
    ),
    e(
        Act::Quit,
        &[&[c('q')], &[ctrl('c')]],
        "q",
        "close a layer, else quit",
        "quit",
    ),
];

/// The board's footer, most needed first; a narrow board drops them from the end.
pub const FOOTER: &[Act] = &[
    Act::Down,
    Act::Jump,
    Act::Full,
    Act::Card,
    Act::Keys,
    Act::NextNeeds,
    Act::Marked,
    Act::Filter,
    Act::Seen,
    Act::Answer,
    Act::NextView,
    Act::Nth,
    Act::CardDown,
];

/// The full view, in the order its footer lists it.
pub const FULL: &[Entry] = &[
    e(
        Act::Leave,
        &[&[c(' ')], &[code(KeyCode::Esc)], &[c('q')]],
        "space",
        "back to the board",
        "back",
    ),
    e(
        Act::Down,
        &[&[c('j')], &[code(KeyCode::Down)], &[ctrl('e')]],
        "j/k",
        "scroll a line",
        "scroll",
    ),
    e(
        Act::Up,
        &[&[c('k')], &[code(KeyCode::Up)], &[ctrl('y')]],
        "",
        "",
        "up",
    ),
    e(
        Act::Answer,
        &[&[c('a')], &[c('i')]],
        "a",
        "answer",
        "answer",
    ),
    e(
        Act::Jump,
        &[&[code(KeyCode::Enter)]],
        "enter",
        "go to the pane",
        "jump",
    ),
    e(
        Act::First,
        &[&[c('g'), c('g')], &[code(KeyCode::Home)]],
        "gg/G",
        "top, bottom",
        "top, bottom",
    ),
    e(
        Act::Last,
        &[&[c('G')], &[code(KeyCode::End)]],
        "",
        "",
        "bottom",
    ),
    e(
        Act::HalfDown,
        &[&[ctrl('d')]],
        "ctrl-d/u",
        "half a page",
        "half page",
    ),
    e(Act::HalfUp, &[&[ctrl('u')]], "", "", "half page up"),
    e(
        Act::PageDown,
        &[&[ctrl('f')], &[code(KeyCode::PageDown)]],
        "ctrl-f/b",
        "a page",
        "page",
    ),
    e(
        Act::PageUp,
        &[&[ctrl('b')], &[code(KeyCode::PageUp)]],
        "",
        "",
        "page up",
    ),
    e(Act::Quit, &[&[ctrl('c')]], "", "", "quit"),
];

thread_local! {
    // The board's own thread draws and handles keys, so the tables are its own.
    static TABLES: Cell<(&'static [Entry], &'static [Entry])> = const { Cell::new((BOARD, FULL)) };
    static COMMANDS: RefCell<Vec<Command>> = const { RefCell::new(Vec::new()) };
}

/// The board's table, with ui.toml's keys in it.
pub fn board() -> &'static [Entry] {
    TABLES.get().0
}

/// The full view's.
pub fn full() -> &'static [Entry] {
    TABLES.get().1
}

pub fn command(at: usize) -> Option<Command> {
    COMMANDS.with_borrow(|commands| commands.get(at).cloned())
}

/// A command ui.toml binds to a key.
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub command: String,
    pub description: Option<String>,
    /// Runs behind the board rather than in its terminal.
    pub background: bool,
}

/// The actions ui.toml's `[keys]` names. `esc`, `ctrl-c` and the digits stay as they are.
const ACTIONS: [(&str, Act); 45] = [
    ("down", Act::Down),
    ("up", Act::Up),
    ("first", Act::First),
    ("last", Act::Last),
    ("screen_top", Act::Top),
    ("screen_middle", Act::Middle),
    ("screen_bottom", Act::Bottom),
    ("half_page_down", Act::HalfDown),
    ("half_page_up", Act::HalfUp),
    ("page_down", Act::PageDown),
    ("page_up", Act::PageUp),
    ("next_group", Act::NextGroup),
    ("previous_group", Act::PrevGroup),
    ("next_needs_you", Act::NextNeeds),
    ("previous_needs_you", Act::PrevNeeds),
    ("next_marked", Act::Marked),
    ("favorite", Act::Favorite),
    ("letter", Act::Letter),
    ("keep_group", Act::Keep),
    ("jump", Act::Jump),
    ("back", Act::Back),
    ("filter", Act::Filter),
    ("status", Act::Status),
    ("command_line", Act::Command),
    ("next_view", Act::NextView),
    ("previous_view", Act::PrevView),
    ("sort", Act::Sort),
    ("actions", Act::Actions),
    ("fold_toggle", Act::FoldToggle),
    ("fold_open", Act::FoldOpen),
    ("fold_close", Act::FoldClose),
    ("open_all", Act::OpenAll),
    ("fold_all", Act::FoldAll),
    ("card", Act::Card),
    ("card_down", Act::CardDown),
    ("card_up", Act::CardUp),
    ("full", Act::Full),
    ("answer", Act::Answer),
    ("seen", Act::Seen),
    ("close", Act::Close),
    ("copy_message", Act::CopyMsg),
    ("copy_place", Act::CopyPlace),
    ("reconnect", Act::Reconnect),
    ("help", Act::Keys),
    ("quit", Act::Quit),
];

type Seq = Vec<K>;

/// ui.toml's `[keys]`: the actions it gives other keys, and its commands.
#[derive(Debug, Default)]
pub struct Keymap {
    set: Vec<(Act, Vec<Seq>)>,
    commands: Vec<Command>,
}

/// One key as ui.toml writes it: `q`, `space`, `ctrl+d`.
fn key(text: &str) -> Result<K, String> {
    let bad = || format!("\"{text}\" is no key; write q, ctrl+d, space, enter, tab, up or f5");
    let lower = text.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("ctrl+")
        .or_else(|| lower.strip_prefix("ctrl-"))
    {
        let mut chars = rest.chars();
        return match (chars.next(), chars.next()) {
            (Some('c'), None) => Err("ctrl+c always quits".into()),
            (Some('i' | 'm' | 'j' | 'h'), None) => {
                Err(format!("a terminal sends {text} as another key"))
            }
            (Some(c @ 'a'..='z'), None) => Ok(ctrl(c)),
            _ => Err(bad()),
        };
    }
    let mut chars = text.chars();
    if let (Some(ch), None) = (chars.next(), chars.next()) {
        return if ch.is_ascii_digit() {
            Err("the digits pick rows".into())
        } else {
            Ok(c(ch))
        };
    }
    Ok(code(match lower.as_str() {
        "space" => return Ok(c(' ')),
        "enter" => KeyCode::Enter,
        "tab" => KeyCode::Tab,
        "shift+tab" => KeyCode::BackTab,
        "backspace" => KeyCode::Backspace,
        "delete" => KeyCode::Delete,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "esc" => return Err("esc always cancels".into()),
        _ => match lower.strip_prefix('f').and_then(|n| n.parse().ok()) {
            Some(n @ 1..=12) => KeyCode::F(n),
            _ => return Err(bad()),
        },
    }))
}

/// `q`, or a prefix and a key: `g t`.
fn seq(text: &str) -> Result<Seq, String> {
    let keys: Seq = text.split_whitespace().map(key).collect::<Result<_, _>>()?;
    match keys.as_slice() {
        [_] => Ok(keys),
        [first, _] => match first.char() {
            // These take a letter of their own after them.
            Some('o' | 'f' | 'x' | '"') => {
                Err(format!("\"{text}\": o, f, x and \" cannot start two keys"))
            }
            Some(_) => Ok(keys),
            None => Err(format!("\"{text}\": two keys start with a plain character")),
        },
        _ => Err(format!("\"{text}\" is not one key or two")),
    }
}

fn shown(seq: &[K]) -> String {
    let names: Vec<String> = seq
        .iter()
        .map(|key| match key {
            K(KeyCode::Char(' '), _) => "space".to_owned(),
            K(KeyCode::Char(ch), true) => format!("ctrl-{ch}"),
            K(KeyCode::Char(ch), false) => ch.to_string(),
            K(KeyCode::BackTab, _) => "shift-tab".to_owned(),
            K(code, _) => format!("{code:?}").to_lowercase().replace(['(', ')'], ""),
        })
        .collect();
    let plain = names.iter().all(|name| name.chars().count() == 1);
    names.join(if plain { "" } else { "-" })
}

/// Whether both cannot be bound at once: the same, or one starts the other.
fn clash(a: &[K], b: &[K]) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// One key or a list of them.
struct Seqs(Vec<Seq>);

impl<'de> Deserialize<'de> for Seqs {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Either;
        impl<'de> Visitor<'de> for Either {
            type Value = Seqs;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a key or a list of keys")
            }
            fn visit_str<E: de::Error>(self, text: &str) -> Result<Seqs, E> {
                Ok(Seqs(vec![seq(text).map_err(E::custom)?]))
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut all: A) -> Result<Seqs, A::Error> {
                let mut seqs = Vec::new();
                while let Some(text) = all.next_element::<String>()? {
                    seqs.push(seq(&text).map_err(de::Error::custom)?);
                }
                Ok(Seqs(seqs))
            }
        }
        d.deserialize_any(Either)
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    #[default]
    Terminal,
    Background,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCommand {
    key: Seqs,
    command: String,
    description: Option<String>,
    #[serde(default, rename = "type")]
    kind: Kind,
}

impl<'de> Deserialize<'de> for Keymap {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Table;
        impl<'de> Visitor<'de> for Table {
            type Value = Keymap;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a table of actions and their keys")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Keymap, A::Error> {
                let mut keymap = Keymap::default();
                while let Some(ActionName(name)) = map.next_key()? {
                    match name {
                        Some(act) => keymap.set.push((act, map.next_value::<Seqs>()?.0)),
                        None => {
                            for raw in map.next_value::<Vec<RawCommand>>()? {
                                let act = Act::User(keymap.commands.len());
                                keymap.set.push((act, raw.key.0));
                                keymap.commands.push(Command {
                                    command: raw.command,
                                    description: raw.description,
                                    background: matches!(raw.kind, Kind::Background),
                                });
                            }
                        }
                    }
                }
                let all: Vec<&Seq> = keymap.set.iter().flat_map(|(_, seqs)| seqs).collect();
                for (i, one) in all.iter().enumerate() {
                    if let Some(other) = all[i + 1..].iter().find(|other| clash(one, other)) {
                        return Err(de::Error::custom(format!(
                            "{} and {} cannot both be bound",
                            shown(one),
                            shown(other)
                        )));
                    }
                }
                Ok(keymap)
            }
        }
        d.deserialize_map(Table)
    }
}

/// An action's name, or None for `command`.
struct ActionName(Option<Act>);

impl<'de> Deserialize<'de> for ActionName {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        if name == "command" {
            return Ok(Self(None));
        }
        match ACTIONS.iter().find(|(known, _)| *known == name) {
            Some((_, act)) => Ok(Self(Some(*act))),
            None => Err(de::Error::custom(format!(
                "no action \"{name}\"; docs/ui.md lists them"
            ))),
        }
    }
}

// The tables are 'static, as the built-in ones are, so one is leaked per change of ui.toml: a few
// KB each time the user saves the file.
fn leaked<T>(all: Vec<T>) -> &'static [T] {
    Box::leak(all.into_boxed_slice())
}

fn leaked_text(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

impl Keymap {
    /// `table` with these keys: an action named here has only the keys given here, and a key
    /// given here is taken from whatever had it.
    fn over(&self, table: &'static [Entry], commands: bool) -> &'static [Entry] {
        // In the full view the keys that quit go back to the board, as its own `q` does.
        let here = |act: Act| match act {
            Act::Quit if !commands => Act::Leave,
            act => act,
        };
        let named: BTreeMap<usize, &Vec<Seq>> = (table.iter().enumerate())
            .filter_map(|(i, entry)| {
                let set = self.set.iter().find(|(act, _)| here(*act) == entry.act)?;
                Some((i, &set.1))
            })
            .collect();
        let mine: Vec<&Seq> = (self.set.iter())
            .filter(|(act, _)| commands || table.iter().any(|entry| entry.act == here(*act)))
            .flat_map(|(_, seqs)| seqs)
            .collect();
        let mut out = Vec::new();
        // First, so a short `?` table still shows them.
        if commands {
            for (i, command) in self.commands.iter().enumerate() {
                let seqs = &self.set.iter().find(|(act, _)| *act == Act::User(i));
                let seqs = seqs.map(|(_, seqs)| seqs.clone()).unwrap_or_default();
                let what = command.description.as_ref().unwrap_or(&command.command);
                let what = leaked_text(crate::output::clean(what));
                out.push(Entry {
                    act: Act::User(i),
                    jump: None,
                    keys: leaked_text(seqs.iter().map(|s| shown(s)).collect::<Vec<_>>().join(" ")),
                    seqs: leaked(seqs.into_iter().map(|seq| leaked(seq)).collect()),
                    help: what,
                    word: what,
                });
            }
        }
        let quit_moved = self.set.iter().any(|(act, _)| *act == Act::Quit);
        let mut at = 0;
        while at < table.len() {
            // An entry and the ones it lists for in `?`, as `j/k` does for both.
            let mut end = at + 1;
            while end < table.len() && table[end].keys.is_empty() {
                end += 1;
            }
            let group: Vec<Vec<Seq>> = (at..end)
                .map(|i| {
                    let always = |seq: &Seq| {
                        *seq == [ctrl('c')]
                            || table[i].act == Act::Leave
                                && *seq != [c('q')]
                                && !mine.iter().any(|taken| clash(seq, taken))
                    };
                    let own = table[i].seqs.iter().map(|seq| seq.to_vec());
                    match named.get(&i) {
                        Some(seqs) => (seqs.iter().cloned()).chain(own.filter(always)).collect(),
                        None => own
                            .filter(|seq| !mine.iter().any(|taken| clash(seq, taken)))
                            .collect(),
                    }
                })
                .collect();
            let same = (at..end).all(|i| table[i].seqs.len() == group[i - at].len())
                && !(at..end).any(|i| named.contains_key(&i));
            for (i, seqs) in (at..end).zip(group) {
                let entry = &table[i];
                let keys = if same {
                    entry.keys
                } else {
                    let listed = seqs.iter().filter(|seq| **seq != [ctrl('c')]);
                    leaked_text(listed.map(|seq| shown(seq)).collect::<Vec<_>>().join(" "))
                };
                out.push(Entry {
                    act: entry.act,
                    jump: entry.jump,
                    seqs: leaked(seqs.into_iter().map(|seq| leaked(seq)).collect()),
                    keys,
                    help: match entry.act {
                        Act::Keys if quit_moved => "this table; esc closes it",
                        _ if entry.help.is_empty() => entry.word,
                        _ => entry.help,
                    },
                    word: entry.word,
                });
            }
            at = end;
        }
        leaked(out)
    }
}

/// Makes `keymap` the keys the board and the full view take.
pub fn install(keymap: &Keymap) {
    TABLES.set(if keymap.set.is_empty() {
        (BOARD, FULL)
    } else {
        (keymap.over(BOARD, true), keymap.over(FULL, false))
    });
    COMMANDS.set(keymap.commands.clone());
}

/// The jamo's keys on the two-set Korean layout, from ㄱ (U+3131) to ㅣ.
const JAMO: [&str; 51] = [
    "r", "R", "rt", "s", "sw", "sg", "e", "E", "f", "fr", "fa", "fq", "ft", "fx", "fv", "fg", "a",
    "q", "Q", "qt", "t", "T", "d", "w", "W", "c", "z", "x", "v", "g", "k", "o", "i", "O", "j", "p",
    "u", "P", "h", "hk", "ho", "hl", "y", "n", "nj", "np", "nl", "b", "m", "ml", "l",
];
/// Where a syllable's first and last consonants are in JAMO; its vowels are in order from ㅏ.
const FIRSTS: [usize; 19] = [
    0, 1, 3, 6, 7, 8, 16, 17, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29,
];
const LASTS: [usize; 27] = [
    0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 19, 20, 21, 22, 23, 25, 26, 27, 28,
    29,
];

/// The keys pressed for a Hangul letter or syllable, when the Korean input source is on.
fn pressed(ch: char) -> Option<String> {
    let n = ch as usize;
    match n {
        0x3131..=0x3163 => Some(JAMO[n - 0x3131].to_owned()),
        0xac00..=0xd7a3 => {
            let n = n - 0xac00;
            let (first, vowel, last) = (n / 588, n % 588 / 28, n % 28);
            let end = last.checked_sub(1).map_or("", |last| JAMO[LASTS[last]]);
            Some(format!("{}{}{end}", JAMO[FIRSTS[first]], JAMO[30 + vowel]))
        }
        _ => None,
    }
}

/// `event` as the board's keys: a Hangul character that no key binds is the Latin keys it was
/// typed with.
pub fn latin(event: KeyEvent) -> Vec<KeyEvent> {
    let bound = |ch| {
        let tables = board().iter().chain(full());
        tables
            .flat_map(|entry| entry.seqs)
            .any(|seq| seq.contains(&c(ch)))
    };
    match event.code {
        KeyCode::Char(ch) if !bound(ch) => match pressed(ch) {
            Some(keys) => keys
                .chars()
                .map(|ch| KeyEvent {
                    code: KeyCode::Char(ch),
                    ..event
                })
                .collect(),
            None => vec![event],
        },
        _ => vec![event],
    }
}

/// What `seq` does in `table`.
pub fn find(table: &[Entry], seq: &[K]) -> Option<Act> {
    table
        .iter()
        .find(|entry| entry.seqs.contains(&seq))
        .map(|entry| entry.act)
}

/// Whether `key` starts a two-key sequence in `table`.
pub fn starts(table: &[Entry], key: K) -> bool {
    table
        .iter()
        .flat_map(|entry| entry.seqs.iter())
        .any(|seq| seq.len() == 2 && seq[0] == key)
}

impl Entry {
    /// The help and the footer's word under `digits`.
    pub fn text(&self, digits: Digits) -> (&'static str, &'static str) {
        match (digits, self.jump) {
            (Digits::Jump, Some(jump)) => jump,
            _ => (self.help, self.word),
        }
    }
}

/// A prefix's continuations: each second key and its word, in table order; the digits are one
/// `1-9`.
pub fn after(table: &[Entry], prefix: K, digits: Digits) -> Vec<(String, &'static str)> {
    let mut pairs = Vec::new();
    for entry in table {
        for seq in entry.seqs.iter().filter(|s| s.len() == 2 && s[0] == prefix) {
            let Some(key) = seq[1].char() else { continue };
            match key {
                '1' => pairs.push(("1-9".to_owned(), entry.text(digits).1)),
                '2'..='9' => {}
                _ => pairs.push((key.to_string(), entry.word)),
            }
        }
    }
    pairs
}

/// The entry for `act` in `table`, as the footer and `?` show it.
pub fn entry(table: &[Entry], act: Act) -> Option<&Entry> {
    table.iter().find(|entry| entry.act == act)
}

/// The key a footer shows for an entry: the first one `?` lists.
pub fn short(entry: &Entry) -> &'static str {
    entry.keys.split_whitespace().next().unwrap_or(entry.keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keymap(text: &str) -> Result<Keymap, String> {
        toml::from_str(text).map_err(|err: toml::de::Error| err.message().to_owned())
    }

    fn does(table: &[Entry], keys: &str) -> Option<Act> {
        find(table, &seq(keys).unwrap())
    }

    #[test]
    fn an_action_has_only_the_keys_given_it_and_they_are_taken_from_the_others() {
        let map =
            keymap("quit = [\"Q\", \"ㅂ\"]\ndown = \"c\"\nclose = []\nfirst = \"g\"").unwrap();
        let board = map.over(BOARD, true);
        assert_eq!(does(board, "Q"), Some(Act::Quit));
        assert_eq!(does(board, "ㅂ"), Some(Act::Quit));
        assert_eq!(does(board, "q"), None);
        assert_eq!(find(board, &[ctrl('c')]), Some(Act::Quit), "always");
        assert_eq!(does(board, "c"), Some(Act::Down), "taken from the card");
        assert_eq!(does(board, "d d"), None, "unbound");
        assert_eq!(does(board, "g"), Some(Act::First));
        assert!(!starts(board, c('g')), "gt and the rest go with it");
        assert_eq!(does(board, "k"), Some(Act::Up), "the others stay");
        let listed = |act| entry(board, act).unwrap().keys;
        assert_eq!(listed(Act::Quit), "Q ㅂ");
        assert_eq!((listed(Act::Down), listed(Act::Up)), ("c", "k up"));
        assert_eq!(listed(Act::Card), "");
    }

    #[test]
    fn a_quit_key_leaves_the_full_view_rather_than_the_board() {
        let map = keymap("quit = \"Q\"").unwrap();
        let full = map.over(FULL, false);
        assert_eq!(does(full, "Q"), Some(Act::Leave));
        assert_eq!(does(full, "space"), Some(Act::Leave));
        assert_eq!(find(full, &[code(KeyCode::Esc)]), Some(Act::Leave));
        assert_eq!(does(full, "q"), None);
        assert_eq!(find(full, &[ctrl('c')]), Some(Act::Quit));
    }

    #[test]
    fn keys_that_cannot_work_are_refused() {
        for (text, says) in [
            ("quit = \"esc\"", "esc always cancels"),
            ("quit = \"ctrl+c\"", "always quits"),
            ("quit = \"1\"", "digits pick rows"),
            ("quit = \"ctrl+i\"", "as another key"),
            ("quit = \"f g\"", "cannot start two keys"),
            ("quit = \"a b c\"", "not one key or two"),
            ("quit = \"hyper+q\"", "is no key"),
            ("quit = \"z\"\nseen = \"z\"", "cannot both be bound"),
            ("quit = \"z\"\nseen = \"z a\"", "cannot both be bound"),
            ("[[command]]\nkey = \"L\"", "missing field `command`"),
        ] {
            let why = keymap(text).unwrap_err();
            assert!(why.contains(says), "{text}: {why}");
        }
    }

    /// docs/ui.md names every action, and its samples load.
    #[test]
    fn the_ui_doc_names_every_action_and_its_samples_load() {
        let doc = include_str!("../../docs/ui.md");
        for (name, _) in ACTIONS {
            assert!(doc.contains(&format!("`{name}`")), "docs/ui.md: {name}");
        }
        for sample in doc.split("```toml\n").skip(1) {
            let sample = sample.split("```").next().unwrap();
            let read = crate::tui::ui::parse(sample);
            assert!(read.is_ok(), "{}: {sample}", read.unwrap_err().why);
        }
    }

    #[test]
    fn hangul_is_the_keys_it_was_typed_with_unless_a_key_binds_it() {
        let typed = |ch| {
            let keys = latin(KeyEvent::from(KeyCode::Char(ch)));
            keys.into_iter()
                .filter_map(|key| K::of(key)?.char())
                .collect::<String>()
        };
        for (hangul, keys) in [
            ('ㅂ', "q"),
            ('ㅓ', "j"),
            ('ㅏ', "k"),
            ('ㅣ', "l"),
            ('ㅆ', "T"),
            ('허', "gj"),
            ('값', "rkqt"),
            ('힣', "glg"),
            ('뷁', "qnpfr"),
            ('q', "q"),
        ] {
            assert_eq!(typed(hangul), keys, "{hangul}");
        }
        install(&keymap("seen = \"ㅂ\"").unwrap());
        assert_eq!(typed('ㅂ'), "ㅂ");
        assert_eq!(typed('ㅓ'), "j");
    }

    /// A sequence as docs/tui.md writes it (`gg`, `ctrl-d`, `space`), or None for the keys it
    /// names in words (arrows, Home, End, the page keys).
    fn doc_name(seq: &[K]) -> Option<String> {
        seq.iter()
            .map(|key| match key {
                K(KeyCode::Char(' '), false) => Some("space".to_owned()),
                K(KeyCode::Char(c), false) => Some(c.to_string()),
                K(KeyCode::Char(c), true) => Some(format!("ctrl-{c}")),
                K(KeyCode::Enter, _) => Some("enter".to_owned()),
                K(KeyCode::Esc, _) => Some("esc".to_owned()),
                K(KeyCode::Tab, _) => Some("tab".to_owned()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .map(|names| names.concat())
    }

    /// docs/tui.md names every key the board and the full view bind, each in its own section,
    /// and the Keys table lists no key the board does not bind.
    #[test]
    fn the_tui_doc_names_every_bound_key_and_no_other() {
        let doc = include_str!("../../docs/tui.md");
        let section = |title: &str| {
            let start = doc.find(title).expect(title) + title.len();
            let rest = &doc[start..];
            &rest[..rest.find("\n## ").unwrap_or(rest.len())]
        };
        let live =
            |table: &'static [Entry]| table.iter().flat_map(|entry| entry.seqs.iter().copied());
        for (table, title) in [(BOARD, "## Keys"), (FULL, "## Full view")] {
            let text = section(title);
            for seq in live(table) {
                let Some(name) = doc_name(seq) else { continue };
                // `1`-`9` and `g1`-`g9` name the digits between.
                let digit = name.len() == 1 && name.as_bytes()[0].is_ascii_digit();
                let g_digit =
                    name.len() == 2 && name.starts_with('g') && name.as_bytes()[1].is_ascii_digit();
                assert!(
                    text.contains(&format!("`{name}`"))
                        || digit && text.contains("`1`-`9`")
                        || g_digit && text.contains("`g1`-`g9`"),
                    "{title} in docs/tui.md does not name `{name}`"
                );
            }
        }
        let bound: std::collections::BTreeSet<String> = live(BOARD)
            .flat_map(|seq| [doc_name(seq), doc_name(&seq[..1])])
            .flatten()
            .collect();
        for row in section("## Keys").lines().filter(|l| l.starts_with("| `")) {
            let cell = row.split('|').nth(1).unwrap_or_default();
            for name in cell.split('`').skip(1).step_by(2) {
                assert!(
                    bound.contains(name),
                    "docs/tui.md lists `{name}`, which the board does not bind: {row}"
                );
            }
        }
    }

    /// No key or sequence means two things in one layer, and the only chords that act are vim's
    /// own.
    #[test]
    fn every_key_is_bound_once_and_no_chord_is_off_the_list() {
        for table in [BOARD, FULL] {
            let seqs: Vec<&[K]> = table.iter().flat_map(|e| e.seqs.iter().copied()).collect();
            for (i, seq) in seqs.iter().enumerate() {
                assert!(!seqs[i + 1..].contains(seq), "{seq:?} is bound twice");
                // A prefix key is never an action of its own.
                assert!(
                    seq.len() == 2 || !starts(table, seq[0]),
                    "{seq:?} is both a key and a prefix"
                );
                for key in seq.iter().filter(|k| k.1) {
                    let K(KeyCode::Char(ch), _) = key else {
                        panic!("{key:?}");
                    };
                    assert!("cdufbeyo".contains(*ch), "ctrl-{ch} is not vim's");
                }
            }
        }
    }

    #[test]
    fn a_prefix_lists_what_follows_it() {
        let words = |p| {
            after(BOARD, c(p), Digits::Select)
                .into_iter()
                .map(|(k, w)| format!("{k} {w}"))
                .collect::<Vec<_>>()
                .join(" · ")
        };
        assert_eq!(
            words('g'),
            "g top · 1-9 jump · t next view · T previous view"
        );
        let under_jump = after(BOARD, c('g'), Digits::Jump);
        assert!(under_jump.contains(&("1-9".to_owned(), "select")));
        assert_eq!(
            words('z'),
            "a toggle · o open · c fold · R open all · M fold all"
        );
        assert_eq!(words('y'), "y message · p place");
        assert_eq!(words('d'), "d close");
    }
}
