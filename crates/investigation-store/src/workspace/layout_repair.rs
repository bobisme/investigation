//! Recover paths Git does not retain around an existing canonical workspace.
//!
//! The `state` directory serializes repair invocations even when the persistent
//! coordination lock is absent. If present, the coordination lock also excludes
//! ordinary journal writers. If absent, publish it last, so normal operations
//! cannot start against a half-repaired layout. Neither lock is replaced.

use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, Read},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

use super::{
    CONFIG_FILE, GENESIS_FILE, LOCK_FILE, Workspace, WorkspaceError, absolute_lexical,
    classify_linux_filesystem, io_at, require_supported_filesystem, required_directories,
};
use crate::{
    durable::{CommitLock, LockError},
    journal::{
        EVENTS_DIRECTORY, GENESIS_FILENAME, JournalRead, canonical_genesis, event_filename, replay,
    },
    store::{
        capture::{STAGING_ROOT, is_capture_run, late::is_finalized},
        lock_wait,
    },
};
use investigation_core::identity::{Id, Kind};
use rustix::{
    fs::{CWD, Dir, Mode, OFlags, ResolveFlags, fchmod, fstatfs, mkdirat, openat, openat2},
    io::Errno,
};

const CASES: &str = "state/cases";
const LOCKS: &str = "state/locks";
const CASE_LOCK: &str = "commit.lock";
const PRIVATE_DIRECTORY: Mode = Mode::from_bits_truncate(0o700);
const PRIVATE_FILE: Mode = Mode::from_bits_truncate(0o600);
const SAFE_PATH: ResolveFlags = ResolveFlags::NO_SYMLINKS.union(ResolveFlags::NO_MAGICLINKS);

#[derive(Debug)]
pub struct LayoutRepair {
    pub workspace: PathBuf,
    pub workspace_id: Id,
    pub applied: bool,
    pub coordination_missing: bool,
    /// Workspace-relative paths, in creation order.
    pub directories: Vec<PathBuf>,
    pub locks: Vec<PathBuf>,
}

/// Find the nearest enclosing workspace marker, including a config entry with
/// the wrong type so repair can reject it rather than select an outer workspace.
pub fn locate(start: &Path) -> Result<PathBuf, WorkspaceError> {
    let start = absolute_lexical(start)?;
    for candidate in start.ancestors() {
        let config = candidate.join(CONFIG_FILE);
        match fs::symlink_metadata(&config) {
            Ok(_) => return Ok(candidate.to_owned()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_at(&config, error)),
        }
    }
    Err(WorkspaceError::WorkspaceNotFound(start))
}

