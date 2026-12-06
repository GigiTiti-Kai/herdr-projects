//! limit.handovers: near limit.tokens the agent is started afresh, with a hand-over note, and the count starts again;
//! at most limit.handovers times, then the task stops at its limit and waits for you; limit.total caps every session
//! together; findings that would go back to an agent near its limit go to a fresh session of it.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use sw::json::*;
use sw::limits::run::{total_of, used_of};
use sw::store::handovers::{handover_line, handovers};

fn line(file: &Path, o: Value) { use std::io::Write; if let Some(d) = file.parent() { std::fs::create_dir_all(d).unwrap(); } std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap().write_all(format!("{o}\n").as_bytes()).unwrap(); }
/// One turn of `tokens` in the conversation `file`, as Claude Code writes it.
fn turn(file: &Path, tokens: i64) {
    let at = sw::clock::now();
    line(file, json!({ "type": "user", "uuid": format!("u{at}"), "timestamp": sw::clock::iso(at - 1000), "message": { "role": "user", "content": "Go on." } }));
    line(file, reply(at, tokens));
}
fn reply(at: i64, tokens: i64) -> Value { json!({ "type": "assistant", "uuid": format!("a{at}"), "timestamp": sw::clock::iso(at), "message": { "id": format!("msg_{at}"), "role": "assistant", "stop_reason": "end_turn", "usage": { "input_tokens": 10, "cache_creation_input_tokens": 20, "cache_read_input_tokens": tokens - 40, "output_tokens": 10 }, "content": [{ "type": "text", "text": "Done." }] } }) }
/// What it did and means to do next in the turn it is on, with its to-do list, as Claude Code writes them.
fn stands(file: &Path) {
    let at = sw::clock::now();
    line(file, json!({ "type": "assistant", "uuid": format!("p{at}"), "timestamp": sw::clock::iso(at), "message": { "id": format!("msg_p{at}"), "role": "assistant", "usage": { "input_tokens": 0, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0, "output_tokens": 0 }, "content": [{ "type": "text", "text": "The parser is done; next come its tests." }, { "type": "tool_use", "id": format!("t{at}"), "name": "TodoWrite", "input": { "todos": [{ "content": "Write the parser", "status": "completed" }, { "content": "Test the parser", "status": "pending" }] } }] } }));
}
fn at_work(w: &World, settings: Value, reviewer: Value) -> String {
    w.patch(|s| { s["pids"] = json!(true); s["agentLeads"] = json!(true); }); // its agents are processes the board can end, each leading its group
    w.script(json!({ "worker": vec![json!({ "status": "working" }); 8], "reviewer": reviewer }));
    let id = w.add("Long work");
    delegate_with(&id, settings);
    assert_eq!(settle(&id).s("stage"), "working");
    sw::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    id
}
/// The session on the task now writes `tokens` into a conversation of its own.
fn spends(w: &World, id: &str, n: usize, tokens: i64) -> PathBuf {
    let file = w.base.join(format!("conversation-{n}.jsonl"));
    turn(&file, tokens);
    sw::store::tasks::patch(id, |t| { t.put("transcript", json!(file.display().to_string())); }).unwrap();
    file
}
/// The limits' pass. Its look and its count are kept per task id for the process, so every pass here is an hour after
/// the one before, ten days ahead: never too soon after another test's pass on the same id, and a pass of another test
/// that comes after it is back in time, which is a new start. (`k` only says the order in the test.)
fn tick(w: &World, k: i64) {
    static N: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let _ = k;
    sw::limits::tick::limits_tick(&sw::flow::live::board_for(&w.socket), sw::clock::now() + 10 * 86400000 + n * 3600000, None);
}
fn sessions(t: &Obj) -> Vec<(String, f64)> { handovers(t).iter().filter(|h| h.s("kind") == "session").map(|h| (h.t("why"), h.f("tokens"))).collect() }
/// The turn ends now, as the agent's hook and herdr say it.
fn ends(w: &World, id: &str, file: &Path) {
    let p = task(id).at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!("done"); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } });
    on_pane(w, &p);
    sw::turn::turn_ended(id, "agent", "tok", 0, &[json!({ "session_id": "s1", "transcript_path": file.display().to_string() }).to_string()]);
}

