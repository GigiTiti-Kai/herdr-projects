//! Whether an agent's input box is empty, read from its screen with its colours (`agent read --format ansi`), before
//! the board types into it: words of yours left unsent would go in with whatever is typed. Read as
//! `composer-empty.py` of the herdr skill reads it, by real screens of Claude Code and Codex: the box starts at the last
//! line with `›` (Codex) or `❯` (Claude Code) in its first column, and ends where its background ends (Codex) or at a
//! rule of `─` from the first column (Claude Code). Empty: nothing in it that is not faint (a placeholder is drawn faint,
//! SGR 2), and either a placeholder on its first line or nothing after that line. A box framed with corners holding one
//! bare prompt mark is empty as before. Anything else is never taken for empty.
use regex::Regex;
use std::sync::LazyLock;

static SGR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;]*m").unwrap());
static BG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;]*?(48;(?:2;\d+;\d+;\d+|5;\d+))[0-9;]*m").unwrap());
static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\][^\x07]*\x07|\x1b\[[0-9;?]*[A-Za-z]").unwrap());
const GLYPHS: [char; 2] = ['›', '❯'];

/// The screen's text alone: no colours, no other escapes, a no-break space as a space.
pub fn plain(s: &str) -> String { OTHER.replace_all(&SGR.replace_all(s, ""), "").replace('\u{a0}', " ").replace('\r', "") }
/// Whether text is faint after these SGR codes. A `2` inside a colour (`38;2;r;g;b`) is no faint.
fn dim_after(codes: &[&str], mut dim: bool) -> bool {
    let mut i = 0;
    while i < codes.len() {
        let c = if codes[i].is_empty() { "0" } else { codes[i] };
        if ["38", "48", "58"].contains(&c) { i += if codes.get(i + 1) == Some(&"2") { 5 } else { 3 }; continue; }
        if c == "2" { dim = true; } else if c == "0" || c == "22" { dim = false; }
        i += 1;
    }
    dim
}
/// What the line holds past byte `start`, its faint part (`faint`) or the rest. Faint never carries over a line.
fn text_after(line: &str, start: usize, faint: bool) -> String {
    let (mut dim, mut kept, mut last) = (false, String::new(), 0);
    // `at`: where the piece starts in the line, so that only what is past `start` is taken.
    let mut take = |at: usize, end: usize, dim: bool| { let from = at.max(start); if dim == faint && from < end { kept.push_str(&line[from..end]); } };
    for m in SGR.find_iter(line) {
        take(last, m.start(), dim);
        let code = m.as_str();
        dim = dim_after(&code[2..code.len() - 1].split(';').collect::<Vec<_>>(), dim);
        last = m.end();
    }
    take(last, line.len(), dim);
    plain(&kept).trim().to_string()
}
/// Claude Code's rule under its box starts in the first column; a rule typed in a draft is indented.
fn is_rule(line: &str) -> bool { let t = plain(line); let t = t.trim_end(); t.starts_with('─') && t.chars().all(|c| c == '─') }
enum Shape { Empty, Words(String), Unknown }
fn composer(screen: &str) -> Shape {
    let lines: Vec<&str> = screen.split('\n').collect();
    let Some(at) = lines.iter().rposition(|l| plain(l).starts_with(GLYPHS)) else { return Shape::Unknown };
    let first = lines[at];
    let Some(start) = first.find(GLYPHS).map(|i| i + first[i..].chars().next().map(char::len_utf8).unwrap_or(1)) else { return Shape::Unknown };
    let typed = text_after(first, start, false);
    if !typed.is_empty() { return Shape::Words(typed); }
    let bg = BG.captures(first).map(|c| c[1].to_string());
    let mut rest = vec![];
    let mut ended = false;
    for l in &lines[at + 1..] {
        if match &bg { Some(b) => !l.contains(b.as_str()), None => is_rule(l) } { ended = true; break; }
        rest.push(*l);
    }
    if !ended { return Shape::Unknown; }
    let words: Vec<String> = rest.iter().map(|l| text_after(l, 0, false)).filter(|w| !w.is_empty()).collect();
    if !words.is_empty() { return Shape::Words(words.join("\n")); }
    // A placeholder shows only while the box is truly empty; without one, lines of nothing but new lines wait in it.
    // A box with its own background (Codex) is empty only with its placeholder: it always has a line under the mark.
    if !text_after(first, start, true).is_empty() || (rest.is_empty() && bg.is_none()) { Shape::Empty } else { Shape::Words("(an empty line or more, typed and not sent)".into()) }
}
/// Some(""): empty. Some(words): anything else, which is never taken for empty: words of yours, a box of a shape not
/// known. None: no input box seen.
/// shortcut: Claude Code's and Codex's boxes as they were drawn on 2026-11-09 (and Claude Code's on 2026-12-06);
/// another program's box, or a new look of theirs, holds the closeout until a real screen of it is added to the tests.
pub fn draft(screen: &str) -> Option<String> {
    let text = plain(screen);
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    // One frame bar off each side, never more: a bar typed in the box is a word of yours.
    let inner = |l: &str| { let l = l.strip_prefix('│').unwrap_or(l); l.strip_suffix('│').unwrap_or(l).trim().to_string() };
    let mark = |l: &str| ["❯", ">", "›"].iter().any(|m| inner(l).starts_with(m));
    let at = lines.iter().rposition(|l| mark(l))?;
    let bare = ["❯", ">", "›"].contains(&inner(lines[at]).as_str());
    let framed = at > 0 && lines[at - 1].starts_with(['╭', '┌']) && lines.get(at + 1).is_some_and(|l| l.starts_with(['╰', '└']));
    let last = !lines[at + 1..].iter().skip(1).any(|l| l.starts_with(['╭', '┌', '│']));
    if bare && framed && last { return Some(String::new()); }
    match composer(screen) {
        Shape::Empty => Some(String::new()),
        Shape::Words(w) => Some(w),
        Shape::Unknown => {
            let words: Vec<String> = lines[at..].iter().take_while(|l| !l.starts_with(['╰', '└'])).map(|l| inner(l)).filter(|x| !x.is_empty()).collect();
            Some(if words.is_empty() { "(an input box of a shape not known to be empty)".into() } else { words.join("\n") })
        }
    }
}