/// Plan or apply a no-replace layout repair for a named workspace. This checks
/// the workspace identity and case layout. When capture staging is absent,
/// replay the canonical journals before deciding whether it can be restored.
pub fn repair(root: &Path, apply: bool) -> Result<LayoutRepair, WorkspaceError> {
    let path = absolute_lexical(root)?;
    let root = openat2(
        CWD,
        root,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        SAFE_PATH,
    )
    .map(File::from)
    .map_err(|error| path_error(&path, error))?;
    let filesystem = fstatfs(&root).map_err(|error| WorkspaceError::FilesystemDetection {
        path: path.clone(),
        source: error.into(),
    })?;
    require_supported_filesystem(&classify_linux_filesystem(filesystem.f_type as u64))?;

    let layout = Layout {
        root: &root,
        path: &path,
    };
    let state = Path::new("state");
    let _bootstrap = layout.lock(layout.require_directory(state)?, None, state, apply)?;
    let coordination = Path::new(LOCK_FILE);
    let coordination_guard =
        match layout.regular_file(coordination, OFlags::RDWR | OFlags::NONBLOCK)? {
            Some(file) => {
                let gate = layout.require_directory(Path::new(LOCKS))?;
                Some(layout.lock(file, Some(&gate), coordination, apply)?)
            }
            None => None,
        };

    let config = layout.read(Path::new(CONFIG_FILE))?;
    let marker = layout.read(Path::new(GENESIS_FILE))?;
    let workspace = Workspace::from_layout_manifest(path.clone(), &config, &marker)?;
    if apply && let Some(refusal) = crate::migration::write_refusal(workspace.format()) {
        return Err(WorkspaceError::LayoutMismatch(refusal.to_string()));
    }
    let vault = &workspace.config().vault_policy;
    if !vault.enabled && layout.open(Path::new("vault"), OFlags::PATH)?.is_some() {
        return Err(WorkspaceError::LayoutMismatch(
            "vault directory exists while vault policy is disabled".to_owned(),
        ));
    }
    let cases = layout.require_directory(Path::new(CASES))?;
    let mut repair = LayoutRepair {
        workspace: path.clone(),
        workspace_id: workspace.id(),
        applied: apply,
        coordination_missing: coordination_guard.is_none(),
        directories: Vec::new(),
        locks: Vec::new(),
    };
    for relative in required_directories(vault.uses_workspace_vault()) {
        if layout.directory(Path::new(relative))?.is_none() {
            repair.directories.push(relative.into());
        }
    }
    let staging_missing = repair
        .directories
        .iter()
        .any(|path| path == Path::new(STAGING_ROOT));
    layout.plan_cases(&cases, &workspace, &mut repair.locks, staging_missing)?;
    if repair.coordination_missing {
        repair.locks.push(coordination.to_owned());
    }
    if apply {
        for directory in &repair.directories {
            layout.create_directory(directory)?;
        }
        for lock in &repair.locks {
            // Normal readers and writers pass through this same gate. Keep
            // them out until the new coordination file and its entry are
            // synced, even after the file becomes visible.
            let _gate = if lock == coordination {
                let gate = Path::new(LOCKS);
                Some(layout.lock(layout.require_directory(gate)?, None, gate, apply)?)
            } else {
                None
            };
            layout.create_lock(lock)?;
        }
    }
    Ok(repair)
}

struct Layout<'a> {
    root: &'a File,
    path: &'a Path,
}

