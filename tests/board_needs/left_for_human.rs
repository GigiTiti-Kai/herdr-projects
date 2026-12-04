//! What a finished task leaves for you (docs/left-for-human.md): the lines under the "Waiting for the human" heading of
//! its closing note keep its row waiting for you once it is done, until you archive it; "none", or no heading, leaves
//! it done as ever.
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;
use sw::shown::states::{as_row, group_of};

fn merged_with(note: &str) -> (World, String) {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": note }] }));
    let id = to_approval(&w, "Ship it");
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    (w, id)
}

#[test]
fn a_done_task_whose_note_leaves_you_something_waits_for_you_until_archived() {
    let (w, id) = merged_with("Merged.\n\n## Waiting for the human\n- OK to install the merged main into production\n");
    let t = task(&id);
    assert_eq!(t.at("leftForHuman"), &json!(["OK to install the merged main into production"]));
    let r = row(&id);
    assert_eq!(r.s("state"), "blocked");
    assert_eq!(r.s("note"), "Waiting for you: OK to install the merged main into production");
    assert_eq!(group_of(&as_row(&r)), "needs you");
    // Archiving every done task leaves it: it waits for you. Archiving it alone is how you say it is seen to.
    assert_eq!(sw::actions::archive_done::left_why(&as_row(&r)), "waiting");
    // Its clean-up waits for you: its space stays, and with it its entry in herdr's sidebar, which says it needs you.
    let t = task(&id);
    assert!(!t.b("cleaned") && t.at("link").b("workspace") && t.b("tidy"), "{t:?}");
    assert!(!w.state().arr("workspaces").is_empty());
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert!(!task(&id).b("cleaned"), "the housekeeping pass leaves it too");
    sw::actions::archive::archive(&id).unwrap();
    assert_eq!(row(&id).s("state"), "done");
    let t = task(&id);
    assert!(t.b("cleaned") && t.b("archivedAt") && !t.at("link").b("workspace"), "archived: the clean-up ran: {t:?}");
    assert_eq!(w.state().arr("workspaces").len(), 0);
}

#[test]
fn none_or_no_section_leaves_it_done_and_leaving_done_drops_what_was_kept() {
    for note in ["Merged.\n\n## Waiting for the human\nnone\n", "Merged, from before the rule."] {
        let (_w, id) = merged_with(note);
        assert!(!task(&id).has("leftForHuman"), "{note}");
        assert_eq!(row(&id).s("state"), "done", "{note}");
    }
    let (_w, id) = merged_with("## Waiting for the human\n- Restart the board\n");
    sw::store::tasks::patch(&id, |t| t.put("stage", "stopped")).unwrap();
    assert!(!task(&id).has("leftForHuman"));
}

/// A note written `ago` seconds ago.
fn note(id: &str, file: &str, text: &str, ago: u64) { note_at(id, file, text, std::time::SystemTime::now() - std::time::Duration::from_secs(ago)); }
fn note_at(id: &str, file: &str, text: &str, at: std::time::SystemTime) {
    let f = sw::store::files::dir_of(id).join(file);
    std::fs::write(&f, text).unwrap();
    std::fs::File::options().write(true).open(&f).unwrap().set_modified(at).unwrap();
}

#[test]
fn an_older_note_saying_none_hides_nothing_the_newest_lists() {
    let w = world();
    let id = w.add("Ship it");
    note(&id, "closing-note.md", "## Waiting for the human\nnone\n", 60);
    note(&id, "closing.md", "## Waiting for the human\n- OK to install into production\n", 10);
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    let t = task(&id);
    assert_eq!(t.at("leftForHuman"), &json!(["OK to install into production"]));
    // board.notify, the voice status and automations all hear of it as of any task that needs you
    assert_eq!(sw::notify::event_of(&t), "needs you");
    // herdr's sidebar: the task's own pane goes with its clean-up, the coordinator's entry names it
    let co = sw::coordinator::co::Co::top(&w.socket);
    assert_eq!(sw::coordinator::sidebar::left_line(&co), format!("{} waits for you", short(&id)));
    let e = sw::flow::sidebar_entry::with_more(sw::flow::sidebar_entry::coordinator_entry("idle", 0, ""), &sw::coordinator::sidebar::left_line(&co));
    assert_eq!(e.stands, format!("Coordinator · idle · {} waits for you", short(&id)));
    sw::actions::archive::archive(&id).unwrap();
    assert_eq!(sw::coordinator::sidebar::left_line(&co), "");
}

