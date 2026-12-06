//! Work merged outside the board (finish/landed.rs): a worktree left detached by a merge of the agent's own (`/land`,
//! FLS-111, FLS-112) is done when main, fetched and named by the remote, holds it and the task's branch. It is cleaned up
//! as a merged pull request is (housekeeping/prs.rs), and a branch that moved since is kept. Work not on main, or a main that cannot
//! be fetched, stays on the wrong branch.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use sw::json::*;

use super::{on_main, pr_world, work};

/// The agent merges its own work on GitHub, the way `/land` does: main takes the commit, the worktree is left
/// detached and the task's branch deleted (FLS-111, FLS-112). `then`: what it does after.
fn landed_itself(then: Value) -> Value {
    let mut steps = vec![json!(["push", "-q", "origin", "HEAD:main"]), json!(["checkout", "-q", "--detach"]), json!(["branch", "-q", "-D", "@{-1}"])];
    steps.extend(then.as_array().cloned().unwrap_or_default());
    work(Value::Array(steps))
}
fn has_branch(w: &World, b: &str) -> bool { git(&w.root, &["for-each-ref", "--format=%(refname)", "refs/heads"]).lines().any(|r| r == format!("refs/heads/{b}")) }
/// Failed as before, with its worktree and branch left as they were.
fn wrong_branch(t: &Obj) { assert_eq!(t.s("stage"), "failed", "{}", t.s("msg")); assert_eq!(t.at("failure").s("title"), "Task is on the wrong branch"); assert!(!t.b("prMerged")); assert!(Path::new(t.s("worktree")).exists()); }
/// Done as merged and cleaned up as a merged pull request is: worktree and branch gone.
fn merged_outside(w: &World, id: &str) -> Obj {
    let t = done_as_merged(w, id);
    assert_eq!(git(&w.root, &["worktree", "list", "--porcelain"]).matches("worktree ").count(), 1, "only your checkout is left: {}", t.s("msg"));
    assert!(t.at("worktree").is_null() && !t.b("kept") && !has_branch(w, t.s("branch")), "cleaned up: {}", t.s("msg"));
    t
}
/// Done as merged, its worktree kept with the commit its teardown made: it is not what was seen on main.
fn kept_late(w: &World, id: &str) {
    let t = done_as_merged(w, id);
    assert!(Path::new(t.s("worktree")).exists() && t.s("msg").contains("new work arrived during clean-up"), "{}", t.s("msg"));
    assert_eq!(git(Path::new(t.s("worktree")), &["log", "-1", "--format=%s"]), "late");
}
fn done_as_merged(w: &World, id: &str) -> Obj {
    let t = settle(id);
    let main = on_main(w);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert!(t.s("msg").starts_with(&format!("Merged outside the board: {}", &main[..12])), "{}", t.s("msg"));
    assert_eq!(t.s("mergeCommit"), main); assert!(t.b("prMerged") && t.b("mergedAt") && !t.b("failure"));
    assert!(!gh_log(w).contains("pr create"));
    t
}

#[test]
fn work_merged_outside_the_board_that_left_its_worktree_detached_is_done_not_on_the_wrong_branch() {
    let w = pr_world();
    w.script(json!({ "worker": [landed_itself(json!([]))] }));
    let id = w.add("Landed itself");
    delegate(&id);
    merged_outside(&w, &id);
}

#[test]
fn work_merged_outside_the_board_on_another_branch_keeps_that_worktree() {
    let w = pr_world();
    w.script(json!({ "worker": [work(json!([["push", "-q", "origin", "HEAD:main"], ["checkout", "-q", "-b", "other"]]))] }));
    let id = w.add("Branch kept");
    delegate(&id);
    merged_outside(&w, &id);
}

#[test]
fn a_teardown_that_commits_on_the_detached_head_loses_nothing() {
    // the teardown's commit, on no branch, is not what was seen on main: the worktree that holds it stays
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never", "workspace.teardown": "touch late.txt && git add late.txt && git -c user.email=a@t -c user.name=a commit -qm late" }), ..Default::default() });
    w.script(json!({ "worker": [landed_itself(json!([]))] }));
    let id = w.add("Late commit");
    delegate(&id);
    kept_late(&w, &id);
}

