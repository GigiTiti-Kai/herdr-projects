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
    assert_eq!(items("**Waiting for the human**\n\n1. OK to deploy\nAlso noticed:\n- z"), Some(vec!["OK to deploy".to_string()]));
    assert_eq!(items("Waiting for the human:\nInstall the merged main\nTurn on X\n"), two);
    assert_eq!(items("## Waiting for the human\nThe following need your OK:\n- Install the merged main\n- Turn on X\n"), two, "a lead-in is no item");
    assert_eq!(items("## Waiting for the human\n以下が残っています：\n- 本番への反映\n"), Some(vec!["本番への反映".to_string()]));
    assert_eq!(items("## Waiting for the human\n- None from this task, but the install needs your OK\n- なし（ただし本番は要承認）\n").map(|v| v.len()), Some(2), "none with more after it is shown");
    for none in ["Waiting for the human:\nnone\n", "## Waiting for the human\n- None.\n", "## Waiting for the human\nなし\n", "## Waiting for the human\n- 特になし。\n", "## Waiting for the human\n"] {
        assert_eq!(items(none), Some(vec![]), "{none}");
    }
    assert_eq!(items("A section headed exactly \"Waiting for the human\" is required."), None, "words about the heading are not one");
    assert_eq!(items("Merged, nothing else."), None);
}

#[test]
fn a_done_task_whose_note_leaves_you_something_waits_for_you_until_archived() {
    let (_w, id) = merged_with("Merged.\n\n## Waiting for the human\n- OK to install the merged main into production\n");
    let t = task(&id);
    assert_eq!(t.at("leftForHuman"), &json!(["OK to install the merged main into production"]));
    let r = row(&id);
    assert_eq!(r.s("state"), "blocked");
    assert_eq!(r.s("note"), "Waiting for you: OK to install the merged main into production");
    assert_eq!(group_of(&as_row(&r)), "needs you");
    // Archiving every done task leaves it: it waits for you. Archiving it alone is how you say it is seen to.
    assert_eq!(sw::actions::archive_done::left_why(&as_row(&r)), "waiting");
    sw::actions::archive::archive(&id).unwrap();
    assert_eq!(row(&id).s("state"), "done");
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
