//! Reading the person-owned folders (`Notes/`, `Boards/`, `Inbox/`) of a
//! `vault/` folder the removed Markdown vault projection left in a workspace
//! (ADR 0043), without following links, for a workspace archive.
//!
//! The folders were the person's own, not generated, so an archive keeps
//! copying them when the workspace still has them ([`read_all`]), listing
//! what it leaves out and why; a restore puts them back under `vault/`.
//! Every directory below `vault/` is opened from its parent's handle with
//! `O_NOFOLLOW`, and every file with `O_NOFOLLOW | O_NONBLOCK` and checked
//! with `fstat`, so no symbolic link, special file or path outside the
//! folder is ever read. Nothing here writes.

use std::{fs::File, io::Read, os::fd::OwnedFd};

use investigation_core::human_file::HUMAN_FOLDERS;
use investigation_store::{
    Workspace,
    store::archive::{MAX_HUMAN_NOTE_BYTES, MAX_HUMAN_NOTES},
};
use rustix::{
    fs::{AtFlags, CWD, Dir, FileType, Mode, OFlags, fstat, openat, statat},
    io::Errno,
};

use crate::{
    RenderError,
    export::archive::{HumanNote, SkippedNote},
};

/// The folder the removed projection wrote, relative to the workspace root.
pub const LEGACY_VAULT: &str = "vault";

const DIRECTORY: OFlags = OFlags::DIRECTORY
    .union(OFlags::RDONLY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);
const FILE: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

/// A reason a link is skipped.
pub const SYMBOLIC_LINK: &str = "symbolic link";
/// A reason a device, socket, FIFO or folder is skipped.
pub const NOT_A_REGULAR_FILE: &str = "not a regular file";

/// What reading one person-owned file found.
enum FileRead {
    Bytes(Vec<u8>),
    Missing,
    Refused(String),
}

/// The workspace's left-over `vault/`, opened without following a link, or
/// `None` when there is none.
fn open_root(workspace: &Workspace) -> Result<Option<OwnedFd>, RenderError> {
    let path = workspace.root().join(LEGACY_VAULT);
    match openat(CWD, &path, DIRECTORY, Mode::empty()) {
        Ok(fd) => Ok(Some(fd)),
        Err(Errno::NOENT | Errno::LOOP | Errno::NOTDIR) => Ok(None),
        Err(error) => Err(RenderError::io(LEGACY_VAULT, error)),
    }
}

/// Open and read one entry of `directory` without following a link.
fn read_file(
    directory: &OwnedFd,
    name: &str,
    label: &str,
    limit: u64,
    limit_name: &str,
) -> Result<FileRead, RenderError> {
    let fd = match openat(directory, name, FILE, Mode::empty()) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(FileRead::Missing),
        Err(Errno::LOOP) => return Ok(FileRead::Refused(SYMBOLIC_LINK.to_owned())),
        // A FIFO with no writer, or a socket or device that refuses a read.
        Err(Errno::NXIO | Errno::OPNOTSUPP) => {
            return Ok(FileRead::Refused(NOT_A_REGULAR_FILE.to_owned()));
        }
        Err(error) => return Err(RenderError::io(label, error)),
    };
    let stat = fstat(&fd).map_err(|error| RenderError::io(label, error))?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Ok(FileRead::Refused(NOT_A_REGULAR_FILE.to_owned()));
    }
    let over = || FileRead::Refused(format!("larger than {limit_name}"));
    if u64::try_from(stat.st_size).unwrap_or(u64::MAX) > limit {
        return Ok(over());
    }
    let mut bytes = Vec::new();
    File::from(fd)
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| RenderError::io(label, error))?;
    if bytes.len() as u64 > limit {
        return Ok(over());
    }
    Ok(FileRead::Bytes(bytes))
}