impl Layout<'_> {
    fn open(&self, relative: &Path, flags: OFlags) -> Result<Option<File>, WorkspaceError> {
        match openat2(
            self.root,
            relative,
            flags | OFlags::CLOEXEC,
            Mode::empty(),
            SAFE_PATH | ResolveFlags::BENEATH,
        ) {
            Ok(fd) => Ok(Some(File::from(fd))),
            Err(Errno::NOENT) => Ok(None),
            Err(error) => Err(path_error(&self.path.join(relative), error)),
        }
    }

    fn directory(&self, relative: &Path) -> Result<Option<File>, WorkspaceError> {
        self.open(relative, OFlags::RDONLY | OFlags::DIRECTORY)
    }

    fn require_directory(&self, relative: &Path) -> Result<File, WorkspaceError> {
        self.directory(relative)?
            .ok_or_else(|| self.invalid(relative, "required canonical directory is missing"))
    }

    fn regular_file(&self, relative: &Path, flags: OFlags) -> Result<Option<File>, WorkspaceError> {
        let Some(file) = self.open(relative, flags)? else {
            return Ok(None);
        };
        if !file
            .metadata()
            .map_err(|error| io_at(&self.path.join(relative), error))?
            .is_file()
        {
            return Err(self.invalid(relative, "expected a regular file"));
        }
        Ok(Some(file))
    }

    fn read(&self, relative: &Path) -> Result<Vec<u8>, WorkspaceError> {
        let mut file = self
            .regular_file(relative, OFlags::RDONLY | OFlags::NONBLOCK)?
            .ok_or_else(|| self.invalid(relative, "required canonical file is missing"))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|error| io_at(&self.path.join(relative), error))?;
        Ok(bytes)
    }

    fn lock(
        &self,
        file: File,
        gate: Option<&File>,
        relative: &Path,
        apply: bool,
    ) -> Result<CommitLock, WorkspaceError> {
        CommitLock::acquire_files(file, gate, lock_wait(), !apply).map_err(|error| {
            let source = match error {
                LockError::Io(error) => error,
                LockError::Busy { waited } => io::Error::new(
                    io::ErrorKind::WouldBlock,
                    format!("workspace is busy after waiting {} ms", waited.as_millis()),
                ),
            };
            io_at(&self.path.join(relative), source)
        })
    }

    fn plan_cases(
        &self,
        cases: &File,
        workspace: &Workspace,
        locks: &mut Vec<PathBuf>,
        staging_missing: bool,
    ) -> Result<(), WorkspaceError> {
        let cases_path = Path::new(CASES);
        let entries = self.entries(cases, cases_path)?;
        if let Some(fork) = workspace.fork() {
            for inherited in &fork.cases {
                let name = inherited.case_id.to_string();
                if entries.binary_search(&OsString::from(&name)).is_err() {
                    return Err(self.invalid(&cases_path.join(name), "inherited case is missing"));
                }
            }
        }
        for name in entries {
            let case = cases_path.join(&name);
            let case_id = name
                .to_str()
                .and_then(|name| name.parse::<Id>().ok())
                .filter(|id| id.kind() == Kind::Case && name == id.to_string().as_str())
                .ok_or_else(|| self.invalid(&case, "expected a canonical case ID"))?;
            self.require_directory(&case)?;
            if staging_missing {
                self.verify_no_unfinalized_capture(&case, workspace, case_id)?;
            } else {
                self.verify_case_layout(&case, workspace, case_id)?;
            }
            let lock = case.join(CASE_LOCK);
            if self.regular_file(&lock, OFlags::PATH)?.is_none() {
                locks.push(lock);
            }
        }
        Ok(())
    }

    fn verify_case_layout(
        &self,
        case: &Path,
        workspace: &Workspace,
        case_id: Id,
    ) -> Result<(), WorkspaceError> {
        let genesis = case.join(GENESIS_FILENAME);
        canonical_genesis(
            &genesis,
            &self.read(&genesis)?,
            workspace.writers(case_id).at(0),
            case_id,
        )
        .map_err(|error| self.invalid(&genesis, &error.reason))?;
        let events = case.join(EVENTS_DIRECTORY);
        let events_dir = self.require_directory(&events)?;
        let event_names = self.entries(&events_dir, &events)?;
        let minimum = workspace
            .fork()
            .and_then(|fork| fork.case(case_id))
            .map_or(1, |head| head.sequence);
        if (event_names.len() as u64) < minimum {
            return Err(self.invalid(&events, "published case journal is incomplete"));
        }
        for (index, name) in event_names.into_iter().enumerate() {
            let filename = event_filename(index as u64 + 1)
                .map_err(|error| self.invalid(&events, &error.reason))?;
            let event = events.join(&name);
            if name != filename.as_str() {
                return Err(self.invalid(&event, &format!("expected journal file {filename}")));
            }
            if self.regular_file(&event, OFlags::PATH)?.is_none() {
                return Err(self.invalid(&event, "required journal file is missing"));
            }
        }
        Ok(())
    }

    fn verify_no_unfinalized_capture(
        &self,
        case: &Path,
        workspace: &Workspace,
        case_id: Id,
    ) -> Result<(), WorkspaceError> {
        // With the coordination lock (or bootstrap lock if none exists), replay
        // canonical bytes directly. Index and cache state cannot establish
        // that a declared capture was finalized.
        let replay =
            replay(self, case, workspace.writers(case_id), case_id, None).map_err(|error| {
                self.invalid(
                    &error.object,
                    &format!("{}: {}", error.kind.code(), error.reason),
                )
            })?;
        if replay.events.is_empty() {
            return Err(self.invalid(
                &case.join(EVENTS_DIRECTORY),
                "published case journal is incomplete",
            ));
        }
        if let Some(run) = replay
            .state
            .records()
            .find(|record| is_capture_run(record) && !is_finalized(record))
        {
            return Err(self.invalid(
                Path::new(STAGING_ROOT),
                &format!(
                    "CAPTURE_STAGING_ROOT_MISSING: Run {} in case {case_id} is unfinalized. The journal cannot establish whether the capture had accepted data.",
                    run.header.id
                ),
            ));
        }
        Ok(())
    }

    fn entries(&self, directory: &File, relative: &Path) -> Result<Vec<OsString>, WorkspaceError> {
        let at = |error: Errno| io_at(&self.path.join(relative), error.into());
        let mut names = Vec::new();
        for entry in Dir::read_from(directory).map_err(at)? {
            let entry = entry.map_err(at)?;
            let name = entry.file_name().to_bytes();
            if !matches!(name, b"." | b"..") {
                names.push(OsStr::from_bytes(name).to_owned());
            }
        }
        names.sort();
        Ok(names)
    }

    fn create_directory(&self, relative: &Path) -> Result<(), WorkspaceError> {
        let (parent, name) = self.creation_parent(relative)?;
        let path = self.path.join(relative);
        mkdirat(&parent, name, PRIVATE_DIRECTORY).map_err(|error| path_error(&path, error))?;
        self.require_directory(relative)?
            .sync_all()
            .and_then(|()| parent.sync_all())
            .map_err(|error| io_at(&path, error))
    }

    fn create_lock(&self, relative: &Path) -> Result<(), WorkspaceError> {
        let (parent, name) = self.creation_parent(relative)?;
        let path = self.path.join(relative);
        let file = openat(
            &parent,
            name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            PRIVATE_FILE,
        )
        .map(File::from)
        .map_err(|error| path_error(&path, error))?;
        fchmod(&file, PRIVATE_FILE).map_err(|error| path_error(&path, error))?;
        file.sync_all()
            .and_then(|()| parent.sync_all())
            .map_err(|error| io_at(&path, error))
    }

    fn creation_parent<'a>(&self, relative: &'a Path) -> Result<(File, &'a OsStr), WorkspaceError> {
        let parent = relative
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let name = relative
            .file_name()
            .expect("repair paths always name a directory entry");
        Ok((self.require_directory(parent)?, name))
    }

    fn invalid(&self, relative: &Path, reason: &str) -> WorkspaceError {
        WorkspaceError::LayoutMismatch(format!("{}: {reason}", self.path.join(relative).display()))
    }
}

