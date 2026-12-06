//! Closing a done task by your ask (`herdr-projects close <id>`, and the archive key on a done task whose own pane is
//! open): its agent gets the record-only closeout whatever `workspace.closeout` says (land/closeout.rs: a save it made
//! in its own last turn counts), its clean-up runs whatever `workspace.cleanup` says and without the wait for its agent
//! to be quiet (land/cleanup.rs: a worktree with unsaved or unmerged work stays, with the reason), and it is archived
//! once that is through (`archiveAfterTidy`, archive.rs). The housekeeping pass carries it on. What cannot be proved
//! holds it (`closeout 未確認`) and archives nothing: archiving it at once is still yours (`archive_now`).
use crate::err::Res;
use crate::json::*;
use crate::runner::runner_alive;
use crate::store::tasks::{find, get, update_wait, Change, Task};

/// Asked for and not through yet (`closeNow`). The mark is dropped when the task leaves done (store/left_for_human.rs).
pub fn closing(t: &Obj) -> bool { t.b("closeNow") && t.s("stage") == "done" && !t.b("archivedAt") }

/// Ask for it, and take its first step at once. The line says where it stands.
pub fn close(id: &str) -> Res<(Task, String)> {
    let t = find(id)?;
    let id = t.t("id");
    if t.b("archivedAt") { crate::fail!("{id} is archived already."); }
    if t.s("stage") != "done" { crate::fail!("{id} is not done: only a done task is closed. `herdr-projects archive {id}` archives it at once."); }
    if closing(&t) { crate::fail!("{id} is closing already: it is archived by itself once its agent's record is saved and its space closed. `herdr-projects archive {id} --now` archives it at once."); }
    if runner_alive(&t) { crate::fail!("{id} is busy. Try again in a moment."); }
    let at = crate::clock::now();
    update_wait(&id, 10000, |c| {
        c.put("closeNow", at); c.put("archiveAfterTidy", at);
        // Held before: asked again, it goes on from its record (nothing typed twice); one that never typed anything waits
        // anew from now.
        let kept: Vec<Value> = c.arr("kept").iter().filter(|k| !k.as_str().is_some_and(|k| k.starts_with(crate::land::closeout::HELD))).cloned().collect();
        if kept.is_empty() { c.del("kept"); } else { c.put("kept", kept); }
        if c.at("closeout").is_object() && c.at("closeout").s("phase").is_empty() { for k in ["waitFrom", "failed"] { c.obj_mut("closeout").remove(k); } }
        // One the board was not cleaning up (`workspace.cleanup` off, or cleaned before): its branch only once merged.
        if !c.at("tidy").is_object() { let m = crate::flow::spaces::tidy_mark(c, "merged", ""); c.put("tidy", m.unwrap_or(Value::Null)); }
        Ok(Change::Write)
    })?;
    crate::land::cleanup::tidy_now(&id);
    let _ = super::archive::archive_deferred(&id);
    let c = get(&id).unwrap_or(t);
    let line = if c.b("archivedAt") { format!("{id}: closed and archived. {}", c.s("msg")) } else { format!("{id}: closing. {}", c.s("msg")) };
    Ok((c, line))
}