#[test]
fn a_tasks_branch_that_is_a_symbolic_ref_is_not_followed_by_the_clean_up() {
    let w = pr_world();
    w.script(json!({ "worker": [{ "note": "Which one?" }] }));
    let id = w.add("Symbolic");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "asks");
    let own = format!("refs/heads/{}", task(&id).s("branch"));
    w.script(json!({ "worker": [work(json!([["push", "-q", "origin", "HEAD:main"], ["checkout", "-q", "-b", "other"], ["branch", "keep"], ["symbolic-ref", own, "refs/heads/keep"]]))] }));
    sw::actions::talk::tell(&id, "The first one.", false).unwrap();
    let t = done_as_merged(&w, &id);
    assert!(has_branch(&w, "keep"), "the branch it points at is left: {}", t.s("msg"));
}

#[test]
fn a_branch_below_the_deleted_tasks_branch_name_is_not_taken_for_it() {
    let w = pr_world();
    w.script(json!({ "worker": [{ "note": "Which one?" }] }));
    let id = w.add("Side branch");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "asks");
    // its own branch deleted, and an unlanded one named below it: task/unrelated is not the task's branch
    let side = format!("{}/unrelated", task(&id).s("branch"));
    let stray = json!(["-c", "user.email=a@t", "-c", "user.name=a", "commit", "-q", "--allow-empty", "-m", "unrelated"]);
    w.script(json!({ "worker": [landed_itself(json!([stray, ["branch", "-q", side], ["checkout", "-q", "--detach", "HEAD~1"]]))] }));
    sw::actions::talk::tell(&id, "The first one.", false).unwrap();
    merged_outside(&w, &id);
    assert!(has_branch(&w, &side), "the other branch is left alone");
}

