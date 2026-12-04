//! What a finished task leaves for you: the lines under the "Waiting for the human" heading of its closing note, kept
//! on the task (`leftForHuman`) when it reaches done, so that its row goes on waiting for you (state.rs) until you
//! archive it. No heading, an empty section or "none" leaves nothing.
use super::files::dir_of;
use crate::json::*;

pub const HEADING: &str = "Waiting for the human";
pub const FIELD: &str = "leftForHuman";

/// The line's words without the marks of a heading: `## X`, `## X ##`, `**X**`, `X:`.
fn bare(line: &str) -> &str {
    let l = line.trim().trim_start_matches('#').trim().trim_end_matches('#').trim();
    let l = l.trim_matches(|c| c == '*' || c == '_').trim();
    l.trim_end_matches([':', '：']).trim_end_matches(|c| c == '*' || c == '_').trim()
}
/// How far a line is indented, as Markdown counts it: a tab to the next multiple of four.
fn indent(line: &str) -> usize {
    let mut n = 0;
    for c in line.chars() { match c { ' ' => n += 1, '\t' => n += 4 - n % 4, _ => break } }
    n
}
/// The level of a `#` heading as Markdown reads one: at most three spaces in, one to six `#`, then a space or
/// nothing. `#42` is an issue, not a heading.
fn atx(line: &str) -> Option<usize> {
    if indent(line) > 3 { return None; }
    let l = line.trim();
    let n = l.chars().take_while(|c| *c == '#').count();
    ((1..=6).contains(&n) && l[n..].chars().next().is_none_or(|c| c == ' ' || c == '\t')).then_some(n)
}
/// The marks of a horizontal rule (`---`, `***`, `___`, `- - -`), wherever it is: a separator, never words.
fn rule(line: &str) -> bool {
    let marks: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3 && ['-', '*', '_'].contains(&marks[0]) && marks.iter().all(|c| *c == marks[0])
}
/// The line without its list mark (`-`, `*`, `+`, `•`, `1.`, `1)`, then a space or a tab; `・`), or None when it has none.
fn after(r: &str) -> Option<&str> { r.starts_with([' ', '\t']).then(|| r.trim()) }
fn listed(line: &str) -> Option<&str> {
    let l = line.trim();
    if let Some(r) = l.strip_prefix(['-', '*', '+', '•']) { return after(r); }
    if let Some(r) = l.strip_prefix('・') { return Some(r.trim()); }
    let digits = l.chars().take_while(|c| c.is_ascii_digit()).count();
    if (1..=9).contains(&digits) { if let Some(r) = l[digits..].strip_prefix(['.', ')']) { return after(r); } }
    None
}
/// "none" and its kin, bold or not, with nothing after them but punctuation: "None, but …" is an item, shown rather
/// than buried.
fn is_none(item: &str) -> bool {
    let l = item.trim().to_lowercase();
    let l = l.trim_matches(|c| "*_`".contains(c));
    let l = l.trim_end_matches(|c: char| c.is_whitespace() || c.is_ascii_punctuation() || "。．、！".contains(c));
    ["none", "n/a", "nothing", "なし", "無し", "特になし", "特に無し"].contains(&l)
}
/// The items under the last "Waiting for the human" heading of a note; None when the note has no such heading.
pub fn items(note: &str) -> Option<Vec<String>> {
    // What is in a fenced block is an example, never the section: those lines are left out. As Markdown reads a fence:
    // three or more ` or ~ open it, and only a line of the same mark, at least as long and with nothing after, closes it.
    // A fence may open a list item's text (`- ```sh`): that item is the example, never a decision. A fence is at most
    // three spaces further in than where it opened its container's text; further in, it is the example's own text.
    let mut open: Option<(char, usize, usize)> = None;
    let lines: Vec<&str> = note.lines().filter(|l| {
        let (s, at) = match listed(l) { Some(r) if open.is_none() => (r, l.find(r).unwrap_or(0)), _ => (l.trim_start(), indent(l)) };
        let c = s.chars().next().filter(|c| *c == '`' || *c == '~');
        let run = c.map(|c| s.chars().take_while(|x| *x == c).count()).unwrap_or(0);
        match (open, c) {
            (None, Some(c)) if run >= 3 && (at <= 3 || listed(l).is_some()) => { open = Some((c, run, at)); false }
            (Some((o, n, base)), Some(c)) if c == o && run >= n && at < base + 4 && s[run..].trim().is_empty() => { open = None; false }
            _ => open.is_none(),
        }
    }).collect();
    // Indented four or more, it is a code block: an example, never the heading.
    let at = lines.iter().rposition(|l| indent(l) < 4 && bare(l).eq_ignore_ascii_case(HEADING))?;
    // Under a `#` heading the section ends only at the next `#` heading of its level or higher: a deeper one (`###` under
    // `##`) is part of it, and every paragraph in it is an item, past a blank line too (shown rather than buried). Under
    // a heading in bold or plain words, any `#` heading ends it, and so does a paragraph past a blank line after its items.
    let level = atx(lines[at]).unwrap_or(0);
    // `bullet`: the item above is a list item (`- x`), not a plain line; `cols`: where the text of each list item still
    // open begins, the outermost first.
    let (mut out, mut begun, mut gap, mut kept, mut bullet): (Vec<String>, _, _, _, _) = (vec![], false, false, false, false);
    let mut cols: Vec<usize> = vec![];
    let more = |out: &mut Vec<String>, kept: bool, l: &str| if kept { if let Some(last) = out.last_mut() { last.push(' '); last.push_str(l.trim()); } };
    for l in &lines[at + 1..] {
        if l.trim().is_empty() { gap = begun; continue; }
        let (own, ind, head) = (listed(l), indent(l), atx(l));
        let inside = begun && cols.first().is_some_and(|c| ind >= *c);
        // Four or more in outside any list item, before its items or past a blank line: a code block, an example.
        if !inside && ind >= 4 && (gap || !begun) { continue; }
        // A horizontal rule is no item. Inside a list item still open (`  ***`, `    - - -` under `1. None.`) it is
        // part of that item; at the margin it separates, as a blank line does.
        if rule(l) && (inside || ind <= 3) {
            if inside { continue; }
            if begun && level == 0 { break; }
            (gap, bullet) = (begun, false); cols.clear(); continue;
        }
        // In as far as the text of a list item still open or further (the outermost one's, under a nested list too), it
        // is inside that item, as Markdown reads a list: a heading there (`  ## Context`) too. It goes on the item above,
        // and the list goes on after it.
        if inside && own.is_none() { more(&mut out, kept, l); gap = false; continue; }
        // Less indented, or straight under a list item's text at the margin (a lazy continuation, bold or ending in a
        // colon all the same): it belongs to the item above it too. Only a `#` heading interrupts it.
        if begun && own.is_none() && head.is_none() && (ind > 0 || (bullet && !gap)) { more(&mut out, kept, l); gap = false; continue; }
        // A heading inside it (`### Production rollout`): what comes under it is read anew, as under its own heading.
        match head { Some(n) if level > 0 && n > level => { (begun, gap, bullet) = (false, false, false); cols.clear(); continue; } Some(_) => break, None => {} }
        if gap && own.is_none() && level == 0 { break; }
        // A line such as "Also noticed:" only leads in to what follows it; never an item.
        if own.is_none() && l.trim().ends_with([':', '：']) { if begun && level == 0 { break; } continue; }
        (begun, gap, bullet) = (true, false, own.is_some());
        let item = own.unwrap_or(l.trim());
        // A list item closes the ones nested deeper than its own mark; a plain line closes them all.
        cols.retain(|c| own.is_some() && *c <= ind);
        if own.is_some() { cols.push(l.find(item).unwrap_or(0)); }
        kept = !item.is_empty() && !is_none(item);
        if kept { out.push(item.to_string()); }
    }
    Some(out)
}
/// Real time in whole nanoseconds, not the board's clock: it is compared with the files' own times, which may fall in
/// one millisecond, and as whole numbers, never two that differ taken for the same.
fn wall_ns(t: std::time::SystemTime) -> u64 { t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0) }
fn mtime(f: &std::path::Path) -> Option<u64> { Some(wall_ns(std::fs::metadata(f).ok()?.modified().ok()?)) }
const SAID_AT: &str = "saidAtNs";
/// When its last words (`said`) changed, kept beside them (`saidAtNs`): store/tasks.rs calls this on every change.
pub fn stamp_said(t: &mut Obj, before: &Value) { if t.at("said") != before { said_now(t); } }
/// Its last words are this turn's, also when they read as before (the keeper kept them while the agent worked): the
/// finish line says so after it copied the note (finish/turn_ended.rs), so that an older note never outdates them. At
/// least as new as its notes: the wall clock can step back under load (WSL).
pub fn said_now(t: &mut Obj) {
    let newest = notes_of(t).filter_map(|f| mtime(&f)).max().unwrap_or(0);
    t.put(SAID_AT, wall_ns(std::time::SystemTime::now()).max(newest));
}
/// Its closing notes: `closing.md` and `closing-note.md`, in its own folder and a kept attempt's.
fn notes_of(t: &Obj) -> impl Iterator<Item = std::path::PathBuf> {
    let mut ids = vec![t.t("id")];
    if t.b("as") { ids.push(t.t("as")); } // a kept attempt's note is in the attempt's own folder
    ["closing.md", "closing-note.md"].into_iter().flat_map(move |f| ids.clone().into_iter().map(move |id| dir_of(&id).join(f)))
}
/// What the task's closing note leaves for you, by what it said last. Its newest note (`closing.md`, the copy the finish
/// line kept, or `closing-note.md`, the one its agent wrote) decides, with or without the heading: an older note brings
/// nothing back. Its last words decide instead when they have the heading and are newer than that note. Nothing when
/// none has it (a task from before the rule).
pub fn of(t: &Obj) -> Vec<String> {
    // The newest by the file's time; at the very same time, the one that lists more: shown rather than buried.
    let note = notes_of(t).filter_map(|f| Some((mtime(&f)?, std::fs::read_to_string(&f).ok()?))).max_by_key(|n| (n.0, count(&n.1)));
    // At the same time the last words win, as they come last in a turn (and are stamped after the note's copy).
    let said = items(t.s("said")).filter(|_| note.as_ref().is_none_or(|n| t.at(SAID_AT).as_u64().unwrap_or(0) >= n.0));
    said.or_else(|| note.and_then(|n| items(&n.1))).unwrap_or_default()
}
fn count(note: &str) -> usize { items(note).map(|v| v.len()).unwrap_or(0) }
/// Kept on the task when it reaches done; dropped when it leaves done (sent back, talked to again), and so is an archive
/// you asked for while its closeout went on (`archiveAfterTidy`, actions/archive.rs): it was for that round's work, never
/// for what a later round leaves you.
pub fn keep(t: &mut Obj, was: &str) {
    if t.s("stage") == "done" && was != "done" {
        let left = of(t);
        if left.is_empty() { t.del(FIELD); } else { t.put(FIELD, left); }
    } else if t.s("stage") != "done" {
        t.del(FIELD); t.del("archiveAfterTidy");
        // Its last words were that round's: the next round's note decides, whatever the files' times say, until the
        // next turn's end stamps its own last words.
        if was == "done" { t.del(SAID_AT); }
    }
}

