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
    let Some(target) = crate::sync::landed(t, tree) else { return Ok(false) };
    // prs.rs's rule: the branch's tip is covered by what landed (sync::landed saw to it), so its clean-up is "always".
    let mark = tidy_mark(t, "always", "");
    let short: String = target.chars().take(12).collect();
    let d = g.set(|t| {
        t.put("stage", "done"); t.put("mergedAt", now()); t.put("mergeCommit", target.clone()); t.put("tidy", mark.clone().unwrap_or(Value::Null)); t.put("msg", format!("Merged outside the board: {short}"));
        t.put("failure", Value::Null); t.put("prFailure", Value::Null); t.put("prMerged", true); t.put("prState", "merged"); t.put("autoMerge", false); t.put("mergeIntent", Value::Null);
    })?;
    tell_sidebar(&d);
    crate::land::tidy(d.s("id"), "always");
    Ok(true)
}
