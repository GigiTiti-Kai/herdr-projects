//! Clean-up's branch delete (land/branch_drop.rs): only the tip its last look saw goes, `-d` or `-D`, never a branch
//! in use or one the repo's own hook stops, and nothing of git's settings is written down.
use crate::common;
use common::*;

#[test]
fn a_forced_branch_delete_after_its_last_look_takes_only_the_tip_that_look_saw_and_never_one_in_use() {
    let w = world();
    let drop = |tip: &str| sw::land::branch_drop::drop_branch(&w.root, "late-x", tip, true);
    git(&w.root, &["branch", "late-x"]);
    // the last look at its tip, then a commit on it before the delete (also when git keeps it in packed-refs)
    let seen = git(&w.root, &["rev-parse", "refs/heads/late-x"]);
    let c = git(&w.root, &["commit-tree", &format!("{seen}^{{tree}}"), "-p", &seen, "-m", "late"]);
    git(&w.root, &["update-ref", "refs/heads/late-x", &c, &seen]);
    git(&w.root, &["pack-refs", "--all"]);
    assert_eq!(drop(&seen), Some("new work arrived during clean-up"));
    assert_eq!(git(&w.root, &["rev-parse", "refs/heads/late-x"]), c);
    // out in another worktree: as `git branch -D` refuses it, and that checkout keeps its HEAD
    let other = w.base.join("other-checkout");
    git(&w.root, &["worktree", "add", "-q", other.to_str().unwrap(), "late-x"]);
    assert_eq!(drop(&c), Some("not merged yet"));
    assert_eq!(git(&other, &["rev-parse", "--verify", "HEAD"]), c);
    git(&w.root, &["worktree", "remove", other.to_str().unwrap()]);
    // the repo's own reference-transaction hook still has its say, and its no keeps it
    let own = w.root.join(".git/hooks/reference-transaction");
    std::fs::create_dir_all(own.parent().unwrap()).unwrap();
    std::fs::write(&own, format!("#!/bin/sh\ncat > \"{}\"\n[ \"$1\" = prepared ] && exit 1\nexit 0\n", w.base.join("own-saw").display())).unwrap();
    { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o755)).unwrap(); }
    assert_eq!(drop(&c), Some("not merged yet"));
    assert_eq!(git(&w.root, &["rev-parse", "refs/heads/late-x"]), c);
    assert!(read(&w.base.join("own-saw")).contains("refs/heads/late-x"), "it was handed what git deletes");
    // also when it hands the say to another hook of the repo (`git hook run`; a hook name git knows, as newer git runs
    // no other)
    let other = w.root.join(".git/hooks/pre-applypatch");
    std::fs::write(&own, "#!/bin/sh\nexec git hook run pre-applypatch -- \"$@\"\n").unwrap();
    std::fs::write(&other, format!("#!/bin/sh\ntouch \"{}\"\n[ \"$1\" = prepared ] && exit 1\nexit 0\n", w.base.join("other-ran").display())).unwrap();
    { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o755)).unwrap(); }
    assert_eq!(drop(&c), Some("not merged yet"));
    assert_eq!(git(&w.root, &["rev-parse", "refs/heads/late-x"]), c);
    assert!(w.base.join("other-ran").exists());
    std::fs::remove_file(&own).unwrap();
    std::fs::remove_file(&other).unwrap();
    // nothing in the way: it goes, with its settings, and git's own hooks folder is left as it was
    git(&w.root, &["config", "branch.late-x.merge", "refs/heads/late-x"]);
    assert_eq!(drop(&c), None);
    assert!(sw::store::repos::git_out(&w.root, &["rev-parse", "--verify", "-q", "refs/heads/late-x"]).is_err());
    assert!(sw::store::repos::git_out(&w.root, &["config", "--get", "branch.late-x.merge"]).is_err());
    assert!(std::fs::read_dir(w.root.join(".git")).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with("herdr-projects-delete")));
}

