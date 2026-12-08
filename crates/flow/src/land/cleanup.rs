//! Remove a task's herdr workspace, worktree and branch. Returns what was kept (and why), so no work is ever lost: a
//! checkout with unsaved files is never forced. Only things the board created are closed. The space leaves herdr's
//! sidebar either way: a kept checkout stays on disk, and a reply reopens it. Clean-up takes a while (teardown), and
//! the agent's terminal is open until its end: whatever it was looked at is looked at again right before anything is
//! removed. A clean-up put off because the space was in use says so (`retry`), and the housekeeping pass tries again;
//! `since` is what the attempt before saw, so nothing that happened in between is missed. What keeps it in use is said
//! in words (in_use.rs).
use crate::agents::installed::read_turn_of;
use crate::clock::now;
use crate::flow;
use crate::herdr::api::read_screen;
use crate::herdr::cli::{args, current_socket, same_socket, socket_exists};
use crate::herdr::Herdr;
use crate::json::*;
use super::in_use::{self, InUse, Why};
use crate::leftovers::ends::Ended;
use crate::runner::{claim, release, sh};
use crate::store::marks::tilde;
use crate::store::repos::{cwd_of, folder_of, git_out};
use crate::store::settings::lookup::setting;
use crate::store::settings::values::command_of;
use crate::store::tasks::{get, update_wait, Change, Task};
use std::cell::{Cell, RefCell};
use std::path::Path;

