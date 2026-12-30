//! The list as ui.toml's `[list]` lays it out: each row on one or more lines of tokens.

use chrono::{DateTime, Utc};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::app::{App, Item, Link, NUMBERED};
use super::theme;
use super::ui::{List, Token, What};
use super::view::{hidden_below, is_selected, item_header, sticky_header};
use crate::board::Row;
use crate::output::{clean, dollars, fit, harness, in_state, name, span, tokens};
use crate::pane::bare_title;

/// A row's number, right-aligned, and a mark keep their cells whether or not they show.
const NUMBER: usize = 2;

/// A token's text in pieces of one style, and the number behind it for `gt` and `lt`.
struct Value {
    parts: Vec<(String, Style)>,
    number: Option<f64>,
}

fn value(
    what: &What,
    app: &App,
    row: &Row,
    number: Option<usize>,
    soft: Style,
    now: DateTime<Utc>,
) -> Option<Value> {
    let usage = row.usage.as_ref();
    let place = if row.marked { theme::marked() } else { soft };
    let fill = |pct: u8| {
        (
            format!("{pct}%"),
            theme::fill(pct).unwrap_or(soft),
            Some(f64::from(pct)),
        )
    };
    let plain = |text: String| (text, soft, None);
    let (text, style, number) = match what {
        What::Number => (
            format!(
                "{:>NUMBER$}",
                number.map_or_else(String::new, |n| n.to_string())
            ),
            theme::quiet(),
            None,
        ),
        What::Mark => {
            let mark = match row.letter {
                Some(letter) => letter.to_ascii_uppercase(),
                None if row.marked => '*',
                None => ' ',
            };
            (mark.to_string(), theme::marked(), None)
        }
        What::StateIcon => (theme::glyph(row, now).to_owned(), theme::state(row), None),
        What::StateText => (super::columns::state(row), theme::state(row), None),
        What::Age => {
            let since = DateTime::parse_from_rfc3339(&row.since).ok();
            let secs = since.map(|at| (now - at.with_timezone(&Utc)).num_seconds() as f64);
            let text = in_state(row, now);
            if text == "-" {
                return None;
            }
            (text, soft, secs)
        }
        What::Turn => row.last_turn.map(|s| (span(s), soft, Some(s as f64)))?,
        What::Agent => plain(harness(row)),
        What::Model => plain(usage?.shown_model()?.to_owned()),
        What::Effort => plain(usage?.effort.clone()?),
        What::Ctx => fill(usage?.ctx_pct?),
        What::Quota => fill(usage?.quota_5h?),
        What::Tok => usage?.tok.map(|n| (tokens(n), soft, Some(n as f64)))?,
        What::Cost => usage?.cost_usd.map(|usd| (dollars(usd), soft, Some(usd)))?,
        What::Host => (row.pane.host.clone(), theme::quiet(), None),
        What::Session => (row.pane.session.clone(), place, None),
        What::Tab => (row.pane.window().to_owned(), place, None),
        What::Pane => (name(row), place, None),
        What::Title => plain(bare_title(&row.pane.title).to_owned()),
        What::Msg => {
            let parts: Vec<(String, Style)> = (app.marked(row).msg.iter())
                .map(|(text, strong)| {
                    let style = if *strong {
                        soft.patch(theme::strong())
                    } else {
                        soft
                    };
                    (text.clone(), style)
                })
                .collect();
            return parts
                .iter()
                .any(|(text, _)| !text.trim().is_empty())
                .then_some(Value {
                    parts,
                    number: None,
                });
        }
        What::Field(field) => {
            let by_name = || {
                let known = app.fields.iter().find(|(f, _)| f.name == *field);
                known.and_then(|(f, _)| row.ext.get(&f.id))
            };
            plain(row.ext.get(field).or_else(by_name)?.clone())
        }
    };
    let text = match what {
        What::Number | What::Mark => text,
        _ => clean(&text),
    };
    (!text.is_empty()).then(|| Value {
        parts: vec![(text, style)],
        number,
    })
}

