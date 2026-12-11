//! The task panel's part for a seat's own work the board tracks (actions/track.rs, the words: shown/tracking.rs): how
//! far, what was done, what it does now, whose it is next and on what, why it is on the board, its Issue, every choice
//! of the question it asks with what each leads to, the one recommended and why, who acts once it is answered, and the
//! answer it holds for its seat. Only what was sent is said: nothing is read from the seat or its Issue.
use super::kit::Kit;
use super::Ctx;
use crate::board::keys::key_name;
use crate::json::*;
use crate::shown::ink::{Ink, Inked};
use crate::shown::tracking::{how_far, next_seat, reason_words};
use crate::shown::words::age;

pub fn tracking(k: &mut Kit, c: &Ctx, r: &Obj) {
    let tr = r.at("tracking");
    if !tr.is_object() { return; }
    let done = r.s("stage") == "done";
    let mut lines = vec![k.head(if done { "席が追った仕事" } else { "席が追う仕事" }, None)];
    lines.extend(k.fact_text("全体", &how_far(tr)));
    lines.extend(k.fact_text("済んだこと", tr.s("completed")));
    if !done {
        lines.extend(k.fact_text("今", tr.s("current")));
        let (next, ink) = next_seat(r);
        lines.extend(k.fact("次の担当", Kit::wrap_at(&next, k.room).into_iter().map(|l| l.recolor(ink)).collect()));
        lines.extend(k.fact_text("再開条件", tr.s("resumeWhen")));
    }
    lines.extend(k.fact_text("理由", reason_words(tr.s("reason"))));
    if tr.b("issue") {
        let url = tr.t("issue");
        let mut v = vec![Inked::of(url.clone(), Ink::Soft).link(&url)];
        if !c.web { v.extend(Kit::wrap_at(&format!("{} opens it", key_name("openLink")), k.room).into_iter().map(|l| l.recolor(Ink::Muted))); }
        lines.extend(k.fact("Issue", v));
    }
    let a = tr.at("answer");
    if a.is_object() { lines.extend(k.fact_text("回答", &format!("{}（{}、{}前{}）", a.s("text"), a.s("by"), age(c.now.saturating_sub(a.i("at"))), if a.b("read") { "、担当が受け取り済み" } else { "、担当はまだ読んでいない" }))); }
    let handed: Vec<String> = tr.arr("handoffs").iter().map(|h| format!("{} → {}（{}前）", h.s("from"), h.s("to"), age(c.now.saturating_sub(h.i("at"))))).collect();
    if !handed.is_empty() { lines.extend(k.items("引き継ぎ", &handed)); }
    lines.extend(k.fact("照合", vec![Kit::dim(format!("{}{} · 改訂 {}", if tr.b("key") { format!("key {}", tr.s("key")) } else { String::new() }, if tr.b("key") && tr.b("issue") { " · Issue" } else if tr.b("issue") { "Issue" } else { "" }, tr.t("revision")))]));
    k.part(lines);
    // The question: every choice and what it leads to, whole, with the one recommended and who acts once it is answered.
    let q = tr.at("question");
    if q.is_object() {
        let wide = q.arr("choices").iter().any(|ch| crate::text::width(ch.s("label")) > super::kit::LABEL - 1);
        let mut facts: Vec<(String, String)> = q.arr("choices").iter().enumerate().map(|(n, ch)| if wide { ((n + 1).to_string(), format!("{}：{}", ch.s("label"), ch.s("result"))) } else { (ch.t("label"), ch.t("result")) }).collect();
        facts.push(("推奨".into(), format!("{} · {}", q.s("recommend"), q.s("why"))));
        facts.push(("回答後".into(), if q.b("after") { q.t("after") } else { format!("{}が続ける", crate::flow::owner_seat::words(tr.at("owner"))) }));
        let refs: Vec<(&str, String)> = facts.iter().map(|(a, b)| (a.as_str(), b.clone())).collect();
        let how = if c.web { "Answer with the reply box: your answer is kept on the row for its seat.".to_string() } else { format!("{} answers: your words are kept on the row for its seat, which reads them there.", key_name("talk")) };
        k.alert(Ink::Red, "選択肢", &how, &refs);
    }
}
