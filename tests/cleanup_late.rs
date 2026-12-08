//! Clean-up never takes work that arrives while it runs: a reply waits, a late commit keeps its worktree and branch
//! (also one right before the worktree or the branch goes), and a turn typed in the agent's own terminal during
//! clean-up keeps its terminal open.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use sw::herdr::cli::{Fake, Ran};
use sw::json::*;

/// The world's fake herdr, with a look at every call first: `on` may do something in the middle of a step (as you
/// would, at the same time) and answers None to let the fake answer as usual.
struct Hooked { inner: Rc<herdr::FakeHerdr>, on: RefCell<Option<Box<dyn Fn(&[String])>>>, busy: Cell<bool> }
impl Fake for Hooked {
    fn run(&self, args: &[String], input: &str) -> Ran {
        if !self.busy.get() { if let Some(f) = self.on.borrow().as_ref() { self.busy.set(true); f(args); self.busy.set(false); } }
        self.inner.run(args, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.inner.kids(pid) }
    fn wired_to(&self, pid: i64, group: &[i64]) -> Option<bool> { self.inner.wired_to(pid, group) }
    fn kill(&self, pid: i64) { self.inner.kill(pid) }
}
fn hooked(w: &World) -> Rc<Hooked> { let h = Rc::new(Hooked { inner: w.fake.clone(), on: RefCell::new(None), busy: Cell::new(false) }); sw::herdr::cli::set_fake(Some(h.clone())); h }
fn open(w: &World, t: &Obj) -> bool { w.state().arr("workspaces").iter().any(|x| x.s("workspace_id") == t.at("link").s("workspace")) }
fn set_agent(st: &mut Value, pane: &str, status: &str, done: bool) {
    let seq = st.i("seq") + 1; st["seq"] = json!(seq);
    for p in st["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!(status); p["agent"]["seq"] = json!(seq); if done { p["agent"]["completion"] = json!(seq); } } }
}

#[test]
fn clean_up_never_takes_work_that_arrives_while_it_runs_a_reply_waits_and_a_late_commit_keeps_its_worktree_and_branch() {
    // the repo's teardown stands in for a turn typed in the agent's own terminal during clean-up: it commits a file
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), repo_settings: Some(json!({ "workspace.teardown": "echo late > late.txt; git add -A; git commit -qm late" })), ..Default::default() });
    w.script(json!({ "worker": [{ "note": "Looked. Nothing to change." }] }));
    let id = w.add("Look");
    // a reply typed while clean-up runs (at its first look at herdr): it waits
    let refused: Rc<RefCell<Option<String>>> = Rc::default();
    let h = hooked(&w);
    { let (id, refused) = (id.clone(), refused.clone()); *h.on.borrow_mut() = Some(Box::new(move |_| {
        let c = task(&id);
        if refused.borrow().is_none() && c.s("stage") == "done" && c.b("runner") { *refused.borrow_mut() = Some(match sw::actions::talk::tell(&id, "one more thing", false) { Ok(_) => "sent".into(), Err(e) => e.msg }); }
    })); }
    delegate(&id);
    let t = settle(&id);
    *h.on.borrow_mut() = None;
    assert!(refused.borrow().clone().unwrap_or_default().contains("cleaning up after it finished"), "{:?}", refused.borrow());
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert!(t.arr("kept")[0].as_str().unwrap().contains("new work arrived during clean-up"), "{}", t.at("kept"));
    assert!(Path::new(t.s("worktree")).join("late.txt").exists());
    assert_eq!(git(&w.root, &["log", "-1", "--format=%s", t.s("branch")]), "late");
    assert!(!open(&w, &t), "its space still left the sidebar");
    // the reply goes through afterwards and continues in that worktree
    w.script(json!({ "worker": [{ "files": { "m.txt": "m\n" }, "commit": "m", "note": "Did m." }] }));
    let said = sw::actions::talk::tell(&id, "one more thing", false).unwrap().msg;
    assert!(said.contains("starting it again"), "{said}");
    let again = settle(&id);
    assert_eq!(again.s("stage"), "approval", "{}", again.at("failure"));
    assert!(Path::new(again.s("worktree")).join("late.txt").exists());
}

#[test]
fn a_turn_started_in_the_agents_own_terminal_during_clean_up_keeps_its_terminal_open_and_its_worktree_in_place() {
    // the teardown stands in for you typing in the agent's terminal while clean-up runs: herdr says "working" from then on
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), repo_settings: Some(json!({ "workspace.teardown": "touch \"$HERDR_PROJECTS_HOME/../typed\"" })), ..Default::default() });
    let h = hooked(&w);
    { let (fake, typed) = (w.fake.clone(), w.base.join("typed")); *h.on.borrow_mut() = Some(Box::new(move |_| {
        if std::fs::remove_file(&typed).is_ok() { let mut st = fake.st.borrow_mut(); let panes: Vec<String> = st.arr("panes").iter().filter(|p| p.at("agent").is_object()).map(|p| p.t("pane_id")).collect(); for p in panes { set_agent(&mut st, &p, "working", false); } }
    })); }
    w.script(json!({ "worker": [{ "note": "Looked. Nothing to change." }] }));
    let id = w.add("Look");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert!(t.arr("kept")[0].as_str().unwrap().contains("its space is in use: a turn in its agent's terminal"), "{}", t.at("kept"));
    assert!(Path::new(t.s("worktree")).exists());
    assert!(!git(&w.root, &["branch", "--list", t.s("branch")]).is_empty());
    assert!(open(&w, &t), "not closed under its agent");
    assert!(w.pane_of(&t).at("agent").is_object());
}

