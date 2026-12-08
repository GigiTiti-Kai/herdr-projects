//! Clean-up's forced branch delete: `git branch -D` itself, so it refuses all that refuses (a branch checked out,
//! rebased or bisected in any worktree, one the repo's own hook stops), with one more test inside git's own delete,
//! while git holds the branch: it still is the tip first seen. And whether a git folder is in a rebase or a bisect.
use crate::store::repos::git_out;
use std::fs;
use std::path::PathBuf;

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
    // The repo's own hook runs first, as it would with no hooks folder of ours, and its no stops the delete.
    let Ok(own) = git_out(root, &["rev-parse", "--path-format=absolute", "--git-path", "hooks/reference-transaction"]) else { return why() };
    let q = |v: &str| format!("'{}'", v.replace('\'', "'\\''"));
    let own = q(&own);
    // It runs with git's settings as they were before ours (`-c` reaches git's children in GIT_CONFIG_PARAMETERS), so
    // a `git hook run` in it finds the repo's own hooks, not our folder.
    let env = std::env::var("GIT_CONFIG_PARAMETERS").map(|v| format!("env GIT_CONFIG_PARAMETERS={}", q(&v))).unwrap_or_else(|_| "env -u GIT_CONFIG_PARAMETERS".into());
    // `git branch -D` hands git no value to compare (all zeros), so the hook reads the branch itself: at "prepared" git
    // holds it (and packed-refs before it), so what it reads is what goes. A branch with no value there is nothing lost.
    let script = format!("#!/bin/sh\nin=$(cat; echo x); in=${{in%x}}\nif [ -x {own} ]; then printf '%s' \"$in\" | {env} {own} \"$@\" || exit $?; fi\n[ \"$1\" = prepared ] || exit 0\nprintf '%s' \"$in\" | while read -r old new ref; do now=$(git rev-parse --verify -q \"$ref\" </dev/null) || continue; [ \"$now\" = {tip} ] || exit 1; done || exit 1\n");
    let made = fs::create_dir_all(&dir).and_then(|_| fs::write(&hook, script)).and_then(|_| { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)) });
    let gone = made.is_ok() && git_out(root, &["-c", &format!("core.hooksPath={}", dir.display()), "branch", "-D", branch]).is_ok();
    let _ = fs::remove_dir_all(&dir);
    if gone { None } else { why() }
}
