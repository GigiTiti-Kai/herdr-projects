//! Work merged outside the board: the worktree left the task's branch (a `/land` of its own detaches it and deletes
//! the branch), and everything of the task's is on main already. The task is done as a merged pull request is
//! (housekeeping/prs.rs), never failed as on the wrong branch. Seen on FLS-111 and FLS-112.
use crate::clock::now;
use crate::err::Res;
use crate::flow::{sidebar::tell_sidebar, spaces::tidy_mark};
use crate::json::*;
use crate::runner::Guard;
use crate::store::tasks::Task;

/// Marks the task done when its work is on main (sync::landed). False, with nothing changed, when it is not or that
/// cannot be told: then it is on the wrong branch.
pub fn merged_outside(g: &mut Guard, t: &Task, tree: &str) -> Res<bool> {
    let Some((target, tip)) = crate::sync::landed(t, tree) else { return Ok(false) };
    mark_merged(g, t, &target, &tip)?;
    Ok(true)
}
/// Done as merged on `target`. `tip`: the task's branch as it was seen on main, "" when it was gone.
pub fn mark_merged(g: &mut Guard, t: &Task, target: &str, tip: &str) -> Res<()> {
    // Tidied (prs.rs's rule, "always") only when the branch is gone: git deletes a branch only after a look at it, and a
    // commit added in between would go with it. A branch still there is left, with its worktree, for you. The tip kept
    // is "": a branch that comes back holds new work, and the clean-up keeps it (land/cleanup.rs).
    let tidy = tip.is_empty();
    let mut mark = if tidy { tidy_mark(t, "always", "") } else { None };
    if let Some(o) = mark.as_mut().and_then(Value::as_object_mut) { o.put("tip", ""); }
    let short: String = target.chars().take(12).collect();
    let msg = if tidy { format!("Merged outside the board: {short}") } else { format!("Merged outside the board: {short}. Kept: branch {} and its worktree (delete them once you no longer need them)", t.s("branch")) };
    let d = g.set(|t| {
        t.put("stage", "done"); t.put("mergedAt", now()); t.put("mergeCommit", target); t.put("tidy", mark.clone().unwrap_or(Value::Null)); t.put("msg", msg.as_str());
        t.put("failure", Value::Null); t.put("prFailure", Value::Null); t.put("prMerged", true); t.put("prState", "merged"); t.put("autoMerge", false); t.put("mergeIntent", Value::Null);
    })?;
    tell_sidebar(&d);
    if tidy { crate::land::tidy(d.s("id"), "always"); }
    Ok(())
}