/// The tokens that lead a line: what follows them is one space away, and the lines under them
/// start where that does.
fn leads(what: &What) -> bool {
    matches!(what, What::Number | What::Mark | What::StateIcon)
}

/// `token` as the row shows it, or None when it has nothing to show or a rule hides it.
fn piece(token: &Token, value: Value) -> Option<Vec<(String, Style)>> {
    let whole: String = value.parts.iter().map(|(text, _)| text.as_str()).collect();
    let rule = (token.rules.iter()).find(|rule| rule.matches(whole.trim(), value.number));
    if rule.is_some_and(|rule| rule.hide) {
        return None;
    }
    let look = rule.map_or(token.look, |rule| token.look.under(rule.look));
    let mut parts: Vec<(String, Style)> = (value.parts.into_iter())
        .map(|(text, style)| (text, theme::over(style, look.fg, look.bold, look.dim)))
        .collect();
    if let Some(width) = token.width {
        parts = cut(parts, width);
        let used: usize = parts.iter().map(|(text, _)| text.width()).sum();
        parts.push((" ".repeat(width - used), theme::plain()));
    }
    Some(parts)
}

/// `parts` in at most `width` cells, a cut marked at the end.
fn cut(parts: Vec<(String, Style)>, width: usize) -> Vec<(String, Style)> {
    if parts.iter().map(|(text, _)| text.width()).sum::<usize>() <= width {
        return parts;
    }
    let mut room = width.saturating_sub(1);
    let mut out = Vec::new();
    for (text, style) in parts {
        let mut kept = String::new();
        let mut full = false;
        for c in text.chars() {
            let cells = c.width().unwrap_or(0);
            if cells > room {
                full = true;
                break;
            }
            room -= cells;
            kept.push(c);
        }
        if full {
            kept.push_str(theme::CUT);
        }
        out.push((kept, style));
        if full {
            break;
        }
    }
    out
}

/// One row's lines, at least one, without the blank ones under it.
fn lines(
    list: &List,
    app: &App,
    row: &Row,
    number: Option<usize>,
    selected: bool,
    width: usize,
    now: DateTime<Utc>,
) -> Vec<Line<'static>> {
    let faded = row.stale || app.link != Link::Up;
    let soft = if row.pane.source == "inferred" || row.suspect || faded {
        theme::quiet()
    } else {
        theme::plain()
    };
    let agent = harness(row);
    let layout = (list.rows_by_agent)
        .get(agent.trim_end_matches('?'))
        .unwrap_or(&list.rows);
    let mut out: Vec<Vec<(String, Style)>> = Vec::new();
    let mut indent = 0;
    for (n, tokens) in layout.iter().enumerate() {
        let mut parts: Vec<(String, Style)> = Vec::new();
        let mut leading = true;
        // The token before, when it wants one space after it rather than the separator.
        let mut close = false;
        for token in tokens {
            let Some(shown) = value(&token.what, app, row, number, soft, now)
                .and_then(|value| piece(token, value))
            else {
                continue;
            };
            if !parts.is_empty() {
                let gap = if close { " " } else { list.separator.as_str() };
                parts.push((gap.to_owned(), theme::quiet()));
            }
            parts.extend(shown);
            close = leads(&token.what) || token.width.is_some();
            leading &= leads(&token.what);
            if n == 0 && leading {
                indent = parts.iter().map(|(text, _)| text.width()).sum::<usize>() + 1;
            }
        }
        if parts.is_empty() {
            continue;
        }
        if n > 0 && !tokens.first().is_some_and(|token| leads(&token.what)) {
            parts.insert(0, (" ".repeat(indent), theme::plain()));
        }
        out.push(parts);
    }
    if out.is_empty() {
        out.push(vec![(name(row), soft)]);
    }
    out.into_iter()
        .map(|parts| {
            let mut parts = cut(parts, width);
            let used: usize = parts.iter().map(|(text, _)| text.width()).sum();
            parts.push((" ".repeat(width.saturating_sub(used)), theme::plain()));
            let spans = parts.into_iter().map(|(text, mut style)| {
                if faded {
                    style = style.patch(theme::quiet());
                }
                if selected {
                    style = theme::selected(style);
                }
                Span::styled(text, style)
            });
            Line::from(spans.collect::<Vec<_>>())
        })
        .collect()
}

