//! What a row a seat tracks says, read after half an hour away (shown/tracking.rs, view/panel/tracking.rs): the work's
//! name, how far (`60%（3/5）` or 全体量未確定), what was done, what it does now, whose it is next (担当未定,
//! 担当を確認中), the question with every choice, the answer held for its seat; its Issue on the link key; and what the
//! board's own keys do to it: no agent started, nothing stopped, nothing sent.
use super::seats::{acted, leave, sit};
use super::*;
use common::board::open;

/// The list alone, without the task panel beside it.
fn list(b: &mut common::board::Board, cols: usize) -> String { b.screen(cols).iter().map(|l| l.split('│').next().unwrap_or("").to_string()).collect::<Vec<_>>().join("\n") }
/// Line 2 of the row whose name holds `name`.
fn under(text: &str, name: &str) -> String { let n = text.lines().position(|l| l.contains(name)).unwrap_or_else(|| panic!("{name}: {text}")); text.lines().nth(n + 1).unwrap().trim_matches(['▌', ' ']).to_string() }
fn said(id: &str) -> String { sw::shown::row_says::sentence(&sw::shown::states::as_row(&row(id))).text() }

#[test]
fn back_after_half_an_hour_its_row_says_how_far_what_was_done_and_whose_it_is() {
    let w = world();
    sit(&w, "1", None);
    let id = ok("open", with(waits(&w, "k"), json!({ "progress": { "confirmed": 3, "total": 5 }, "issue": "https://github.com/example/app/issues/12" })), &seat("1")).t("id");
    sw::clock::advance(30 * 60_000);
    let mut b = open(&w.root, 30);
    let text = list(&mut b, 150);
    let l2 = under(&text, "領収書の表示崩れを直す");
    // Cut where the list ends; whole in its words (herdr's sidebar, the web board) and in its panel.
    assert!(l2.starts_with("今：WindowsのCI結果を確認中 · 60%（3/5） · 済：修正をPRに反映"), "{l2}");
    assert_eq!(said(&id), "今：WindowsのCI結果を確認中 · 60%（3/5） · 済：修正をPRに反映 · 次：claude seat-1 (w1:p1) · 条件：PR #24 の対象コミットのCIが終了");
    assert!(!text.contains("エージェントなし") && !text.contains("w1:p1 は今は無い"), "{text}");
    // Its Issue is its link; working, never the human's question.
    assert_eq!(sw::board::update::link::of(&row(&id)), Some(("issue", "https://github.com/example/app/issues/12".to_string())));
    assert_eq!(row(&id).s("state"), "working");
    // A day on, still where work on its way is: never 運用中.
    sw::clock::advance(2 * sw::shown::ongoing::AFTER);
    assert_eq!(sw::shown::ongoing::section_of(&row(&id), sw::clock::now()), "working");
    // Its seat gone: 担当未定, with what it waits for; herdr not answering: 担当を確認中. Neither asks the human.
    leave(&w, "1");
    // What it does now first, then that nobody holds it: what a narrow board still shows.
    assert!(said(&id).starts_with("今：WindowsのCI結果を確認中 · 次：担当未定 · 60%（3/5）"), "{}", said(&id));
    let at90 = list(&mut open(&w.root, 30), 90);
    // Beside the panel the row has some 40 cells: its line wraps, whole, these two on its first two lines.
    let n = at90.lines().position(|l| l.contains("領収書")).unwrap();
    let two: String = at90.lines().skip(n + 1).take(2).map(|l| l.trim_matches(['▌', ' '])).collect::<Vec<_>>().join(" ");
    assert!(two.starts_with("今：WindowsのCI結果を確認中 · 次：担当未定"), "{at90}");
    assert!(at90.contains("の対象コミットのCIが終了"), "{at90}");
    w.patch(|st| st["paneListFails"] = json!(true));
    assert!(said(&id).starts_with("今：WindowsのCI結果を確認中 · 次：担当を確認中（herdr が応答しない）"), "{}", said(&id));
    assert_eq!(row(&id).s("state"), "working");
    // The panel has all of it, whole.
    w.patch(|st| st["paneListFails"] = json!(false));
    let mut b = open(&w.root, 40);
    let panel = b.screen(160).join("\n");
    for f in ["席が追う仕事", "全体", "60%（3/5）", "済んだこと", "次の担当", "担当未定", "再開条件", "CI 結果待ち", "https://github.com/example/app/issues/12"] { assert!(panel.contains(f), "{f}: {panel}"); }
    // None of a worker's settings, nor whose it is as "you": it is its seat's.
    for f in ["Settings", "Worktree", "changes them", "On it", "put an agent on this task"] { assert!(!panel.contains(f), "{f}: {panel}"); }
}