impl JournalRead for Layout<'_> {
    fn open_journal_file(&self, path: &Path) -> io::Result<Box<dyn Read>> {
        let file = self
            .regular_file(path, OFlags::RDONLY | OFlags::NONBLOCK)
            .map_err(journal_io)?
            .ok_or(io::ErrorKind::NotFound)?;
        Ok(Box::new(file))
    }

    fn list_journal_directory(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        let directory = self
            .directory(path)
            .map_err(journal_io)?
            .ok_or(io::ErrorKind::NotFound)?;
        Ok(self
            .entries(&directory, path)
            .map_err(journal_io)?
            .into_iter()
            .map(|name| path.join(name))
            .collect())
    }
}

fn journal_io(error: WorkspaceError) -> io::Error {
    match error {
        WorkspaceError::Io { source, .. } => source,
        error => io::Error::new(io::ErrorKind::InvalidData, error),
    }
}

fn path_error(path: &Path, error: Errno) -> WorkspaceError {
    match error {
        Errno::LOOP => WorkspaceError::LayoutMismatch(format!(
            "{}: symbolic links are not allowed in the repair layout",
            path.display()
        )),
        Errno::NOTDIR | Errno::ISDIR => {
            WorkspaceError::LayoutMismatch(format!("{}: unexpected path type", path.display()))
        }
        error => io_at(path, error.into()),
    }
}
