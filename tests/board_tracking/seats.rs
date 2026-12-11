//! Where a tracking row's seat is, as herdr lists it (flow/owner_seat.rs), and who may take the row on: its seat ended
//! while CI ran, a seat back in the same conversation after a cut, a pane reused by another conversation, two seats that
//! claim at once, a claim once CI is over. At every step one row, not done, and nothing sent to any seat.
use super::*;

/// Seat `n`'s pane in the world's herdr: its agent at work, in conversation `sess-<n>` (`session`: another one, or none).
pub fn sit(w: &World, n: &str, session: Option<&str>) {
    let s = session.map(String::from).unwrap_or_else(|| format!("sess-{n}"));
    let mut agent = json!({ "kind": "claude", "status": "working", "name": format!("seat-{n}") });
    if !s.is_empty() { agent["session"] = json!(s); }
    let pane = json!({ "pane_id": format!("w1:p{n}"), "workspace_id": "w1", "tab_id": "w1:t1", "terminal_id": format!("term_{n}"), "cwd": w.root_str(), "agent": agent });
    w.patch(|st| { let ps = st["panes"].as_array_mut().unwrap(); ps.retain(|p| p.s("pane_id") != pane.s("pane_id")); ps.push(pane); });
}
/// Its pane is left at its shell: the seat ended.
pub fn leave(w: &World, n: &str) { w.patch(|st| { for p in st["panes"].as_array_mut().unwrap() { if p.s("pane_id") == format!("w1:p{n}") { p["agent"] = Value::Null; } } }); }
/// Where the row's seat is, as the board shows the row now.
pub fn seen(id: &str) -> Value { row(id).at("trackingNow").clone() }
/// Every herdr call made but those that only read: a stop, a close, a message, a start, a worktree removed.
pub fn acted(w: &World) -> Vec<String> {
    calls(w).into_iter().filter(|c| !["agent list", "pane list", "agent get", "pane get", "pane process-info", "workspace list", "tab list"].iter().any(|r| c.starts_with(r))).collect()
}
fn one_row_not_done(id: &str) { assert_eq!(all().len(), 1); assert_ne!(task(id).s("stage"), "done"); }

#[test]
fn its_seat_ends_while_ci_runs_then_another_seat_claims_it_and_goes_on_in_the_same_row() {
    let w = world();
    let (a, b) = (seat("1"), seat("2"));
    sit(&w, "1", None);
    let id = ok("open", waits(&w, "k"), &a).t("id");
    assert_eq!(seen(&id), json!({ "state": "here", "pane": "w1:p1" }));
    // While it is there and offered nothing, no other seat takes it.
    sit(&w, "2", None);
    assert!(refused("claim", json!({ "op": op(), "id": id, "revision": 1 }), &b).contains("still there (pane w1:p1)"));
    leave(&w, "1");
    assert_eq!(seen(&id).s("state"), "gone");
    one_row_not_done(&id);
    let c = ok("claim", json!({ "op": op(), "id": id, "revision": 1 }), &b);
    assert_eq!((c.i("revision"), c.at("tracking").s("resumeWhen"), c.at("tracking").at("owner").s("name")), (2, "PR #24 の対象コミットのCIが終了", "seat-2"));
    assert_eq!(seen(&id), json!({ "state": "here", "pane": "w1:p2" }));
    ok("update", json!({ "op": op(), "id": id, "revision": 2, "current": "引き継いだCIを確認中" }), &b);
    // The seat before, late: it changes nothing, at the row's revision or not.
    assert!(refused("update", json!({ "op": op(), "id": id, "revision": 3, "current": "古い席" }), &a).contains("is held by claude seat-2 (w1:p2)"));
    one_row_not_done(&id);
    assert_eq!(task(&id).at("tracking").arr("handoffs").len(), 1);
    assert!(acted(&w).is_empty(), "{:?}", acted(&w));
}

#[test]
fn back_in_the_same_conversation_after_a_cut_it_is_the_same_seat() {
    let w = world();
    sit(&w, "1", None);
    let id = ok("open", waits(&w, "k"), &seat("1")).t("id");
    // Its pane went; the same conversation came back in another pane (another terminal, the same session).
    leave(&w, "1");
    sit(&w, "5", Some("sess-1"));
    w.patch(|st| { for p in st["panes"].as_array_mut().unwrap() { if p.s("pane_id") == "w1:p5" { p["agent"]["name"] = json!("seat-1"); } } });
    assert_eq!(seen(&id), json!({ "state": "here", "pane": "w1:p5" }));
    let mut back = seat("1").unwrap(); back.put("pane", "w1:p5"); back.put("terminal", "term_5");
    let r = ok("update", json!({ "op": op(), "id": id, "revision": 1, "current": "戻ってCIを確認中" }), &Ok(back));
    assert_eq!(r.i("revision"), 2);
    assert_eq!(task(&id).at("tracking").at("owner").s("pane"), "w1:p5");
    one_row_not_done(&id);
}

