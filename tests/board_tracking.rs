//! A direct seat's own work on the board (`herdr-projects track`, actions/track.rs): a row only once the work waits
//! for CI, goes to another seat or is left for later; one row per piece of work, whatever is sent twice or at once;
//! another's work never taken; a task the board's own agent works never tracked a second time.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use sw::json::*;

/// [real programs] The command line: one JSON object on its input, exit 1 with nothing done on a refusal.
mod cli;
/// What its row says, read after half an hour away, and what the board's own keys do to it (shown/tracking.rs).
mod rows;
/// The board's reply box on its question: the answer kept on the row, no coordinator told (update/answer.rs).
mod reply;
/// Its seat's end, a pane reused, a seat back after a cut, two seats that claim at once (flow/owner_seat.rs).
mod seats;

static OP: AtomicUsize = AtomicUsize::new(0);
/// A fresh operation id, as a caller keeps one before it sends.
pub fn op() -> String { format!("op-{}-{}", std::process::id(), OP.fetch_add(1, Ordering::SeqCst)) }
/// A seat as herdr would name it: this machine, the world's herdr, its agent and its conversation.
pub fn seat(n: &str) -> Result<Obj, String> {
    Ok(obj(json!({ "machine": sw::flow::owner_seat::machine(), "socket": sw::herdr::cli::current_socket(), "agent": "claude", "name": format!("seat-{n}"), "session": format!("sess-{n}"), "pane": format!("w1:p{n}"), "terminal": format!("term_{n}") })))
}
pub fn track(op: &str, input: Value, by: &Result<Obj, String>) -> sw::err::Res<Value> { sw::actions::track::run(op, &input, by).map(|(v, _)| v) }
pub fn ok(op: &str, input: Value, by: &Result<Obj, String>) -> Value { track(op, input.clone(), by).unwrap_or_else(|e| panic!("track {op} {input}: {}", e.msg)) }
pub fn refused(op: &str, input: Value, by: &Result<Obj, String>) -> String { match track(op, input.clone(), by) { Ok(v) => panic!("track {op} {input} went through: {v}"), Err(e) => e.msg } }
/// What `open` is sent for a CI wait, of a work key of its own.
pub fn waits(w: &World, key: &str) -> Value {
    json!({ "op": op(), "repo": w.root_str(), "key": key, "reason": "ci_wait", "title": "領収書の表示崩れを直す", "completed": "修正をPRに反映", "current": "WindowsのCI結果を確認中", "resumeWhen": "PR #24 の対象コミットのCIが終了" })
}
pub fn with(mut v: Value, extra: Value) -> Value { for (k, x) in extra.as_object().cloned().unwrap_or_default() { v[k] = x; } v }
/// Every task on the board, archived ones too.
pub fn all() -> Vec<Obj> { sw::store::tasks::list(sw::store::tasks::ListOpts { include_archived: true, ..Default::default() }) }

#[test]
fn a_short_talk_that_ends_in_its_seat_leaves_no_row() {
    let w = world();
    // A seat at work in herdr, done without waiting for anything: it never calls track, and nothing adds a row for it.
    w.patch(|s| s["panes"] = json!([{ "pane_id": "w1:p1", "workspace_id": "w1", "tab_id": "w1:t1", "terminal_id": "term_1", "cwd": w.root_str(), "agent": { "kind": "claude", "status": "done", "session": "sess-1" } }]));
    assert!(sw::flow::live::board(true).is_empty());
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert!(all().is_empty());
}

#[test]
fn the_same_issue_waiting_for_ci_twice_is_one_row() {
    let w = world();
    let a = seat("1");
    let issue = "https://github.com/example/app/issues/12";
    let first = ok("open", with(waits(&w, "receipt-display"), json!({ "issue": issue })), &a);
    assert_eq!((first.s("id"), first.i("revision")), ("proj/1", 1));
    // CI ran again: the same seat says so with a new op, no id at hand. The row it had is changed, not a second one made.
    let again = ok("open", with(waits(&w, "receipt-display-2"), json!({ "issue": "https://GitHub.com/Example/App/issues/12/", "current": "再実行したCIを確認中" })), &a);
    assert_eq!((again.s("id"), again.i("revision")), ("proj/1", 2));
    assert_eq!(all().len(), 1);
    let t = task("proj/1");
    assert_eq!((t.at("tracking").s("issue"), t.at("tracking").s("current")), (issue, "再実行したCIを確認中"));
    // Never the board's own: no link to a pane, no pull request to merge, no issue to close.
    assert!(!t.has("link") && !t.has("pr") && t.at("settings").at("merge.closes").is_null() && !t.has("worktree") && !t.has("branch"), "{t:?}");
}