#[test]
fn near_its_token_limit_the_agent_is_started_afresh_twice_then_the_task_stops_and_waits_for_you() {
    let w = world();
    let id = at_work(&w, json!({ "limit.tokens": "500k" }), json!([]));
    // under 85% of the limit nothing happens
    spends(&w, &id, 1, 400000);
    tick(&w, 1); settle(&id);
    assert_eq!(starts(&w), vec!["claude"]);
    // from 85% on, mid-turn: stopped, and the same program started again with a new conversation and a hand-over note
    let file = spends(&w, &id, 1, 30000);
    stands(&file);
    tick(&w, 2);
    let t = settle(&id);
    assert_eq!((t.t("stage"), starts(&w)), ("working".into(), vec!["claude".to_string(), "claude".into()]), "{}", t.at("failure"));
    assert_eq!(sessions(&t), vec![("near its 500k token limit, with 430k used".to_string(), 430000.0)]);
    assert_eq!(handover_line(&handovers(&t)[0]), "a fresh session of claude took over: near its 500k token limit, with 430k used");
    assert_eq!((t.i("freshSessions"), t.at("spent").f("base"), used_of(&t), t.at("transcript").is_null()), (1, 430000.0, 0.0, true));
    let told = prompts(&w, t.at("link").s("pane")).last().cloned().unwrap_or_default();
    assert!(told.starts_with("Work board task proj/1, role: agent.\n\nLong work"), "{told}");
    assert!(told.contains("You are a fresh session of this task's agent (claude), the first of at most 2. The session before you came near the task's token limit (near its 500k token limit, with 430k used)"), "{told}");
    assert!(told.contains(&format!("in the same folder ({}), on the same branch ({})", t.s("worktree"), t.s("branch"))), "{told}");
    assert!(told.contains("It committed nothing on this branch yet."), "{told}");
    // where it stood in its turn, from its own saved conversation, and nothing of its screen
    assert!(told.contains("What it wrote in that turn, oldest first (what it did, and what it meant to do next):\n- Done.\n- The parser is done; next come its tests."), "{told}");
    assert!(told.contains("Its to-do list when it was stopped:\n[done] Write the parser\n[to do] Test the parser"), "{told}");
    assert!(!told.contains("screen"), "{told}");
    assert_eq!(read(Path::new(handovers(&t)[0].s("memo"))), format!("{told}\n"), "the note is kept beside the task");
    let d = sw::actions::finish_line::details(&id).unwrap();
    assert_eq!(d.at("limits").at("freshSessions"), &json!({ "made": 1, "most": 2 }));
    assert_eq!(d.arr("handovers")[0].t("words"), "a fresh session of claude took over: near its 500k token limit, with 430k used");
    // the second time
    spends(&w, &id, 2, 450000);
    tick(&w, 3);
    let t = settle(&id);
    assert_eq!((starts(&w).len(), t.i("freshSessions"), t.at("spent").f("base")), (3, 2, 880000.0));
    assert!(prompts(&w, t.at("link").s("pane")).last().unwrap().contains("the second of at most 2"));
    // used up: near the limit it goes on, and at the limit it stops and waits for you, as it always did
    let file = spends(&w, &id, 3, 450000);
    tick(&w, 4);
    assert_eq!(settle(&id).s("stage"), "working");
    assert_eq!(starts(&w).len(), 3, "no third fresh session");
    turn(&file, 100000);
    ends(&w, &id, &file);
    let t = settle(&id);
    assert_eq!((t.t("stage"), t.t("msg"), row(&id).t("state")), ("stopped".into(), "stopped at 500k tokens after 2 fresh sessions".into(), "blocked".into()), "{}", t.at("failure"));
    assert_eq!((t.at("limitStop").f("used"), t.at("limitStop").i("freshSessions"), total_of(&t)), (550000.0, 2, 1430000.0));
    // your "continue" gives it its limit and its fresh sessions once more
    sw::actions::limits::carry_on(&id, false).unwrap();
    let t = task(&id);
    assert_eq!((t.t("stage"), t.has("freshSessions"), used_of(&t)), ("working".into(), false, 0.0));
}