#[test]
fn the_coordinators_entry_in_herdrs_sidebar_names_the_done_tasks_that_wait_for_you() {
    let w = crate::coordinator_messages::coord_world_with(json!({}));
    let id = w.add("Ship it");
    sw::coordinator::requests::send(&w.root, "hi", false, "", &w.socket).unwrap();
    flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); });
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    sw::store::tasks::set(&id, json!({ "leftForHuman": ["OK to install"] })).unwrap();
    sw::coordinator::sidebar::tell_sidebar(&w.socket);
    let meta = w.state().arr("metadata").last().map(|m| m.arr("args").iter().map(text).collect::<Vec<_>>().join(" ")).unwrap_or_default();
    assert!(meta.contains(&format!("--display-agent Coordinator · ")) && meta.contains(&format!(" · {} waits for you", short(&id))), "{meta}");
}

#[test]
fn what_it_said_last_decides_and_an_older_note_brings_nothing_back() {
    let w = world();
    let id = w.add("Ship it");
    note(&id, "closing.md", "## Waiting for the human\n- OK to install\n", 120);
    note(&id, "closing-note.md", "## Waiting for the human\n- OK to install\n", 120);
    // a round: taken up again, its last words of this round (if any) said, done again
    let round = |said: Option<&str>| {
        sw::store::tasks::patch(&id, |t| t.put("stage", "working")).unwrap();
        if let Some(s) = said { sw::store::tasks::set(&id, json!({ "said": s })).unwrap(); }
        sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
        task(&id)
    };
    let done = || round(None);
    assert_eq!(done().at("leftForHuman"), &json!(["OK to install"]));
    // a newer copy of its note with no section at all: nothing is left, the older note brings nothing back
    note(&id, "closing.md", "Fixed what the review asked.\n", 60);
    assert!(!done().has("leftForHuman"));
    // its last words, newer than every note, list none: the older note's approval stays cleared
    note(&id, "closing.md", "## Waiting for the human\n- OK to install\n", 30);
    assert!(!round(Some("Done.\n\n## Waiting for the human\nnone\n")).has("leftForHuman"), "the newest words cleared it");
    // last words without the section say nothing either way: the note decides
    assert_eq!(round(Some("Done.")).at("leftForHuman"), &json!(["OK to install"]));
    // taken up again with no new words: those of the round before (none) decide nothing, the note does
    assert_eq!(round(Some("Done.\n\n## Waiting for the human\nnone\n")).at("leftForHuman"), &json!(null));
    assert_eq!(done().at("leftForHuman"), &json!(["OK to install"]));
    assert_eq!(row(&id).s("state"), "blocked");
}

#[test]
fn last_words_kept_before_the_turn_ended_still_outdate_the_note_copied_at_its_end() {
    // The keeper kept the last words while the agent worked; at the turn's end the finish line copies the older note
    // (with an approval) to closing.md, then says the words are this turn's.
    let w = world();
    let id = w.add("Ship it");
    sw::store::tasks::set(&id, json!({ "said": "Done.\n\n## Waiting for the human\nnone\n" })).unwrap();
    note(&id, "closing.md", "## Waiting for the human\n- OK to install into production\n", 0);
    sw::store::tasks::patch(&id, |t| sw::store::left_for_human::said_now(t)).unwrap();
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert!(!task(&id).has("leftForHuman"), "{:?}", task(&id).at("leftForHuman"));
}

