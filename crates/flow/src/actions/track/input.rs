//! What `track` is sent, checked before anything is written: only the fields its operation takes, an op id to know a
//! resend by, an Issue only as `https://github.com/OWNER/REPO/issues/N` (no login inside it, no other host, page or
//! query), whole numbers for the progress, one line of words for each text, and a question with its choices.
use crate::err::Res;
use crate::json::*;
use crate::store::tasks::one_line;

/// Why a row is opened: CI to wait for, another seat to take it on, or a later day.
pub const REASONS: [&str; 3] = ["ci_wait", "handoff", "resume_later"];
/// The fields each operation takes. Every one takes `op`; every one after `open` takes the row's `id` and `revision`.
pub fn takes(op: &str) -> &'static [&'static str] {
    match op {
        "open" => &["op", "id", "repo", "key", "issue", "reason", "title", "completed", "current", "resumeWhen", "progress", "question"],
        "update" => &["op", "id", "revision", "reason", "title", "completed", "current", "resumeWhen", "progress", "question"],
        "offer" => &["op", "id", "revision", "completed", "current", "resumeWhen", "to"],
        "claim" => &["op", "id", "revision"],
        "answer" => &["op", "id", "revision", "answer"],
        "done" => &["op", "id", "revision", "completed", "progress"],
        _ => &[],
    }
}
/// The fields known and the op id there, before anything else is looked at.
pub fn check_fields(op: &str, input: &Value) -> Res<()> {
    let known = takes(op);
    if known.is_empty() { crate::fail!("track takes: open, update, offer, claim, answer, done. Nothing was done."); }
    let Some(o) = input.as_object() else { crate::fail!("track {op} is sent one JSON object. Nothing was done.") };
    if let Some(k) = o.keys().find(|k| !known.contains(&k.as_str())) { crate::fail!("track {op} does not take {k}. It takes: {}. Nothing was done.", known.join(", ")); }
    if !crate::re!(r"^[A-Za-z0-9][A-Za-z0-9._:-]{7,99}$").is_match(input.s("op")) || !input.at("op").is_string() {
        crate::fail!("track {op} needs op: an id of this one operation (8 to 100 letters, digits and . _ : -), kept before it is sent, and sent again as it was when no answer came. Nothing was done.");
    }
    Ok(())
}
/// A text field as one line of at most 500 bytes. `need`: it must be there, and say something.
pub fn words(input: &Value, k: &str, need: bool) -> Res<Option<String>> {
    let v = input.at(k);
    if v.is_null() { if need { crate::fail!("track needs {k}. Nothing was done."); } return Ok(None); }
    let Some(s) = v.as_str() else { crate::fail!("{k} is words, in a JSON string. Nothing was done.") };
    let s = one_line(s, 500);
    if s.is_empty() && need { crate::fail!("track needs {k}: it is empty. Nothing was done."); }
    Ok(Some(s))
}
/// An Issue's address, the one way it is kept and matched: `https://github.com/owner/repo/issues/12`.
pub fn issue(s: &str) -> Res<String> {
    let Some(m) = crate::re!(r"(?i)^https://github\.com/([A-Za-z0-9-]{1,39})/([A-Za-z0-9._-]{1,100})/issues/([1-9][0-9]{0,9})/?$").captures(s.trim()) else {
        crate::fail!("issue must be https://github.com/OWNER/REPO/issues/N, and nothing more: no login in it, no other host, page, query or #part. Nothing was done.");
    };
    Ok(format!("https://github.com/{}/{}/issues/{}", m[1].to_lowercase(), m[2].to_lowercase(), &m[3]))
}
/// A work key of the caller's own: what a piece of work with no Issue is known by, from its first wait on.
pub fn key(s: &str) -> Res<String> {
    if !crate::re!(r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,99}$").is_match(s) { crate::fail!("key is the work's own id: 1 to 100 letters, digits and . _ : / -, the same every time it is sent. Nothing was done."); }
    Ok(s.to_string())
}
/// How far: `confirmed` of `total` finish conditions checked (total left out: not known yet). Null takes it away.
pub fn progress(v: &Value) -> Res<Value> {
    if v.is_null() { return Ok(Value::Null); }
    let whole = |x: &Value| x.as_u64().filter(|n| *n <= 100_000);
    let ok = v.as_object().is_some_and(|o| o.keys().all(|k| k == "confirmed" || k == "total")) && whole(v.at("confirmed")).is_some() && (v.at("total").is_null() || whole(v.at("total")).is_some());
    if !ok { crate::fail!("progress is {{\"confirmed\": N, \"total\": N}}, whole numbers from 0 (total left out while it is not known). Nothing was done."); }
    Ok(json!({ "confirmed": v.at("confirmed"), "total": v.at("total") }))
}
/// A question for the human: what is asked, two to six choices with what each leads to, the one recommended and why,
/// and who acts once it is answered (`after`, else the row's seat). Null takes it away.
pub fn question(v: &Value) -> Res<Value> {
    if v.is_null() { return Ok(Value::Null); }
    let bad = || -> Res<Value> { crate::fail!("question is {{\"ask\", \"choices\": [{{\"label\", \"result\"}}, …] (2 to 6), \"recommend\": a label, \"why\", \"after\"}}. Nothing was done.") };
    let Some(o) = v.as_object() else { return bad() };
    if o.keys().any(|k| !["ask", "choices", "recommend", "why", "after"].contains(&k.as_str())) { return bad(); }
    let w = |k: &str, need: bool| words(v, k, need);
    let choices: Vec<Value> = v.arr("choices").iter().map(|c| Ok(json!({ "label": words(c, "label", true)?, "result": words(c, "result", true)? }))).collect::<Res<_>>()?;
    let labels: Vec<String> = choices.iter().map(|c| c.t("label")).collect();
    if !(2..=6).contains(&choices.len()) || labels.iter().enumerate().any(|(n, l)| labels[..n].contains(l)) { return bad(); }
    let (ask, recommend, why, after) = (w("ask", true)?, w("recommend", true)?, w("why", true)?, w("after", false)?);
    if !labels.contains(recommend.as_ref().unwrap()) { crate::fail!("question's recommend must be one of its choices' labels ({}). Nothing was done.", labels.join(", ")); }
    Ok(json!({ "ask": ask, "choices": choices, "recommend": recommend, "why": why, "after": after }))
}
/// The input as sent, without its op id: what a resend must carry again, as a short fingerprint.
pub fn fingerprint(input: &Value) -> String {
    fn canon(v: &Value) -> String {
        match v {
            Value::Object(o) => { let mut ks: Vec<&String> = o.keys().filter(|k| *k != "op").collect(); ks.sort(); format!("{{{}}}", ks.iter().map(|k| format!("{}:{}", Value::String((*k).clone()), canon(&o[*k]))).collect::<Vec<_>>().join(",")) }
            Value::Array(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(",")),
            v => v.to_string(),
        }
    }
    // FNV-1a: the same on every build and machine, so a resend after an update still matches.
    format!("{:016x}", canon(input).bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_issue_is_kept_one_way_and_nothing_else_passes() {
        assert_eq!(issue("HTTPS://GitHub.com/Example/App/issues/12/").unwrap(), "https://github.com/example/app/issues/12");
        for bad in ["https://u:p@github.com/a/b/issues/1", "http://github.com/a/b/issues/1", "https://github.com/a/b/issues/1#x", "https://github.com/a/b/issues/0", "https://github.com:443/a/b/issues/1", "https://github.com/a/b/issues/1/comments"] { assert!(issue(bad).is_err(), "{bad}"); }
        assert_eq!(fingerprint(&json!({ "op": "a", "x": 1, "y": [1] })), fingerprint(&json!({ "y": [1], "x": 1, "op": "b" })));
        assert_ne!(fingerprint(&json!({ "x": 1 })), fingerprint(&json!({ "x": 2 })));
    }
}
