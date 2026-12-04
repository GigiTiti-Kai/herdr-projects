//! What a finished task leaves for you (docs/left-for-human.md): the lines under the "Waiting for the human" heading of
//! its closing note keep its row waiting for you once it is done, until you archive it; "none", or no heading, leaves
//! it done as ever.
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;
use sw::shown::states::{as_row, group_of};
use sw::store::left_for_human::items;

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
fn the_section_is_read_in_the_shapes_agents_write_it() {
    let two = Some(vec!["Install the merged main".to_string(), "Turn on X".to_string()]);
    assert_eq!(items("Done.\n\n## Waiting for the human\n- Install the merged main\n- Turn on X\n\n## Also noticed\n- y"), two);
    assert_eq!(items("**Waiting for the human**\n\n1. OK to deploy\n\nAlso noticed:\n- z"), Some(vec!["OK to deploy".to_string()]));
    assert_eq!(items("Waiting for the human:\nInstall the merged main\nTurn on X\n"), two);
    assert_eq!(items("## Waiting for the human\nThe following need your OK:\n- Install the merged main\n- Turn on X\n"), two, "a lead-in is no item");
    assert_eq!(items("## Waiting for the human\n以下が残っています：\n- 本番への反映\n"), Some(vec!["本番への反映".to_string()]));
    assert_eq!(items("## Waiting for the human\n- None from this task, but the install needs your OK\n- なし（ただし本番は要承認）\n").map(|v| v.len()), Some(2), "none with more after it is shown");
    for none in ["Waiting for the human:\nnone\n", "## Waiting for the human\n- None.\n", "## Waiting for the human\nなし\n", "## Waiting for the human\n- 特になし。\n", "## Waiting for the human\n"] {
        assert_eq!(items(none), Some(vec![]), "{none}");
    }
    assert_eq!(items("## Waiting for the human\n- Install the merged main\n\n- Turn on X\n\nThanks for reading.\n"), two, "a blank line inside the list ends nothing");
    assert_eq!(items("## Waiting for the human\n- **None**\n"), Some(vec![]), "a bold none is none");
    let paragraph = "## Waiting for the human\n- Approve the production install.\n\n  It runs the migration, so pick a quiet hour.\n\n- Confirm the maintenance window.\n";
    assert_eq!(items(paragraph), Some(vec!["Approve the production install. It runs the migration, so pick a quiet hour.".to_string(), "Confirm the maintenance window.".to_string()]), "a paragraph inside an item hides nothing after it");
    assert_eq!(items("## Waiting for the human\n- Approve the install\n  of the merged main\n- Turn on X\n"), Some(vec!["Approve the install of the merged main".to_string(), "Turn on X".to_string()]), "a wrapped line");
    assert_eq!(items("## Waiting for the human\n- none\n\n  Nothing else waits.\n\nThanks.\n"), Some(vec![]), "under a none, its paragraph adds nothing");
    let both = |a: &str| vec![format!("Approve the production install. {a}"), "Confirm the maintenance window.".to_string()];
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\n\n  **It runs the migration.**\n\n- Confirm the maintenance window.\n"), Some(both("**It runs the migration.**")), "a bold paragraph inside an item");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\n\n  It runs the migration,\nso pick a quiet hour.\n\n- Confirm the maintenance window.\n"), Some(both("It runs the migration, so pick a quiet hour.")), "a lazily wrapped paragraph");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\nIt runs the migration.\n- Confirm the maintenance window.\n"), Some(both("It runs the migration.")), "a lazy line straight under the item");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\n**Maintenance can wait until Friday.**\n- Confirm the maintenance window.\n"), Some(both("**Maintenance can wait until Friday.**")), "a bold lazy line");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\nIt needs these steps:\n- Confirm the maintenance window.\n"), Some(both("It needs these steps:")), "a lazy line ending in a colon");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\n## Also noticed\n- z\n"), Some(vec!["Approve the production install.".to_string()]), "a # heading straight under it still ends it");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\n#42 tracks the deployment.\n- Confirm the maintenance window.\n"), Some(both("#42 tracks the deployment.")), "an issue number is no heading");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\n####### seven marks\n- Confirm the maintenance window.\n"), Some(both("####### seven marks")), "seven # are no heading");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\n#\n- Confirm the maintenance window.\n"), Some(vec!["Approve the production install.".to_string()]), "a bare # is an empty heading");
    let two = vec!["Approve production install.".to_string(), "Confirm the maintenance window.".to_string()];
    assert_eq!(items("## Waiting for the human\n1. Approve production install.\n2.\tConfirm the maintenance window.\n"), Some(two.clone()), "a tab after an ordered mark");
    assert_eq!(items("## Waiting for the human\n-\tApprove production install.\n*\tConfirm the maintenance window.\n"), Some(two.clone()), "a tab after a bullet");
    assert_eq!(items("## Waiting for the human\n### Production rollout\n- Approve production install.\n\n### Maintenance\n\n- Confirm the maintenance window.\n\n## Also noticed\n- z\n"), Some(two.clone()), "headings inside it");
    assert_eq!(items("# Waiting for the human\n## Rollout\n- Approve production install.\n# Notes\n- z\n"), Some(vec!["Approve production install.".to_string()]), "a heading of its own level ends it");
    assert_eq!(items("Notes:\n\n    ## Waiting for the human\n    - Example only.\n"), None, "an indented code block is no heading");
    assert_eq!(items("Notes:\n\n\t## Waiting for the human\n\t- Example only.\n"), None, "nor one indented by a tab");
    assert_eq!(items("## Waiting for the human\n\n    - Example only.\n"), Some(vec![]), "nor are its lines items");
    assert_eq!(items("## Waiting for the human\n- Approve production install.\n\n### Maintenance\n\nConfirm the maintenance window.\n"), Some(two.clone()), "a plain line under a heading inside it, after a blank line");
    for sp in [" ", "  ", "   "] { assert_eq!(items(&format!("## Waiting for the human\n- Approve production install.\n\n{sp}### Maintenance\n\nConfirm the maintenance window.\n")), Some(two.clone()), "a heading inside it {} spaces in", sp.len()); }
    assert_eq!(items("## Waiting for the human\n**Approve the staging rollout.**\n"), Some(vec!["**Approve the staging rollout.**".to_string()]), "a decision in bold");
    assert_eq!(items("## Waiting for the human\n- Approve production install.\n\n**Notes**\nwhatever\n"), Some(vec!["Approve production install.".to_string()]), "a bold paragraph past a blank line ends it");
    assert_eq!(items("## Waiting for the human\n- Approve production install.\n\nExample:\n```\n    ```\n## Waiting for the human\n- Sample approval only\n```\n"), Some(vec!["Approve production install.".to_string()]), "a fence four spaces in closes nothing");
    assert_eq!(items("## Waiting for the human ##\n- Approve the maintenance window\n"), Some(vec!["Approve the maintenance window".to_string()]), "a heading with closing hashes");
    assert_eq!(items("## Waiting for the human\n- None\n\nThat is all.\n"), Some(vec![]), "a paragraph after it is no item");
    let fenced = "## Waiting for the human\n- Approve the window\n\nA template:\n```markdown\n## Waiting for the human\nnone\n```\n";
    assert_eq!(items(fenced), Some(vec!["Approve the window".to_string()]), "an example in a fence is no section");
    assert_eq!(items("Use this shape:\n~~~\n## Waiting for the human\n- Sample approval\n~~~\n"), None, "a fenced example alone lists nothing");
    assert_eq!(items(A_SECTION_EXAMPLE), None);
    let longer = "## Waiting for the human\n- Approve the window\n\n````markdown\n```\n## Waiting for the human\nnone\n```\n````\n";
    assert_eq!(items(longer), Some(vec!["Approve the window".to_string()]), "a shorter fence inside a longer one closes nothing");
    assert_eq!(items("~~~\n```\n## Waiting for the human\n- Sample only\n```\n~~~\n"), None, "a fence of the other mark inside closes nothing");
    assert_eq!(items("A section headed exactly \"Waiting for the human\" is required."), None, "words about the heading are not one");
    assert_eq!(items("Merged, nothing else."), None);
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

const A_SECTION_EXAMPLE: &str = "```\n## Waiting for the human\n- OK to deploy\n```";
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
    let done = || { sw::store::tasks::patch(&id, |t| t.put("stage", "working")).unwrap(); sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap(); task(&id) };
    assert_eq!(done().at("leftForHuman"), &json!(["OK to install"]));
    // a newer copy of its note with no section at all: nothing is left, the older note brings nothing back
    note(&id, "closing.md", "Fixed what the review asked.\n", 60);
    assert!(!done().has("leftForHuman"));
    // its last words, newer than every note, list none: the older note's approval stays cleared
    note(&id, "closing.md", "## Waiting for the human\n- OK to install\n", 30);
    sw::store::tasks::set(&id, json!({ "said": "Done.\n\n## Waiting for the human\nnone\n" })).unwrap();
    assert!(!done().has("leftForHuman"), "the newest words cleared it");
    // last words without the section say nothing either way: the note decides
    sw::store::tasks::set(&id, json!({ "said": "Done." })).unwrap();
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
