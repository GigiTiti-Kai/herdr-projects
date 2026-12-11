//! The board's own reply box on a row a seat tracks (update/answer.rs), as the human uses it: space on its question,
//! the answer typed, enter. The answer is kept on the row; no coordinator is started or told, no agent started, nothing
//! sent to the seat; and an answer typed for a question the seat has asked anew since is refused, the words kept.
use super::seats::{acted, sit};
use super::*;
use common::board::open;
use sw::board::state::Row;

fn question(ask: &str) -> Value {
    json!({ "ask": ask, "choices": [{ "label": "狭い幅", "result": "小さい画面で折返しを確認" }, { "label": "広い幅", "result": "一覧で一度に確認" }], "recommend": "狭い幅", "why": "折返しが起こる条件を先に試せる" })
}
/// A world whose chat has a Coordinator to send to, as on a real board: a reply that went the usual way would reach it.
fn asked(ask: &str) -> (World, String) {
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "claude" }), ..Default::default() });
    sit(&w, "1", None);
    let id = ok("open", with(waits(&w, "k"), json!({ "question": question(ask) })), &seat("1")).t("id");
    (w, id)
}

#[test]
fn space_on_its_question_and_enter_keep_the_answer_on_its_row_and_tell_no_coordinator() {
    let (w, id) = asked("どの幅で先に確認する？");
    let mut b = open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    let hints = b.screen(140).join("\n");
    assert!(hints.contains("answer its question") && !hints.contains("put an agent on this task"), "{hints}");
    b.press(&["space"]);
    assert!(b.s.reply && b.s.reply_id == id);
    let empty = b.screen(140).join("\n");
    assert!(empty.contains("your answer, kept on its row for its seat") && !empty.contains("goes to"), "{empty}");
    b.typed("狭い幅");
    let typing = b.screen(140).join("\n");
    assert!(typing.contains("answer PRJ-1's question: kept on its row for its seat") && !typing.contains("coordinator"), "{typing}");
    b.press(&["enter"]);
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("tracking").at("answer").s("choice"), t.at("tracking").at("answer").s("by")), ("progress", "狭い幅", "you"));
    assert!(t.at("tracking").at("question").is_null());
    // Nobody was started or told: no coordinator, no agent, nothing typed into any pane.
    assert!(sw::coordinator::state::all(&w.socket).iter().all(|co| sw::coordinator::state::get(co).map(|c| !c.b("pane")).unwrap_or(true)));
    assert!(acted(&w).is_empty(), "{:?}", acted(&w));
    assert_eq!(all().len(), 1);
}

#[test]
fn an_answer_typed_for_a_question_the_seat_has_since_replaced_is_refused_and_the_words_come_back() {
    let (w, id) = asked("どの幅で先に確認する？");
    let mut b = open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    b.press(&["space"]);
    b.typed("狭い幅");
    // While the human types, the seat asks something else.
    ok("update", json!({ "op": op(), "id": id, "revision": 1, "question": question("色の確認を先にする？") }), &seat("1"));
    b.load();
    b.press(&["enter"]);
    let t = task(&id);
    assert!(t.at("tracking").at("answer").is_null(), "{t:?}");
    assert_eq!(t.at("tracking").at("question").s("ask"), "色の確認を先にする？");
    let shown = b.screen(140).join("\n");
    assert!(shown.contains("asks another question since you began your answer"), "{shown}");
    assert!(b.s.value().contains("狭い幅") || b.s.draft_away.is_some(), "the words are kept: {:?}", b.s.value());
    // Read again, the same words sent again from the same box: they answer the question it asks now.
    b.press(&["enter"]);
    let a = task(&id).at("tracking").at("answer").clone();
    assert_eq!((a.s("ask"), a.s("text")), ("色の確認を先にする？", "狭い幅"), "{a:?}");
    assert!(acted(&w).is_empty(), "{:?}", acted(&w));
}

#[test]
fn words_put_away_keep_their_question_when_the_board_closes_and_opens_again() {
    let (w, id) = asked("どの幅で先に確認する？");
    let mut b = open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    b.press(&["space"]); b.typed("狭い幅"); b.press(&["esc"]);
    sw::board::run::prefs::save(&b.s);
    ok("update", json!({ "op": op(), "id": id, "revision": 1, "question": question("色の確認を先にする？") }), &seat("1"));
    // Another board, as after a close: space on the row takes the question it asks now, the words come back held to theirs.
    let mut b = open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    b.press(&["space", "ctrl+z"]);
    assert_eq!(b.s.value(), "狭い幅");
    b.press(&["enter"]);
    assert!(task(&id).at("tracking").at("answer").is_null());
}

#[test]
fn moved_to_another_tracked_row_the_answer_is_held_to_that_rows_own_question() {
    let (w, a) = asked("どの幅で先に確認する？");
    let other = ok("open", with(waits(&w, "k2"), json!({ "question": question("色の確認を先にする？") })), &seat("1")).t("id");
    let mut b = open(&w.root, 40);
    b.s.sel = a.clone(); b.load();
    b.press(&["space"]);
    let ids: Vec<String> = b.s.rows.iter().filter_map(|r| if let Row::Rec(o) = r { Some(o.t("id")) } else { None }).collect();
    let at = |x: &String| ids.iter().position(|i| i == x).unwrap();
    b.press(&[if at(&other) > at(&a) { "down" } else { "up" }]);
    assert!(b.s.reply && b.s.reply_id == other, "{:?}", b.s.reply_id);
    b.typed("広い幅"); b.press(&["enter"]);
    assert_eq!(task(&other).at("tracking").at("answer").s("ask"), "色の確認を先にする？");
    assert!(task(&a).at("tracking").at("answer").is_null() && task(&a).at("tracking").at("question").is_object());
}

#[test]
fn words_put_away_come_back_held_to_the_question_they_were_typed_for() {
    let (w, id) = asked("どの幅で先に確認する？");
    let mut b = open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    b.press(&["space"]); b.typed("狭い幅"); b.press(&["esc"]);
    assert!(b.s.draft_away.is_some() && b.s.value().is_empty());
    // Put away, the seat asks something else; brought back, the words are still those typed for the first question.
    ok("update", json!({ "op": op(), "id": id, "revision": 1, "question": question("色の確認を先にする？") }), &seat("1"));
    b.load();
    b.press(&["ctrl+z"]);
    assert_eq!(b.s.value(), "狭い幅");
    b.press(&["enter"]);
    assert!(task(&id).at("tracking").at("answer").is_null());
    assert!(b.screen(140).join("\n").contains("asks another question since you began your answer"));
}
