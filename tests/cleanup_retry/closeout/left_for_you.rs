//! A done task whose closing note leaves you something keeps its space, closeout and all, until you archive it; archived
//! while the closeout it then begins still waits for its agent, its space stays open, and the task is archived by
//! itself once the closeout is through and the space closed (docs/left-for-human.md).
use super::*;

/// A merged task whose note leaves you an approval, its agent's process and session as herdr shows them.
fn left(w: &World, n: i64) -> (String, Obj) {
    w.script(json!({ "worker": [{ "files": { format!("l{n}.txt"): "x\n" }, "commit": format!("l{n}"), "note": "Did it.\n\n## Waiting for the human\n- OK to install\n" }, { "said": SAFE }] }));
    let id = w.add(&format!("Left for you {n}"));
    delegate(&id);
    let t = settle(&id);
    pane(w, &t, |p| { p["frontPid"] = json!(4900 + n); p["agent"]["session"] = json!(t.s("session")); p["agent"]["screen"] = json!("Done.\n╭──\n│ ❯ \n╰──"); p["screen"] = json!("user@host:/work$ claude --session-id x\nBye.\nuser@host:/work$ "); });
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(t.at("leftForHuman"), &json!(["OK to install"]));
    (id, t)
}

#[test]
fn archived_while_its_closeout_waits_it_closes_nothing_until_that_is_through() {
    let w = world();
    on();
    let jobs = Rc::new(std::cell::RefCell::new(Ok(vec![])));
    queue(jobs.clone());
    let (id, t) = left(&w, 1);
    assert_eq!(pass(&w, &id), 0, "its clean-up waits for you");
    assert_eq!(closeouts(&w, &t), 0);
    // you archive it: the closeout goes in, and nothing closes while it waits for its agent's save
    let e = sw::actions::archive::archive(&id).unwrap_err().msg;
    assert!(e.contains("closes out first") && e.contains("archived by itself"), "{e}");
    let c = task(&id);
    assert_eq!(closeouts(&w, &t), 1);
    assert_eq!(c.at("closeout").s("phase"), "checkpointing");
    assert!(!c.b("archivedAt") && open(&w, &c) && Path::new(c.s("worktree")).exists(), "{c:?}");
    let asked = task(&id).i("archiveAfterTidy");
    sw::clock::advance(100);
    assert_eq!(sw::actions::archive::archive(&id).unwrap_err().msg, e, "asked again while it waits: the same");
    assert_eq!(task(&id).i("archiveAfterTidy"), asked, "when you first asked stays");
    assert!(open(&w, &task(&id)));
    // the save, the exit, its process gone: the space closes, and then it is archived
    let sent = c.at("closeout").i("sentAt");
    *jobs.borrow_mut() = Ok(vec![job("j1", c.s("worktree"), sent + 1)]);
    for _ in 0..3 { pass(&w, &id); }
    pane(&w, &t, |p| { p["agent"] = Value::Null; p["frontPid"] = Value::Null; });
    for _ in 0..3 { pass(&w, &id); }
    let c = task(&id);
    assert!(c.b("archivedAt") && c.b("cleaned") && !open(&w, &c), "{} {:?}", c.s("msg"), c.at("closeout"));
    assert_eq!(c.at("closeout").s("phase"), "pane_closed");
    set_fake(None);
}

#[test]
fn a_closeout_not_proved_in_time_after_you_archived_closes_nothing_by_itself() {
    let w = world();
    on();
    fixed(Ok(vec![]));
    let (id, t) = left(&w, 2);
    assert!(sw::actions::archive::archive(&id).unwrap_err().msg.contains("closes out first"));
    assert_eq!(task(&id).at("closeout").s("phase"), "checkpointing");
    pass(&w, &id);
    sw::clock::advance(LATE);
    for _ in 0..3 { pass(&w, &id); }
    // no save was accepted: held, with its reason; its space open, nothing archived behind your back
    let c = task(&id);
    assert!(c.s("msg").contains("closeout 未確認"), "{}", c.s("msg"));
    assert!(!c.b("archivedAt") && open(&w, &c) && !c.b("cleaned"), "{c:?}");
    assert_eq!(c.at("closeout").s("phase"), "checkpointing");
    // taken up again instead, then done with a new approval: the archive asked for before is gone with that round
    sw::store::tasks::patch(&id, |t| t.put("stage", "working")).unwrap();
    assert!(!task(&id).has("archiveAfterTidy"));
    std::fs::write(sw::store::files::dir_of(&id).join("closing.md"), "## Waiting for the human\n- OK to install v2\n").unwrap();
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert_eq!(task(&id).at("leftForHuman"), &json!(["OK to install v2"]));
    assert!(sw::land::cleanup::held_for_you(&task(&id)), "its clean-up waits for you again");
    sw::clock::advance(LATE);
    for _ in 0..3 { pass(&w, &id); }
    let c = task(&id);
    assert!(!c.b("archivedAt") && Path::new(c.s("worktree")).exists(), "nothing archived or removed by itself: {c:?}");
    // archiving it now is yours: as for any held closeout, that closes its space
    sw::actions::archive::archive(&id).unwrap();
    assert!(task(&id).b("archivedAt") && !open(&w, &task(&id)));
    let _ = t;
    set_fake(None);
}