#[test]
fn findings_for_an_agent_near_its_limit_go_to_a_fresh_session_and_limit_total_caps_every_session_together() {
    let w = world();
    let fail = json!({ "verdict": { "meets": false, "findings": [{ "severity": "major", "subject": "The file says v1, the task asked for v2", "where": "f.txt:1", "proof": "cat f.txt" }], "text": "Not what was asked." } });
    let id = at_work(&w, json!({ "limit.tokens": "500k", "limit.total": "800k" }), json!([fail]));
    // its turn ends at 90% of the limit: checked and reviewed; the findings go to a fresh session, not the old one
    let tree = PathBuf::from(task(&id).s("worktree"));
    std::fs::write(tree.join("f.txt"), "v1\n").unwrap();
    git(&tree, &["add", "f.txt"]); git(&tree, &["commit", "-qm", "v1"]);
    let file = spends(&w, &id, 1, 450000);
    ends(&w, &id, &file);
    let t = settle(&id);
    assert_eq!((t.t("stage"), starts(&w).len(), t.i("reviewRounds"), t.at("review").b("stale")), ("working".into(), 2, 1, true), "{}", t.at("failure"));
    assert_eq!(sessions(&t), vec![("near its 500k token limit, with 450k used".to_string(), 450000.0)]);
    let told = prompts(&w, t.at("link").s("pane")).last().cloned().unwrap_or_default();
    assert!(told.contains("The file says v1, the task asked for v2"), "{told}");
    // the new session comes near its own limit, but every session together is past limit.total: no fresh session, and
    // it is stopped there, mid-turn, at the total
    spends(&w, &id, 2, 430000);
    tick(&w, 1);
    let t = settle(&id);
    assert_eq!(starts(&w).len(), 2);
    assert_eq!((t.t("stage"), t.t("msg"), t.at("limitStop").t("what")), ("stopped".into(), "stopped at 800k tokens in all after 1 fresh session".into(), "total".into()), "{}", t.at("failure"));
    let d = sw::actions::finish_line::details(&id).unwrap();
    assert_eq!(d.at("limits").at("total"), &json!({ "limit": "800k", "used": 880000.0 }));
}

#[test]
fn a_turn_of_yours_or_one_that_already_ended_is_not_cut_short() {
    let w = world();
    let id = at_work(&w, json!({ "limit.tokens": "500k" }), json!([]));
    spends(&w, &id, 1, 450000);
    // a turn that answers your reply: its words are in no note, so it runs to its end
    sw::actions::talk::tell(&id, "And one more thing.", false).unwrap();
    tick(&w, 1);
    assert_eq!((settle(&id).s("stage"), starts(&w).len(), handovers(&task(&id)).len()), ("working", 1, 0));
    // a turn whose end was reported, and waits for the finish line: nothing is stopped
    sw::store::tasks::patch(&id, |t| { t.put("expectedWake", json!({ "reason": "review", "at": sw::clock::now() })); let n = t.f("eventsHandled") + 1.0; t.put("events", json!([{ "role": "agent", "n": n, "at": sw::clock::now() }])); }).unwrap();
    sw::limits::fresh::fresh_job(&id);
    assert_eq!((starts(&w).len(), handovers(&task(&id)).len()), (1, 0));
    // its pane's id now names another terminal (herdr hands closed panes' ids on): nothing there is stopped
    sw::store::tasks::patch(&id, |t| { t.put("events", json!([])); t.put("sent", Value::Null); }).unwrap();
    let pane = task(&id).at("link").t("pane");
    let set_term = |term: &str| w.patch(|s| { for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == pane { x["terminal_id"] = json!(term); } } });
    let was = w.state().arr("panes").iter().find(|x| x.s("pane_id") == pane).unwrap().t("terminal_id");
    set_term("term_someone_else");
    sw::limits::fresh::fresh_job(&id);
    assert_eq!((starts(&w).len(), handovers(&task(&id)).len(), agent_of(&w, &pane).is_object()), (1, 0, true), "its program is not ended");
    set_term(&was);
    // the board's own turn with nothing waiting: started afresh, and what the stopped session reported is handled
    sw::limits::fresh::fresh_job(&id);
    let t = settle(&id);
    assert_eq!((starts(&w).len(), sessions(&t).len(), sw::store::marks::pending_events(&t).len()), (2, 1, 0), "{}", t.at("failure"));
}