#[test]
fn through_the_whole_finish_line_the_last_message_clears_what_the_note_lists() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "## Waiting for the human\n- OK to install\n", "said": "Done.\n\n## Waiting for the human\nnone\n" }] }));
    let id = to_approval(&w, "Ship it");
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done");
    assert!(!t.has("leftForHuman"), "{:?} said {:?}", t.at("leftForHuman"), t.s("said"));
}

#[test]
fn within_one_millisecond_the_newer_note_still_decides() {
    let w = world();
    let id = w.add("Ship it");
    let ms = std::time::UNIX_EPOCH + std::time::Duration::from_millis(1_700_000_000_000);
    let us = |n: u64| ms + std::time::Duration::from_micros(n);
    note_at(&id, "closing-note.md", "## Waiting for the human\nnone\n", us(100));
    note_at(&id, "closing.md", "## Waiting for the human\n- OK to install\n", us(900));
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert_eq!(task(&id).at("leftForHuman"), &json!(["OK to install"]), "the newer one, 0.8 ms later");
    note_at(&id, "closing-note.md", "## Waiting for the human\nnone\n", us(950));
    sw::store::tasks::patch(&id, |t| t.put("stage", "working")).unwrap();
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert!(!task(&id).has("leftForHuman"), "now the none is the newer one");
}

#[test]
fn notes_a_hundred_nanoseconds_apart_are_still_told_apart() {
    let w = world();
    let id = w.add("Ship it");
    let at = |ns: u64| std::time::UNIX_EPOCH + std::time::Duration::from_nanos(ns);
    note_at(&id, "closing-note.md", "## Waiting for the human\n- Stale one\n- Stale two\n", at(1_700_000_000_000_000_000));
    note_at(&id, "closing.md", "## Waiting for the human\n- OK to install\n", at(1_700_000_000_000_000_100));
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert_eq!(task(&id).at("leftForHuman"), &json!(["OK to install"]));
}

#[test]
fn a_deferred_archive_is_decided_on_the_task_as_it_is_now_never_on_an_older_look() {
    let w = world();
    let id = w.add("Ship it");
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    sw::store::tasks::set(&id, json!({ "archiveAfterTidy": 5, "cleaned": 6 })).unwrap();
    // the housekeeping pass looked here; meanwhile the task is taken up again and done with a new approval
    let older_look = task(&id);
    sw::store::tasks::patch(&id, |t| t.put("stage", "working")).unwrap();
    std::fs::write(sw::store::files::dir_of(&id).join("closing.md"), "## Waiting for the human\n- OK to install v2\n").unwrap();
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert!(older_look.b("archiveAfterTidy"));
    sw::actions::archive::archive_deferred(older_look.s("id")).unwrap();
    let t = task(&id);
    assert!(!t.b("archivedAt") && !t.has("archiveAfterTidy"), "{t:?}");
    assert_eq!(row(&id).s("state"), "blocked", "its new approval still waits for you");
    // asked for in this round, but cleaned up only in an earlier one (its closeout held since): nothing by itself
    sw::store::tasks::set(&id, json!({ "archiveAfterTidy": 7 })).unwrap();
    sw::actions::archive::archive_deferred(&id).unwrap();
    assert!(!task(&id).b("archivedAt"));
    // its clean-up through after you asked: archived
    sw::store::tasks::set(&id, json!({ "cleaned": 8 })).unwrap();
    sw::actions::archive::archive_deferred(&id).unwrap();
    assert!(task(&id).b("archivedAt"));
}