/// How many lines each item takes.
fn heights(list: &List, app: &App, items: &[Item], width: usize, now: DateTime<Utc>) -> Vec<usize> {
    let tall = |item: &Item| match item {
        Item::Row(i) => lines(list, app, &app.rows[*i], None, false, width, now).len() + list.gap,
        Item::Header { .. } | Item::Gap => 1,
    };
    items.iter().map(tall).collect()
}

/// The lines the whole list wants.
pub fn height(list: &List, app: &App, items: &[Item], width: usize, now: DateTime<Utc>) -> usize {
    heights(list, app, items, width, now).iter().sum()
}

/// What the list shows: from which item, under which group's header, how many items whole, and
/// whether the last line says how many are below.
#[derive(Debug, PartialEq, Clone, Copy)]
struct Window {
    offset: usize,
    sticky: Option<usize>,
    count: usize,
    more: bool,
}

fn window_from(items: &[Item], tall: &[usize], offset: usize, room: usize) -> Window {
    let sticky = sticky_header(items, offset, room);
    let fits = |room: usize| {
        let mut left = room - usize::from(sticky.is_some());
        let whole = tall[offset..].iter().take_while(|&&h| {
            let fits = h <= left;
            left = left.saturating_sub(h);
            fits
        });
        whole.count()
    };
    let mut count = fits(room);
    let more = room > 1 && hidden_below(items, offset + count) > 0;
    if more {
        count = fits(room - 1);
    }
    Window {
        offset,
        sticky,
        // A row taller than the list is drawn as far as it goes.
        count: count.max(1).min(items.len() - offset),
        more,
    }
}

/// The window that keeps the list's place (`kept`) while the selection `at` is in view, and
/// moves it only as far as it must otherwise.
fn window(items: &[Item], tall: &[usize], at: Option<usize>, kept: usize, room: usize) -> Window {
    let holds = |w: &Window| at.is_none_or(|at| (w.offset..w.offset + w.count).contains(&at));
    let kept = if at.is_some() { kept } else { 0 };
    let mut offset = kept.min(items.len() - 1).min(at.unwrap_or(usize::MAX));
    // A group's first row brings its header along.
    if at == Some(offset) && offset > 0 && matches!(items[offset - 1], Item::Header { .. }) {
        offset -= 1;
    }
    let mut shown = window_from(items, tall, offset, room);
    while !holds(&shown) && offset < at.unwrap_or(0) {
        offset += 1;
        shown = window_from(items, tall, offset, room);
    }
    // No blank end while there is something above to show.
    while offset > 0 && shown.offset + shown.count == items.len() {
        let above = window_from(items, tall, offset - 1, room);
        if above.offset + above.count < items.len() || !holds(&above) {
            break;
        }
        (offset, shown) = (offset - 1, above);
    }
    shown
}