#[test]
fn sent_again_after_its_answer_was_lost_it_is_still_one_row() {
    let w = world();
    let a = seat("1");
    let input = waits(&w, "receipt-display");
    let first = ok("open", input.clone(), &a);
    // The answer never came back: the same op is sent again, and gets the same answer, with nothing changed.
    let again = ok("open", input.clone(), &a);
    assert_eq!((again.s("id"), again.i("revision")), (first.s("id"), first.i("revision")));
    assert!(again.b("replayed"), "{again}");
    assert_eq!((all().len(), task("proj/1").at("tracking").i("revision")), (1, 1));
    // The same op with other words is a mistake of the caller's: refused, nothing written.
    let e = refused("open", with(input, json!({ "current": "別の作業" })), &a);
    assert!(e.contains("was sent before with other words"), "{e}");
    assert_eq!(task("proj/1").at("tracking").s("current"), "WindowsのCI結果を確認中");
}

#[test]
fn opened_at_once_from_many_threads_it_is_one_row() {
    let w = world();
    let a = seat("1");
    let inputs: Vec<Value> = (0..8).map(|_| waits(&w, "receipt-display")).collect();
    let got: Vec<sw::err::Res<Value>> = std::thread::scope(|sc| {
        let hs: Vec<_> = inputs.iter().map(|i| { let a = a.clone(); sc.spawn(move || track("open", i.clone(), &a)) }).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let ids: Vec<String> = got.iter().map(|r| r.as_ref().map(|v| v.t("id")).unwrap_or_else(|e| panic!("{}", e.msg))).collect();
    assert!(ids.iter().all(|i| i == "proj/1"), "{ids:?}");
    assert_eq!(all().len(), 1);
    assert_eq!(task("proj/1").at("tracking").i("revision"), 8);
    // Two seats at once on one piece of work: one holds it, the other is told whose it is.
    let b = seat("2");
    let (x, y) = std::thread::scope(|sc| { let (i, j) = (waits(&w, "other-work"), waits(&w, "other-work")); let (a, b) = (a.clone(), b.clone()); let h1 = sc.spawn(move || track("open", i, &a)); let h2 = sc.spawn(move || track("open", j, &b)); (h1.join().unwrap(), h2.join().unwrap()) });
    assert_eq!([x.is_ok(), y.is_ok()].iter().filter(|o| **o).count(), 1, "{:?} {:?}", x.as_ref().map_err(|e| &e.msg), y.as_ref().map_err(|e| &e.msg));
    assert!(x.err().or(y.err()).unwrap().msg.contains("track claim"));
    assert_eq!(all().len(), 2);
}

#[test]
fn other_work_is_another_row_even_under_the_same_title() {
    let w = world();
    let a = seat("1");
    let one = ok("open", waits(&w, "receipt-display"), &a);
    let two = ok("open", waits(&w, "receipt-print"), &a);
    assert_ne!(one.s("id"), two.s("id"));
    assert_eq!(all().len(), 2);
    // Two open rows that both match what is sent: neither is chosen until the id is given.
    sw::store::tasks::set("proj/2", json!({ "tracking": with(task("proj/2").at("tracking").clone(), json!({ "issue": "https://github.com/example/app/issues/9" })) })).unwrap();
    let both = with(waits(&w, "receipt-display"), json!({ "issue": "https://github.com/example/app/issues/9" }));
    let e = refused("open", both.clone(), &a);
    assert!(e.contains("proj/1") && e.contains("proj/2") && e.contains("\"id\""), "{e}");
    assert_eq!(all().len(), 2);
    // Sent again with the id it means: that row, and only what is its own. The other row keeps its Issue, this one its key.
    let one = ok("open", with(both.clone(), json!({ "op": op(), "id": "proj/1" })), &a);
    assert_eq!((one.s("id"), one.i("revision")), ("proj/1", 2));
    assert_eq!((task("proj/1").at("tracking").s("key"), task("proj/1").at("tracking").s("issue")), ("receipt-display", ""));
    let two = ok("open", with(both, json!({ "op": op(), "id": "proj/2" })), &a);
    assert_eq!((two.s("id"), task("proj/2").at("tracking").s("key"), task("proj/2").at("tracking").s("issue")), ("proj/2", "receipt-print", "https://github.com/example/app/issues/9"));
    // A row of the human's own, named by its id, takes the tracking, but not another row's key.
    let mine = w.add("手で足した行");
    let r = ok("open", with(waits(&w, "receipt-display"), json!({ "id": mine })), &a);
    assert_eq!((r.s("id"), r.i("revision")), (mine.as_str(), 1));
    assert_eq!((task(&mine).s("stage"), task(&mine).at("tracking").s("key")), ("progress", ""));
    assert_eq!(all().len(), 3);
}

#[test]
fn what_is_sent_is_checked_before_anything_is_written() {
    let w = world();
    let a = seat("1");
    for (bad, says) in [
        (json!({ "issue": "https://user:token@github.com/example/app/issues/12" }), "https://github.com/OWNER/REPO/issues/N"),
        (json!({ "issue": "https://evil.example/example/app/issues/12" }), "https://github.com/OWNER/REPO/issues/N"),
        (json!({ "issue": "https://github.com/example/app/pull/12" }), "https://github.com/OWNER/REPO/issues/N"),
        (json!({ "issue": "https://github.com/example/app/issues/12?token=x" }), "https://github.com/OWNER/REPO/issues/N"),
        (json!({ "reason": "lunch" }), "ci_wait, handoff or resume_later"),
        (json!({ "progress": { "confirmed": 2.5, "total": 5 } }), "whole numbers"),
        (json!({ "resume_when": "x" }), "does not take resume_when"),
        (json!({ "repo": "" }), "needs repo"),
        (json!({ "op": "" }), "needs op"),
    ] {
        let e = refused("open", with(waits(&w, "k"), bad.clone()), &a);
        assert!(e.contains(says), "{bad}: {e}");
    }
    // No repo named: never the folder it runs in (a chat seat's ~/chat), never a guessed one.
    let mut no_repo = waits(&w, "k"); no_repo.as_object_mut().unwrap().remove("repo");
    assert!(refused("open", no_repo, &a).contains("needs repo"));
    assert!(refused("open", with(waits(&w, "k"), json!({ "repo": "chat" })), &a).contains("not a repo the board knows"));
    // No seat herdr can name: nothing is opened in its name.
    assert!(refused("open", waits(&w, "k"), &Err("not in herdr".into())).contains("not in herdr"));
    assert!(all().is_empty());
}

#[test]
fn a_task_the_boards_own_agent_works_keeps_its_one_row() {
    let w = world();
    w.script(json!({ "worker": [step(1)] }));
    let id = w.add("Fix the receipt");
    delegate(&id);
    let t = settle(&id);
    // Its agent's land step runs `track open` from its own pane: the board tracks that task already.
    common::pilot::in_pane(&w, t.at("link").s("pane"));
    let (v, said) = sw::cli::tasks::command("track", &sw::cli::flags::parse(&["track".to_string(), "open".to_string()])).unwrap_or_else(|e| panic!("{}", e.msg));
    assert_eq!((v.s("id"), v.b("managed")), (id.as_str(), true), "{v}");
    assert!(said.contains("nothing was written"), "{said}");
    assert_eq!(all().len(), 1);
    assert!(!task(&id).has("tracking"));
    common::pilot::in_pane(&w, "");
    // Nor can a seat put tracking on it: its agent owns it.
    assert!(refused("open", with(waits(&w, "k"), json!({ "id": id })), &seat("1")).contains("its own agent"));
    assert!(sw::store::tasks::get(&id).unwrap().at("tracking").is_null());
    // Nor does its agent answer a seat's question for the human: refused, the question still open.
    let q = json!({ "ask": "どう進める?", "choices": [{ "label": "A", "result": "a" }, { "label": "B", "result": "b" }], "recommend": "A", "why": "w" });
    let asks = ok("open", with(waits(&w, "k2"), json!({ "question": q })), &seat("1")).t("id");
    common::pilot::in_pane(&w, t.at("link").s("pane"));
    let tell = sw::cli::tasks::command("tell", &sw::cli::flags::parse(&["tell".into(), asks.clone(), "A".into()]));
    common::pilot::in_pane(&w, "");
    assert!(tell.unwrap_err().msg.contains("an agent of the board's does not answer for them"));
    // Nor from another machine: its tell says who sends it, and an agent's, an autopilot turn's or an unknown one's is refused.
    let far = |extra: Value| sw::remote::door("do", &with(json!({ "action": "tell", "id": asks, "text": "A" }), extra)).map_err(|e| e.msg);
    assert!(far(json!({ "caller": { "agent": true } })).unwrap_err().contains("an agent of the board's does not answer"));
    assert!(far(json!({ "autopilot": true, "caller": {} })).unwrap_err().contains("an agent of the board's does not answer"));
    assert!(far(json!({ "caller": { "agent": false, "unknown": "herdr does not answer" } })).unwrap_err().contains("is not known"));
    assert!(task(&asks).at("tracking").at("question").is_object() && task(&asks).at("tracking").at("answer").is_null());
}

#[test]
fn an_update_holds_to_the_revision_it_read_and_to_its_seat() {
    let w = world();
    let (a, b) = (seat("1"), seat("2"));
    let id = ok("open", waits(&w, "k"), &a).t("id");
    let up = json!({ "op": op(), "id": id, "revision": 1, "current": "Linux の CI を確認中", "progress": { "confirmed": 3, "total": 5 } });
    assert_eq!(ok("update", up.clone(), &a).i("revision"), 2);
    // Sent again: the same answer, nothing changed. A late one at the revision before: refused.
    let again = ok("update", up, &a);
    assert_eq!((again.i("revision"), again.b("replayed")), (2, true));
    let e = refused("update", json!({ "op": op(), "id": id, "revision": 1, "current": "古い話" }), &a);
    assert!(e.contains("is at revision 2, not 1"), "{e}");
    // Another seat changes nothing on it, at any revision.
    let e = refused("update", json!({ "op": op(), "id": id, "revision": 2, "current": "横から" }), &b);
    assert!(e.contains("is held by claude seat-1 (w1:p1)") && e.contains("track claim"), "{e}");
    let t = task(&id);
    assert_eq!((t.at("tracking").s("current"), t.at("tracking").i("revision"), t.s("msg")), ("Linux の CI を確認中", 2, "Linux の CI を確認中"));
    // One op is one change of one kind: the same op sent as a claim is refused, not answered as the update was.
    let same = json!({ "op": "op-reused-001", "id": id, "revision": 2 });
    ok("update", same.clone(), &a);
    assert!(refused("claim", same, &a).contains("was sent before with other words (track update"));
    // Done holds to the 5 finish conditions the row had: dropping them, or the total, does not make it done.
    for p in [Value::Null, json!({ "confirmed": 3 }), json!({ "confirmed": 3, "total": 3 })] {
        assert!(refused("done", json!({ "op": op(), "id": id, "revision": 3, "completed": "済んだ", "progress": p }), &a).contains("of 5 finish conditions confirmed"), "{p}");
    }
    // `track answer`: never the seat that asked; the human's, outside any seat.
    ok("update", json!({ "op": op(), "id": id, "revision": 3, "question": { "ask": "どう進める?", "choices": [{ "label": "A", "result": "a" }, { "label": "B", "result": "b" }], "recommend": "A", "why": "w" } }), &a);
    assert!(refused("answer", json!({ "op": op(), "id": id, "revision": 4, "answer": "A" }), &a).contains("this is the seat that asked"));
    let r = ok("answer", json!({ "op": op(), "id": id, "revision": 4, "answer": "b" }), &Err("you".into()));
    assert_eq!((r.i("revision"), task(&id).at("tracking").at("answer").s("choice"), task(&id).at("tracking").at("answer").s("by")), (5, "B", "you"));
}

#[test]
fn an_old_open_sent_again_after_many_changes_sets_nothing_back() {
    let w = world();
    let a = seat("1");
    let first = waits(&w, "k");
    let id = ok("open", first.clone(), &a).t("id");
    let second = with(waits(&w, "k"), json!({ "current": "2回目のCI待ち" }));
    assert_eq!(ok("open", second.clone(), &a).i("revision"), 2);
    let ups: Vec<Value> = (0..17).map(|n| json!({ "op": op(), "id": id, "revision": 2 + n, "current": format!("確認 {n}"), "progress": { "confirmed": n % 5, "total": 5 } })).collect();
    for u in &ups { ok("update", u.clone(), &a); }
    let latest = task(&id).at("tracking").clone();
    assert_eq!(latest.i("revision"), 19);
    // Every open is known for good, however many changes came after it: its first answer, nothing set back.
    for (input, rev) in [(first.clone(), 1), (second, 2)] {
        let r = ok("open", input, &a);
        assert_eq!((r.s("id"), r.i("revision"), r.b("replayed")), (id.as_str(), rev, true));
    }
    // An update from that far back is refused for its revision: never applied twice.
    assert!(refused("update", ups[0].clone(), &a).contains("is at revision 19, not 2"));
    let now = task(&id).at("tracking").clone();
    assert_eq!((now.at("current"), now.at("progress"), now.i("revision")), (latest.at("current"), latest.at("progress"), 19));
    // Done, archived even: the first open sent again is still that row's, and makes none.
    ok("done", json!({ "op": op(), "id": id, "revision": 19, "completed": "全OSのCIが通った", "progress": { "confirmed": 5, "total": 5 } }), &a);
    sw::actions::archive::archive(&id).unwrap();
    assert_eq!(ok("open", first, &a).s("id"), id);
    assert_eq!(all().len(), 1);
}