#[test]
fn a_terminal_turn_that_starts_before_clean_up_and_ends_during_its_first_wait_still_keeps_the_terminal_a_trailing_status_does_not() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let h = hooked(&w);
    // clean-up waits for herdr's status (HERDR_PROJECTS_SETTLE_MS); the turn ends at its second look, during that wait
    unsafe { std::env::set_var("HERDR_PROJECTS_SETTLE_MS", "60") };
    let run = |n: i64, is_hooked: bool, event: bool| -> (Obj, bool) {
        w.script(json!({ "worker": [{ "files": { format!("f{n}.txt"): "x\n" }, "commit": format!("f{n}"), "note": "Did it." }] }));
        let id = w.add(&format!("Task {n}"));
        delegate(&id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
        let pane = t.at("link").t("pane");
        sw::store::tasks::update(&id, |c| { c.put("hooked", is_hooked); Ok(sw::store::tasks::Change::Write) }).unwrap();
        w.patch(|s| set_agent(s, &pane, "working", false));
        // the agent task is called done; herdr says its agent is working, and that ends while clean-up waits
        sw::store::tasks::update(&id, |c| { c.put("stage", "done"); Ok(sw::store::tasks::Change::Write) }).unwrap();
        let gets = Rc::new(Cell::new(0));
        { let (fake, id, pane, gets) = (w.fake.clone(), id.clone(), pane.clone(), gets.clone()); *h.on.borrow_mut() = Some(Box::new(move |a| {
            if a.len() > 2 && a[0] == "agent" && a[1] == "get" && a[2] == pane { gets.set(gets.get() + 1); if gets.get() == 2 {
                set_agent(&mut fake.st.borrow_mut(), &pane, "done", true);
                if event { sw::store::tasks::update(&id, |c| { let n = c.i("eventSeq") + 1; c.put("eventSeq", n); Ok(sw::store::tasks::Change::Write) }).unwrap(); }
            } }
        })); }
        sw::land::cleanup_job(&id, "merged");
        *h.on.borrow_mut() = None;
        let t = task(&id);
        let o = open(&w, &t);
        (t, o)
    };
    let kept = |t: &Obj| t.arr("kept").first().map(text).unwrap_or_default();
    let (t, o) = run(1, false, false); // no hook: a status that was "working" is a turn
    assert!(kept(&t).contains("its space is in use: a turn in its agent's terminal"), "{}", kept(&t)); assert!(o); assert!(Path::new(t.s("worktree")).exists());
    let (t, o) = run(2, true, true); // the hook reported the turn's end
    assert!(kept(&t).contains("its space is in use: a turn in its agent's terminal"), "{}", kept(&t)); assert!(o); assert!(Path::new(t.s("worktree")).exists());
    let (t, o) = run(3, true, false); // only herdr's status trailing the turn that ended the task
    assert!(kept(&t).contains("unmerged work"), "{}", kept(&t)); assert!(!o); assert!(Path::new(t.s("worktree")).exists());
    unsafe { std::env::set_var("HERDR_PROJECTS_SETTLE_MS", "0") };
}

