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
fn is_heading(line: &str) -> bool {
    let l = line.trim().trim_end_matches([':', '：']);
    l.starts_with('#') || (l.len() > 4 && l.starts_with("**") && l.ends_with("**"))
}
/// The line without its list mark (`- `, `* `, `+ `, `• `, `1. `, `1) `), or None when it has none.
fn listed(line: &str) -> Option<&str> {
    let l = line.trim();
    for m in ["- ", "* ", "+ ", "• ", "・"] { if let Some(r) = l.strip_prefix(m) { return Some(r.trim()); } }
    let digits = l.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 { if let Some(r) = l[digits..].strip_prefix(". ").or_else(|| l[digits..].strip_prefix(") ")) { return Some(r.trim()); } }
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
    let lines: Vec<&str> = note.lines().collect();
    let at = lines.iter().rposition(|l| bare(l).eq_ignore_ascii_case(HEADING))?;
    let (mut out, mut begun, mut gap) = (vec![], false, false);
    for l in &lines[at + 1..] {
        if l.trim().is_empty() { gap = begun; continue; }
        if is_heading(l) { break; }
        // Past a blank line only more of its list goes on: a paragraph after it is no item of it.
        if gap && listed(l).is_none() { break; }
        // A line such as "Also noticed:" after its items ends it; before them it only leads in to them.
        if listed(l).is_none() && l.trim().ends_with([':', '：']) { if begun { break; } continue; }
        begun = true;
        let item = listed(l).unwrap_or(l.trim());
        if !item.is_empty() && !is_none(item) { out.push(item.to_string()); }
    }
    Some(out)
}
/// What the task's closing note leaves for you, from the first place that has the heading: `closing.md`, the copy of
/// its last note the finish line kept, first, so that neither an older note nor another one overrules it; then the note
/// its agent wrote, then its last words. Nothing when none has it (a task from before the rule).
pub fn of(t: &Obj) -> Vec<String> {
    let mut ids = vec![t.t("id")];
    if t.b("as") { ids.push(t.t("as")); } // a kept attempt's note is in the attempt's own folder
    let files = ["closing.md", "closing-note.md"].into_iter().flat_map(|f| ids.iter().map(move |id| dir_of(id).join(f)));
    let mut notes = files.filter_map(|f| std::fs::read_to_string(f).ok()).chain(["said", "summary"].map(|k| t.t(k)));
    notes.find_map(|n| items(&n)).unwrap_or_default()
}
/// Kept on the task when it reaches done; dropped when it leaves done (sent back, talked to again).
pub fn keep(t: &mut Obj, was: &str) {
    if t.s("stage") == "done" && was != "done" {
        let left = of(t);
        if left.is_empty() { t.del(FIELD); } else { t.put(FIELD, left); }
    } else if t.s("stage") != "done" && t.has(FIELD) { t.del(FIELD); }
}

