//! Work the board opens no pull request of its own for (finish/already.rs): a pull request the agent opened itself is
//! taken on (HSW-3, SKL-8), and gets the `Closes #N` lines of `merge.closes` it lacks; a branch that brings main nothing is done, saying why: no change needed (ELA-2, ELA-3),
//! already on main (HSW-213), already merged by the agent (HP-5); a repo the task archived is not pushed to (HSW-219).
//! Work merged outside the board, its worktree left detached, is done (FLS-111). Work that is not on main is never done.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use sw::json::*;

fn pr_world() -> World { world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never" }), ..Default::default() }) }
fn says(id: &str) -> String { sw::shown::row_says::sentence(&row(id)).text() }
fn pushed(w: &World, branch: &str) -> bool { !git(&w.root, &["ls-remote", "--heads", "origin", branch]).is_empty() }
fn on_main(w: &World) -> String { git(&w.root, &["ls-remote", "origin", "refs/heads/main"]).split('\t').next().unwrap_or("").to_string() }
fn work(git: Value) -> Value { json!({ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1.", "git": git }) }
/// The agent squash-merges its own branch into main on GitHub, as a merged pull request does.
fn squash_to_main() -> Value {
    json!([["push", "-q", "origin", "HEAD"], ["fetch", "-q", "origin", "main"], ["checkout", "-q", "--detach", "FETCH_HEAD"], ["merge", "-q", "--squash", "@{-1}"],
        ["-c", "user.email=agent@test", "-c", "user.name=agent", "commit", "-qm", "Release (#133)"], ["push", "-q", "origin", "HEAD:main"], ["checkout", "-q", "-"]])
}
/// GitHub's archived repo, as git sees it: every push refused once the agent archived it.
fn archivable(w: &World) -> Value {
    let bare = w.base.join("origin.git");
    let hook = bare.join("hooks").join("pre-receive");
    std::fs::write(&hook, "#!/bin/sh\nif [ \"$(git config --get herdr.archived)\" = true ]; then echo 'ERROR: This repository was archived so it is read-only.' >&2; exit 1; fi\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    json!(["--git-dir", bare.display().to_string(), "config", "herdr.archived", "true"])
}

#[test]
fn a_pull_request_the_agent_opened_itself_is_taken_on_and_merged_as_usual() {
    let w = pr_world();
    let url = "https://github.com/o/r/pull/9";
    w.gh_says(json!({ "createFail": "a pull request for branch \"work/1-own-pr\" into branch \"main\" already exists:\nhttps://github.com/o/r/pull/9", "prs": [{ "number": 9, "url": url, "state": "OPEN" }] }));
    let id = to_approval(&w, "Own PR");
    let t = task(&id);
    assert_eq!(t.s("pr"), url);
    assert!(t.s("msg").contains(&format!("Pull request: {url}")), "{}", t.s("msg"));
    assert!(t.at("failure").is_null() && t.at("doneWhy").is_null());
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert!(gh_log(&w).contains("pr merge 9"), "{}", gh_log(&w));
}

#[test]
fn a_pull_request_the_agent_opened_itself_gets_the_closes_lines_it_lacks() {
    let w = pr_world();
    let url = "https://github.com/o/r/pull/9";
    w.gh_says(json!({ "createFail": "a pull request for branch \"work/1-own-pr\" into branch \"main\" already exists", "prs": [{ "number": 9, "url": url, "state": "OPEN" }],
        "view": { "state": "OPEN", "body": "Mine. Fixes #4", "statusCheckRollup": [], "comments": [], "reviews": [], "author": { "login": "me" } } }));
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }] }));
    let id = sw::actions::filing::add(&w.root, "Own PR", sw::actions::filing::AddOpts { settings: vec![("merge.closes".into(), json!("4, 5"))], ..Default::default() }).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("pr"), url);
    assert!(gh_log(&w).contains("pr edit 9 --body Mine. Fixes #4\n\nCloses #5\n"), "only the line it lacks: {}", gh_log(&w));
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(gh_log(&w).matches("pr edit").count(), 1, "{}", gh_log(&w));
    assert!(t.s("msg").contains("GitHub closes #4, #5."), "{}", t.s("msg"));
    assert!(!gh_log(&w).contains("issue close"), "{}", gh_log(&w));
}

#[test]
fn a_task_with_nothing_to_change_is_done_without_a_pull_request() {
    let w = pr_world();
    w.script(json!({ "worker": [{ "note": "Nothing needed changing." }] }));
    let id = w.add("Nothing to do");
    delegate(&id);
    // main moved on meanwhile: the branch takes it in, and still brings nothing of its own
    git(&w.root, &["-c", "user.email=h@test", "-c", "user.name=h", "commit", "-q", "--allow-empty", "-m", "elsewhere"]);
    git(&w.root, &["push", "-q", "origin", "main"]);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.s("doneWhy"), "No change needed");
    assert!(t.s("msg").contains("No change needed"), "{}", t.s("msg"));
    assert!(!gh_log(&w).contains("pr create") && !pushed(&w, t.s("branch")), "{}", gh_log(&w));
    assert_eq!(says(&id), "No change needed");
}

