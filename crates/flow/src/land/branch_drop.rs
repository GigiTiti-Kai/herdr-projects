//! What clean-up holds still while it removes a task's worktree: its HEAD, held as git holds it while it changes it
//! (`HEAD.lock`), so no commit, checkout, rebase or bisect in that worktree moves it in between. And its forced branch
//! delete: `git branch -D` itself, so it refuses all that refuses (a branch checked out, rebased or bisected in any
//! worktree), with one more test inside git's own delete, while git holds the branch: it still is the tip first seen.
use crate::store::repos::git_out;
use std::fs;
use std::path::PathBuf;

/// HEAD held in some git folders until this is dropped. Only the locks it made itself are let go.
pub struct Held(Vec<PathBuf>);
impl Drop for Held { fn drop(&mut self) { for l in &self.0 { let _ = fs::remove_file(l); } } }
/// None when one of them is held already (git is changing it right now) or cannot be.
pub fn hold(dirs: &[PathBuf]) -> Option<Held> {
    let mut h = Held(vec![]);
    for d in dirs { let l = d.join("HEAD.lock"); fs::OpenOptions::new().write(true).create_new(true).open(&l).ok()?; h.0.push(l); }
    Some(h)
}
/// A rebase or a bisect under way in one of these git folders: of `branch`, or of anything when it is empty.
pub fn mid_op(dirs: &[PathBuf], branch: &str) -> bool {
    let ours = |l: &str| branch.is_empty() || l.trim() == branch || l.trim() == format!("refs/heads/{branch}");
    dirs.iter().any(|d| ["rebase-merge/head-name", "rebase-merge/update-refs", "rebase-apply/head-name", "BISECT_START"].iter().any(|f| fs::read_to_string(d.join(f)).is_ok_and(|s| s.lines().any(ours))))
}
/// Delete `branch` by force with `git branch -D`, only while it still is `tip`: git's reference-transaction hook, run
/// for this one command, sees the value git is about to delete with the branch locked, and stops the delete when it is
/// another (a commit came in since). None: deleted; else why it is kept. Anything not known keeps it.
pub fn drop_forced(root: &std::path::Path, branch: &str, tip: &str) -> Option<&'static str> {
    let why = || Some(if git_out(root, &["rev-parse", "--verify", "-q", &format!("refs/heads/{branch}")]).ok().as_deref() != Some(tip) { "new work arrived during clean-up" } else { "not merged yet" });
    // empty or all zeros would compare with nothing; anything but a commit id is no tip
    if !tip.chars().all(|c| c.is_ascii_hexdigit()) || !tip.chars().any(|c| c != '0') { return why(); }
    let Ok(common) = git_out(root, &["rev-parse", "--path-format=absolute", "--git-common-dir"]) else { return why() };
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = PathBuf::from(common).join(format!("herdr-projects-delete-{}-{stamp}", std::process::id()));
    let hook = dir.join("reference-transaction");
    // `git branch -D` hands git no value to compare (all zeros), so the hook reads the branch itself: at "prepared" git
    // holds it (and packed-refs before it), so what it reads is what goes. A branch with no value there is nothing lost.
    let script = format!("#!/bin/sh\n[ \"$1\" = prepared ] || exit 0\nwhile read -r old new ref; do now=$(git rev-parse --verify -q \"$ref\" </dev/null) || continue; [ \"$now\" = {tip} ] || exit 1; done\n");
    let made = fs::create_dir_all(&dir).and_then(|_| fs::write(&hook, script)).and_then(|_| { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)) });
    let gone = made.is_ok() && git_out(root, &["-c", &format!("core.hooksPath={}", dir.display()), "branch", "-D", branch]).is_ok();
    let _ = fs::remove_dir_all(&dir);
    if gone { None } else { why() }
}