#[test]
fn a_terminal_that_takes_the_pane_over_as_its_processes_are_read_is_not_touched() {
    let w = world();
    let id = at_work(&w, json!({ "limit.tokens": "500k" }), json!([]));
    spends(&w, &id, 1, 450000);
    let pane = task(&id).at("link").t("pane");
    w.patch(|s| { for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == pane { x["swapOnInfo"] = json!("term_swapped"); } } });
    tick(&w, 1);
    settle(&id);
    assert_eq!((w.state().arr("killed").to_vec(), starts(&w).len(), handovers(&task(&id)).len()), (vec![], 1, 0));
}

#[test]
fn what_the_agent_writes_as_it_is_stopped_counts_and_past_limit_total_no_fresh_session_starts() {
    let w = world();
    let id = at_work(&w, json!({ "limit.tokens": "500k", "limit.total": "480k" }), json!([]));
    let file = spends(&w, &id, 1, 430000);
    w.patch(|s| s["onKill"] = json!({ "file": file.display().to_string(), "line": reply(sw::clock::now() + 1, 60000) }));
    tick(&w, 1);
    let t = settle(&id);
    assert_eq!((t.t("stage"), t.t("msg"), t.at("limitStop").t("what"), t.at("limitStop").f("used")), ("stopped".into(), "stopped at 480k tokens in all".into(), "total".into(), 490000.0), "{}", t.at("failure"));
    assert_eq!((starts(&w).len(), handovers(&t).len(), row(&id).t("state")), (1, 0, "blocked".into()), "no fresh session: the task waits for you");
}

#[test]
fn a_terminal_that_takes_the_pane_over_during_the_start_gets_nothing_typed_or_started() {
    let w = world();
    let id = at_work(&w, json!({ "limit.tokens": "500k" }), json!([]));
    spends(&w, &id, 1, 450000);
    let pane = task(&id).at("link").t("pane");
    w.patch(|s| s["swapOnList"] = json!({ "pane": pane, "terminal": "term_swapped" })); // the start lists the agents first
    let runs = |w: &World| calls(w).iter().filter(|c| c.starts_with("pane run")).count();
    let before = runs(&w);
    tick(&w, 1);
    let t = settle(&id);
    assert_eq!((starts(&w).len(), runs(&w), t.t("stage"), t.at("failure").t("title")), (1, before, "failed".into(), "Could not start a fresh session".into()), "{}", t.at("failure"));
    assert!(t.at("failure").s("detail").contains("its pane is another terminal's now"), "{}", t.at("failure"));
    assert_eq!((t.at("freshTerm").is_null(), handovers(&t).len(), t.at("transcript").is_null()), (true, 0, false), "its old conversation is back");
}

#[test]
fn a_process_of_the_agent_that_does_not_end_keeps_the_fresh_session_from_starting() {
    let w = world();
    unsafe { std::env::set_var("HERDR_PROJECTS_QUIT_MS", "0") } // no wait for it to end: it never does
    let id = at_work(&w, json!({ "limit.tokens": "500k" }), json!([]));
    spends(&w, &id, 1, 450000);
    let pane = task(&id).at("link").t("pane");
    w.patch(|s| { for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == pane { x["frontPid"] = json!(77); x["frontName"] = json!("claude"); x["agent"]["pid"] = json!(77); } } }); // herdr loses the agent as it is ended, its process stays
    tick(&w, 1);
    let t = settle(&id);
    assert_eq!((starts(&w).len(), handovers(&t).len(), t.t("stage"), t.at("failure").t("title")), (1, 0, "failed".into(), "Could not stop the agent for a fresh session".into()), "{}", t.at("failure"));
}

#[test]
fn a_note_goes_to_no_agent_herdr_shows_in_another_terminal() {
    let w = world();
    let id = at_work(&w, json!({ "limit.tokens": "500k" }), json!([]));
    spends(&w, &id, 1, 450000);
    w.patch(|s| s["swapOnStart"] = json!("term_foreign"));
    tick(&w, 1);
    let t = settle(&id);
    let pane = t.at("link").t("pane");
    assert_eq!((starts(&w).len(), prompts(&w, &pane).len(), t.t("stage")), (2, 0, "failed".into()), "the agent started there was typed nothing: {}", t.at("failure"));
    assert!(t.at("failure").s("detail").contains("its pane is another terminal's now"), "{}", t.at("failure"));
    assert_eq!((handovers(&t).len(), t.at("freshTerm").is_null()), (0, true));
}

