//! Where an agent stood in the turn it is on, read from its own saved conversation, never from its screen: all its own
//! words since the turn's prompt (what it did, what it meant to do next) and the last plan or to-do list it kept.
//! Claude Code (its TodoWrite), Codex (its update_plan) and pi; for another program nothing. For a fresh session's
//! hand-over note (limits).
use super::read_turn::{tail_lines, TAIL};
use crate::json::*;
use std::path::Path;

/// Its words of this turn, the last `MOST` of them, each cut at `LONG` characters.
const MOST: usize = 12;
const LONG: usize = 1200;
fn cut(s: &str) -> String { let s = s.trim(); if s.chars().count() <= LONG { s.to_string() } else { format!("{}…", s.chars().take(LONG).collect::<String>()) } }
/// One entry of a conversation, as far as this is concerned.
enum Item { Prompt, Words(Vec<String>), Todos(Vec<String>), Other }
fn texts(content: &Value, kinds: &[&str]) -> Vec<String> {
    match content {
        Value::String(s) => vec![s.clone()],
        _ => content.as_array().map(|a| a.iter().filter(|x| kinds.contains(&x.s("type"))).map(|x| x.t("text")).collect()).unwrap_or_default(),
    }.into_iter().filter(|s| !s.trim().is_empty()).map(|s| cut(&s)).collect()
}
fn status(s: &str) -> &'static str { match s { "completed" => "done", "in_progress" => "in progress", _ => "to do" } }
/// What one entry holds: one item, or for a Claude Code message its words and its to-do list.
fn items(kind: &str, e: &Value) -> Vec<Item> {
    match kind {
        "claude" => {
            if e.b("isSidechain") { return vec![]; }
            let m = e.at("message");
            if e.s("type") == "user" && !e.b("isMeta") && !e.b("isCompactSummary") && !texts(m.at("content"), &["text"]).is_empty() { return vec![Item::Prompt]; }
            if e.s("type") != "assistant" { return vec![]; }
            let todo = m.arr("content").iter().rev().find(|b| b.s("type") == "tool_use" && b.s("name") == "TodoWrite");
            std::iter::once(Item::Words(texts(m.at("content"), &["text"])))
                .chain(todo.map(|x| Item::Todos(x.at("input").arr("todos").iter().map(|x| format!("[{}] {}", status(x.s("status")), cut(x.s("content")))).collect())))
                .collect()
        }
        "codex" => {
            let p = e.at("payload");
            if e.s("type") != "response_item" { return vec![]; }
            vec![match (p.s("type"), p.s("role")) {
                ("message", "user") => Item::Prompt,
                ("message", "assistant") => Item::Words(texts(p.at("content"), &["output_text", "text"])),
                ("function_call", _) if p.s("name") == "update_plan" => {
                    let args: Value = serde_json::from_str(p.s("arguments")).unwrap_or(Value::Null);
                    Item::Todos(args.arr("plan").iter().map(|x| format!("[{}] {}", status(x.s("status")), cut(x.s("step")))).collect())
                }
                _ => Item::Other,
            }]
        }
        "pi" => {
            let m = e.at("message");
            if e.s("type") != "message" { return vec![]; }
            vec![match m.s("role") { "user" => Item::Prompt, "assistant" => Item::Words(texts(m.at("content"), &["text"])), _ => Item::Other }]
        }
        _ => vec![],
    }
}
/// (its words of this turn, oldest first; its last plan or to-do list as lines: "[done] …", "[in progress] …", "[to do] …").
pub fn progress(kind: &str, file: &Path) -> (Vec<String>, Vec<String>) {
    if !["claude", "codex", "pi"].contains(&kind) { return (vec![], vec![]); }
    let Ok(lines) = tail_lines(file, TAIL) else { return (vec![], vec![]) };
    let items: Vec<Item> = lines.iter().flat_map(|e| items(kind, e)).collect();
    let from = items.iter().rposition(|i| matches!(i, Item::Prompt)).map(|i| i + 1).unwrap_or(0);
    let (mut words, mut todos) = (vec![], vec![]);
    for i in items.into_iter().skip(from) {
        match i {
            Item::Words(w) => words.extend(w),
            Item::Todos(t) => todos = t,
            _ => {}
        }
    }
    let skip = words.len().saturating_sub(MOST);
    (words.split_off(skip), todos)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(name: &str, lines: &[Value]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("turn-progress-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(name);
        std::fs::write(&f, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        f
    }
    #[test]
    fn words_and_todos_of_the_turn_only() {
        let claude = file("c.jsonl", &[
            json!({ "type": "user", "message": { "content": "First turn." } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Old words." }] } }),
            json!({ "type": "user", "message": { "content": "Go on." } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Did A." }, { "type": "tool_use", "name": "TodoWrite", "input": { "todos": [{ "content": "A", "status": "completed" }, { "content": "B", "status": "pending" }] } }] } }),
            json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "content": "ok" }] } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Next: B." }] } }),
        ]);
        assert_eq!(progress("claude", &claude), (vec!["Did A.".to_string(), "Next: B.".into()], vec!["[done] A".to_string(), "[to do] B".into()]));
        let codex = file("x.jsonl", &[
            json!({ "type": "response_item", "payload": { "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Go on." }] } }),
            json!({ "type": "response_item", "payload": { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Did A." }] } }),
            json!({ "type": "response_item", "payload": { "type": "function_call", "name": "update_plan", "arguments": "{\"plan\":[{\"step\":\"A\",\"status\":\"completed\"},{\"step\":\"B\",\"status\":\"in_progress\"}]}" } }),
            json!({ "type": "response_item", "payload": { "type": "function_call_output", "output": "ok" } }),
            json!({ "type": "response_item", "payload": { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Left: B." }] } }),
        ]);
        assert_eq!(progress("codex", &codex), (vec!["Did A.".to_string(), "Left: B.".into()], vec!["[done] A".to_string(), "[in progress] B".into()]));
        assert_eq!(progress("opencode", &codex), (vec![], vec![]));
    }
}