#[test]
fn the_forced_delete_writes_none_of_gits_settings_down_and_the_repos_own_hook_has_its_say_wherever_git_finds_it() {
    use std::os::unix::ffi::OsStringExt;
    use std::os::unix::fs::PermissionsExt;
    let w = world();
    let tip = || git(&w.root, &["rev-parse", "refs/heads/late-y"]);
    let drop = |t: &str| sw::land::branch_drop::drop_branch(&w.root, "late-y", t, true);
    git(&w.root, &["branch", "late-y"]);
    // the repo's hook, in a folder whose name is no UTF-8: it looks at what clean-up put in the git dir, then says no
    let hooks = w.base.join(std::ffi::OsString::from_vec(b"hooks-\xff".to_vec()));
    std::fs::create_dir_all(&hooks).unwrap();
    let saw = w.base.join("saw");
    std::fs::write(hooks.join("reference-transaction"), format!("#!/bin/sh\n[ \"$1\" = prepared ] || exit 0\nd=$(git rev-parse --path-format=absolute --git-common-dir)\ncat \"$d\"/herdr-projects-delete-*/* > \"{0}\"\nfind \"$d\"/herdr-projects-delete-* -perm -004 >> \"{0}\"\nexit 1\n", saw.display())).unwrap();
    std::fs::set_permissions(hooks.join("reference-transaction"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let st = std::process::Command::new("git").arg("config").arg("core.hooksPath").arg(&hooks).current_dir(&w.root).status().unwrap();
    assert!(st.success());
    // settings handed down to clean-up, one of them a secret and one no UTF-8
    let params = std::ffi::OsString::from_vec(b"'http.extraheader'='Authorization: SECRET-123' 'user.name'='\xff'".to_vec());
    unsafe { std::env::set_var("GIT_CONFIG_PARAMETERS", &params) };
    let said = drop(&tip());
    unsafe { std::env::remove_var("GIT_CONFIG_PARAMETERS") };
    assert_eq!(said, Some("not merged yet"));
    assert!(!tip().is_empty(), "the repo's hook said no: the branch stays");
    let seen = read(&saw);
    assert!(seen.contains("#!/bin/sh") && !seen.contains("SECRET-123"), "{seen}");
    assert!(!seen.contains("herdr-projects-delete-"), "nothing of it others can read: {seen}");
    git(&w.root, &["config", "--unset", "core.hooksPath"]);
}

#[test]
fn a_count_of_gits_settings_with_a_blank_before_it_is_read_as_git_reads_it_and_the_hooks_it_names_still_say_no() {
    use std::os::unix::fs::PermissionsExt;
    let w = world();
    git(&w.root, &["branch", "late-z"]);
    let tip = git(&w.root, &["rev-parse", "refs/heads/late-z"]);
    let hooks = w.base.join("their-hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    std::fs::write(hooks.join("reference-transaction"), format!("#!/bin/sh\ntouch \"{}\"\n[ \"$1\" = prepared ] && exit 1\nexit 0\n", w.base.join("theirs-ran").display())).unwrap();
    std::fs::set_permissions(hooks.join("reference-transaction"), std::fs::Permissions::from_mode(0o755)).unwrap();
    // git takes " 1" as one setting: their hooks folder
    let set = [("GIT_CONFIG_COUNT", " 1".to_string()), ("GIT_CONFIG_KEY_0", "core.hooksPath".into()), ("GIT_CONFIG_VALUE_0", hooks.display().to_string())];
    for (k, v) in &set { unsafe { std::env::set_var(k, v) }; }
    let said = sw::land::branch_drop::drop_branch(&w.root, "late-z", &tip, true);
    for (k, _) in &set { unsafe { std::env::remove_var(k) }; }
    assert_eq!(said, Some("not merged yet"));
    assert_eq!(git(&w.root, &["rev-parse", "refs/heads/late-z"]), tip);
    assert!(w.base.join("theirs-ran").exists());
}

#[test]
fn a_branch_deleted_as_merged_after_its_last_look_takes_only_the_tip_that_look_saw() {
    let w = world();
    let drop = |tip: &str| sw::land::branch_drop::drop_branch(&w.root, "late-m", tip, false);
    // merged: the commit before your checkout's HEAD; then it moves on to HEAD, merged too, so `-d` alone would take it
    git(&w.root, &["commit", "-q", "--allow-empty", "-m", "ahead"]);
    git(&w.root, &["branch", "late-m", "HEAD~1"]);
    let seen = git(&w.root, &["rev-parse", "refs/heads/late-m"]);
    let head = git(&w.root, &["rev-parse", "HEAD"]);
    git(&w.root, &["update-ref", "refs/heads/late-m", &head, &seen]);
    assert_eq!(drop(&seen), Some("new work arrived during clean-up"));
    assert_eq!(git(&w.root, &["rev-parse", "refs/heads/late-m"]), head);
    // not merged: kept as before
    let c = git(&w.root, &["commit-tree", &format!("{head}^{{tree}}"), "-p", &head, "-m", "unmerged"]);
    git(&w.root, &["update-ref", "refs/heads/late-m", &c, &head]);
    assert_eq!(drop(&c), Some("not merged yet"));
    // merged and where it was seen: it goes
    git(&w.root, &["update-ref", "refs/heads/late-m", &head, &c]);
    assert_eq!(drop(&head), None);
    assert!(sw::store::repos::git_out(&w.root, &["rev-parse", "--verify", "-q", "refs/heads/late-m"]).is_err());
}