#[test]
fn past_limit_total_mid_turn_the_agent_is_stopped_at_once() {
    let w = world();
    let id = at_work(&w, json!({ "limit.total": "400k" }), json!([]));
    spends(&w, &id, 1, 410000);
    tick(&w, 1);
    let t = settle(&id);
    assert_eq!((t.t("stage"), t.t("msg"), row(&id).t("state")), ("stopped".into(), "stopped at 400k tokens in all".into(), "blocked".into()), "{}", t.at("failure"));
}

#[test]
fn past_limit_total_only_the_agent_herdr_shows_is_ended_and_it_is_marked_stopped_only_once_that_ended() {
    let w = world();
    unsafe { std::env::set_var("HERDR_PROJECTS_QUIT_MS", "0") } // no wait for a process that does not end
    let id = at_work(&w, json!({ "limit.total": "400k" }), json!([]));
    spends(&w, &id, 1, 410000);
    let pane = task(&id).at("link").t("pane");
    let set = |k: &str, v: Value| w.patch(|s| { for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == pane { if v.is_null() { x.as_object_mut().unwrap().remove(k); } else { x[k] = v.clone(); } } } });
    let agent = w.state().arr("panes").iter().find(|x| x.s("pane_id") == pane).unwrap().at("agent").clone();
    // herdr shows no agent there, and something else runs in its terminal: nothing is ended, nothing is marked
    set("frontPid", json!(77)); set("agent", Value::Null);
    tick(&w, 1);
    assert_eq!((settle(&id).s("stage"), w.state().arr("killed").to_vec()), ("working", vec![]));
    // its agent stopped with Ctrl-Z, a command of yours in front of it: herdr still names the agent, nothing is ended,
    // also when the agent's name is a word of that command's line
    set("agent", agent.clone()); set("frontName", json!("sleep"));
    tick(&w, 2);
    assert_eq!((settle(&id).s("stage"), w.state().arr("killed").to_vec()), ("working", vec![]));
    set("frontName", json!("python3")); set("frontArgv", json!(["python3", "sleep.py", "claude"]));
    tick(&w, 3);
    assert_eq!((settle(&id).s("stage"), w.state().arr("killed").to_vec()), ("working", vec![]));
    set("frontArgv", Value::Null);
    // the agent in front again, through a wrapper script that does not exec it, and it does not end: it is ended, but
    // nothing is marked, and the next pass tries again
    set("agent", json!({ "kind": "claude", "name": agent.t("name"), "status": "working", "pid": 77 }));
    set("frontName", json!("bash")); set("frontArgv", json!(["bash", "/home/u/.local/bin/claude", "--resume"]));
    tick(&w, 4);
    assert_eq!((settle(&id).s("stage"), w.state().arr("killed").is_empty()), ("working", false));
    set("frontPid", Value::Null); set("frontName", Value::Null); set("frontArgv", Value::Null); set("agent", agent);
    tick(&w, 5);
    assert_eq!((settle(&id).s("stage"), task(&id).t("msg")), ("stopped", "stopped at 400k tokens in all".to_string()));
}

#[test]
fn past_limit_total_an_agent_herdr_shows_in_another_terminal_is_not_stopped() {
    let w = world();
    let id = at_work(&w, json!({ "limit.total": "400k" }), json!([]));
    spends(&w, &id, 1, 410000);
    let pane = task(&id).at("link").t("pane");
    w.patch(|s| { for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == pane { x["swapOnInfo"] = json!("term_foreign"); } } });
    tick(&w, 1);
    let t = settle(&id);
    assert_eq!((w.state().arr("killed").to_vec(), t.t("stage"), calls(&w).iter().any(|c| c.starts_with("agent send-keys") || c.starts_with("pane send-keys"))), (vec![], "working".into(), false));
}

#[test]
fn with_limit_handovers_0_nothing_happens_near_the_limit_as_before() {
    let w = world();
    let id = at_work(&w, json!({ "limit.tokens": "500k", "limit.handovers": 0 }), json!([]));
    spends(&w, &id, 1, 480000);
    tick(&w, 1);
    assert_eq!((settle(&id).s("stage"), starts(&w).len(), handovers(&task(&id)).len()), ("working", 1, 0));
}
