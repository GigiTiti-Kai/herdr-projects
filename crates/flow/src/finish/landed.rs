//! Work merged outside the board: the worktree left the task's branch (a `/land` of its own detaches it and deletes
//! the branch), and everything of the task's is on main already. The task is done as a merged pull request is
//! (housekeeping/prs.rs), never failed as on the wrong branch. Seen on FLS-111 and FLS-112.
use crate::clock::now;
use crate::err::Res;
use crate::flow::{sidebar::tell_sidebar, spaces::tidy_mark};
use crate::store::repos::{folder_of, git_out};
use crate::json::*;
use crate::runner::Guard;
use crate::store::tasks::Task;

/// Marks the task done when its work is on main (sync::landed). False, with nothing changed, when it is not or that
/// cannot be told: then it is on the wrong branch.
pub fn merged_outside(g: &mut Guard, t: &Task, tree: &str) -> Res<bool> {
    let Some((target, tip, head)) = crate::sync::landed(t, tree) else { return Ok(false) };
    mark_merged(g, t, &target, &tip, &head)?;
    Ok(true)
}
/// Done as merged on `target`, then tidied by prs.rs's rule for a merged pull request. `tip`: the task's branch as it
/// was seen on main, "" when it was gone: the only tip its clean-up may delete (land/cleanup.rs keeps one that moved).
/// `head`: the worktree's HEAD as it was seen on main; a worktree that moved from it since is kept.
pub fn mark_merged(g: &mut Guard, t: &Task, target: &str, tip: &str, head: &str) -> Res<()> {
    let covered = tip.is_empty() || git_out(&folder_of(t.s("id")), &["merge-base", "--is-ancestor", tip, target]).is_ok();
    let mode = if covered { "always" } else { "merged" };
    let mut mark = tidy_mark(t, mode, "");
    if let Some(o) = mark.as_mut().and_then(Value::as_object_mut) { o.put("tip", tip); }
    let short: String = target.chars().take(12).collect();
    let d = g.set(|t| {
        t.put("stage", "done"); t.put("mergedAt", now()); t.put("mergeCommit", target); t.put("tidy", mark.clone().unwrap_or(Value::Null)); t.put("msg", format!("Merged outside the board: {short}"));
        t.put("failure", Value::Null); t.put("prFailure", Value::Null); t.put("prMerged", true); t.put("prState", "merged"); t.put("autoMerge", false); t.put("mergeIntent", Value::Null);
        t.put("mergedOutside", head); // its clean-up keeps the worktree once its HEAD is another commit (land/cleanup.rs)
    })?;
    tell_sidebar(&d);
    crate::land::tidy(d.s("id"), mode);
    Ok(())
}