#[test]
fn a_pane_another_conversation_took_over_is_not_its_seat() {
    let w = world();
    sit(&w, "1", None);
    let id = ok("open", waits(&w, "k"), &seat("1")).t("id");
    // herdr gave the pane to another conversation: the row's seat is gone, and the newcomer is not it.
    sit(&w, "1", Some("sess-9"));
    assert_eq!(seen(&id).s("state"), "gone");
    let mut other = seat("1").unwrap(); other.put("session", "sess-9");
    assert!(refused("update", json!({ "op": op(), "id": id, "revision": 1, "current": "x" }), &Ok(other.clone())).contains("is held by"));
    // It may claim it as any seat may, now that the row's seat is gone: then it is its own.
    assert_eq!(ok("claim", json!({ "op": op(), "id": id, "revision": 1 }), &Ok(other)).i("revision"), 2);
    one_row_not_done(&id);
}

#[test]
fn not_known_is_not_gone_when_herdr_does_not_answer_or_does_not_name_the_conversation() {
    let w = world();
    sit(&w, "1", None);
    let id = ok("open", waits(&w, "k"), &seat("1")).t("id");
    sit(&w, "2", None);
    // herdr itself answers, but names no conversation in the row's pane: not taken for gone.
    sit(&w, "1", Some(""));
    assert_eq!(seen(&id).s("state"), "unknown", "{}", seen(&id));
    assert!(refused("claim", json!({ "op": op(), "id": id, "revision": 1 }), &seat("2")).contains("is not known"));
    // herdr does not answer at all: not known either, and nobody claims it.
    sit(&w, "1", None);
    w.patch(|st| st["paneListFails"] = json!(true));
    assert_eq!(seen(&id), json!({ "state": "unknown", "why": "herdr does not answer" }));
    assert!(refused("claim", json!({ "op": op(), "id": id, "revision": 1 }), &seat("2")).contains("herdr does not answer"));
    one_row_not_done(&id);
}

#[test]
fn two_seats_that_claim_at_once_one_gets_it_and_a_claim_after_ci_ended_goes_on() {
    let w = world();
    let (a, b, c) = (seat("1"), seat("2"), seat("3"));
    for n in ["1", "2", "3"] { sit(&w, n, None); }
    let id = ok("open", waits(&w, "k"), &a).t("id");
    let o = ok("offer", json!({ "op": op(), "id": id, "revision": 1, "completed": "修正をPRに反映、Windows CI 実行中", "resumeWhen": "PR #24 head 89a2c3e2 の Windows CI が終わったら", "to": "親の席" }), &a);
    assert_eq!(o.i("revision"), 2);
    assert_eq!(task(&id).at("tracking").at("offer").s("to"), "親の席");
    // Offered, its seat still holds it until a claim: its own updates go on.
    let got: Vec<bool> = [&b, &c].iter().map(|s| track("claim", json!({ "op": op(), "id": id, "revision": 2 }), s).is_ok()).collect();
    assert_eq!(got, vec![true, false]);
    assert!(refused("claim", json!({ "op": op(), "id": id, "revision": 2 }), &c).contains("is at revision 3, not 2"));
    assert_eq!(task(&id).at("tracking").at("owner").s("session"), "sess-2");
    // CI was over by then: the seat that has it says what it found and closes it, as done only when all is checked.
    assert!(refused("done", json!({ "op": op(), "id": id, "revision": 3, "completed": "CI成功", "progress": { "confirmed": 4, "total": 5 } }), &b).contains("4 of 5"));
    ok("done", json!({ "op": op(), "id": id, "revision": 3, "completed": "CI成功を確認してマージ済み", "progress": { "confirmed": 5, "total": 5 } }), &b);
    assert_eq!((task(&id).s("stage"), all().len()), ("done", 1));
    assert!(refused("update", json!({ "op": op(), "id": id, "revision": 4, "current": "x" }), &b).contains("is done"));
    assert!(acted(&w).is_empty(), "{:?}", acted(&w));
}
