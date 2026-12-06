//! Codex puts a skill it was asked for (`$session-close …`) into the conversation as a message of its own, right after
//! the words typed: the turn is still the one those words began (agents/read_turn.rs), so a closeout's reply is known.
use serde_json::json;

#[test]
fn a_skill_codex_puts_in_after_the_words_typed_is_not_what_the_turn_was_asked() {
    let dir = std::env::temp_dir().join(format!("codex-skill-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("rollout.jsonl");
    let user = |at: &str, text: &str| json!({ "timestamp": at, "type": "response_item", "payload": { "type": "message", "role": "user", "content": [{ "type": "input_text", "text": text }] } });
    let rows = [
        json!({ "timestamp": "2026-11-01T08:47:11.496Z", "type": "event_msg", "payload": { "type": "task_started" } }),
        user("2026-11-01T08:47:12.057Z", &sw::land::closeout::prompt("codex")),
        user("2026-11-01T08:47:12.065Z", "<skill>\n<name>session-close</name>\n<path>/skills/session-close/SKILL.md</path>\n---\nname: session-close"),
        json!({ "timestamp": "2026-11-01T08:48:25.000Z", "type": "response_item", "payload": { "type": "message", "role": "assistant", "phase": "final_answer", "content": [{ "type": "output_text", "text": "Saved.\nsafe to Exit" }] } }),
        json!({ "timestamp": "2026-11-01T08:48:25.820Z", "type": "event_msg", "payload": { "type": "task_complete", "last_agent_message": "Saved.\nsafe to Exit" } }),
    ];
    std::fs::write(&file, rows.iter().map(|r| r.to_string()).collect::<Vec<_>>().join("\n") + "\n").unwrap();
    let turn = sw::agents::read_turn::read_codex(&file, 1 << 20).unwrap();
    assert!(turn.asked.starts_with("$session-close ") && turn.asked.contains(sw::land::closeout::WORDS), "{}", turn.asked);
    assert!(turn.finished && sw::land::closeout::safe(&turn.said));
    let _ = std::fs::remove_dir_all(&dir);
}
