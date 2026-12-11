//! [real programs] `track` as a seat's shell runs it: one JSON object on its input, its answer or why not, and exit 1
//! with nothing done when it refuses (a seat herdr cannot name, an op it does not have, input that is not one object).
use super::*;

fn run(w: &World, args: &[&str], input: &str) -> (i32, String, String) {
    use std::io::Write;
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_herdr-projects")).args(args).current_dir(&w.root)
        .env("HERDR_SOCKET_PATH", "/nonexistent").env("HERDR_BIN_PATH", "/bin/false").env_remove("HERDR_PANE_ID")
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

#[test]
fn real_programs_track_reads_one_json_object_on_its_input_and_exits_1_with_nothing_done_when_it_refuses() {
    let w = world();
    let open = waits(&w, "k").to_string();
    let (code, out, err) = run(&w, &["track", "open", "--json"], &open);
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
    assert!(err.contains("track open needs the seat that runs it, as herdr names it: it does not run in a herdr pane (no HERDR_PANE_ID). Nothing was done."), "{err}");
    let (code, _, err) = run(&w, &["track", "open"], "[1, 2]");
    assert!(code == 1 && err.contains("is not one JSON object"), "{err}");
    let (code, _, err) = run(&w, &["track", "nope"], &open);
    assert!(code == 1 && err.contains("track takes: open, update, offer, claim, answer, done"), "{err}");
    let (code, _, err) = run(&w, &["track", "open", "--repo", "x"], &open);
    assert!(code == 1 && err.contains("track does not know --repo"), "{err}");
    assert!(all().is_empty());
}