#[test]
fn a_commit_between_clean_ups_last_look_and_its_removals_is_never_lost_it_stays_in_the_worktree_or_on_the_branch() {
    // the teardown marks clean-up's last look; a commit comes in at the `nth` herdr call `at` after it
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), repo_settings: Some(json!({ "workspace.teardown": "touch \"$HERDR_PROJECTS_HOME/../torn\"" })), ..Default::default() });
    let h = hooked(&w);
    // `act` other than "commit": your checkout switches to the task's branch ("checkout") or starts rebasing it
    // ("rebase"), or its worktree commits off the branch ("detach") instead, and a forced delete refuses it as
    // `git branch -D` does
    let run = |n: usize, at: &'static [&'static str], nth: usize, act: &'static str| -> (Obj, String) {
        w.script(json!({ "worker": [{ "note": "Looked. Nothing to change." }] }));
        let id = w.add(&format!("Look {n}"));
        let (made, seen): (Rc<RefCell<String>>, Rc<Cell<usize>>) = Default::default();
        { let (torn, root, id, made, seen) = (w.base.join("torn"), w.root.clone(), id.clone(), made.clone(), seen.clone()); *h.on.borrow_mut() = Some(Box::new(move |a| {
            if !torn.exists() || !made.borrow().is_empty() || a.len() < at.len() || a.iter().zip(at).any(|(x, y)| x != y) { return; }
            seen.set(seen.get() + 1); if seen.get() < nth { return; }
            // a commit on the task's branch, as one in its worktree makes (made in your checkout: the worktree may be gone)
            let b = format!("refs/heads/{}", task(&id).s("branch"));
            if act == "checkout" { git(&root, &["checkout", "-q", &task(&id).t("branch")]); *made.borrow_mut() = act.into(); return; }
            if act == "detach" { let wt = task(&id).t("worktree"); git(Path::new(&wt), &["checkout", "-q", "--detach"]); git(Path::new(&wt), &["commit", "-q", "--allow-empty", "-m", "off the branch"]); *made.borrow_mut() = git(Path::new(&wt), &["rev-parse", "HEAD"]); return; }
            if act == "rebase" { std::fs::create_dir_all(root.join(".git/rebase-merge")).unwrap(); std::fs::write(root.join(".git/rebase-merge/head-name"), format!("{b}\n")).unwrap(); *made.borrow_mut() = act.into(); return; }
            let tip = git(&root, &["rev-parse", &b]);
            let c = git(&root, &["commit-tree", &format!("{tip}^{{tree}}"), "-p", &tip, "-m", "late"]);
            git(&root, &["update-ref", &b, &c, &tip]);
            *made.borrow_mut() = c;
        })); }
        delegate(&id);
        let t = settle(&id);
        *h.on.borrow_mut() = None;
        let _ = std::fs::remove_file(w.base.join("torn"));
        let c = made.borrow().clone();
        assert!(!c.is_empty(), "no commit came in at {at:?}");
        assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
        assert!(!t.at("tidy").is_object(), "one attempt, so the call counted is the one after its last look");
        if act == "commit" { assert_eq!(git(&w.root, &["rev-parse", &format!("refs/heads/{}", t.s("branch"))]), c, "the late commit is the branch's tip"); }
        (t, c)
    };
    let kept = |t: &Obj| t.at("kept").to_string();
    // while what it left running is ended, right before the worktree goes: the worktree stays, with the commit
    let (t, c) = run(1, &["pane", "list"], 2, "commit");
    assert!(kept(&t).contains(&format!("{} (new work arrived during clean-up)", sw::store::marks::tilde(t.s("worktree")))), "{}", kept(&t));
    assert_eq!(git(Path::new(t.s("worktree")), &["rev-parse", "HEAD"]), c);
    // inside herdr's remove, after the last look (the gap the owner accepted on 2026-12-08: nothing holds the
    // worktree): it goes, and the branch keeps the commit
    let (t, _) = run(2, &["worktree", "remove"], 1, "commit");
    assert!(!Path::new(t.s("worktree")).exists());
    assert!(kept(&t).contains(&format!("branch {} (new work arrived during clean-up)", t.s("branch"))), "{}", kept(&t));
    // after the worktree went, right before the branch is deleted: the branch keeps it
    let (t, _) = run(3, &["workspace", "get"], 1, "commit");
    assert!(kept(&t).contains(&format!("branch {} (new work arrived during clean-up)", t.s("branch"))), "{}", kept(&t));
    // a branch checked out in your checkout by then is not deleted either
    let (t, _) = run(4, &["workspace", "get"], 1, "checkout");
    assert!(kept(&t).contains(&format!("branch {} (not merged yet)", t.s("branch"))), "{}", kept(&t));
    assert_eq!(git(&w.root, &["rev-parse", "--abbrev-ref", "HEAD"]), t.s("branch"));
    git(&w.root, &["checkout", "-q", "main"]);
    // nor one a rebase in your checkout is working on
    let (t, _) = run(5, &["workspace", "get"], 1, "rebase");
    assert!(kept(&t).contains(&format!("branch {} (not merged yet)", t.s("branch"))), "{}", kept(&t));
    std::fs::remove_dir_all(w.root.join(".git/rebase-merge")).unwrap();
    // a commit off the branch in its worktree (a detached HEAD) right before it goes: the worktree stays, with it
    let (t, c) = run(6, &["pane", "list"], 2, "detach");
    assert!(kept(&t).contains(&format!("{} (new work arrived during clean-up)", sw::store::marks::tilde(t.s("worktree")))), "{}", kept(&t));
    assert_eq!(git(Path::new(t.s("worktree")), &["rev-parse", "HEAD"]), c);
}

#[test]
fn a_forced_branch_delete_after_its_last_look_takes_only_the_tip_that_look_saw_and_never_one_in_use() {
    let w = world();
    let drop = |tip: &str| sw::land::branch_drop::drop_forced(&w.root, "late-x", tip);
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
    let drop = |t: &str| sw::land::branch_drop::drop_forced(&w.root, "late-y", t);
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
    let said = sw::land::branch_drop::drop_forced(&w.root, "late-z", &tip);
    for (k, _) in &set { unsafe { std::env::remove_var(k) }; }
    assert_eq!(said, Some("not merged yet"));
    assert_eq!(git(&w.root, &["rev-parse", "refs/heads/late-z"]), tip);
    assert!(w.base.join("theirs-ran").exists());
}
