//! What clean-up holds still while it removes a task's worktree or deletes its branch by force: HEAD, held as git holds
//! it while it changes it (`HEAD.lock`), so no commit, checkout, rebase or bisect moves it in between; and the forced
//! delete itself, only while the branch still is the tip first seen and nothing uses it, as `git branch -D` refuses.
use crate::store::repos::git_out;
use std::path::{Path, PathBuf};

/// HEAD held in some git folders until this is dropped. Only the locks it made itself are let go.
pub struct Held(Vec<PathBuf>);
impl Drop for Held { fn drop(&mut self) { for l in &self.0 { let _ = std::fs::remove_file(l); } } }
/// None when one of them is held already (git is changing it right now) or cannot be.
pub fn hold(dirs: &[PathBuf]) -> Option<Held> {
    let mut h = Held(vec![]);
    for d in dirs { let l = d.join("HEAD.lock"); std::fs::OpenOptions::new().write(true).create_new(true).open(&l).ok()?; h.0.push(l); }
    Some(h)
}
/// The git folders of a repo: its own and every worktree's.
fn git_dirs(root: &Path) -> Option<Vec<PathBuf>> {
    let c = PathBuf::from(git_out(root, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).ok()?);
    Some(std::iter::once(c.clone()).chain(std::fs::read_dir(c.join("worktrees")).into_iter().flatten().flatten().map(|e| e.path())).collect())
}
/// A rebase or a bisect under way in one of these git folders: of `branch`, or of anything when it is empty.
pub fn mid_op(dirs: &[PathBuf], branch: &str) -> bool {
    let ours = |l: &str| branch.is_empty() || l.trim() == branch || l.trim() == format!("refs/heads/{branch}");
    dirs.iter().any(|d| ["rebase-merge/head-name", "rebase-merge/update-refs", "rebase-apply/head-name", "BISECT_START"].iter().any(|f| std::fs::read_to_string(d.join(f)).is_ok_and(|s| s.lines().any(ours))))
}
/// Delete `branch` by force, only while it still is `tip` (git compares as it deletes) and no worktree has it out or
/// rebases or bisects it, with every HEAD held meanwhile so none takes it in between. Its settings go with it. None:
/// deleted; else why it is kept. Anything not known (an error, a HEAD git holds right now) keeps it.
pub fn drop_forced(root: &Path, branch: &str, tip: &str) -> Option<&'static str> {
    let r = format!("refs/heads/{branch}");
    let why = || Some(if git_out(root, &["rev-parse", "--verify", "-q", &r]).ok().as_deref() != Some(tip) { "new work arrived during clean-up" } else { "not merged yet" });
    let Some(dirs) = git_dirs(root) else { return why() };
    let Some(_held) = hold(&dirs) else { return why() };
    if mid_op(&dirs, branch) || git_out(root, &["worktree", "list", "--porcelain"]).map(|l| l.lines().any(|l| l == format!("branch {r}"))).unwrap_or(true) { return why(); }
    if git_out(root, &["update-ref", "--no-deref", "-d", &r, tip]).is_err() { return why(); }
    let _ = git_out(root, &["config", "--remove-section", &format!("branch.{branch}")]);
    None
}