/// Every regular file below the human folders of the workspace's left-over
/// `vault/`, never following a link, with what was left out and why: links,
/// special files, names that are not UTF-8, render temporaries and files
/// over the archive limits. Paths are relative to `vault/`
/// (`Notes/plan.md`). `None` when the workspace has no `vault/`.
#[allow(clippy::type_complexity)]
pub fn read_all(
    workspace: &Workspace,
) -> Result<Option<(Vec<HumanNote>, Vec<SkippedNote>)>, RenderError> {
    let mut notes = Vec::new();
    let mut skipped = Vec::new();
    let Some(root) = open_root(workspace)? else {
        return Ok(None);
    };
    for folder in HUMAN_FOLDERS {
        match openat(&root, folder, DIRECTORY, Mode::empty()) {
            Ok(directory) => walk(&directory, folder, &mut notes, &mut skipped)?,
            Err(Errno::NOENT) => {}
            Err(Errno::LOOP | Errno::NOTDIR) => skipped.push(SkippedNote {
                path: folder.to_owned(),
                reason: match statat(&root, folder, AtFlags::SYMLINK_NOFOLLOW) {
                    Ok(stat) if FileType::from_raw_mode(stat.st_mode) == FileType::Symlink => {
                        SYMBOLIC_LINK
                    }
                    _ => NOT_A_REGULAR_FILE,
                }
                .to_owned(),
            }),
            Err(error) => return Err(RenderError::io(folder, error)),
        }
    }
    Ok(Some((notes, skipped)))
}

fn walk(
    directory: &OwnedFd,
    relative: &str,
    notes: &mut Vec<HumanNote>,
    skipped: &mut Vec<SkippedNote>,
) -> Result<(), RenderError> {
    let mut names = Vec::new();
    let mut listing =
        Dir::read_from(directory).map_err(|error| RenderError::io(relative, error))?;
    while let Some(item) = listing.read() {
        let item = item.map_err(|error| RenderError::io(relative, error))?;
        let raw = item.file_name().to_bytes();
        if raw != b"." && raw != b".." {
            names.push(raw.to_vec());
        }
    }
    names.sort();
    for raw in names {
        let shown = format!("{relative}/{}", String::from_utf8_lossy(&raw));
        let skip = |reason: &str, skipped: &mut Vec<SkippedNote>| {
            skipped.push(SkippedNote {
                path: shown.clone(),
                reason: reason.to_owned(),
            });
        };
        let Ok(name) = std::str::from_utf8(&raw) else {
            skip("name is not UTF-8", skipped);
            continue;
        };
        let stat = match statat(directory, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(stat) => stat,
            Err(Errno::NOENT) => continue,
            Err(error) => return Err(RenderError::io(shown, error)),
        };
        match FileType::from_raw_mode(stat.st_mode) {
            FileType::Symlink => skip(SYMBOLIC_LINK, skipped),
            FileType::Directory => match openat(directory, name, DIRECTORY, Mode::empty()) {
                Ok(child) => walk(&child, &format!("{relative}/{name}"), notes, skipped)?,
                Err(Errno::NOENT) => {}
                Err(Errno::LOOP | Errno::NOTDIR) => skip(SYMBOLIC_LINK, skipped),
                Err(error) => return Err(RenderError::io(shown, error)),
            },
            FileType::RegularFile => {
                if name.ends_with(".inv-tmp") || name.ends_with(".inv-del") {
                    skip("render temporary", skipped);
                } else if u64::try_from(stat.st_size).unwrap_or(u64::MAX) > MAX_HUMAN_NOTE_BYTES {
                    skip("larger than archive.human_note_bytes", skipped);
                } else if notes.len() >= MAX_HUMAN_NOTES {
                    skip("over archive.human_notes", skipped);
                } else {
                    match read_file(
                        directory,
                        name,
                        &shown,
                        MAX_HUMAN_NOTE_BYTES,
                        "archive.human_note_bytes",
                    )? {
                        FileRead::Bytes(bytes) => notes.push(HumanNote { path: shown, bytes }),
                        FileRead::Missing => {}
                        FileRead::Refused(reason) => skip(&reason, skipped),
                    }
                }
            }
            _ => skip(NOT_A_REGULAR_FILE, skipped),
        }
    }
    Ok(())
}
