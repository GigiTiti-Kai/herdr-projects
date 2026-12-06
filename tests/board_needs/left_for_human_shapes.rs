//! The shapes a "Waiting for the human" section is written in, read as Markdown reads them (store/left_for_human.rs):
//! list marks, continuations, headings inside it and inside its items, fences and code blocks, bold, "none".
use crate::common;
use common::*;
use sw::json::*;
use sw::store::left_for_human::items;

const A_SECTION_EXAMPLE: &str = "```\n## Waiting for the human\n- OK to deploy\n```";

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
    // A none with a note in brackets on why is none (an ask in words outside the list too: the owner's accepted risk); a
    // bracket with a but or an ask in it, or words after it, are items.
    for none in ["## Waiting for the human\nnone（受容リスクの記録は decisions/x.md に残した）\n", "## Waiting for the human\n- None (recorded in the PR).\n", "## Waiting for the human\nなし（記録済み）。\n", "## Waiting for the human\nnone (button colours were checked)\n", "## Waiting for the human\nなし（対応不要）\n", "## Waiting for the human\nnone (no need to act)\n", "## Waiting for the human\nnone (only docs changed)\n", "## Waiting for the human\nなし（本番は承認が必要）\n", "## Waiting for the human\nnone (prod needs approval)\n"] {
        assert_eq!(items(none), Some(vec![]), "{none}");
    }
    for item in ["## Waiting for the human\nnone (but restart the board)\n", "## Waiting for the human\n- None (x), but turn on X\n", "## Waiting for the human\n- なし（但し本番は要承認）\n", "## Waiting for the human\n- None (x), but turn on X (see PR)\n", "## Waiting for the human\nnone（記録済み）。本番の反映は要承認（手順は PR）\n", "## Waiting for the human\n- none (x)\n  Restart the board (y)\n", "## Waiting for the human\n- なし（本番反映は要承認）\n", "## Waiting for the human\nnone (restart the board)\n", "## Waiting for the human\nNothing (apart from enabling X)\n", "## Waiting for the human\nなし（ただ、本番は承認が必要）\n", "## Waiting for the human\nnone (unless prod needs a restart)\n", "## Waiting for the human\nなし（記録済み。ただし本番は別途対応）\n", "## Waiting for the human\nnone (docs updated; but the cron must be re-enabled)\n"] {
        assert_eq!(items(item).map(|v| v.len()), Some(1), "{item}");
    }
    assert_eq!(items("## Waiting for the human\n- Install the merged main\n\n- Turn on X\n\n## Notes\nThanks for reading.\n"), two, "a blank line inside the list ends nothing");
    // Under a `#` heading only a heading ends it: a paragraph past a blank line is one more item, shown rather than buried.
    assert_eq!(items("## Waiting for the human\n- Install the merged main\n\nThanks for reading.\n").map(|v| v.len()), Some(2));
    // Under a heading in bold, a paragraph past a blank line after its items ends it.
    assert_eq!(items("**Waiting for the human**\n- Install the merged main\n\nThanks for reading.\n"), Some(vec!["Install the merged main".to_string()]));
    assert_eq!(items("## Waiting for the human\n- **None**\n"), Some(vec![]), "a bold none is none");
    let paragraph = "## Waiting for the human\n- Approve the production install.\n\n  It runs the migration, so pick a quiet hour.\n\n- Confirm the maintenance window.\n";
    assert_eq!(items(paragraph), Some(vec!["Approve the production install. It runs the migration, so pick a quiet hour.".to_string(), "Confirm the maintenance window.".to_string()]), "a paragraph inside an item hides nothing after it");
    assert_eq!(items("## Waiting for the human\n- Approve the install\n  of the merged main\n- Turn on X\n"), Some(vec!["Approve the install of the merged main".to_string(), "Turn on X".to_string()]), "a wrapped line");
    assert_eq!(items("## Waiting for the human\n- none\n\n  Nothing else waits.\n\n## Notes\nThanks.\n"), Some(vec![]), "under a none, its paragraph adds nothing");
    let both = |a: &str| vec![format!("Approve the production install. {a}"), "Confirm the maintenance window.".to_string()];
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\n\n  **It runs the migration.**\n\n- Confirm the maintenance window.\n"), Some(both("It runs the migration.")), "a bold paragraph inside an item");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\n\n  It runs the migration,\nso pick a quiet hour.\n\n- Confirm the maintenance window.\n"), Some(both("It runs the migration, so pick a quiet hour.")), "a lazily wrapped paragraph");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\nIt runs the migration.\n- Confirm the maintenance window.\n"), Some(both("It runs the migration.")), "a lazy line straight under the item");
    assert_eq!(items("## Waiting for the human\n- Approve the production install.\n**Maintenance can wait until Friday.**\n- Confirm the maintenance window.\n"), Some(both("Maintenance can wait until Friday.")), "a bold lazy line");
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
    // one space in: a heading of the section's own; as far in as the item's text: inside that item, as Markdown reads it.
    // Either way no decision is lost.
    assert_eq!(items("## Waiting for the human\n- Approve production install.\n\n ### Maintenance\n\nConfirm the maintenance window.\n"), Some(two.clone()), "a heading inside it one space in");
    for sp in ["  ", "   "] {
        let got = items(&format!("## Waiting for the human\n- Approve production install.\n\n{sp}### Maintenance\n\nConfirm the maintenance window.\n")).unwrap();
        assert_eq!(got, vec!["Approve production install. Maintenance".to_string(), two[1].clone()], "{} spaces in", sp.len());
    }
    assert_eq!(items("## Waiting for the human\n**Approve the staging rollout.**\n"), Some(vec!["Approve the staging rollout.".to_string()]), "a decision in bold");
    assert_eq!(items("**Waiting for the human**\n- Approve production install.\n\n**Notes**\nwhatever\n"), Some(vec!["Approve production install.".to_string()]), "under a bold heading, a bold paragraph past a blank line ends it");
    assert_eq!(items("## Waiting for the human\n- Approve production install.\n\nExample:\n```\n    ```\n## Waiting for the human\n- Sample approval only\n```\n"), Some(vec!["Approve production install.".to_string()]), "a fence four spaces in closes nothing");
    assert_eq!(items("## Waiting for the human ##\n- Approve the maintenance window\n"), Some(vec!["Approve the maintenance window".to_string()]), "a heading with closing hashes");
    assert_eq!(items("Waiting for the human:\n- None\n\nThat is all.\n"), Some(vec![]), "under a plain heading, a paragraph after it is no item");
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
fn round_17_a_second_bold_decision_past_a_blank_line_and_a_heading_inside_an_item_hide_nothing() {
    // F20: two bold decisions, a blank line between them, then the next section.
    let bold = "## Waiting for the human\n**Approve the production deployment.**\n\n**Approve the production rollback plan.**\n\n## Also noticed\n- x\n";
    assert_eq!(items(bold), Some(vec!["Approve the production deployment.".to_string(), "Approve the production rollback plan.".to_string()]));
    // F21: a heading two spaces in is inside the first list item, as Markdown reads it, not the section's end.
    let inside = "## Waiting for the human\n- Approve the production install.\n\n  ## Context\n\n  The window is short.\n\n- Confirm the database maintenance window.\n\n## Also noticed\n- x\n";
    let got = items(inside).unwrap();
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got[0].starts_with("Approve the production install.") && got[1] == "Confirm the database maintenance window.", "{got:?}");
    // the same through done: stored, and needs you
    let w = world();
    let id = w.add("Ship it");
    std::fs::write(sw::store::files::dir_of(&id).join("closing.md"), inside).unwrap();
    sw::store::tasks::patch(&id, |t| t.put("stage", "done")).unwrap();
    assert_eq!(task(&id).arr("leftForHuman").len(), 2);
    assert!(row(&id).s("note").contains("Confirm the database maintenance window."));
}