#[test]
fn a_tasks_branch_that_moves_on_right_after_it_was_seen_on_main_is_kept() {
    let w = pr_world();
    w.script(json!({ "worker": [{ "note": "Which one?" }] }));
    let id = w.add("Moved on");
    delegate(&id);
    let t = settle(&id);
    let (wt, b) = (Path::new(t.s("worktree")), t.t("branch"));
    std::fs::write(wt.join("f.txt"), "v1\n").unwrap();
    for a in [&["add", "-A"][..], &["-c", "user.email=a@t", "-c", "user.name=a", "commit", "-qm", "v1"], &["push", "-q", "origin", "HEAD:main"], &["checkout", "-q", "-b", "other"]] { git(wt, a); }
    let t = sw::runner::claim(&id, "pipeline", |t| { t.put("stage", "checking"); }).unwrap().unwrap();
    let (target, tip, head) = sw::sync::landed(&t, t.s("worktree")).expect("on main");
    // the branch takes a commit of its own between the look at main and the clean-up
    let late = git(wt, &["-c", "user.email=a@t", "-c", "user.name=a", "commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "late"]);
    git(wt, &["update-ref", &format!("refs/heads/{b}"), &late]);
    let mut g = sw::runner::Guard::new(&id); g.expect(&t, &[]);
    sw::finish::landed::mark_merged(&mut g, &t, &target, &tip, &head).unwrap();
    sw::runner::release(&id, false);
    assert_eq!(task(&id).s("stage"), "done");
    assert_eq!(git(&w.root, &["rev-parse", &format!("refs/heads/{b}")]), late, "the branch with the new commit is kept");
}

#[test]
fn a_detached_worktree_whose_work_is_not_on_main_stays_on_the_wrong_branch() {
    let w = pr_world();
    w.script(json!({ "worker": [work(json!([["checkout", "-q", "--detach"]]))] }));
    let id = w.add("Detached only");
    delegate(&id);
    wrong_branch(&settle(&id));
}

#[test]
fn a_landed_head_with_unlanded_commits_on_the_tasks_branch_stays_on_the_wrong_branch() {
    let w = pr_world();
    let more = json!(["-c", "user.email=agent@test", "-c", "user.name=agent", "commit", "-q", "--allow-empty", "-m", "more"]);
    w.script(json!({ "worker": [work(json!([["push", "-q", "origin", "HEAD:main"], more, ["checkout", "-q", "--detach", "HEAD~1"]]))] }));
    let id = w.add("Half landed");
    delegate(&id);
    let t = settle(&id);
    wrong_branch(&t);
    assert_eq!(git(&w.root, &["log", "-1", "--format=%s", t.s("branch")]), "more", "the unlanded commit is kept");
}

#[test]
fn a_remote_tracking_main_no_fetch_wrote_is_not_taken_for_main() {
    // every fetch says it lost the race for origin/main, which holds the task's own commit: the remote's main does not
    let w = pr_world();
    let pack = w.base.join("upload-pack");
    std::fs::write(&pack, "#!/bin/sh\necho \"error: cannot lock ref 'refs/remotes/origin/main': is at 1 but expected 2\" >&2\nexit 1\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&pack, std::fs::Permissions::from_mode(0o755)).unwrap();
    w.script(json!({ "worker": [work(json!([["update-ref", "refs/remotes/origin/main", "HEAD"], ["config", "remote.origin.uploadpack", pack.display().to_string()], ["checkout", "-q", "--detach"]]))] }));
    let id = w.add("Not fetched");
    delegate(&id);
    wrong_branch(&settle(&id));
}

#[test]
fn work_on_main_when_the_remotes_own_default_is_another_branch_stays_on_the_wrong_branch() {
    // no origin/HEAD here and a start from your checkout: "main" would be a guess, and the remote's default is trunk
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never", "workspace.from": "here" }), ..Default::default() });
    let bare = w.base.join("origin.git");
    git(&w.root, &["push", "-q", "origin", "main:trunk"]);
    git(&bare, &["symbolic-ref", "HEAD", "refs/heads/trunk"]);
    let _ = std::process::Command::new("git").current_dir(&w.root).args(["update-ref", "-d", "refs/remotes/origin/HEAD"]).status();
    w.script(json!({ "worker": [landed_itself(json!([]))] }));
    let id = w.add("Trunk");
    delegate(&id);
    wrong_branch(&settle(&id));
}

#[test]
fn work_on_main_when_an_unnamed_start_guessed_main_and_the_remotes_default_is_trunk_stays_on_the_wrong_branch() {
    // a start that named no branch, with no origin/HEAD here: its origin/main is a guess, not the remote's default
    let w = pr_world();
    let bare = w.base.join("origin.git");
    git(&w.root, &["push", "-q", "origin", "main:trunk"]);
    git(&bare, &["symbolic-ref", "HEAD", "refs/heads/trunk"]);
    let _ = std::process::Command::new("git").current_dir(&w.root).args(["update-ref", "-d", "refs/remotes/origin/HEAD"]).status();
    w.script(json!({ "worker": [{ "note": "Which one?" }] }));
    let id = w.add("Guessed main");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "asks");
    // what a start saves when the remote's default could not be read (delegate/from.rs)
    sw::store::tasks::update(&id, |t| { t.put("from", "origin/main"); t.put("fromNamed", false); Ok(sw::store::tasks::Change::Write) }).unwrap();
    w.script(json!({ "worker": [landed_itself(json!([]))] }));
    sw::actions::talk::tell(&id, "The first one.", false).unwrap();
    wrong_branch(&settle(&id));
}

#[test]
fn work_on_main_of_a_task_started_from_develop_before_from_named_was_saved_stays_on_the_wrong_branch() {
    // a start saved before `fromNamed`: origin/develop is a name, not a guess, and the work is only on main
    let w = pr_world();
    git(&w.root, &["push", "-q", "origin", "main:develop"]);
    git(&w.root, &["fetch", "-q", "origin"]);
    w.script(json!({ "worker": [{ "note": "Which one?" }] }));
    let id = w.add("Legacy develop");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "asks");
    sw::store::tasks::update(&id, |t| { t.put("from", "origin/develop"); t.del("fromNamed"); Ok(sw::store::tasks::Change::Write) }).unwrap();
    w.script(json!({ "worker": [landed_itself(json!([]))] }));
    sw::actions::talk::tell(&id, "The first one.", false).unwrap();
    wrong_branch(&settle(&id));
}

/// A task started from master before `fromNamed` was saved, in a repo whose remote default is trunk; its work is pushed
/// to `onto` only. Whichever it is on, the task cannot tell where it lands.
fn legacy_master(onto: &str) -> (World, String) {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never", "workspace.from": "master" }), ..Default::default() });
    for b in ["master", "trunk"] { git(&w.root, &["push", "-q", "origin", &format!("main:{b}")]); }
    git(&w.base.join("origin.git"), &["symbolic-ref", "HEAD", "refs/heads/trunk"]);
    w.script(json!({ "worker": [{ "note": "Which one?" }] }));
    let id = w.add("Legacy master");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "asks");
    sw::store::tasks::update(&id, |t| { t.put("from", "origin/master"); t.del("fromNamed"); Ok(sw::store::tasks::Change::Write) }).unwrap();
    w.script(json!({ "worker": [work(json!([["push", "-q", "origin", format!("HEAD:{onto}")], ["checkout", "-q", "--detach"], ["branch", "-q", "-D", "@{-1}"]]))] }));
    sw::actions::talk::tell(&id, "The first one.", false).unwrap();
    (w, id)
}

