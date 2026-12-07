//! Work merged outside the board (finish/landed.rs), the branch it lands on: the one its start named, else the remote's
//! own default asked then; a start saved before `fromNamed` from main or master only when that is the remote's default.
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

use super::merged_outside::{landed_itself, merged_outside, wrong_branch};
use super::{pr_world, work};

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
fn a_task_started_from_main_before_from_named_was_saved_lands_on_the_remotes_default_whatever_its_name() {
    // `main` in workspace.from is the word for the default, never a branch's name: origin/main meant the default (trunk)
    let w = pr_world();
    git(&w.root, &["push", "-q", "origin", "main:trunk"]);
    git(&w.base.join("origin.git"), &["symbolic-ref", "HEAD", "refs/heads/trunk"]);
    w.script(json!({ "worker": [{ "note": "Which one?" }] }));
    let id = w.add("Legacy main on trunk");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "asks");
    sw::store::tasks::update(&id, |t| { t.put("from", "origin/main"); t.del("fromNamed"); Ok(sw::store::tasks::Change::Write) }).unwrap();
    w.script(json!({ "worker": [work(json!([["push", "-q", "origin", "HEAD:trunk"], ["checkout", "-q", "--detach"], ["branch", "-q", "-D", "@{-1}"]]))] }));
    sw::actions::talk::tell(&id, "The first one.", false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.s("mergeCommit"), git(&w.root, &["ls-remote", "origin", "refs/heads/trunk"]).split('\t').next().unwrap());
}