#[test]
fn with_no_total_it_says_the_whole_is_not_known_and_a_narrow_board_keeps_the_name_and_where_it_stands() {
    let w = world();
    sit(&w, "1", None);
    ok("open", with(waits(&w, "k"), json!({ "progress": { "confirmed": 2 } })), &seat("1"));
    let mut b = open(&w.root, 30);
    let wide = list(&mut b, 150);
    assert!(under(&wide, "領収書の表示崩れを直す").starts_with("今：WindowsのCI結果を確認中 · 全体量未確定 · 確認済み2件 · 済：修正をPRに反映"), "{wide}");
    let narrow = b.screen(60).join("\n");
    let l2 = under(&narrow, "領収書の表示崩");
    assert!(l2.starts_with("今：WindowsのCI結果を確認中"), "{narrow}");
}

#[test]
fn a_question_waits_for_the_human_with_every_choice_and_the_boards_reply_is_kept_as_its_answer() {
    let w = world();
    sit(&w, "1", None);
    let q = json!({ "ask": "Windows CI が2回落ちた。どう進める?", "choices": [{ "label": "A", "result": "失敗ジョブだけ再実行して10分待つ" }, { "label": "B", "result": "CIの準備手順を直すPRを先に出す（30分）" }], "recommend": "B", "why": "同じ原因で2回落ちた", "after": "claude seat-1 が選ばれた方を進める" });
    let id = ok("open", with(waits(&w, "k"), json!({ "question": q })), &seat("1")).t("id");
    assert_eq!((row(&id).s("state"), sw::shown::states::group_of(&row(&id))), ("blocked", "needs you"));
    assert!(said(&id).starts_with("質問：Windows CI が2回落ちた。どう進める? · 推奨 B（同じ原因で2回落ちた） · 回答後：claude seat-1 が選ばれた方を進める"), "{}", said(&id));
    let mut b = open(&w.root, 50);
    let panel = b.screen(170).join("\n");
    for f in ["選択肢", "失敗ジョブだけ再実行して10分待つ", "CIの準備手順を直すPRを先に出す（30分）", "推奨", "回答後"] { assert!(panel.contains(f), "{f}: {panel}"); }
    // The seat that asked cannot answer itself; the human's reply on the board is the answer, kept on the row.
    assert!(sw::actions::talk::tracked_reply(&task(&id), "B", &seat("1")).unwrap_err().msg.contains("the seat that asked"));
    let r = sw::actions::talk::reply(&id, "b", "you").unwrap();
    assert!(r.msg.contains("answered"), "{}", r.msg);
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("tracking").at("answer").s("choice"), t.at("tracking").at("question").is_null()), ("progress", "B", true));
    assert!(said(&id).contains("回答あり：b（担当が次に読む）"), "{}", said(&id));
    // Its seat has it with its next change, and from then on the row does not say it waits.
    let up = ok("update", json!({ "op": op(), "id": id, "revision": 2, "current": "B を進める" }), &seat("1"));
    assert_eq!(up.at("answer").s("choice"), "B");
    assert!(!said(&id).contains("回答あり"));
    // No question now: a reply sends nothing and starts nothing.
    assert!(sw::actions::talk::reply(&id, "もう一度", "you").unwrap_err().msg.contains("asks no question now"));
    assert!(acted(&w).is_empty(), "{:?}", acted(&w));
    assert_eq!(all().len(), 1);
}