#[test]
fn a_task_started_from_master_before_from_named_was_saved_is_not_done_on_the_remotes_default() {
    let (_w, id) = legacy_master("trunk");
    wrong_branch(&settle(&id));
}

#[test]
fn a_task_started_from_master_before_from_named_was_saved_cannot_tell_and_stays_on_the_wrong_branch() {
    // its origin/master may have been a guess or a name, and today's workspace.from may not be what it started with
    let (_w, id) = legacy_master("master");
    wrong_branch(&settle(&id));
}

#[test]
fn a_task_started_from_main_before_from_named_was_saved_is_done_when_main_is_the_remotes_default() {
    // name or guess, both are main here: no doubt where it lands
    let w = pr_world();
    w.script(json!({ "worker": [{ "note": "Which one?" }] }));
    let id = w.add("Legacy main");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "asks");
    sw::store::tasks::update(&id, |t| { t.put("from", "origin/main"); t.del("fromNamed"); Ok(sw::store::tasks::Change::Write) }).unwrap();
    w.script(json!({ "worker": [landed_itself(json!([]))] }));
    sw::actions::talk::tell(&id, "The first one.", false).unwrap();
    merged_outside(&w, &id);
}

#[test]
fn work_only_on_the_tasks_branch_at_the_remote_stays_on_the_wrong_branch() {
    // pushed for its pull request, then the worktree moved onto main's commit and the local branch went
    let w = pr_world();
    w.script(json!({ "worker": [work(json!([["push", "-q", "origin", "HEAD"], ["fetch", "-q", "origin", "main"], ["checkout", "-q", "-b", "other", "FETCH_HEAD"], ["branch", "-q", "-D", "@{-1}"]]))] }));
    let id = w.add("Pushed only");
    delegate(&id);
    wrong_branch(&settle(&id));
}

#[test]
fn a_teardown_that_commits_on_another_branch_of_the_worktree_loses_nothing() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never", "workspace.teardown": "touch late.txt && git add late.txt && git -c user.email=a@t -c user.name=a commit -qm late" }), ..Default::default() });
    w.script(json!({ "worker": [work(json!([["push", "-q", "origin", "HEAD:main"], ["checkout", "-q", "-b", "other"]]))] }));
    let id = w.add("Late on other");
    delegate(&id);
    kept_late(&w, &id);
}

#[test]
fn work_on_main_only_through_a_replace_ref_here_stays_on_the_wrong_branch() {
    // a replace ref makes main's commit a child of the task's here: the remote's history has no such thing
    let w = pr_world();
    w.script(json!({ "worker": [work(json!([["fetch", "-q", "origin", "main"], ["replace", "--graft", "FETCH_HEAD", "HEAD"], ["checkout", "-q", "--detach"], ["branch", "-q", "-D", "@{-1}"]]))] }));
    let id = w.add("Grafted");
    delegate(&id);
    wrong_branch(&settle(&id));
}

#[test]
fn landed_work_whose_main_cannot_be_fetched_stays_on_the_wrong_branch() {
    let w = pr_world();
    w.script(json!({ "worker": [landed_itself(json!([["remote", "set-url", "origin", "/nowhere/origin.git"]]))] }));
    let id = w.add("Offline");
    delegate(&id);
    wrong_branch(&settle(&id));
}
