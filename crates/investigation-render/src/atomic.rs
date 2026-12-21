//! Writing one file durably beside its final name: a private temporary in
//! the same directory, synced, then renamed into place and the directory
//! synced. Exports write every file this way ([`crate::export::write`]).

use std::{
    fs::File,
    io::Write,
    os::fd::{AsFd, OwnedFd},
};

use rustix::{
    fs::{AtFlags, Mode, OFlags, RenameFlags, fsync, openat, renameat, renameat_with, unlinkat},
    io::Errno,
};

use crate::RenderError;

/// Fresh temporary names tried before giving up on leftovers.
const TEMP_ATTEMPTS: usize = 8;

/// Write `bytes` to a private temporary file in `directory`, sync it, and
/// rename it to `name`, then sync the directory. Without `replace` the rename
/// never replaces an existing file and the result is `false` when one is
/// there. A temporary file this call created is always removed unless it was
/// renamed into place. `label` names the target in errors.
pub(crate) fn write_bytes_atomically(
    directory: &OwnedFd,
    label: &str,
    name: &str,
    bytes: &[u8],
    tag: &str,
    replace: bool,
) -> Result<bool, RenderError> {
    let temp = write_temporary(directory, label, name, bytes, tag)?;
    let renamed = rename_into_place(directory, label, &temp, name, replace);
    if !matches!(renamed, Ok(true)) {
        let _ = unlinkat(directory, temp.as_str(), AtFlags::empty());
    }
    renamed
}

/// Create a fresh hidden file `.{name}.{tag}-{n}.inv-tmp` beside `name`.
fn create_temporary(
    directory: &OwnedFd,
    label: &str,
    name: &str,
    tag: &str,
) -> Result<(String, OwnedFd), RenderError> {
    for attempt in 0..TEMP_ATTEMPTS {
        let temp = format!(".{name}.{tag}-{attempt}.inv-tmp");
        match openat(
            directory,
            temp.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        ) {
            Ok(fd) => return Ok((temp, fd)),
            Err(Errno::EXIST) => {}
            Err(error) => return Err(RenderError::io(label, error)),
        }
    }
    Err(RenderError::io(
        label,
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "leftover temporary files block this write; remove the hidden .inv-tmp files beside it",
        ),
    ))
}

/// Write `bytes` to a fresh synced private temporary beside `name` and
/// return its name. A temporary that could not be written whole is removed.
fn write_temporary(
    directory: &OwnedFd,
    label: &str,
    name: &str,
    bytes: &[u8],
    tag: &str,
) -> Result<String, RenderError> {
    let (temp, fd) = create_temporary(directory, label, name, tag)?;
    let mut file = File::from(fd);
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = written {
        let _ = unlinkat(directory, temp.as_str(), AtFlags::empty());
        return Err(RenderError::io(label, error));
    }
    Ok(temp)
}

/// Rename `temp` to `name` in `directory`, then sync the directory. Without
/// `replace` an existing `name` is left alone and the result is `false`.
fn rename_into_place(
    directory: &OwnedFd,
    label: &str,
    temp: &str,
    name: &str,
    replace: bool,
) -> Result<bool, RenderError> {
    let renamed = if replace {
        renameat(directory, temp, directory, name)
    } else {
        renameat_with(directory, temp, directory, name, RenameFlags::NOREPLACE)
    };
    match renamed {
        Ok(()) => {}
        Err(Errno::EXIST) if !replace => return Ok(false),
        Err(error) => return Err(RenderError::io(label, error)),
    }
    fsync(directory.as_fd()).map_err(|error| RenderError::io(label, error))?;
    Ok(true)
}