#[test]
fn round_18_a_nested_checklist_before_a_heading_in_the_item_and_a_rule_after_none() {
    // F22: a nested checklist, then a heading as far in as the outer item's text: still inside the outer item.
    let nested = "## Waiting for the human\n- Approve the production install.\n  - [ ] Check the backup first\n\n  ## Context\n\n  The window is short.\n\n- Confirm the database maintenance window.\n\n## Also noticed\n- x\n";
    let got = items(nested).unwrap();
    assert!(got.iter().any(|i| i == "Confirm the database maintenance window."), "{got:?}");
    assert!(got[0].starts_with("Approve the production install."), "{got:?}");
    // F23: a horizontal rule after an explicit none is no decision, in any of its spellings.
    for rule in ["---", "***", "___", "- - -", " * * *", "-----"] {
        assert_eq!(items(&format!("## Waiting for the human\nnone\n\n{rule}\n\n## Also noticed\n- x\n")), Some(vec![]), "{rule}");
    }
    assert_eq!(items("## Waiting for the human\n- OK to deploy\n\n---\n\n- OK to restart\n").map(|v| v.len()), Some(2), "a rule between two decisions hides neither");
}

#[test]
fn round_19_a_rule_inside_a_list_item_is_part_of_that_item() {
    // F24: a rule as far in as the outer item's text, between its nested checklist and its heading.
    let rule = "## Waiting for the human\n- Approve the production install.\n  - [ ] Check the backup first\n\n  ***\n\n  ## Context\n\n  The window is short.\n\n- Confirm the database maintenance window.\n\n## Also noticed\n- x\n";
    let got = items(rule).unwrap();
    assert!(got.iter().any(|i| i == "Confirm the database maintenance window."), "{got:?}");
    // F25: a rule four spaces in, inside an ordered None item: still none.
    assert_eq!(items("## Waiting for the human\n1. None.\n\n    - - -\n\n## Also noticed\n- x\n"), Some(vec![]));
    assert_eq!(items("## Waiting for the human\n1. None.\n\n   ***\n"), Some(vec![]));
    assert_eq!(items("## Waiting for the human\nnone\n\n    - - -\n"), Some(vec![]), "four in past a blank line, outside a list: a code block");
}

