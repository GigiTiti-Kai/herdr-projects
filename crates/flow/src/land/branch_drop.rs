//! Clean-up's branch delete: `git branch -d` or `-D` itself, so it refuses all that refuses (a branch not merged, for
//! `-d`; one checked out, rebased or bisected in any worktree; one the repo's own hook stops), with one more test
//! inside git's own delete, while git holds the branch: it still is the tip first seen. And whether a git folder is in
//! a rebase or a bisect.
use crate::store::repos::git_out;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A rebase or a bisect under way in one of these git folders: of `branch`, or of anything when it is empty.
pub fn mid_op(dirs: &[PathBuf], branch: &str) -> bool {
    let ours = |l: &str| branch.is_empty() || l.trim() == branch || l.trim() == format!("refs/heads/{branch}");
    dirs.iter().any(|d| ["rebase-merge/head-name", "rebase-merge/update-refs", "rebase-apply/head-name", "BISECT_START"].iter().any(|f| fs::read_to_string(d.join(f)).is_ok_and(|s| s.lines().any(ours))))
}
/// Delete `branch` with `git branch -d` (`-D` when `force`), only while it still is `tip`: git's reference-transaction
/// hook, run for this one command, sees the value git is about to delete with the branch locked, and stops the delete
/// when it is another (a commit came in since, also one after `-d` found it merged). None: deleted; else why it is
/// kept. Anything not known keeps it.
pub fn drop_branch(root: &Path, branch: &str, tip: &str, force: bool) -> Option<&'static str> {
    let why = || Some(if git_out(root, &["rev-parse", "--verify", "-q", &format!("refs/heads/{branch}")]).ok().as_deref() != Some(tip) { "new work arrived during clean-up" } else { "not merged yet" });
    // empty or all zeros would compare with nothing; anything but a commit id is no tip
    if !tip.chars().all(|c| c.is_ascii_hexdigit()) || !tip.chars().any(|c| c != '0') { return why(); }
    // Our hooks folder reaches git as one more setting in GIT_CONFIG_COUNT/KEY_n/VALUE_n, after any it has already, and
    // nothing else of git's settings is touched or written anywhere.
    // Read as git reads it (base 10, after blanks and a sign); a count git would take otherwise keeps the branch.
    let n: usize = match std::env::var_os("GIT_CONFIG_COUNT") { None => 0, Some(c) => match c.to_str().map(|c| c.trim_start().trim_start_matches('+')).and_then(|c| c.parse().ok()) { Some(n) => n, None => return why() } };
    let Some(common) = git(root, &["rev-parse", "--path-format=absolute", "--git-common-dir"], None) else { return why() };
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = PathBuf::from(common).join(format!("herdr-projects-delete-{}-{stamp}", std::process::id()));
    let ours = Some((n, dir.as_os_str()));
    // The hook first puts git's settings back as they were (so the repo's own hook, and a `git hook run` in it, find
    // the repo's own hooks), runs the repo's own hook as git would, and its no stops the delete. `git branch` hands
    // git no value to compare (all zeros), so the hook then reads the branch itself: at "prepared" git holds it (and
    // packed-refs before it), so what it reads is what goes. A branch with no value there (git says 1) is nothing lost;
    // a read that fails otherwise stops the delete.
    let back = if n == 0 { "unset GIT_CONFIG_COUNT".to_string() } else { format!("GIT_CONFIG_COUNT={n}; export GIT_CONFIG_COUNT") };
    let script = format!("#!/bin/sh\n[ \"$1\" = herdr-projects-can-run ] && exit 0\nin=$(cat; echo x); in=${{in%x}}\nunset GIT_CONFIG_KEY_{n} GIT_CONFIG_VALUE_{n}; {back}\nown=$(git rev-parse --path-format=absolute --git-path hooks/reference-transaction </dev/null) || exit 1\nif [ -x \"$own\" ]; then printf '%s' \"$in\" | \"$own\" \"$@\" || exit $?; fi\n[ \"$1\" = prepared ] || exit 0\nprintf '%s' \"$in\" | while read -r old new ref; do now=$(git rev-parse --verify -q \"$ref\" </dev/null); rc=$?; [ $rc = 1 ] && continue; [ $rc = 0 ] && [ \"$now\" = {tip} ] || exit 1; done || exit 1\n");
    let hook = dir.join("reference-transaction");
    let made = { use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt}; fs::DirBuilder::new().mode(0o700).create(&dir).and_then(|_| fs::OpenOptions::new().write(true).create_new(true).mode(0o700).open(&hook)).and_then(|mut f| std::io::Write::write_all(&mut f, script.as_bytes())) };
    // A hook git cannot run (a git dir on a noexec mount: git then skips it without a word) or a setting of the caller's
    // that wins over ours (its own `-c core.hooksPath`) would leave the delete unchecked: kept.
    let runs = made.is_ok() && Command::new(&hook).arg("herdr-projects-can-run").stdin(Stdio::null()).status().is_ok_and(|s| s.success());
    let in_use = runs && git(root, &["config", "--get", "core.hooksPath"], ours).is_some_and(|p| p == dir.as_os_str());
    let gone = in_use && git(root, &["branch", if force { "-D" } else { "-d" }, branch], ours).is_some();
    let _ = fs::remove_dir_all(&dir);
    if gone { None } else { why() }
}
/// A git command's output, as bytes (a path need not be UTF-8), with `with` as one more setting at GIT_CONFIG_*_n.
fn git(root: &Path, args: &[&str], with: Option<(usize, &std::ffi::OsStr)>) -> Option<std::ffi::OsString> {
    let mut c = Command::new("git");
    c.args(args).current_dir(root).stdin(Stdio::null());
    if let Some((n, dir)) = with { c.env("GIT_CONFIG_COUNT", (n + 1).to_string()).env(format!("GIT_CONFIG_KEY_{n}"), "core.hooksPath").env(format!("GIT_CONFIG_VALUE_{n}"), dir); }
    let out = c.output().ok().filter(|o| o.status.success())?;
    let mut b = out.stdout; while b.last() == Some(&b'\n') { b.pop(); }
    Some(std::os::unix::ffi::OsStringExt::from_vec(b))
}