#[test]
fn with_chat_only_on_neither_yes_nor_finish_ends_a_tracked_question() {
    let w = world_with(Opts { repo: true, settings: json!({ "chat.only": true }), ..Default::default() });
    sit(&w, "1", None);
    let q = json!({ "ask": "どう進める?", "choices": [{ "label": "A", "result": "a" }, { "label": "B", "result": "b" }], "recommend": "A", "why": "w" });
    let id = ok("open", with(waits(&w, "k"), json!({ "question": q })), &seat("1")).t("id");
    assert!(!sw::chat_only::is_chat(&task(&id)) && !sw::chat_only::is_chat_among(&task(&id), &mut Default::default()));
    assert!(sw::actions::finish_line::finish_anyway(&id).unwrap_err().msg.contains("track done"));
    let mut b = open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    let (r, mut fx) = (b.s.current().unwrap().clone(), vec![]);
    sw::board::update::actions::yes(&mut b.s, &r, &mut fx);
    assert!(fx.is_empty());
    assert_eq!(task(&id).s("stage"), "asks");
    assert!(acted(&w).is_empty(), "{:?}", acted(&w));
}

#[test]
fn a_choice_too_long_for_the_label_column_is_said_whole_with_what_it_leads_to() {
    let w = world();
    let q = json!({ "ask": "どう進める?", "choices": [{ "label": "失敗したジョブだけ再実行", "result": "10分待つ" }, { "label": "準備手順を直す", "result": "30分" }], "recommend": "準備手順を直す", "why": "w" });
    let id = ok("open", with(waits(&w, "k"), json!({ "question": q })), &seat("1")).t("id");
    let mut b = open(&w.root, 50);
    b.s.sel = id; b.load();
    let panel = b.screen(170).join("\n");
    for f in ["失敗したジョブだけ再実行：10分待つ", "準備手順を直す：30分"] { assert!(panel.contains(f), "{f}: {panel}"); }
}

#[test]
fn the_boards_own_keys_never_start_stop_or_close_anything_for_a_tracked_row() {
    let w = world();
    sit(&w, "1", None);
    let id = ok("open", waits(&w, "k"), &seat("1")).t("id");
    assert!(sw::actions::start::delegate(&id, vec![]).unwrap_err().msg.contains("no agent of the board's is put on it"));
    assert!(sw::actions::talk::stop(&id).unwrap_err().msg.contains("no agent of the board's is on it"));
    assert!(sw::actions::talk::reply(&id, "続けて", "you").unwrap_err().msg.contains("asks no question now"));
    // `report` is no way around its seat, its revision and its finish conditions: refused, with the way that is.
    for state in ["done", "working", "blocked", "idle", "error"] {
        let e = sw::actions::filing::report(&id, sw::actions::filing::Report { state: state.into(), ..Default::default() }).unwrap_err().msg;
        assert!(e.contains("changes with track") && e.contains("Nothing was done"), "{state}: {e}");
    }
    assert!(sw::actions::filing::start_human(&id).is_err());
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("tracking").i("revision")), ("progress", 1));
    // A row of the human's own is reported as ever.
    let plain = w.add("手の行");
    assert_eq!(sw::actions::filing::report(&plain, sw::actions::filing::Report { state: "done".into(), ..Default::default() }).unwrap().s("stage"), "done");
    // Done the one way, a seat's late update reopens nothing.
    ok("done", json!({ "op": op(), "id": id, "revision": 1, "completed": "修正をPRに反映" }), &seat("1"));
    assert!(refused("update", json!({ "op": op(), "id": id, "revision": 2, "current": "まだやる" }), &seat("1")).contains("is done"));
    // Done stays under done, found by what was done; closed and archived, nothing of the seat's is touched.
    assert_eq!(sw::shown::states::group_of(&row(&id)), "done");
    let a = sw::cli::flags::parse(&["list", "--query", "PRに反映", "--json"].iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let (found, _) = sw::cli::tasks::command("list", &a).unwrap();
    assert_eq!(found.as_array().map(|v| v.len()), Some(1), "{found}");
    sw::actions::close::close(&id).unwrap();
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    assert!(task(&id).b("archivedAt"));
    // No automation fires for it: added, asking, done, it starts nothing (automations/events.rs).
    let (fired, _, _) = sw::automations::events::new_events(&[task(&id)], None);
    assert!(fired.is_empty());
    // Cleared, a live one goes with nothing of its seat's: no worktree, branch or pane is its to take away.
    let other = ok("open", waits(&w, "k2"), &seat("1")).t("id");
    let (_, kept, _) = sw::actions::archive::clear(&other).unwrap();
    assert!(kept.is_empty() && sw::store::tasks::get(&other).is_none());
    assert!(acted(&w).is_empty(), "{:?}", acted(&w));
    assert_eq!(all().len(), 2);
}
