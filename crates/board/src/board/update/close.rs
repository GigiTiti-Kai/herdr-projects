//! The archive key on a task's row. On a done task of this machine whose own pane is open it closes the task properly
//! (actions/close.rs: its agent saves its record and exits, its worktree goes once merged with nothing unsaved, its space
//! closes, then it is archived). Again on one that is closing, it asks first, and a yes archives it at once, as the key
//! ever did. Anywhere else (not done, no pane of its own, another machine's, in the archive) it archives or restores at
//! once (actions.rs).
use super::actions::{archive_selected, name};
use super::ask::confirm;
use super::Effect;
use crate::actions::close::closing;
use crate::board::job::Job;
use crate::board::keys::key_name;
use crate::board::state::{State, Valid};
use crate::json::*;

/// What the key does on this row: close it properly. Only where herdr was last read with its pane open: a pane gone, or
/// its session down or away, is archived at once, as ever.
pub fn closes(r: &Obj) -> bool { !r.b("archivedAt") && !r.b("host") && r.s("stage") == "done" && r.at("link").b("pane") && r.at("live").b("pane") && crate::flow::task::is_agent_task(r) && !closing(r) }
pub fn key(s: &mut State, r: &Obj, fx: &mut Vec<Effect>) {
    let (id, n) = (r.t("id"), name(s, r));
    if !r.b("host") && closing(r) {
        let said = format!("Archived {n} at once. {} shows it.", key_name("archiveView"));
        let detail = "Its space closes now, with whatever runs in it, without waiting for its agent to save its record; its worktree stays.".to_string();
        return confirm(s, format!("Archive {n} now, without waiting for its closeout?"), Job::ArchiveNow { id, said }, Valid::Always, vec![("sayYes", "archive it now".into()), ("sayNo", "let it close".into())], detail, false);
    }
    if !closes(r) { return archive_selected(s, r, fx); }
    s.full = false;
    fx.push(Effect::Run(Job::Close { id, name: n }));
}
