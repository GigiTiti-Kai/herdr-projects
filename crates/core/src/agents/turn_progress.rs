//! Where an agent stood in the turn it is on, read from its own saved conversation, never from its screen: its own
//! words since the turn's prompt (what it did, what it meant to do next) and the last to-do list it kept. Claude Code
//! only; for another program, "" (the caller has its last message). For a fresh session's hand-over note (limits).
use super::read_turn::{tail_lines, TAIL};
use crate::json::*;
use std::path::Path;

/// Its words of this turn, the last `MOST` of them, each cut at `LONG` characters.
const MOST: usize = 8;
const LONG: usize = 1200;
fn cut(s: &str) -> String { let s = s.trim(); if s.chars().count() <= LONG { s.to_string() } else { format!("{}…", s.chars().take(LONG).collect::<String>()) } }
/// A prompt: a user entry with text of its own (not a tool's result, not a note of the program's, not a helper's).
fn is_prompt(e: &Value) -> bool {
    if e.s("type") != "user" || e.b("isMeta") || e.b("isSidechain") || e.b("isCompactSummary") { return false; }
    match e.at("message").at("content") { Value::String(s) => !s.trim().is_empty(), Value::Array(a) => a.iter().any(|x| x.s("type") == "text"), _ => false }
}
/// (its words of this turn, oldest first; its last to-do list as lines: "[done] …", "[in progress] …", "[to do] …").
pub fn progress(kind: &str, file: &Path) -> (Vec<String>, Vec<String>) {
    if kind != "claude" { return (vec![], vec![]); }
    let Ok(lines) = tail_lines(file, TAIL) else { return (vec![], vec![]) };
    let from = lines.iter().rposition(is_prompt).map(|i| i + 1).unwrap_or(0);
    let (mut words, mut todos) = (vec![], vec![]);
    for e in &lines[from..] {
        if e.s("type") != "assistant" || e.b("isSidechain") { continue; }
        for b in e.at("message").arr("content") {
            if b.s("type") == "text" && !b.s("text").trim().is_empty() { words.push(cut(b.s("text"))); }
            if b.s("type") == "tool_use" && b.s("name") == "TodoWrite" {
                todos = b.at("input").arr("todos").iter().map(|x| format!("[{}] {}", match x.s("status") { "completed" => "done", "in_progress" => "in progress", _ => "to do" }, cut(x.s("content")))).collect();
            }
        }
    }
    let skip = words.len().saturating_sub(MOST);
    (words.split_off(skip), todos)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_and_todos_of_the_turn_only() {
        let dir = std::env::temp_dir().join(format!("turn-progress-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("c.jsonl");
        let lines = [
            json!({ "type": "user", "message": { "content": "First turn." } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Old words." }] } }),
            json!({ "type": "user", "message": { "content": "Go on." } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Did A." }, { "type": "tool_use", "name": "TodoWrite", "input": { "todos": [{ "content": "A", "status": "completed" }, { "content": "B", "status": "pending" }] } }] } }),
            json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "content": "ok" }] } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Next: B." }] } }),
        ];
        std::fs::write(&f, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        assert_eq!(progress("claude", &f), (vec!["Did A.".to_string(), "Next: B.".into()], vec!["[done] A".to_string(), "[to do] B".into()]));
        assert_eq!(progress("codex", &f), (vec![], vec![]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