#[test]
fn round_20_a_code_example_that_is_a_list_item_of_its_own_hides_nothing_and_is_no_decision() {
    let fenced = "## Waiting for the human\n- ```sh\n  herdr-projects approve PRJ-1\n  ```\n- Approve the production install.\n\n## Also noticed\n- x\n";
    assert_eq!(items(fenced), Some(vec!["Approve the production install.".to_string()]));
    let tilde = "## Waiting for the human\n1. ~~~\n   ## Waiting for the human\n   - Sample only\n   ~~~\n2. Approve the production install.\n";
    assert_eq!(items(tilde), Some(vec!["Approve the production install.".to_string()]));
}

#[test]
fn round_21_a_code_example_in_a_list_tab_indented_or_left_open_hides_nothing() {
    let approve = Some(vec!["Approve the production install.".to_string()]);
    assert_eq!(items("## Waiting for the human\n- ```sh\n\techo example\n\t```\n- Approve the production install.\n"), approve, "tab-indented");
    assert_eq!(items("## Waiting for the human\n- ```\n  example\n- Approve the production install.\n"), approve, "left open: the next item ends it");
    assert_eq!(items("## Waiting for the human\n1. Run this first:\n\n\t\tcode\n2. Approve the production install.\n").map(|v| v.last().cloned()), Some(Some("Approve the production install.".to_string())), "an indented code block by tabs");
}

#[test]
fn round_22_a_quoted_note_is_never_the_section() {
    let quoted_none = "## Waiting for the human\n- Approve the production install.\n\n## Also noticed\nThe old note said:\n\n> ## Waiting for the human\n> none\n";
    assert_eq!(items(quoted_none), Some(vec!["Approve the production install.".to_string()]));
    assert_eq!(items("Done.\n\n> ## Waiting for the human\n> - Approve the old rollout.\n"), None, "a quoted section alone is none");
    assert_eq!(items("## Waiting for the human\n- Approve the install.\n\n> - A quoted decision\n").map(|v| v.len()), Some(1), "a quote inside it adds nothing");
}
