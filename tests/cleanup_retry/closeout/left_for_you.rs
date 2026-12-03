//! A done task whose closing note leaves you something keeps its space, closeout and all, until you archive it; archived
//! while the closeout it then begins still waits for its agent, its space stays open, and the task is archived by
//! itself once the closeout is through and the space closed (docs/left-for-human.md).
use super::*;

#[test]
fn archived_while_its_closeout_waits_it_closes_nothing_until_that_is_through() {
    let w = world();
    on();
    let jobs = Rc::new(std::cell::RefCell::new(Ok(vec![])));
    queue(jobs.clone());
    w.script(json!({ "worker": [{ "files": { "l.txt": "x\n" }, "commit": "l", "note": "Did it.\n\n## Waiting for the human\n- OK to install\n" }, { "said": SAFE }] }));
    let id = w.add("Left for you");
    delegate(&id);
    let t = settle(&id);
    pane(&w, &t, |p| { p["frontPid"] = json!(4900); p["agent"]["session"] = json!(t.s("session")); p["agent"]["screen"] = json!("Done.\n╭──\n│ ❯ \n╰──"); p["screen"] = json!("user@host:/work$ claude --session-id x\nBye.\nuser@host:/work$ "); });
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(t.at("leftForHuman"), &json!(["OK to install"]));
    assert_eq!(pass(&w, &id), 0, "its clean-up waits for you");
    assert_eq!(closeouts(&w, &t), 0);
    // you archive it: the closeout goes in, and nothing closes while it waits for its agent's save
    let e = sw::actions::archive::archive(&id).unwrap_err().msg;
    assert!(e.contains("closes out first") && e.contains("archived by itself"), "{e}");
    let c = task(&id);
    assert_eq!(closeouts(&w, &t), 1);
    assert_eq!(c.at("closeout").s("phase"), "checkpointing");
    assert!(!c.b("archivedAt") && open(&w, &c) && Path::new(c.s("worktree")).exists(), "{c:?}");
    assert_eq!(sw::actions::archive::archive(&id).unwrap_err().msg, e, "asked again while it waits: the same");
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
