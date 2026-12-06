//! Work merged outside the board (finish/landed.rs): a worktree left detached by a merge of the agent's own (`/land`,
//! FLS-111, FLS-112) is done when main at the remote holds it and the task's branch, and its clean-up keeps whatever
//! took a commit since. Work not on main, or a main that cannot be asked, stays on the wrong branch.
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
/// Done as merged, its worktree and branch cleaned up.
fn merged_outside(w: &World, id: &str) -> Obj {
    let wt = task(id).t("worktree");
    let t = settle(id);
    let main = on_main(w);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.s("msg"), format!("Merged outside the board: {}", &main[..12]));
    assert_eq!(t.s("mergeCommit"), main); assert!(t.b("prMerged") && t.b("mergedAt") && !t.b("failure") && !t.b("kept"));
    assert!(!Path::new(&wt).exists() && !has_branch(w, t.s("branch")), "cleaned up");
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
fn work_merged_outside_the_board_whose_branch_is_still_there_and_on_main_is_done_too() {
    let w = pr_world();
    w.script(json!({ "worker": [work(json!([["push", "-q", "origin", "HEAD:main"], ["checkout", "-q", "--detach"]]))] }));
    let id = w.add("Branch kept");
    delegate(&id);
    merged_outside(&w, &id);
}

#[test]
fn a_commit_made_on_the_detached_head_after_it_was_seen_on_main_keeps_the_worktree() {
    // the teardown runs after the look at main, right before the worktree goes: what it commits lands nowhere, and a
    // remote-tracking ref whose branch is gone at the remote (origin/temporary) holds nothing
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never", "workspace.teardown": "git -c user.email=a@t -c user.name=a commit -q --allow-empty -m new-work && git update-ref refs/remotes/origin/temporary HEAD" }), ..Default::default() });
    w.script(json!({ "worker": [landed_itself(json!([]))] }));
    let id = w.add("Late commit");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.s("msg"));
    assert!(Path::new(t.s("worktree")).exists() && t.s("msg").contains("no branch holds"), "{}", t.s("msg"));
    assert_eq!(git(Path::new(t.s("worktree")), &["log", "-1", "--format=%s"]), "new-work");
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
    for a in [&["add", "-A"][..], &["-c", "user.email=a@t", "-c", "user.name=a", "commit", "-qm", "v1"], &["push", "-q", "origin", "HEAD:main"], &["checkout", "-q", "--detach"]] { git(wt, a); }
    let t = sw::runner::claim(&id, "pipeline", |t| { t.put("stage", "checking"); }).unwrap().unwrap();
    let (target, tip) = sw::sync::landed(&t, t.s("worktree")).expect("on main");
    // the branch takes a commit of its own between the look at main and the clean-up
    let late = git(wt, &["-c", "user.email=a@t", "-c", "user.name=a", "commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "late"]);
    git(wt, &["update-ref", &format!("refs/heads/{b}"), &late]);
    let mut g = sw::runner::Guard::new(&id); g.expect(&t, &[]);
    sw::finish::landed::mark_merged(&mut g, &t, &target, &tip).unwrap();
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
fn landed_work_whose_main_cannot_be_fetched_stays_on_the_wrong_branch() {
    let w = pr_world();
    w.script(json!({ "worker": [landed_itself(json!([["remote", "set-url", "origin", "/nowhere/origin.git"]]))] }));
    let id = w.add("Offline");
    delegate(&id);
    wrong_branch(&settle(&id));
}
