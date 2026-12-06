//! Closing a done task by your ask (`close`, and the archive key on a done task whose pane is open: actions/close.rs):
//! the record-only closeout whatever `workspace.closeout` says, a save its agent made in its own last turn counted, then
//! the clean-up whatever `workspace.cleanup` says (a worktree with unsaved work kept, with the reason), then the archive.
//! What cannot be proved archives nothing; archiving it at once is still yours.
use super::*;
use sw::actions::close::{close, closing};

/// A merged task whose space stays open, its agent at rest in its pane, a minute after its own last turn (a session-close
/// of its own): the board waits for it to be quiet a while (a turn under way when it was done), or `workspace.cleanup` is off.
fn done(w: &World, n: i64, reply: &str, cleanup: bool) -> Obj {
    if !cleanup { sw::store::settings::change::set_value("workspace.cleanup", &json!(false), &sw::store::settings::lookup::Scope::you()).unwrap(); }
    let t = merged_with(w, n, reply, |t| if cleanup { pane(w, t, |p| p["agent"]["status"] = json!("working")) });
    w.script(json!({ "worker": [{ "said": "Saved: accepted.\nsafe to Exit" }, { "said": reply }] }));
    pane(w, &t, |p| p["agent"]["status"] = json!("idle"));
    sw::herdr::Herdr::new(None).agent_prompt(t.at("link").s("pane"), "/session-close").unwrap();
    settle(t.s("id"));
    pass(w, t.s("id"));
    let t = task(t.s("id"));
    assert!(t.s("stage") == "done" && open(w, &t) && Path::new(t.s("worktree")).exists() && !t.b("closeNow"), "{}", t.s("msg"));
    sw::clock::advance(60_000);
    t
}
/// Passes until nothing moves, at most a few.
fn passes(w: &World, id: &str) { for _ in 0..4 { pass(w, id); } }

#[test]
fn its_agent_saves_and_exits_its_merged_worktree_goes_its_space_closes_and_it_is_archived() {
    let w = world();
    let t = done(&w, 60, SAFE, true);
    let id = t.t("id");
    // it closed itself out earlier (its own session-close, in its last turn): that save counts, a second one is not needed
    fixed(Ok(vec![job("own", t.s("worktree"), sw::clock::now() - 1)]));
    let (c, line) = close(&id).unwrap();
    assert!(closing(&c) && c.b("archiveAfterTidy") && !c.b("archivedAt"), "{line}");
    assert_eq!(closeouts(&w, &t), 2, "the closeout goes in at once, though workspace.closeout is off (after its own)");
    assert!(said(&w, &t, "/session-close 記録だけの session-close。") == 1);
    assert!(task(&id).at("tidy").i("quietFrom") > 0, "the board itself would still wait for it to be quiet");
    assert!(close(&id).is_err(), "asked again while it closes: nothing more");
    pass(&w, &id);
    assert_eq!(exits(&w, &t), 1, "{}", task(&id).s("msg"));
    assert_eq!(task(&id).at("closeout").s("job"), "own");
    pane(&w, &t, |p| { p["agent"] = Value::Null; p["frontPid"] = Value::Null; });
    passes(&w, &id);
    let c = task(&id);
    assert!(c.b("archivedAt") && c.b("cleaned") && !open(&w, &c) && !Path::new(t.s("worktree")).exists(), "{}", c.s("msg"));
    assert!(!closing(&c) && !c.b("closeNow"));
    // restored: an ordinary done task again, not one that is closing
    let r = sw::actions::archive::restore(&id).unwrap();
    assert!(!closing(&r) && !r.b("closeNow"));
    set_fake(None);
}

#[test]
fn a_save_older_than_its_last_turn_proves_nothing_and_without_one_nothing_is_closed() {
    let w = world();
    let t = done(&w, 61, SAFE, true);
    fixed(Ok(vec![job("old", t.s("worktree"), sw::clock::now() - 10 * 60_000)]));
    close(t.s("id")).unwrap();
    pass(&w, t.s("id"));
    assert_eq!(exits(&w, &t), 0, "{}", task(t.s("id")).s("msg"));
    assert!(open(&w, &task(t.s("id"))) && !task(t.s("id")).b("archivedAt"));
    sw::clock::advance(LATE);
    pass(&w, t.s("id"));
    held(&task(t.s("id")), "Agent Memory has no accepted job for its session");
    assert!(!task(t.s("id")).b("archivedAt"));
    set_fake(None);
}

