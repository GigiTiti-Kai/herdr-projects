//! What a finished task leaves for you: the lines under the "Waiting for the human" heading of its closing note, kept
//! on the task (`leftForHuman`) when it reaches done, so that its row goes on waiting for you (state.rs) until you
//! archive it. No heading, an empty section or "none" leaves nothing.
use super::files::dir_of;
use crate::json::*;

mod read;
pub use read::items;

pub const HEADING: &str = "Waiting for the human";
pub const FIELD: &str = "leftForHuman";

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

