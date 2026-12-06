//! The archive key on a done task whose own pane is open closes it properly (board/update/close.rs): its agent gets the
//! record-only closeout first, and the task is archived once that is through. Again while it closes: a question, and a
//! yes archives it at once. On any other task the key archives at once, as ever.
use crate::common;
use common::board::open;
use common::*;
use serde_json::json;
use sw::json::*;

#[test]
fn on_a_ready_to_close_row_the_archive_key_closes_it_and_again_asks_before_archiving_it_at_once() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "workspace.cleanup": false }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Merged.\n\n## Waiting for the human\nnone\n" }, { "said": "Saved.\nsafe to Exit" }] }));
    let id = to_approval(&w, "Ship it");
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    let pane = t.at("link").t("pane");
    set_status(&w, &pane, "idle");
    // its session as herdr shows it, and its input box empty as Claude Code draws it, between two rules
    w.patch(|st| { let p = st["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == pane).unwrap(); p["agent"]["session"] = json!(t.s("session")); p["agent"]["screen"] = json!("Done.\n────\n❯ \n────\n  status"); });
    let other = w.add("Not begun");
    let mut s = open(&w.root, 40);
    s.s.sel = id.clone(); s.load();
    assert!(s.text().contains("ctrl+a close this task"), "{}", s.text());
    s.press(&["ctrl+a"]);
    let c = task(&id);
    assert!(sw::actions::close::closing(&c) && !c.b("archivedAt"), "{}", c.s("msg"));
    assert_eq!(prompts(&w, &pane).iter().filter(|p| p.starts_with("/session-close 記録だけの session-close。")).count(), 1, "{}", c.s("msg"));
    // it stays under ready to close while it closes, whatever its agent does, its line saying what it waits for
    set_status(&w, &pane, "working");
    assert_eq!(sw::shown::ongoing::section_of(&row(&id), sw::clock::now()), sw::shown::ready_to_close::READY_TO_CLOSE);
    assert!(task(&id).s("msg").contains("Closeout"), "{}", task(&id).s("msg"));
    set_status(&w, &pane, "idle");
    // again: asked first; n keeps it closing, y archives it at once
    s.load(); s.press(&["ctrl+a"]);
    assert_eq!(s.s.ask.as_ref().map(|a| a.q.clone()).as_deref(), Some("Archive PRJ-1 \"Ship it\" now, without waiting for its closeout?"));
    s.press(&["n"]); assert!(!task(&id).b("archivedAt"));
    s.press(&["ctrl+a", "y"]);
    assert!(task(&id).b("archivedAt") && std::path::Path::new(t.s("worktree")).exists(), "archived at once, its worktree kept");
    // a task that is not done: archived at once, as ever
    s.s.sel = other.clone(); s.load(); s.press(&["ctrl+a"]);
    assert!(task(&other).b("archivedAt"));
}

#[test]
fn a_row_whose_pane_is_gone_or_whose_agent_herdr_cannot_place_is_archived_at_once() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "workspace.cleanup": false }), ..Default::default() });
    for n in 0..2 { w.script(json!({ "worker": [{ "files": { format!("f{n}.txt"): "v1\n" }, "commit": format!("v{n}"), "note": "Merged.\n\n## Waiting for the human\nnone\n" }] })); let id = to_approval(&w, &format!("Ship {n}")); sw::actions::finish_line::approve(&id, None, false).unwrap(); settle(&id); }
    let (gone, unknown) = ("proj/1".to_string(), "proj/2".to_string());
    let pane = task(&gone).at("link").t("pane");
    w.patch(|s| { s["panes"].as_array_mut().unwrap().retain(|p| p.s("pane_id") != pane); });
    set_status(&w, &task(&unknown).at("link").t("pane"), "unknown");
    let mut s = open(&w.root, 40);
    s.press(&["alt+d"]); // a done row whose pane is gone is folded away with the other done ones
    for id in [&gone, &unknown] {
        s.s.sel = id.clone(); s.load(); s.press(&["ctrl+a"]);
        let c = task(id);
        assert!(c.b("archivedAt") && std::path::Path::new(c.s("worktree")).exists(), "{id}: archived at once, its worktree kept: {} / {}", c.s("msg"), s.s.msg);
    }
}

#[test]
fn on_a_close_that_was_held_the_archive_key_asks_to_archive_it_now_or_close_it_again() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "workspace.cleanup": false }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Merged.\n\n## Waiting for the human\nnone\n" }] }));
    let id = to_approval(&w, "Ship it");
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    let pane = t.at("link").t("pane");
    set_status(&w, &pane, "idle");
    // words left unsent in its box: held before anything is typed
    w.patch(|st| { let p = st["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == pane).unwrap(); p["agent"]["session"] = json!(t.s("session")); p["agent"]["screen"] = json!("Done.\n────\n❯ half a thought\n────"); });
    let mut s = open(&w.root, 40);
    s.s.sel = id.clone(); s.load(); s.press(&["ctrl+a"]);
    assert!(sw::land::closeout::was_held(&task(&id)) && !task(&id).b("archivedAt"), "{}", task(&id).s("msg"));
    assert!(s.s.msg.contains("was not closed"), "{}", s.s.msg);
    s.load(); s.press(&["ctrl+a"]);
    assert_eq!(s.s.ask.as_ref().map(|a| a.q.clone()).as_deref(), Some("PRJ-1 \"Ship it\" was not closed. Archive it now?"));
    s.press(&["y"]);
    assert!(task(&id).b("archivedAt") && std::path::Path::new(t.s("worktree")).exists());
    assert_eq!(prompts(&w, &pane).len(), 0, "nothing was typed");
    // in the archive the key restores it, held before or not
    s.press(&["alt+a"]); s.s.sel = id.clone(); s.load(); s.press(&["ctrl+a"]);
    assert!(s.s.ask.is_none() && !task(&id).b("archivedAt"));
}
