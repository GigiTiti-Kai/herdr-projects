//! Work merged outside the board: the worktree left the task's branch (a `/land` of its own detaches it and deletes
//! the branch), and everything of the task's is on main already. The task is done as a merged pull request is
//! (housekeeping/prs.rs), never failed as on the wrong branch, and nothing of it is cleaned up by itself. Seen on FLS-111 and FLS-112.
use crate::clock::now;
use crate::err::Res;
use crate::flow::sidebar::tell_sidebar;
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
    // Nothing is cleaned up by itself: git deletes a branch or a worktree only after a look at it, and a commit made in
    // between would go with it. Its worktree and branch are left for you, and the line says so.
    let short: String = target.chars().take(12).collect();
    let branch = if tip.is_empty() { String::new() } else { format!(" and branch {}", t.s("branch")) };
    let msg = format!("Merged outside the board: {short}. Kept: its worktree{branch} (delete them once you no longer need them)");
    let d = g.set(|t| {
        t.put("stage", "done"); t.put("mergedAt", now()); t.put("mergeCommit", target); t.put("tidy", Value::Null); t.put("msg", msg.as_str());
        t.put("failure", Value::Null); t.put("prFailure", Value::Null); t.put("prMerged", true); t.put("prState", "merged"); t.put("autoMerge", false); t.put("mergeIntent", Value::Null);
    })?;
    tell_sidebar(&d);
    Ok(())
}