#[test]
fn work_the_agent_put_on_main_itself_is_done_saying_so() {
    let w = pr_world();
    w.script(json!({ "worker": [work(json!([["push", "-q", "origin", "HEAD:main"]]))] }));
    let id = w.add("Straight to main");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.s("doneWhy"), "Already on main");
    assert!(!gh_log(&w).contains("pr create") && !pushed(&w, t.s("branch")));
    assert_eq!(says(&id), "Already on main");
}

#[test]
fn work_the_agent_merged_in_its_own_pull_request_is_done_naming_it() {
    let w = pr_world();
    w.gh_says(json!({ "prs": [{ "number": 133, "url": "https://github.com/o/r/pull/133", "state": "MERGED" }] }));
    w.script(json!({ "worker": [work(squash_to_main())] }));
    let id = w.add("Release");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.s("doneWhy"), "Already merged in #133");
    assert!(t.s("msg").contains("Already merged in #133"), "{}", t.s("msg"));
    assert!(!gh_log(&w).contains("pr create"), "{}", gh_log(&w));
    assert_eq!(git(&w.root, &["log", "-1", "--format=%s", &on_main(&w)]), "Release (#133)", "main is as the agent's merge left it");
    assert_eq!(says(&id), "Already merged in #133");
}

#[test]
fn work_the_agent_merged_itself_closes_the_issues_of_merge_closes() {
    let w = pr_world();
    w.gh_says(json!({ "prs": [{ "number": 133, "url": "https://github.com/o/r/pull/133", "state": "MERGED" }] }));
    w.script(json!({ "worker": [work(squash_to_main())] }));
    let id = sw::actions::filing::add(&w.root, "Release", sw::actions::filing::AddOpts { settings: vec![("merge.closes".into(), json!("12"))], ..Default::default() }).unwrap().t("id");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("doneWhy"), "Already merged in #133", "{} {}", t.s("msg"), t.at("failure"));
    assert!(gh_log(&w).contains("issue close 12 --comment Closed by task"), "{}", gh_log(&w));
    assert!(t.s("msg").contains("Already merged in #133. Closed #12."), "{}", t.s("msg"));
}

#[test]
fn work_that_is_not_on_main_is_never_done_whatever_was_merged_before() {
    let w = pr_world();
    // An older pull request of the branch was merged; the work since is not on main: a new one is opened.
    w.gh_says(json!({ "prs": [{ "number": 133, "url": "https://github.com/o/r/pull/133", "state": "MERGED" }] }));
    let id = to_approval(&w, "More after the merge");
    let t = task(&id);
    assert_eq!(t.s("pr"), "https://github.com/o/r/pull/7");
    assert!(t.at("doneWhy").is_null());
    assert!(says(&id) != "Already merged in #133");
}

#[test]
fn a_repo_the_task_archived_is_not_pushed_to() {
    let w = pr_world();
    // HSW-219: the work went to main, then the repo was archived. Done, and nothing is pushed.
    let archive = archivable(&w);
    w.gh_says(json!({ "archived": true }));
    w.script(json!({ "worker": [work(json!([["push", "-q", "origin", "HEAD:main"], archive]))] }));
    let id = w.add("Archive the repo");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.s("doneWhy"), "Already on main");
    assert!(!gh_log(&w).contains("pr create") && !pushed(&w, t.s("branch")));
}

#[test]
fn work_that_cannot_land_because_the_repo_is_archived_fails_saying_so() {
    let w = pr_world();
    let archive = archivable(&w);
    w.gh_says(json!({ "archived": true }));
    w.script(json!({ "worker": [work(json!([archive]))] }));
    let id = w.add("Not on main");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed", "{}", t.s("msg"));
    assert_eq!(t.at("failure").s("title"), "The repo is archived on GitHub");
    assert!(t.at("failure").s("detail").contains("its work is not on main"), "{}", t.at("failure"));
    assert!(t.at("doneWhy").is_null() && !pushed(&w, t.s("branch")));
    assert!(Path::new(t.s("worktree")).exists(), "its work is kept");
}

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
    // the teardown runs after the look at main, right before the worktree goes: what it commits lands nowhere
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never", "workspace.teardown": "git -c user.email=a@t -c user.name=a commit -q --allow-empty -m new-work" }), ..Default::default() });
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
fn landed_work_whose_main_cannot_be_fetched_stays_on_the_wrong_branch() {
    let w = pr_world();
    w.script(json!({ "worker": [landed_itself(json!([["remote", "set-url", "origin", "/nowhere/origin.git"]]))] }));
    let id = w.add("Offline");
    delegate(&id);
    wrong_branch(&settle(&id));
}
