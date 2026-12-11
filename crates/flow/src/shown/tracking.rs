//! What a row a seat tracks says (actions/track.rs), in the same words on the board's rows, its panel, herdr's
//! sidebar and the web board: how far (`60%（3/5）`, else 全体量未確定 and what is known), what was done, what it
//! does now, whose it is next and on what (担当未定 once its seat is gone, 担当を確認中 while that cannot be told), the
//! question it asks the human, and the answer it holds for its seat.
use super::ink::{Ink, Inked};
use crate::flow::owner_seat::{why_short, words as seat_words};
use crate::json::*;

pub fn tracked(r: &Obj) -> bool { r.at("tracking").is_object() }
/// How far, from the finish conditions checked: `60%（3/5）`. With no total, a total of 0, or more checked than there
/// are, no percent: 全体量未確定, and how many were checked.
pub fn how_far(tr: &Value) -> String {
    let p = tr.at("progress");
    let (c, t) = (p.at("confirmed").as_u64(), p.at("total").as_u64());
    // In u128: a count written by hand or by another version, up to u64::MAX, never overflows.
    if let (Some(c), Some(t)) = (c, t) { if t > 0 && c <= t { return format!("{}%（{c}/{t}）", (c as u128 * 100 + t as u128 / 2) / t as u128); } }
    match c { Some(c) => format!("全体量未確定 · 確認済み{c}件"), None => "全体量未確定".into() }
}
/// Why it is on the board, in words.
pub fn reason_words(reason: &str) -> &'static str { match reason { "ci_wait" => "CI 結果待ち", "handoff" => "引き継ぎ", "resume_later" => "後日再開", _ => "" } }
/// Whose it is next, in words and in what colour: its seat where herdr shows it now, 引き継ぎ待ち while it is offered,
/// 担当未定 once its seat is gone (amber: someone takes it on), 担当を確認中 while that is not known.
pub fn next_seat(r: &Obj) -> (String, Ink) {
    let tr = r.at("tracking");
    let mut owner = tr.at("owner").clone();
    let now = r.at("trackingNow");
    if now.s("state") == "here" && now.b("pane") { owner["pane"] = now.at("pane").clone(); } // where it is now
    let who = seat_words(&owner);
    let offer = tr.at("offer");
    let to = if offer.b("to") { format!(" → {}", offer.s("to")) } else { String::new() };
    match now.s("state") {
        "gone" if offer.is_object() => (format!("担当未定（{}が引き継ぎを提示{to}）", offer.s("from")), Ink::Peach),
        "gone" => ("担当未定".into(), Ink::Peach),
        "unknown" => (format!("担当を確認中（{}）", why_short(now.s("why"))), Ink::Soft),
        _ if offer.is_object() => (format!("引き継ぎ待ち（{who}が提示{to}）"), Ink::Peach),
        _ => (who, Ink::Soft),
    }
}
fn join(parts: Vec<Inked>) -> Inked { let mut out = Inked::new(); for (n, p) in parts.into_iter().filter(|p| !p.is_empty()).enumerate() { if n > 0 { out.push(" · ", Ink::Soft); } out = out.add(p); } out }
/// What a live row says under its name, the most needed first, so a narrow board still shows it, each label held to
/// its words by a full-width colon (`今：…`), so a wrapped line never leaves a label alone at its end. A question first, in
/// the colour of what waits for you: what is asked, the choice recommended and why, who acts once it is answered. Else
/// what it does now; that nobody holds it (担当未定, 担当を確認中, 引き継ぎ待ち) right after; how far; an answer its
/// seat has not had yet; what was done; its seat, where all is as usual; and what it waits for.
pub fn line(r: &Obj) -> Inked {
    let tr = r.at("tracking");
    let q = tr.at("question");
    let who = seat_words(tr.at("owner"));
    if q.is_object() {
        let after = if q.b("after") { q.t("after") } else { format!("{who}が続ける") };
        return Inked::of(format!("質問：{} · 推奨 {}（{}） · 回答後：{after}", q.s("ask"), q.s("recommend"), q.s("why")), super::states::status_ink(r));
    }
    let a = tr.at("answer");
    let (next, ink) = next_seat(r);
    let usual = r.at("trackingNow").s("state") == "here" && !tr.at("offer").is_object();
    let seat = Inked::of(format!("次：{next}"), ink);
    join(vec![
        Inked::of(format!("今：{}", tr.s("current")), Ink::Soft),
        if usual { Inked::new() } else { seat.clone() },
        Inked::of(how_far(tr), Ink::Soft),
        if a.is_object() && !a.b("read") { Inked::of(format!("回答あり：{}（担当が次に読む）", a.s("text")), Ink::Peach) } else { Inked::new() },
        Inked::of(format!("済：{}", tr.s("completed")), Ink::Soft),
        if usual { seat } else { Inked::new() },
        Inked::of(format!("条件：{}", tr.s("resumeWhen")), Ink::Soft),
    ])
}
/// What a done row says after its name: what was done, so it is found by that too.
pub fn done_line(r: &Obj) -> Inked { Inked::of(format!("済：{}", r.at("tracking").s("completed")), Ink::Soft) }
/// The row's words, live or done.
pub fn said(r: &Obj) -> Inked { if r.s("stage") == "done" { done_line(r) } else { line(r) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_far_is_a_percent_only_of_a_count_it_can_be() {
        let of = |p: Value| how_far(&json!({ "progress": p }));
        assert_eq!(of(json!({ "confirmed": 3, "total": 5 })), "60%（3/5）");
        assert_eq!(of(json!({ "confirmed": 1, "total": 3 })), "33%（1/3）");
        assert_eq!(of(json!({ "confirmed": 3 })), "全体量未確定 · 確認済み3件");
        assert_eq!(of(json!({ "confirmed": 3, "total": 0 })), "全体量未確定 · 確認済み3件");
        assert_eq!(of(json!({ "confirmed": 7, "total": 5 })), "全体量未確定 · 確認済み7件");
        assert_eq!(of(json!({ "confirmed": -1, "total": 5 })), "全体量未確定");
        assert_eq!(of(Value::Null), "全体量未確定");
        assert_eq!(of(json!({ "confirmed": u64::MAX, "total": u64::MAX })), format!("100%（{0}/{0}）", u64::MAX));
        assert_eq!(of(json!({ "confirmed": u64::MAX - 1, "total": u64::MAX })), format!("100%（{}/{}）", u64::MAX - 1, u64::MAX));
    }
}
