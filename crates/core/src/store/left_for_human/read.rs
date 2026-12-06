//! Reading a closing note's "Waiting for the human" section as Markdown reads it (CommonMark, by pulldown-cmark): its
//! list items and the lines of its paragraphs are the decisions; code, rules, HTML and quotes (`> …`, an old note
//! quoted) are none; a heading of its level or higher ends it, a deeper one is part of it.
use pulldown_cmark::{Event, Parser, Tag};

/// A block of the note, in the order it starts: a heading outside any list item (its level, its words), a paragraph
/// outside any list item (its lines), or a list item (its own words, a part for each of its paragraphs and headings,
/// without those of the lists nested in it).
enum Block { Heading(usize, String), Para(Vec<String>), Item(Vec<String>) }
/// What an open element does with the words in it: they go to a block, they are dropped (code, HTML, a quote: nothing
/// in it is a block of the note's own either), or they go on to the element around it.
#[derive(Clone, Copy)]
enum Gets { Block(usize), Mute, Pass }

fn blocks(note: &str) -> Vec<Block> {
    let (mut out, mut open): (Vec<Block>, Vec<Gets>) = (vec![], vec![]);
    let in_item = |open: &[Gets], out: &[Block]| open.iter().any(|g| matches!(g, Gets::Block(i) if matches!(out[*i], Block::Item(_))));
    let owner = |open: &[Gets]| open.iter().rev().find(|g| !matches!(g, Gets::Pass)).copied();
    for ev in Parser::new(note) {
        match ev {
            Event::Start(tag) => {
                let muted = open.iter().any(|g| matches!(g, Gets::Mute));
                let g = match tag {
                    _ if muted => Gets::Mute,
                    Tag::BlockQuote(_) => Gets::Mute,
                    Tag::Item => { out.push(Block::Item(vec![String::new()])); Gets::Block(out.len() - 1) }
                    Tag::CodeBlock(_) | Tag::HtmlBlock => Gets::Mute,
                    Tag::Heading { level, .. } if !in_item(&open, &out) => { out.push(Block::Heading(level as usize, String::new())); Gets::Block(out.len() - 1) }
                    Tag::Paragraph if !in_item(&open, &out) => { out.push(Block::Para(vec![String::new()])); Gets::Block(out.len() - 1) }
                    // A paragraph or heading inside a list item: one more part of that item's words.
                    Tag::Paragraph | Tag::Heading { .. } => {
                        if let Some(Gets::Block(i)) = owner(&open) { if let Block::Item(p) = &mut out[i] { if !p.last().is_some_and(|l| l.is_empty()) { p.push(String::new()); } } }
                        Gets::Pass
                    }
                    _ => Gets::Pass,
                };
                open.push(g);
            }
            Event::End(_) => { open.pop(); }
            Event::Text(s) | Event::Code(s) => if let Some(Gets::Block(i)) = owner(&open) {
                match &mut out[i] { Block::Heading(_, t) => t.push_str(&s), Block::Para(l) | Block::Item(l) => if let Some(x) = l.last_mut() { x.push_str(&s) } }
            },
            Event::SoftBreak | Event::HardBreak => if let Some(Gets::Block(i)) = owner(&open) {
                match &mut out[i] { Block::Para(l) => l.push(String::new()), Block::Heading(_, t) => t.push(' '), Block::Item(l) => if let Some(x) = l.last_mut() { x.push(' ') } }
            },
            _ => {}
        }
    }
    out
}
/// The words without the marks of a heading written as a line of its own (`X:`; `**X**` and `## X ##` are read already).
fn bare(line: &str) -> &str { line.trim().trim_end_matches([':', '：']).trim() }
fn is_heading(words: &str) -> bool { bare(words).eq_ignore_ascii_case(super::HEADING) }
/// "none" and its kin with nothing after them but punctuation, or a note in brackets on why (`none（記録は … に残した）`):
/// "None, but …" is an item, shown rather than buried, and so is a bracket with a but or an ask anywhere in it
/// (`なし（記録済み。ただし本番は要承認）`).
fn is_none(item: &str) -> bool {
    // Punctuation at the end goes, a closing bracket only once the bracket is looked at.
    let end = |s: &str, bracket: bool| s.trim_end_matches(|c: char| (c.is_whitespace() || c.is_ascii_punctuation() || "。．、！".contains(c)) && (bracket || c != ')')).to_string();
    let l = end(&item.trim().to_lowercase(), false);
    // One bracket, closed at the very end: words after it, or a second bracket, are more than a why.
    let why = l.find(['(', '（']).map(|i| (&l[..i], &l[i..])).and_then(|(head, rest)| {
        let inner = &rest[rest.chars().next()?.len_utf8()..];
        let close = inner.find([')', '）'])?;
        (close + inner[close..].chars().next()?.len_utf8() == inner.len()).then_some((head, inner[..close].trim_start()))
    });
    let l = match why { Some((head, why)) if !ASKS.iter().any(|w| says(why, w)) => end(head, true), _ => end(&l, true) };
    ["none", "n/a", "nothing", "なし", "無し", "特になし", "特に無し"].contains(&l.as_str())
}
/// Words that make a bracket after a none add a decision rather than explain it: a but, or an ask. Not a bare `要` or
/// `need`, which a none's why says as often (`対応不要`, `no need to act`).
const ASKS: [&str; 25] = ["ただし", "但し", "ただ、", "しかし", "要承認", "要確認", "要対応", "必要があ", "必要です", "してください", "お願い", "but", "however", "except", "although", "unless", "apart from", "other than", "aside from", "please", "restart", "approve", "you need", "need your", "needs your"];
/// `why` says `w` anywhere: an English word whole (`button` is no `but`).
fn says(why: &str, w: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    why.match_indices(w).any(|(i, _)| !w.is_ascii() || (!word(why[..i].chars().next_back()) && !word(why[i + w.len()..].chars().next())))
}
/// A line that ends in a colon on its own (`The following need your OK:`): it leads in to what follows, never an item.
fn lead_in(line: &str) -> bool { line.trim().ends_with([':', '：']) }
/// The items under the last "Waiting for the human" heading of a note; None when the note has no such heading. The
/// heading is a `#` heading of those words, or a paragraph whose first line is them (`**Waiting for the human**`,
/// `Waiting for the human:`). Under a `#` heading, the section ends at the next one of its level or higher and every
/// paragraph in it is items (shown rather than buried); under one in words, at any `#` heading, or at a paragraph that
/// comes after its items.
pub fn items(note: &str) -> Option<Vec<String>> {
    let bs = blocks(note);
    let at = bs.iter().rposition(|b| match b { Block::Heading(_, t) => is_heading(t), Block::Para(l) => l.first().is_some_and(|f| is_heading(f)), _ => false })?;
    let (level, first) = match &bs[at] { Block::Heading(n, _) => (*n, vec![]), Block::Para(l) => (0, l[1..].to_vec()), Block::Item(_) => return None };
    let mut out: Vec<String> = vec![];
    let take = |out: &mut Vec<String>, words: &str| {
        let w = words.trim().trim_start_matches(['・', '•']).trim();
        if !w.is_empty() && !is_none(w) { out.push(w.to_string()); }
    };
    let mut begun = false;
    for l in first.iter().filter(|l| !lead_in(l)) { begun = true; take(&mut out, l); }
    for b in &bs[at + 1..] {
        match b {
            Block::Heading(n, _) => if level > 0 && *n > level { continue } else { break },
            Block::Para(ls) => {
                if level == 0 && begun { break; }
                for l in ls.iter().filter(|l| !l.trim().is_empty() && !lead_in(l)) { begun = true; take(&mut out, l); }
            }
            // An item that says none at its start is none, whatever it explains after; one with no words (a code
            // example) is no decision.
            Block::Item(parts) => {
                begun = true;
                let parts: Vec<&str> = parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect();
                if parts.first().is_some_and(|p| !is_none(p)) { take(&mut out, &parts.join(" ")); }
            }
        }
    }
    Some(out)
}
