//! Whether an agent's input box is empty before the board types into it (land/input_box.rs), read from real screens:
//! the `.ansi` files in input_box/ are the ends of Claude Code's and Codex's terminals as `herdr pane read --format
//! ansi` gave them (2026-11-09), empty and with words left unsent. Only an empty box is ever taken for empty.
use sw::land::closeout::draft;

fn screen(name: &str) -> String { std::fs::read_to_string(format!("{}/tests/cleanup_retry/closeout/input_box/{name}.ansi", env!("CARGO_MANIFEST_DIR"))).unwrap() }

#[test]
fn claude_code_s_box_between_two_rules_and_codex_s_with_its_faint_placeholder_are_empty() {
    for f in ["claude-empty", "claude-empty-after-turn", "codex-empty"] { assert_eq!(draft(&screen(f)), Some(String::new()), "{f}"); }
}

#[test]
fn words_left_unsent_are_never_taken_for_empty() {
    for f in ["claude-draft", "claude-multiline-draft", "claude-border-draft", "claude-glyph-draft", "codex-draft", "codex-multiline-draft", "codex-blank-lines-draft", "codex-border-draft", "synthetic-placeholder-with-text"] {
        let d = draft(&screen(f));
        assert!(d.as_ref().is_some_and(|d| !d.is_empty()), "{f}: {d:?}");
    }
    assert!(draft(&screen("codex-draft")).unwrap().contains("hello draft"));
}

#[test]
fn as_plain_text_a_codex_placeholder_is_words_and_a_framed_box_is_as_before() {
    // without its colours nothing tells a placeholder from words of yours
    assert_ne!(draft("› Ask Codex to do anything\n\n  GPT high · Context 0% used"), Some(String::new()));
    assert_eq!(draft("Done.\n╭──\n│ ❯ \n╰──"), Some(String::new()));
    assert_eq!(draft("Done.\n────\n❯ \n────\n  status"), Some(String::new()));
    assert_ne!(draft("Done.\n────\n❯ fix the\n────"), Some(String::new()));
    // a rule typed in a draft is indented, never the box's own end
    assert_ne!(draft("────\n❯ \n  ────\n────"), Some(String::new()));
    assert_eq!(draft("no box at all"), None);
    // a box with its own background and nothing under its mark: its end was found too soon, never taken for empty
    assert_ne!(draft("\x1b[48;5;236m›\x1b[0m\x1b[48;5;236m   \x1b[0m\n  status"), Some(String::new()));
}