/// What a clean-up kept, what it ended right before the worktree went and what still runs (`ends`), and, when it was
/// put off, what it saw for the next try.
#[derive(Default, Debug)]
pub struct Cleanup { pub kept: Vec<String>, pub ends: Ended, pub in_use: Vec<String>, pub retry: bool, pub turn: bool, pub comp: Value, pub tip: String, pub still: Value, pub event_seq: i64 }
pub struct Opts<'a> { pub delete_branch: &'a str, pub keep_unmerged: bool, pub still: Option<&'a dyn Fn() -> bool>, pub since: Option<Value>, pub first: Option<String> }
pub fn cleanup(t: &Task, delete_branch: &str) -> Cleanup { cleanup_with(t, Opts { delete_branch, keep_unmerged: false, still: None, since: None, first: None }) }
fn still_ms() -> i64 { std::env::var("HERDR_PROJECTS_STILL_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(120000) }
fn settle_ms() -> i64 { std::env::var("HERDR_PROJECTS_SETTLE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(5000) }
#[derive(Clone, Copy)]
struct AgentNow { busy: bool, unknown: bool, why: Why }
pub fn cleanup_with(t: &Task, o: Opts) -> Cleanup {
    let root = folder_of(t.s("id"));
    let link = t.at("link");
    let sock = link.t("socket");
    // After a task ended its own herdr session is asked, whichever session this runs in. A delete acts in this one only.
    let api = if !sock.is_empty() && (o.still.is_some() || same_socket(&sock, &current_socket())) && socket_exists(&sock) { Some(Herdr::new(Some(sock.clone()))) } else { None };
    let (mut ws, mut unknown) = (None::<Value>, false); // a space herdr did not answer for is not "closed already"
    if let (Some(api), true) = (&api, link.b("workspace")) {
        match api.call(args(&["workspace", "get", link.s("workspace")])) { Ok(r) => ws = Some(r.at("workspace").clone()).filter(|w| w.is_object()), Err(e) => unknown = !e.code.contains("not_found") }
    }
    let still = o.still.is_some();
    // False when herdr did not close it (a timeout): then it is still in the sidebar, and that is tried again.
    let close_space = || -> bool {
        if crate::hosted::is(t) { if let Some(api) = &api { crate::hosted::close_tabs(api, t); } return true; } // a space of yours: only its own tabs
        let (Some(w), true, Some(api)) = (&ws, link.b("ownsWorkspace"), &api) else { return true };
        match api.workspace_close(w.s("workspace_id")) { Ok(_) => true, Err(e) => e.code.contains("not_found") || !still }
    };
    let quiet: RefCell<Value> = RefCell::new(o.since.as_ref().map(|s| s.at("still").clone()).unwrap_or(Value::Null));
    let seen: RefCell<Value> = RefCell::new(o.since.as_ref().map(|s| s.at("comp").clone()).unwrap_or(Value::Null));
    let turn = Cell::new(false);
    let tip_of = || if t.b("branch") { git_out(&root, &["rev-parse", "--verify", &format!("refs/heads/{}", t.s("branch"))]).unwrap_or_default() } else { String::new() };
    let tip = match (&o.since, &o.first) { (Some(s), _) => s.t("tip"), (None, Some(f)) => f.clone(), (None, None) => tip_of() }; // what is safe to delete is what the first look saw
    let held: RefCell<InUse> = RefCell::default(); // what kept it in use at the last look
    let later = |kept: Vec<String>| Cleanup { kept, ends: Ended::default(), in_use: held.borrow().all(), retry: true, turn: turn.get(), comp: seen.borrow().clone(), tip: tip.clone(), still: quiet.borrow().clone(), event_seq: get(t.s("id")).map(|c| c.i("eventSeq")).unwrap_or(0) };
    // An agent herdr cannot place (status "unknown"): its screen must have stood still from one attempt to a later
    // one, its saved conversation end in a finished turn, and nothing run under it.
    let at_rest = |a: &Value| -> Result<(), Why> {
        let Some(api) = &api else { return Err(Why::Unsure) };
        let screen = read_screen(api, link.s("pane"), Some(a.s("agent_status")), 120);
        if screen.trim().is_empty() { return Err(Why::Blank); }
        let sig = format!("{}|{}", text(a.at("state_change_seq")), sha1_smol::Sha1::from(screen.as_bytes()).digest());
        let at = { let q = quiet.borrow(); if q.s("sig") == sig { q.i("at") } else { now() } };
        *quiet.borrow_mut() = json!({ "sig": sig, "at": at });
        if o.since.as_ref().map(|s| s.at("still").s("sig") != sig).unwrap_or(true) || now() - at < still_ms() { return Err(Why::Moving); }
        if let Some(turn) = read_turn_of(t.s("agent"), t.so("transcript").map(Path::new), t.s("session"), &cwd_of(t), false) { if !(turn.finished || !turn.error.is_empty() || turn.interrupted) { return Err(Why::TurnOpen); } }
        if api.pane_childless(link.s("pane"), a.s("agent")) { Ok(()) } else { Err(Why::Beside) } // a command it left running in the background would go down with the space
    };
    // After a task ended (`still`): herdr is asked directly: an agent at work in the pane, or a turn of it that ended
    // since, is a turn you started in its terminal. What herdr cannot tell counts as busy.
    let agent_now = || -> Option<AgentNow> {
        let (true, Some(api), true) = (still, &api, link.b("pane")) else { return None };
        match api.agent_get(link.s("pane")) {
            Ok(Some(a)) => {
                *seen.borrow_mut() = crate::herdr::turns::completion(&a);
                let st = a.s("agent_status");
                let busy = st == "working" || st == "blocked";
                let (unknown, why) = if st == "idle" || st == "done" { (!api.pane_childless(link.s("pane"), a.s("agent")), Why::Beside) } else if busy { (false, Why::Turn) } else { at_rest(&a).err().map(|w| (true, w)).unwrap_or((false, Why::Turn)) };
                Some(AgentNow { busy, unknown, why })
            }
            Ok(None) => { *seen.borrow_mut() = Value::Null; None }
            Err(_) => { *seen.borrow_mut() = o.since.as_ref().map(|s| s.at("comp").clone()).unwrap_or(Value::Null); Some(AgentNow { busy: true, unknown: true, why: Why::NoAnswer }) }
        }
    };
    let comp_now = || seen.borrow().clone();
    // The space is closed whole: a pane of yours in it with something running keeps it open as well.
    let others_busy = || -> Option<InUse> {
        if still && unknown { return Some(in_use::space_unanswered()); }
        let (true, Some(w), Some(api)) = (still, &ws, &api) else { return None };
        match api.panes(Some(w.s("workspace_id"))) {
            Ok(ps) => ps.iter().filter(|p| (!crate::hosted::is(t) || crate::hosted::in_tabs(t, p)) && p.s("pane_id") != link.at("reviewer").s("pane")).find_map(|p| { let own = p.s("pane_id") == link.s("pane"); let a = api.agent_get(p.s("pane_id")).ok().flatten(); if own && a.is_some() { None } else if a.is_some() || !api.pane_idle(p.s("pane_id")) { Some(in_use::other(api, p.s("pane_id"), a.is_some())) } else { None } }),
            Err(_) => Some(in_use::space_unanswered()),
        }
    };
    // Turn-end events the agent's own hook filed since clean-up began.
    let events = || if still { get(t.s("id")).map(|c| c.i("eventSeq")).unwrap_or(0) - o.since.as_ref().map(|s| s.i("eventSeq")).unwrap_or(t.i("eventSeq")) } else { 0 };
    let mut agent = agent_now();
    let mut since_comp: Option<Value> = o.since.as_ref().map(|s| s.at("comp").clone());
    // herdr's status can trail the turn that just ended: give it a moment before believing "working".
    let mut reused = false;
    if o.since.is_some() {
        reused = agent.map(|a| !a.unknown && (a.busy || (since_comp.as_ref().map(|c| !c.is_null()).unwrap_or(false) && comp_now() != *since_comp.as_ref().unwrap()))).unwrap_or(false);
        if let Some(a) = agent { if !a.unknown && since_comp.as_ref().map(|c| c.is_null()).unwrap_or(true) { since_comp = Some(comp_now()); } }
    } else if agent.map(|a| a.busy || a.unknown).unwrap_or(false) {
        let until = now() + settle_ms();
        while agent.map(|a| a.busy || a.unknown).unwrap_or(false) && now() < until { std::thread::sleep(std::time::Duration::from_millis((settle_ms() / 6).clamp(1, 500) as u64)); agent = agent_now(); }
        reused = !agent.map(|a| a.unknown).unwrap_or(false) && (agent.map(|a| a.busy).unwrap_or(false) || !t.b("hooked") || events() > 0);
    }
    let base = if o.since.is_some() { since_comp.clone() } else if agent.is_some() { Some(comp_now()) } else { None };
    // What keeps the space in use, if anything; it is also kept for the line of a clean-up put off (`held`).
    let in_use = || -> bool {
        let pane = |w: Why| in_use::agent(w, api.as_ref(), link.s("pane"));
        let found = (|| {
            if reused || events() > 0 { turn.set(true); return Some(pane(Why::Turn)); }
            let a = agent_now();
            if let Some(x) = a { if !x.unknown && (x.busy || (o.since.is_none() && agent.is_none()) || base.as_ref().map(|b| comp_now() != *b).unwrap_or(false)) { turn.set(true); return Some(pane(Why::Turn)); } }
            if let Some(x) = a.filter(|x| x.unknown).or(agent.filter(|x| x.unknown)) { return Some(pane(x.why)); }
            others_busy()
        })();
        if let Some(f) = &found { *held.borrow_mut() = f.clone(); }
        found.is_some()
    };
    let keep = |why: String| -> Cleanup { let open = in_use() || !close_space(); if let Some(api) = &api { flow::spaces::close_repo_space(api, &root); } if open { later(vec![why]) } else { Cleanup { kept: vec![why], ..Default::default() } } };
    let used = || later(vec![format!("{} ({})", tilde(&cwd_of(t).display().to_string()), held.borrow().line(t.s("id")))]);
    let stuck = || later(vec![format!("{} (herdr did not close its space)", tilde(&cwd_of(t).display().to_string()))]);
    // Its session is not there to ask (herdr is down, or gone): whether its agent works is unknown: nothing is touched.
    if still && api.is_none() && !sock.is_empty() && (link.b("pane") || link.b("workspace")) { return later(vec![format!("{} (its herdr session cannot be reached)", tilde(&cwd_of(t).display().to_string()))]); }
    if in_use() { return used(); }
    let moved = || tip_of() != tip || o.still.map(|f| !f()).unwrap_or(false);
    // Nothing on the branch that your checkout or the commit it started from does not already have.
    let landed = || tip.is_empty() || ["HEAD", t.s("baseSha"), t.s("from")].iter().filter(|r| !r.is_empty()).any(|r| git_out(&root, &["merge-base", "--is-ancestor", &tip, r]).is_ok());
    let spent = o.keep_unmerged && t.b("branch") && landed();
    let wt = t.s("worktree");
    let wt_short = tilde(wt);
    // Work merged outside the board: its worktree's HEAD was seen on main (finish/landed.rs). One that is another
    // commit since (its teardown's, the agent's) is kept, as a branch that moved is. No other task's.
    let unheld = || t.b("mergedOutside") && git_out(Path::new(wt), &["rev-parse", "--verify", "-q", "HEAD"]).ok().as_deref() != Some(t.s("mergedOutside"));
    // Its own HEAD, as first seen: a commit off the branch (a detached HEAD) or a rebase or bisect under way keeps it too.
    let head = |w: &str| git_out(Path::new(w), &["rev-parse", "--verify", "-q", "HEAD"]).unwrap_or_default();
    let head0 = head(wt);
    let late = || moved() || unheld() || head(wt) != head0 || git_out(Path::new(wt), &["rev-parse", "--absolute-git-dir"]).map(|d| mid_op(&[d.into()], "")).unwrap_or(true);
    let arrived = || format!("{wt_short} (new work arrived during clean-up)");
    let mut ends = Ended::default();
    if !wt.is_empty() && Path::new(wt).exists() {
        if t.at("plan").b("locked") { crate::plan::lock::unlock(t); } // read-only while its plan waited: a worktree that cannot be written cannot be removed
        if !flow::git::dirty(Path::new(wt)).is_empty() { return keep(format!("{wt_short} (uncommitted changes)")); }
        if late() { return keep(arrived()); }
        if o.keep_unmerged && t.b("branch") && !spent { return keep(format!("{wt_short} (unmerged work on {})", t.s("branch"))); }
        let teardown = command_of(&setting("workspace.teardown", Some(t)));
        if !teardown.is_empty() {
            let env = vec![("HERDR_PROJECTS_ID".to_string(), t.t("id")), ("HERDR_PROJECTS_WORKTREE".into(), wt.into()), ("HERDR_PROJECTS_REPO".into(), root.display().to_string())];
            sh(&teardown, Path::new(wt), &env, 5.0, None, None);
        }
        if in_use() { return used(); }
        if !flow::git::dirty(Path::new(wt)).is_empty() { return keep(format!("{wt_short} (uncommitted changes)")); }
        if late() { return keep(arrived()); }
        ends = super::cleanup_ends::before_removal(t); // what it left running from its folders goes first
        // Ending that takes a while: one more look after it. A worktree goes with no compare in git, so the last look for
        // new work is right before the call that removes it (false: kept). A commit after that is still on the branch.
        if !flow::git::dirty(Path::new(wt)).is_empty() { return Cleanup { ends, ..keep(format!("{wt_short} (uncommitted changes)")) }; }
        let removed = (|| -> crate::err::Res<bool> {
            match (&api, link.b("ownsWorkspace")) {
                (Some(api), true) => {
                    // `herdr worktree remove` also closes its workspace. If the human closed the workspace, reopen it first.
                    let reopen = !matches!(&ws, Some(w) if w.at("worktree").s("checkout_path") == wt);
                    let target = if reopen { flow::spaces::opening_worktree(api, &root, || api.worktree_open(&root.display().to_string(), wt, ""))?.at("workspace").t("workspace_id") } else { ws.as_ref().map(|w| w.t("workspace_id")).unwrap_or_default() };
                    if late() { if reopen { let _ = api.workspace_close(&target); } return Ok(false); }
                    api.worktree_remove(&target, false)?;
                }
                _ => { close_space(); if late() { return Ok(false); } git_out(&root, &["worktree", "remove", wt])?; }
            }
            Ok(true)
        })();
        if let Ok(false) = removed { return Cleanup { ends, ..keep(arrived()) }; }
        if let Err(e) = removed { if Path::new(wt).exists() && late() { return Cleanup { ends, ..keep(arrived()) }; } if git_out(&root, &["worktree", "remove", wt]).is_err() { return Cleanup { ends, ..keep(format!("{wt_short} ({})", e.msg.lines().next().unwrap_or("could not be removed"))) }; } }
        let _ = git_out(&root, &["worktree", "prune"]);
        // git removed the checkout, herdr did not: its space is still there, or herdr does not say.
        if let (Some(api), true, true) = (&api, link.b("ownsWorkspace"), link.b("workspace")) {
            let there = match api.call(args(&["workspace", "get", link.s("workspace")])) { Ok(_) => true, Err(e) if e.code.contains("not_found") => false, Err(_) => { if still { return Cleanup { ends, ..stuck() }; } true } };
            if there && !close_space() { return Cleanup { ends, ..stuck() }; }
        }
    } else if in_use() { return used(); } else if !close_space() { return stuck(); }
    if let Some(api) = &api { flow::spaces::close_repo_space(api, &root); }
    let mut kept = vec![];
    let (b, r) = (t.s("branch"), format!("refs/heads/{}", t.s("branch")));
    let (moved_on, unmerged) = (format!("branch {b} (new work arrived during clean-up)"), format!("branch {b} (not merged yet)"));
    if !t.b("branch") {}
    else if (o.delete_branch == "always" || spent) && tip.chars().any(|c| c != '0') { // all zeros would be no compare at all
        // Forced, so only while it still is the tip first seen: git compares as it deletes, and a commit since keeps it.
        // As `git branch -D`: never one checked out, rebased or bisected in any worktree (an error counts as one), and
        // its settings go with it.
        let common = || git_out(&root, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).map(std::path::PathBuf::from);
        let busy = || common().map(|c| mid_op(&std::iter::once(c.clone()).chain(std::fs::read_dir(c.join("worktrees")).into_iter().flatten().flatten().map(|e| e.path())).collect::<Vec<_>>(), b)).unwrap_or(true);
        let held = || busy() || git_out(&root, &["worktree", "list", "--porcelain"]).map(|l| l.lines().any(|l| l == format!("branch {r}"))).unwrap_or(true);
        if held() { kept.push(if tip_of() != tip { moved_on } else { unmerged }); }
        else if git_out(&root, &["update-ref", "--no-deref", "-d", &r, &tip]).is_err() { kept.push(moved_on); }
        // Checked out or rebased in the moment between that look and the delete: it comes back as it was. After the delete
        // nothing can check it out any more.
        else if held() { let _ = git_out(&root, &["update-ref", &r, &tip, ""]); kept.push(unmerged); }
        else { let _ = git_out(&root, &["config", "--remove-section", &format!("branch.{b}")]); }
    }
    else if tip_of() != tip { kept.push(moved_on); }
    // Not forced: `-d` itself refuses what is not merged, as the tip stands when it deletes.
    else if git_out(&root, &["rev-parse", "--verify", &r]).is_ok() && git_out(&root, &["branch", "-d", b]).is_err() { kept.push(unmerged); }
    Cleanup { kept, ends, ..Default::default() }
}
/// A rebase or a bisect under way in one of these git folders: of `branch`, or of anything when it is empty.
fn mid_op(dirs: &[std::path::PathBuf], branch: &str) -> bool {
    let ours = |l: &str| branch.is_empty() || l.trim() == branch || l.trim() == format!("refs/heads/{branch}");
    dirs.iter().any(|d| ["rebase-merge/head-name", "rebase-merge/update-refs", "rebase-apply/head-name", "BISECT_START"].iter().any(|f| std::fs::read_to_string(d.join(f)).is_ok_and(|s| s.lines().any(ours))))
}
/// After landing: remove the leftovers when that is safe, and say where they are when it is not. A task that ended with
/// nothing to land is tidied the same way, only its branch is deleted just when git calls it merged.
pub fn tidy(id: &str, delete_branch: &str) { tidy_with(id, delete_branch, false) }
/// `held`: run also a clean-up that waits for you (`held_for_you`).
fn tidy_with(id: &str, delete_branch: &str, held: bool) {
    let Some(t) = get(id) else { return };
    if t.b("archivedAt") { return; }
    // Kept as it is (`workspace.cleanup` off): its temporary files go all the same, as far as its open agent lets them.
    if setting("workspace.cleanup", Some(&t)) != json!(true) && !crate::actions::close::closing(&t) {
        let n = if t.s("stage") == "done" { crate::leftovers::sweep::free_ended(&t) } else { 0 };
        if !crate::leftovers::said(n).is_empty() { let _ = update_wait(id, 10000, |c| { if c.s("stage") != "done" { return Ok(Change::Keep); } let m = crate::leftovers::with_said(c.s("msg"), n); c.put("msg", m); Ok(Change::Write) }); }
        return;
    }
    if held_for_you(&t) && !held { return; }
    // The task as it ended: a turn started since (typed in the agent's own terminal) means it is no longer over.
    let armed = t.at("armedAt").clone();
    let same = move |c: &Task| c.s("stage") == "done" && !c.b("archivedAt") && *c.at("armedAt") == armed;
    let prev = if t.at("tidy").is_object() && !t.at("tidy").b("fresh") { Some(t.at("tidy").clone()) } else { None };
    if !t.at("tidy").is_object() { let _ = update_wait(id, 10000, |c| { if !same(c) || c.at("tidy").is_object() { return Ok(Change::Keep); } let m = flow::spaces::tidy_mark(c, delete_branch, ""); c.put("tidy", m.unwrap_or(Value::Null)); Ok(Change::Write) }); }
    // A record-only closeout first, when it is on (closeout.rs): until it is through nothing is closed.
    let g = super::closeout::gate(&t);
    if g != super::closeout::Gate::Go { super::closeout::hold(id, &same, &g); return; }
    let Some(t) = super::closeout::through(id) else { return };
    let still = || get(id).map(|c| same(&c)).unwrap_or(false);
    let first = if t.at("tidy").b("fresh") { Some(t.at("tidy").t("tip")) } else { None };
    let kept = cleanup_with(&t, Opts { delete_branch, keep_unmerged: delete_branch != "always", still: Some(&still), since: prev.clone(), first });
    // Its temporary files go once its agent has (a kept worktree stays): docs/disk-space.md.
    let freed = if kept.retry { 0 } else { crate::leftovers::sweep::free_ended(&t) };
    // After a closeout, its pane counts as closed once herdr says there is no such pane (closeout.rs).
    let gone = (t.at("closeout").s("phase") == "agent_exited" && !kept.retry && kept.kept.is_empty()).then(|| if super::closeout::pane_gone(&flow::task::h(&t), t.at("link").s("pane")) == Some(true) { "pane_closed".to_string() } else { "agent_exited".to_string() });
    let mut left = false;
    let _ = update_wait(id, 10000, |t| {
        if !same(t) { return Ok(Change::Keep); }
        let msg = prev.as_ref().filter(|p| p.has("msg")).map(|p| p.t("msg")).unwrap_or_else(|| t.t("msg"));
        // In use: tried again by the housekeeping pass, and after a turn of the agent only once it has been quiet a while.
        // What kept it in use, every thing, is kept with it for `details`.
        let quiet_from = if kept.turn { now() } else { prev.as_ref().map(|p| p.i("quietFrom")).unwrap_or(0) };
        // What it ended right before the worktree went, and what still runs for you to end (`stillRunning`, never `kept`).
        let ends = if kept.ends.is_empty() { prev.as_ref().map(|p| p.t("ends")).unwrap_or_default() } else { kept.ends.said() };
        if !kept.ends.left.is_empty() { t.put("stillRunning", kept.ends.left.clone()); }
        t.put("tidy", if kept.retry { json!({ "deleteBranch": delete_branch, "tip": kept.tip, "comp": kept.comp, "still": if kept.still.is_null() { Value::Null } else { kept.still.clone() }, "eventSeq": kept.event_seq, "quietFrom": quiet_from, "msg": msg, "inUse": kept.in_use, "ends": ends }) } else { Value::Null });
        if !kept.kept.is_empty() { t.put("kept", kept.kept.clone()); } else {
            flow::task::clear_notes(t); left = true; t.del("kept"); t.put("worktree", Value::Null); t.put("cleaned", now()); if let Some(p) = &gone { t.obj_mut("closeout").put("phase", p.as_str()); }
            let s = t.at("link").at("socket").clone(); t.put("link", json!({ "socket": s }));
        }
        let end = if msg.ends_with('.') { "" } else { "." };
        let line = if kept.kept.is_empty() { msg.clone() } else { format!("{msg}{end} Kept: {}", kept.kept.join(", ")) };
        t.put("msg", crate::leftovers::with_said(&crate::leftovers::then_say(&line, &ends), freed));
        Ok(Change::Write)
    });
    if left && !t.arr("attempts").is_empty() {
        let more = crate::attempts::adopt::discard_all(id);
        if !more.is_empty() { let _ = update_wait(id, 10000, |t| { let mut k = strings(t.at("kept")); k.extend(more.clone()); t.put("kept", k); let m = t.t("msg"); t.put("msg", format!("{m}{} Kept: {}", if m.ends_with('.') { "" } else { "." }, more.join(", "))); Ok(Change::Write) }); }
    }
}
/// A done task whose closing note leaves you something (store/left_for_human.rs) keeps its space, and with it its entry
/// in herdr's sidebar, until you archive it: its clean-up waits for that (docs/left-for-human.md).
/// Once you archived it while its closeout was still under way (`archiveAfterTidy`), it waits for you no more: the
/// housekeeping pass carries its clean-up on and then archives it.
pub fn held_for_you(t: &Task) -> bool { t.s("stage") == "done" && t.b(crate::store::left_for_human::FIELD) && !t.b("archiveAfterTidy") }
/// You archive it: the clean-up that waited for you runs first, under its runner marker as any clean-up does. True
/// while the record-only closeout it began still waits for the agent (closeout.rs): its space is not to close yet.
pub fn cleanup_held(id: &str) -> bool {
    let Some(t) = get(id) else { return false };
    if !held_for_you(&t) || !t.at("tidy").is_object() { return false; }
    let Ok(Some(_)) = claim(id, "cleanup", |_| {}) else { return false };
    tidy_with(id, &t.at("tidy").t("deleteBranch"), true);
    release(id, false);
    get(id).is_some_and(|c| c.at("tidy").is_object() && c.at("closeout").has("was"))
}
/// Closing by your ask (actions/close.rs): its clean-up, the closeout first, once now, under its runner marker.
pub fn tidy_now(id: &str) {
    let Ok(Some(t)) = claim(id, "cleanup", |_| {}) else { return };
    tidy_with(id, &t.at("tidy").t("deleteBranch"), true);
    release(id, false);
}
/// Clean-up holds a runner marker like every other long step, so archive answers "busy" until it has ended.
pub fn cleanup_job(id: &str, delete_branch: &str) {
    let Ok(Some(t)) = claim(id, "cleanup", |_| {}) else { return };
    if t.s("stage") == "done" { tidy(id, delete_branch); }
    release(id, false);
}