#[test]
fn an_issue_number_under_the_first_decision_hides_none_of_them_in_the_list_or_the_panel() {
    let w = world();
    let id = w.add("Ship it");
    std::fs::write(sw::store::files::dir_of(&id).join("closing.md"), "Merged.\n\n## Waiting for the human\n- Approve production install.\n#42 tracks the deployment.\n- Confirm the maintenance window.\n").unwrap();
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert_eq!(task(&id).at("leftForHuman"), &json!(["Approve production install. #42 tracks the deployment.", "Confirm the maintenance window."]));
    let r = row(&id);
    assert!(r.s("note").contains("Confirm the maintenance window."), "the list: {}", r.s("note"));
    let panel = super::page(&as_row(&r), 200, true);
    assert!(panel.contains("Confirm the maintenance window."), "the task panel: {panel}");
}

#[test]
fn a_deferred_archive_goes_on_once_its_agent_is_proved_gone_even_with_its_checkout_kept() {
    let w = world();
    let id = w.add("Ship it");
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    // its agent proved gone, and then the closeout held (words may sit unsent at its shell): nothing by itself
    sw::store::tasks::set(&id, json!({ "archiveAfterTidy": 5, "kept": ["closeout 未確認: its agent left, and its shell may hold words typed and not sent; archive the task to close its space"], "closeout": { "phase": "agent_exited", "sentAt": 4, "exitedAt": 6 } })).unwrap();
    sw::actions::archive::archive_deferred(&id).unwrap();
    assert!(!task(&id).b("archivedAt"));
    // the closeout held (not proved): nothing by itself
    sw::store::tasks::set(&id, json!({ "archiveAfterTidy": 5, "kept": ["closeout 未確認: no Agent Memory queue"], "closeout": { "phase": "checkpointing", "sentAt": 4 } })).unwrap();
    sw::actions::archive::archive_deferred(&id).unwrap();
    assert!(!task(&id).b("archivedAt"));
    // an agent gone in an earlier round proves nothing for this one
    sw::store::tasks::set(&id, json!({ "closeout": { "phase": "agent_exited", "sentAt": 1, "exitedAt": 2 } })).unwrap();
    sw::actions::archive::archive_deferred(&id).unwrap();
    assert!(!task(&id).b("archivedAt"));
    // its agent proved gone since you asked, its checkout kept for its changes: archived, the checkout stays
    sw::store::tasks::set(&id, json!({ "kept": ["the worktree has changes"], "closeout": { "phase": "agent_exited", "sentAt": 4, "exitedAt": 6 } })).unwrap();
    sw::actions::archive::archive_deferred(&id).unwrap();
    assert!(task(&id).b("archivedAt"));
}

#[test]
fn a_decision_written_in_bold_waits_for_you_and_archiving_every_done_task_leaves_it() {
    let w = world();
    let id = w.add("Ship it");
    std::fs::write(sw::store::files::dir_of(&id).join("closing.md"), "Merged.\n\n## Waiting for the human\n**Approve the staging rollout.**\n").unwrap();
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert_eq!(task(&id).at("leftForHuman"), &json!(["**Approve the staging rollout.**"]));
    let swept = sw::actions::archive_done::archive_done(None).unwrap();
    assert!(swept.archived.is_empty() && !task(&id).b("archivedAt"), "{}", swept.said);
    assert_eq!(group_of(&as_row(&row(&id))), "needs you");
}


#[test]
fn round_20_taken_up_again_its_last_words_of_the_round_before_decide_nothing() {
    let w = world();
    let id = w.add("Ship it");
    sw::store::tasks::set(&id, json!({ "said": "Done.\n\n## Waiting for the human\nnone\n" })).unwrap();
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert!(!task(&id).has("leftForHuman"));
    sw::store::tasks::patch(&id, |t| t.put("stage", "working")).unwrap();
    // the new round's note, its file's time 100 ns before the old words were stamped
    let said_at = task(&id).at("saidAtNs").as_u64().unwrap_or(0).max(1_700_000_000_000_000_000);
    note_at(&id, "closing.md", "## Waiting for the human\n- OK to install v2\n", std::time::UNIX_EPOCH + std::time::Duration::from_nanos(said_at - 100));
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert_eq!(task(&id).at("leftForHuman"), &json!(["OK to install v2"]));
}
