//! What a finished task leaves for you: the lines under the "Waiting for the human" heading of its closing note, kept
//! on the task (`leftForHuman`) when it reaches done, so that its row goes on waiting for you (state.rs) until you
//! archive it. No heading, an empty section or "none" leaves nothing.
use super::files::dir_of;
use crate::json::*;

mod read;
pub use read::items;

pub const HEADING: &str = "Waiting for the human";
pub const FIELD: &str = "leftForHuman";

/// What the task's closing note leaves for you. `closing.md` in its folder (the copy of its closing note the finish
/// line keeps, written anew at each turn's end that left a fresh one) decides whenever it is there, with or without the
/// heading: neither the note its agent wrote since nor its last words override it. With no `closing.md`, the note its
/// agent wrote (`closing-note.md`) decides; with neither, its last words. Nothing when the one that decides has no
/// heading (a task from before the rule).
pub fn of(t: &Obj) -> Vec<String> {
    let mut ids = vec![t.t("id")];
    if t.b("as") { ids.push(t.t("as")); } // a kept attempt's note is in the attempt's own folder
    let note = ["closing.md", "closing-note.md"].iter().flat_map(|f| ids.iter().map(move |id| dir_of(id).join(f))).find_map(|f| std::fs::read_to_string(f).ok());
    items(&note.unwrap_or_else(|| t.t("said"))).unwrap_or_default()
}
/// Kept on the task when it reaches done; dropped when it leaves done (sent back, talked to again), and so is an archive
/// you asked for while its closeout went on (`archiveAfterTidy`, actions/archive.rs) and a close you asked for
/// (`closeNow`, actions/close.rs): they were for that round's work, never for what a later round leaves you.
pub fn keep(t: &mut Obj, was: &str) {
    if t.s("stage") == "done" && was != "done" {
        let left = of(t);
        if left.is_empty() { t.del(FIELD); } else { t.put(FIELD, left); }
    } else if t.s("stage") != "done" { t.del(FIELD); t.del("archiveAfterTidy"); t.del("closeNow"); }
}