#[test]
fn work_that_is_not_saved_stays_with_its_reason_and_the_task_is_archived_all_the_same() {
    let w = world();
    let t = done(&w, 62, SAFE, true);
    let id = t.t("id");
    std::fs::write(Path::new(t.s("worktree")).join("unsaved.txt"), "mine\n").unwrap();
    accepted_now(&t);
    close(&id).unwrap();
    pass(&w, &id);
    assert_eq!(exits(&w, &t), 1, "{}", task(&id).s("msg"));
    pane(&w, &t, |p| { p["agent"] = Value::Null; p["frontPid"] = Value::Null; });
    passes(&w, &id);
    let c = task(&id);
    assert!(c.b("archivedAt") && Path::new(t.s("worktree")).join("unsaved.txt").exists(), "{}", c.s("msg"));
    assert!(c.s("msg").contains("Kept:") && c.s("msg").contains("uncommitted changes"), "{}", c.s("msg"));
    set_fake(None);
}

#[test]
fn with_no_agent_in_its_pane_nothing_is_typed_and_it_is_cleaned_up_and_archived_at_once() {
    let w = world();
    let t = done(&w, 63, SAFE, true);
    pane(&w, &t, |p| { p["agent"] = Value::Null; p["frontPid"] = Value::Null; });
    let (c, _) = close(t.s("id")).unwrap();
    assert!(c.at("closeout").s("phase").is_empty(), "nothing typed: {:?}", c.at("closeout"));
    assert!(c.b("archivedAt") && !Path::new(t.s("worktree")).exists() && !open(&w, &c), "{}", c.s("msg"));
}

#[test]
fn a_closeout_held_archives_nothing_and_archiving_it_at_once_is_still_there() {
    let w = world();
    let t = done(&w, 64, "Save complete; Exit blocked: a watcher of mine still runs.", true);
    accepted_now(&t);
    close(t.s("id")).unwrap();
    passes(&w, t.s("id"));
    let c = task(t.s("id"));
    held(&c, "its reply gives no Exit decision");
    assert!(!c.b("archivedAt") && !closing(&c), "a held close is over: nothing archives it");
    // asked again: it goes on from its record, nothing typed twice, and is held again for the same reply
    close(t.s("id")).unwrap();
    held(&task(t.s("id")), "its reply gives no Exit decision");
    assert_eq!((closeouts(&w, &t), exits(&w, &t)), (2, 0), "its own one and the board's, once");
    let a = sw::actions::archive::archive_now(t.s("id")).unwrap();
    assert!(a.b("archivedAt") && !open(&w, &a) && Path::new(t.s("worktree")).exists(), "archived at once, its worktree kept");
    set_fake(None);
}

#[test]
fn only_a_done_task_is_closed_and_one_that_is_closing_drops_its_mark_when_it_leaves_done() {
    let w = world();
    let id = w.add("Not started");
    assert!(close(&id).unwrap_err().msg.contains("is not done"));
    let t = done(&w, 65, SAFE, true);
    fixed(Ok(vec![]));
    close(t.s("id")).unwrap();
    update(t.s("id"), |c| { sw::store::left_for_human::keep(c, "done"); Ok(Change::Write) }).unwrap();
    assert!(task(t.s("id")).b("closeNow"), "still done: still closing");
    update(t.s("id"), |c| { c.put("stage", "working"); sw::store::left_for_human::keep(c, "done"); Ok(Change::Write) }).unwrap();
    assert!(!task(t.s("id")).b("closeNow") && !task(t.s("id")).b("archiveAfterTidy"));
    set_fake(None);
}

