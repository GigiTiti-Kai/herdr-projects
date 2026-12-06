//! A done task that leaves you nothing, whose own pane is still open with its agent at rest or gone from it: under its
//! own heading, ready to close, before `to do`; herdr's sidebar says so; its group, its state and `archive --done` stay
//! those of done. A turn in its pane, its pane closed, or archiving it, and it is done as ever (shown/ready_to_close.rs).
use crate::common;
use common::board::{open, web};
use common::*;
use serde_json::json;
use sw::json::*;
use sw::shown::ongoing::section_of;
use sw::shown::ready_to_close::READY_TO_CLOSE;
use sw::shown::states::{as_row, group_of, standing};

fn section(id: &str) -> &'static str { section_of(&row(id), sw::clock::now()) }

#[test]
fn a_done_task_whose_pane_is_still_open_is_ready_to_close_until_its_pane_closes() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "workspace.cleanup": false }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Merged.\n\n## Waiting for the human\nnone（記録は PR に残した）\n" }] }));
    let id = to_approval(&w, "Ship it");
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert!(!t.has("leftForHuman"), "a none with its why in brackets leaves nothing: {t:?}");
    let r = row(&id);
    assert_eq!((section(&id), group_of(&r), r.s("state")), (READY_TO_CLOSE, "done", "done"), "{r:?}");
    assert_eq!(standing(&r), READY_TO_CLOSE);
    // herdr's sidebar says it on row 2, and archiving every done task takes it with them.
    assert_eq!(sw::flow::sidebar_entry::entry_of(&r, "", sw::clock::now()).place, READY_TO_CLOSE);
    assert_eq!(sw::actions::archive_done::left_why(&as_row(&r)), "");
    // On the board: its own heading, after working and before to do and done.
    w.add("Not begun");
    let mut s = open(&w.root, 40);
    let text = s.screen(120).join("\n");
    let at = |p: &str| text.lines().position(|l| l.contains(p)).unwrap_or_else(|| panic!("{p}: {text}"));
    assert!(at(&format!("▾ {READY_TO_CLOSE}")) < at("] Ship it") && at("] Ship it") < at("▾ to do"), "{text}");
    let page = web(&w, "board", json!({}));
    let g = page.at("list").arr("groups").iter().find(|g| g.s("name") == READY_TO_CLOSE).cloned().unwrap_or_else(|| panic!("{page}"));
    assert_eq!((g.s("color"), g.arr("rows").len()), ("teal", 1));
    // A turn under way in its pane: not to be closed now, so done as ever; at rest again, ready to close again.
    let pane = task(&id).at("link").t("pane");
    set_status(&w, &pane, "working");
    assert_eq!(section(&id), "done");
    set_status(&w, &pane, "idle");
    assert_eq!(section(&id), READY_TO_CLOSE);
    // Its pane closed (its agent exited and you closed it): done.
    w.patch(|s| { s["panes"].as_array_mut().unwrap().retain(|p| p.s("pane_id") != pane); });
    assert_eq!(section(&id), "done");
}

#[test]
fn only_a_done_task_with_nothing_left_and_a_pane_open_at_rest_is_ready_to_close() {
    let now = sw::clock::now();
    let at = |v: serde_json::Value| section_of(&obj(v), now);
    let open = json!({ "status": "idle", "agent": { "agent_status": "idle" }, "pane": { "pane_id": "w1:p1" } });
    assert_eq!(at(json!({ "stage": "done", "state": "done", "live": open })), READY_TO_CLOSE);
    assert_eq!(at(json!({ "stage": "done", "state": "done", "live": { "status": "done", "agent": {}, "pane": {} } })), READY_TO_CLOSE);
    // Its agent exited (its shell may run a command of yours), a status herdr does not give, a turn under way, a pane
    // gone, no reading: done.
    for live in [json!({ "status": null, "pane": {} }), json!({ "status": null, "agent": {}, "pane": {} }), json!({ "status": "working", "agent": {}, "pane": {} }), json!({ "status": "blocked", "agent": {}, "pane": {} }), json!({ "status": "unknown", "agent": {}, "pane": {} }), json!({ "gone": true }), json!({ "down": true }), json!({ "away": "other" }), json!({ "pane": {} }), json!(null)] {
        assert_eq!(at(json!({ "stage": "done", "state": "done", "live": live })), "done", "{live}");
    }
    assert_eq!(at(json!({ "stage": "done", "state": "blocked", "leftForHuman": ["Restart the board"], "live": open })), "needs you", "it leaves you something");
    assert_eq!(at(json!({ "stage": "done", "state": "done", "archivedAt": now, "live": open })), "done");
    assert_eq!(at(json!({ "stage": "tried", "state": "done", "live": open })), "done", "an attempt that passed is its task's");
}
