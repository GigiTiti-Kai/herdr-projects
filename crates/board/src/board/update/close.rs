//! The archive key on a task's row. On a done task of this machine whose own pane is open it closes the task properly
//! (actions/close.rs: its agent saves its record and exits, its worktree goes once merged with nothing unsaved, its space
//! closes, then it is archived). Again on one that is closing, it asks first, and a yes archives it at once, as the key
//! ever did. On one whose close was held it asks: archive it now, or close it again from where it stood. Anywhere else
//! (not done, no pane of its own, another machine's, in the archive) it archives or restores at once (actions.rs).
use super::actions::{archive_selected, name};
use super::ask::confirm;
use super::Effect;
use crate::actions::close::closing;
use crate::board::job::Job;
use crate::board::keys::key_name;
use crate::board::state::{State, Valid};
use crate::json::*;

/// What the key does on this row: close it properly. Only where herdr was last read with its pane open and its agent
/// gone, at rest or at work: a pane gone, its session down or away, or an agent herdr cannot place (a dialog, status
/// unknown), is archived at once, as ever.
pub fn closes(r: &Obj) -> bool {
    let live = r.at("live");
    let placed = !live.b("agent") || ["idle", "done", "working"].contains(&live.s("status"));
    !r.b("archivedAt") && !r.b("host") && r.s("stage") == "done" && r.at("link").b("pane") && live.b("pane") && placed && crate::flow::task::is_agent_task(r) && !closing(r) && !crate::land::closeout::was_held(r)
}
pub fn key(s: &mut State, r: &Obj, fx: &mut Vec<Effect>) {
    let (id, n) = (r.t("id"), name(s, r));
    if !r.b("host") && closing(r) {
        let said = format!("Archived {n} at once. {} shows it.", key_name("archiveView"));
        let detail = "Its space closes now, with whatever runs in it, without waiting for its agent to save its record; its worktree stays.".to_string();
        return confirm(s, format!("Archive {n} now, without waiting for its closeout?"), Job::ArchiveNow { id, said }, Valid::Always, vec![("sayYes", "archive it now".into()), ("sayNo", "let it close".into())], detail, false);
    }
    // Held (closeout 未確認): archive it now, or close it again from where it stood (nothing typed twice).
    if !r.b("host") && !r.b("archivedAt") && r.s("stage") == "done" && crate::land::closeout::was_held(r) {
        let said = format!("Archived {n} at once. {} shows it.", key_name("archiveView"));
        let why = r.arr("kept").first().map(text).unwrap_or_default();
        s.ask = Some(crate::board::state::Ask { q: format!("{n} was not closed. Archive it now?"), yes: Job::ArchiveNow { id: id.clone(), said }, no: Some(Job::Close { id, name: n }), valid: Valid::Always, keys: vec![("sayYes", "archive it now".into()), ("sayNo", "close it again".into()), ("back", "later".into())], detail: why, danger: false, nudge: false });
        return;
    }
    if !closes(r) { return archive_selected(s, r, fx); }
    s.full = false;
    fx.push(Effect::Run(Job::Close { id, name: n }));
}