pub fn draw(frame: &mut Frame, area: Rect, app: &App, list: &List, now: DateTime<Utc>) {
    let (width, room) = (usize::from(area.width), usize::from(area.height));
    app.spaced.set(true);
    let mut items = app.items();
    let mut tall = heights(list, app, &items, width, now);
    if tall.iter().sum::<usize>() > room {
        app.spaced.set(false);
        items = app.items();
        tall = heights(list, app, &items, width, now);
    }
    let at = items.iter().position(|item| is_selected(app, item));
    let shown = window(&items, &tall, at, app.scrolled.get(), room);
    app.scrolled.set(shown.offset);
    let top = usize::from(shown.sticky.is_some());
    app.drawn
        .set((area.y + top as u16, shown.offset, shown.count));
    let mut out: Vec<Line> = (shown.sticky.iter())
        .map(|&at| item_header(app, &items[at], false, width))
        .collect();
    let mut under = Vec::new();
    let mut number = 0;
    for (i, item) in (items.iter().enumerate())
        .skip(shown.offset)
        .take(shown.count)
    {
        let selected = is_selected(app, item);
        let mut own = match item {
            Item::Row(row) => {
                number += 1;
                let n = (number <= NUMBERED).then_some(number);
                lines(list, app, &app.rows[*row], n, selected, width, now)
            }
            _ => vec![item_header(app, item, selected, width)],
        };
        own.resize(tall[i], Line::default());
        under.extend(std::iter::repeat_n(i, own.len()));
        out.extend(own);
    }
    if shown.more {
        out.truncate(room - 1);
        out.resize(room - 1, Line::default());
        let hidden = hidden_below(&items, shown.offset + shown.count);
        let more = fit(&format!("{} {hidden} more", theme::MORE), width);
        out.push(Line::styled(more, theme::quiet()));
    }
    under.truncate(room - top - usize::from(shown.more));
    *app.under.borrow_mut() = Some(under);
    frame.render_widget(Paragraph::new(out), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::testkit::{app, fuller, press, render};
    use crate::tui::ui;
    use ratatui::crossterm::event::KeyCode;

    fn with(mut app: App, text: &str) -> App {
        app.restyle(ui::parse(text));
        assert_eq!(app.ui_bad, None, "{:?}", app.failed);
        app
    }

    const TWO: &str = r#"
[list]
rows = [
  ["number", "state_icon", "session", "pane", "age"],
  [{ token = "msg", dim = true }],
]
"#;

    /// The numbers drawn on `screen`, with the line each is on.
    fn numbered(screen: &str) -> Vec<(usize, u16)> {
        (screen.lines().enumerate())
            .filter_map(|(y, line)| {
                let n = line.get(..NUMBER)?.trim().parse().ok()?;
                line[NUMBER..].starts_with(' ').then_some((n, y as u16))
            })
            .collect()
    }

    #[test]
    fn a_row_takes_the_lines_it_has_words_for_and_the_second_starts_under_the_first() {
        let mut app = with(app(), TWO);
        let rows: Vec<Row> = (app.rows.iter().cloned().enumerate())
            .map(|(i, mut row)| {
                row.pane.msg = (i == 0).then(|| "Fixing the tests".to_owned());
                row
            })
            .collect();
        app.set_rows(rows, app.hosts.clone());
        let screen = render(&app, 80, 30);
        let lines: Vec<&str> = screen.lines().collect();
        let at = lines
            .iter()
            .position(|line| line.ends_with("Fixing the tests"))
            .unwrap_or_else(|| panic!("{screen}"));
        assert!(lines[at].starts_with("     Fixing"), "{screen}");
        assert!(lines[at - 1].contains("api · "), "{screen}");
        assert!(!screen.contains("HARNESS"), "no column header: {screen}");
        assert_eq!(numbered(&screen).len(), app.rows.len(), "{screen}");
    }

    #[test]
    fn rules_colour_by_the_value_or_hide_the_token_and_its_separator() {
        let app = with(
            app(),
            r##"
[list]
rows = [[
  { token = "host", rules = [{ equals = "local", hide = true }] },
  { token = "pane", rules = [{ starts_with = "seat", fg = "#ff0000", bold = true }] },
]]
"##,
        );
        let now = Utc::now();
        let line = |key: &str| {
            let row = app.rows.iter().find(|row| row.key == key).unwrap();
            lines(&app.list, &app, row, None, false, 40, now).remove(0)
        };
        let text = |line: &Line| line.to_string().trim_end().to_owned();
        assert_eq!(text(&line("local/claude")), "claude");
        let seat = line("mini/seat-b");
        assert_eq!(text(&seat), "mini · seat-b");
        let span = seat.spans.iter().find(|s| s.content == "seat-b").unwrap();
        assert_eq!(span.style.fg, theme::colour("#f00"));
    }

    #[test]
    fn an_agent_can_have_a_layout_of_its_own() {
        let app = with(
            crate::tui::app::testkit::harnesses("table"),
            "[list]\nrows = [[\"pane\"]]\nrows_by_agent = { codex = [[\"agent\"], [\"pane\"]] }",
        );
        let tall = |harness: &str| {
            let row = (app.rows.iter())
                .find(|row| row.pane.harness.as_deref() == Some(harness))
                .unwrap();
            lines(&app.list, &app, row, None, false, 40, Utc::now()).len()
        };
        assert_eq!((tall("codex"), tall("pi")), (2, 1));
    }

    #[test]
    fn long_and_wide_text_is_cut_inside_the_board() {
        let app = with(
            fuller(),
            "[list]\nrows = [[\"tab\", \"title\"], [{ token = \"title\", width = 9 }, \"pane\"]]",
        );
        let row = app.rows.iter().find(|row| row.key == "mini/rig").unwrap();
        for width in [1, 2, 9, 20, 33, 80] {
            for line in lines(&app.list, &app, row, None, true, width, Utc::now()) {
                assert_eq!(line.width(), width, "{line}");
            }
        }
    }

    /// Down and up through more rows than fit, at every height: the selection is always drawn
    /// whole, the numbers count from 1, a click lands on the row under it, and a draw with no
    /// key changes nothing.
    #[test]
    fn tall_rows_scroll_number_and_click_as_the_columns_do() {
        for (view, extra) in [("table", ""), ("status", ""), ("table", "gap = 1\n")] {
            let mut app = with(fuller(), &TWO.replace("rows =", &format!("{extra}rows =")));
            app.view = (crate::tui::views::views().into_iter())
                .find(|v| v.name == view)
                .unwrap();
            for height in 6..40 {
                app.scrolled.set(0);
                (app.width, app.height) = (60, height);
                for (step, key) in std::iter::repeat_n(KeyCode::Char('j'), app.rows.len() + 1)
                    .chain(std::iter::repeat_n(KeyCode::Char('k'), app.rows.len() + 1))
                    .enumerate()
                {
                    let screen = render(&app, 60, height);
                    let at = format!("{view} {height} {step}\n{screen}");
                    assert_eq!(screen, render(&app, 60, height), "holds still: {at}");
                    let numbers = numbered(&screen);
                    let shown = app.shown_keys();
                    assert_eq!(
                        numbers.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
                        (1..=shown.len()).collect::<Vec<_>>(),
                        "{at}"
                    );
                    let selected = app.current().unwrap().key.clone();
                    assert!(shown.contains(&selected), "{selected} is on screen: {at}");
                    if view == "table" {
                        for (n, y) in numbers {
                            app.click(5, y);
                            assert_eq!(app.current().unwrap().key, shown[n - 1], "{at}");
                        }
                        app.selected = Some(crate::tui::app::Spot::Row(selected));
                    }
                    press(&mut app, key);
                }
            }
        }
    }

    #[test]
    fn a_bad_file_keeps_the_look_there_was_and_says_so_until_it_is_good() {
        let mut app = with(app(), TWO);
        app.restyle(ui::parse("[list]\nrows = [[\"nope\"]]"));
        assert!(!app.list.rows.is_empty(), "the last good look stays");
        let screen = render(&app, 100, 30);
        assert!(screen.contains("ui.toml bad: line 2"), "{screen}");
        assert!(screen.contains("no token \"nope\""), "{screen}");
        app.restyle(ui::parse(""));
        let screen = render(&app, 100, 30);
        assert!(
            screen.contains("HARNESS") && !screen.contains("ui.toml"),
            "{screen}"
        );
    }
}
