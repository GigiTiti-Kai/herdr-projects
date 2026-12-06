//! The HEAD lock of a worktree, held from the last look at its HEAD to its removal: git takes this same lock to move
//! HEAD, so no commit lands on it in between (a task merged outside the board, land/cleanup.rs).
use crate::store::repos::git_out;
use std::path::{Path, PathBuf};

/// Held while it lives; let go when dropped (gone already when the worktree was removed with it).
pub struct HeadLock(PathBuf);
impl Drop for HeadLock { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }
/// The lock, taken now. None when another git holds it, its place cannot be read, or the repo keeps its refs in
/// another form than files (reftable): git does not take HEAD.lock there, so it would hold nothing back.
pub fn hold(wt: &Path) -> Option<HeadLock> {
    // As git itself reads it (a setting may say otherwise per worktree). A git before 2.45 says the option back: it
    // reads no repo whose refs are not files at all.
    let form = git_out(wt, &["rev-parse", "--show-ref-format"]).ok()?;
    if form != "files" && form != "--show-ref-format" { return None; }
    let dir = git_out(wt, &["rev-parse", "--absolute-git-dir"]).ok()?;
    let p = Path::new(&dir).join("HEAD.lock");
    std::fs::OpenOptions::new().write(true).create_new(true).open(&p).ok()?;
    Some(HeadLock(p))
}
