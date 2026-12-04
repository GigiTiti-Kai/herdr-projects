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
    assert_eq!(task(&id).at("leftForHuman"), &json!(["Approve the staging rollout."]));
    let swept = sw::actions::archive_done::archive_done(None).unwrap();
    assert!(swept.archived.is_empty() && !task(&id).b("archivedAt"), "{}", swept.said);
    assert_eq!(group_of(&as_row(&row(&id))), "needs you");
}


#[test]
fn round_24_closing_md_decides_and_nothing_else_overrides_it() {
    let w = world();
    let done = |id: &str| { sw::store::tasks::patch(id, |t| t.put("stage", "done")).unwrap(); task(id) };
    // PRJ-2: a newer closing-note.md with no section hides nothing closing.md lists
    let a = w.add("A");
    note(&a, "closing.md", "## Waiting for the human\n- Approve the production deploy.\n", 60);
    note(&a, "closing-note.md", "Fixed the review.\n", 0);
    assert_eq!(done(&a).at("leftForHuman"), &json!(["Approve the production deploy."]));
    // PRJ-3: a final message saying none hides nothing closing.md lists
    let b = w.add("B");
    note(&b, "closing.md", "## Waiting for the human\n- Approve the production deploy.\n", 60);
    sw::store::tasks::set(&b, json!({ "said": "Done.\n\n## Waiting for the human\nnone\n" })).unwrap();
    assert_eq!(done(&b).at("leftForHuman"), &json!(["Approve the production deploy."]));
    // PRJ-4: closing.md with no section leaves nothing, whatever a final message lists
    let c = w.add("C");
    note(&c, "closing.md", "Merged.\n", 60);
    sw::store::tasks::set(&c, json!({ "said": "## Waiting for the human\n- Approve something.\n" })).unwrap();
    assert!(!done(&c).has("leftForHuman"));
    // no closing.md: the note its agent wrote; no note at all: its last words
    let d = w.add("D");
    note(&d, "closing-note.md", "## Waiting for the human\n- From the note.\n", 0);
    assert_eq!(done(&d).at("leftForHuman"), &json!(["From the note."]));
    let e = w.add("E");
    sw::store::tasks::set(&e, json!({ "said": "## Waiting for the human\n- From its last words.\n" })).unwrap();
    assert_eq!(done(&e).at("leftForHuman"), &json!(["From its last words."]));
}

#[test]
fn through_the_whole_finish_line_closing_md_decides_whatever_the_last_message_says() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "## Waiting for the human\n- OK to install\n", "said": "Done.\n\n## Waiting for the human\nnone\n" }] }));
    let id = to_approval(&w, "Ship it");
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done");
    assert_eq!(t.at("leftForHuman"), &json!(["OK to install"]), "said {:?}", t.s("said"));
}

#[test]
fn taken_up_again_the_new_rounds_closing_md_decides() {
    let w = world();
    let id = w.add("Ship it");
    note(&id, "closing.md", "## Waiting for the human\nnone\n", 60);
    sw::store::tasks::set(&id, json!({ "said": "Done.\n\n## Waiting for the human\nnone\n" })).unwrap();
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert!(!task(&id).has("leftForHuman"));
    sw::store::tasks::patch(&id, |t| t.put("stage", "working")).unwrap();
    note(&id, "closing.md", "## Waiting for the human\n- OK to install v2\n", 0);
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert_eq!(task(&id).at("leftForHuman"), &json!(["OK to install v2"]));
}