#[test]
fn with_workspace_cleanup_off_a_squash_merged_branch_the_board_did_not_note_is_kept_and_the_task_archived() {
    let w = world();
    let t = done(&w, 66, SAFE, false);
    let id = t.t("id");
    fixed(Ok(vec![job("own", t.s("worktree"), sw::clock::now() - 1)]));
    close(&id).unwrap();
    pass(&w, &id);
    assert_eq!(exits(&w, &t), 1, "{}", task(&id).s("msg"));
    pane(&w, &t, |p| { p["agent"] = Value::Null; p["frontPid"] = Value::Null; });
    passes(&w, &id);
    let c = task(&id);
    // the board did not note what it merged (its clean-up was off): a squash-merged branch is kept, never forced
    assert!(c.b("archivedAt") && !open(&w, &c), "{}", c.s("msg"));
    assert!(c.s("msg").contains("unmerged work on") && Path::new(t.s("worktree")).exists(), "{}", c.s("msg"));
    set_fake(None);
}

#[test]
fn its_pane_gone_nothing_is_typed_or_waited_for_and_it_is_cleaned_up_and_archived() {
    let w = world();
    let t = done(&w, 67, SAFE, true);
    let pane = t.at("link").t("pane");
    w.patch(|s| { s["panes"].as_array_mut().unwrap().retain(|p| p.s("pane_id") != pane); });
    let (c, _) = close(t.s("id")).unwrap();
    assert!(c.at("closeout").s("phase").is_empty(), "nothing typed: {:?}", c.at("closeout"));
    passes(&w, t.s("id"));
    let c = task(t.s("id"));
    assert!(c.b("archivedAt") && !Path::new(t.s("worktree")).exists(), "{}", c.s("msg"));
}

#[test]
fn words_left_in_its_box_hold_it_before_anything_is_typed_and_once_cleared_it_closes() {
    let w = world();
    let t = done(&w, 68, SAFE, true);
    let id = t.t("id");
    fixed(Ok(vec![job("own", t.s("worktree"), sw::clock::now() - 1)]));
    pane(&w, &t, |p| p["agent"]["screen"] = json!("Done.\n────\n❯ half a thought\n────"));
    close(&id).unwrap();
    held(&task(&id), "words wait unsent in its input box");
    assert_eq!(closeouts(&w, &t), 1, "only its own");
    pane(&w, &t, |p| p["agent"]["screen"] = json!("Done.\n────\n❯ \n────"));
    let (c, _) = close(&id).unwrap();
    assert!(closing(&c) && !sw::land::closeout::was_held(&c), "{}", c.s("msg"));
    assert_eq!(closeouts(&w, &t), 2);
    set_fake(None);
}

#[test]
fn an_agent_proved_gone_before_whose_pane_has_closed_since_is_cleaned_up_and_archived() {
    let w = world();
    let t = done(&w, 69, SAFE, true);
    update(t.s("id"), |c| { c.put("closeout", json!({ "phase": "agent_exited", "terminal": "term_x", "exitedAt": sw::clock::now() })); Ok(Change::Write) }).unwrap();
    let pane = t.at("link").t("pane");
    w.patch(|s| { s["panes"].as_array_mut().unwrap().retain(|p| p.s("pane_id") != pane); });
    close(t.s("id")).unwrap();
    passes(&w, t.s("id"));
    let c = task(t.s("id"));
    assert!(c.b("archivedAt") && !Path::new(t.s("worktree")).exists(), "{}", c.s("msg"));
}

#[test]
fn herdr_erring_while_it_typed_holds_it_and_asked_again_nothing_is_typed_twice() {
    let w = world();
    let t = done(&w, 70, SAFE, true);
    let id = t.t("id");
    fixed(Ok(vec![job("own", t.s("worktree"), sw::clock::now() - 1)]));
    w.patch(|s| s["promptFails"] = json!(true));
    close(&id).unwrap();
    held(&task(&id), "whether the closeout went in is not known");
    assert_eq!(task(&id).at("closeout").s("phase"), "sending");
    w.patch(|s| s["promptFails"] = json!(false));
    close(&id).unwrap();
    passes(&w, &id);
    held(&task(&id), "whether the closeout went in is not known");
    assert_eq!(closeouts(&w, &t), 1, "only its own: the board's never went in, and is never typed again");
    assert!(!task(&id).b("archivedAt"));
    set_fake(None);
}
