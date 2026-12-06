//! The HEAD lock of a worktree, held from the last look at its HEAD to its removal: git takes this same lock to move
//! HEAD, so no commit lands on it in between (a task merged outside the board, land/cleanup.rs).
use crate::store::repos::git_out;
use std::path::{Path, PathBuf};

/// Held while it lives; let go when dropped (gone already when the worktree was removed with it).
pub struct HeadLock(PathBuf);
impl Drop for HeadLock { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }
/// The lock, taken now. None when another git holds it, or its place cannot be read.
pub fn hold(wt: &Path) -> Option<HeadLock> {
    let dir = git_out(wt, &["rev-parse", "--absolute-git-dir"]).ok()?;
    let p = Path::new(&dir).join("HEAD.lock");
    std::fs::OpenOptions::new().write(true).create_new(true).open(&p).ok()?;
    Some(HeadLock(p))
}
