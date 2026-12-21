//! Workspace initialization, discovery and immutable genesis verification.
//!
//! A workspace is a directory boundary, not a global event sequence. ADR 0002
//! assigns event order to per-case chains; `sequence()` below reports only the
//! workspace marker's genesis sequence (always zero).

use std::{
    collections::BTreeMap,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

use investigation_core::{
    PROGRAM_NAME,
    header::Actor,
    identity::{Id, IdSource, Kind, SystemIdSource},
};
use serde::{Deserialize, Serialize};

const CONFIG_FILE: &str = "investigation.toml";
/// A plain-text pointer at the workspace root for anyone listing it.
pub const POINTER_FILE: &str = "README.txt";
const GENESIS_FILE: &str = "state/workspace.json";
const LOCK_FILE: &str = "state/locks/commit.lock";
/// The workspace marker version this build creates and opens.
pub const WORKSPACE_VERSION: WorkspaceVersion = WorkspaceVersion::V1;
/// The record schema family this build creates and opens.
pub const RECORD_FAMILY: RecordSchemaFamily = RecordSchemaFamily::V0Alpha;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkspaceVersion {
    #[serde(rename = "inv.workspace.v1")]
    V1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordSchemaFamily {
    #[serde(rename = "inv.record.v0-alpha")]
    V0Alpha,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceGenesis {
    schema_version: WorkspaceVersion,
    schema_family: RecordSchemaFamily,
    workspace_id: Id,
    genesis_sequence: u64,
    /// Present only in a tutorial workspace made by `demo`. Optional and
    /// additive: a workspace without it is an ordinary workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    demo: Option<DemoMarker>,
    /// Present only in a workspace `archive fork` made. Optional and
    /// additive, like `demo`; see [`ForkMarker`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fork: Option<ForkMarker>,
    /// Present only once a migration ran. Optional and additive; absent
    /// means [`WorkspaceFormat::BASELINE`]. See [`format`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    format: Option<WorkspaceFormat>,
}

/// Marks a workspace `demo` generated: which tutorial scenario, replayed from
/// which checked-in fixture with which ID seed. Written once, in the immutable
/// workspace marker, so a demo workspace can never pass for real casework.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoMarker {
    /// Tutorial scenario name, such as `choice`.
    pub scenario: String,
    /// The fixture the journal was replayed from, such as
    /// `fixtures/vault-goldens/scenario-c`.
    pub fixture: String,
    /// Seed of the replay's deterministic ID sequence.
    pub seed: u64,
}

/// Human-editable settings. Unknown top-level keys are errors; opt-in extensions
/// stay inert and namespaced under `extensions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceConfig {
    pub schema_version: WorkspaceConfigVersion,
    #[serde(default)]
    pub import_roots: Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<Actor>,
    #[serde(default)]
    pub vault_policy: VaultPolicy,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extensions: BTreeMap<String, toml::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkspaceConfigVersion {
    #[serde(rename = "inv.workspace-config.v1")]
    V1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VaultPolicy {
    pub enabled: bool,
    /// Only approved derivatives may be projected; originals stay canonical.
    pub include_approved_derivatives: bool,
    /// The renderer may manage generated files but preserves Notes/Boards/Inbox.
    pub preserve_human_folders: bool,
    /// The viewer release the vault is read with, as the person states it
    /// (for example `"1.15.1"`). The renderer resolves it against its
    /// compatibility profile to choose optional files: native Bases and the
    /// case map.
    /// Absent, unparseable or unsupported means plain Markdown only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer_release: Option<String>,
    /// Existing-vault mode: an absolute path to a vault the person already
    /// has, outside this workspace. The casebook is rendered into
    /// [`Self::managed_prefix`] inside it and nowhere else; the workspace's
    /// own `vault/` is not used. Set both or neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing_vault: Option<PathBuf>,
    /// The one folder of [`Self::existing_vault`] the renderer manages, such
    /// as `Investigation` or `Projects/Investigation`. Its parent folders
    /// must already exist; the renderer creates only the folder itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub managed_prefix: Option<String>,
}

impl Default for VaultPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            include_approved_derivatives: false,
            preserve_human_folders: true,
            viewer_release: None,
            existing_vault: None,
            managed_prefix: None,
        }
    }
}

/// Folders a managed prefix may nest: `Investigation` up to
/// `a/b/c/Investigation`.
pub const MAX_PREFIX_COMPONENTS: usize = 4;

impl VaultPolicy {
    /// The existing vault and its managed prefix, in existing-vault mode.
    pub fn existing(&self) -> Option<(&Path, &str)> {
        match (&self.existing_vault, &self.managed_prefix) {
            (Some(vault), Some(prefix)) => Some((vault.as_path(), prefix.as_str())),
            _ => None,
        }
    }

    /// Whether the projection lives in the workspace's own `vault/`.
    pub const fn uses_workspace_vault(&self) -> bool {
        self.enabled && self.existing_vault.is_none()
    }

    fn validate(&self) -> Result<(), WorkspaceError> {
        let invalid = |reason: String| Err(WorkspaceError::InvalidConfig(reason));
        match (&self.existing_vault, &self.managed_prefix) {
            (None, None) => return Ok(()),
            (Some(_), None) | (None, Some(_)) => {
                return invalid(
                    "vault_policy.existing_vault and vault_policy.managed_prefix are set together"
                        .to_owned(),
                );
            }
            (Some(_), Some(_)) if !self.enabled => {
                return invalid(
                    "vault_policy.existing_vault needs vault_policy.enabled = true".to_owned(),
                );
            }
            (Some(vault), Some(prefix)) => {
                if !vault.is_absolute()
                    || vault.components().any(|component| {
                        matches!(component, Component::ParentDir | Component::CurDir)
                    })
                {
                    return invalid(format!(
                        "vault_policy.existing_vault {} must be an absolute path without . or .. \
                         components",
                        vault.display()
                    ));
                }
                if let Err(reason) = check_managed_prefix(prefix) {
                    return invalid(format!("vault_policy.managed_prefix {prefix:?} {reason}"));
                }
            }
        }
        Ok(())
    }
}

/// Refuse an existing vault that contains the workspace `root`, or lies
/// inside it, so canonical state is never synchronized as notes.
fn check_vault_apart(vault: &Path, root: &Path) -> Result<(), WorkspaceError> {
    if vault.starts_with(root) || root.starts_with(vault) {
        return Err(WorkspaceError::InvalidConfig(format!(
            "vault_policy.existing_vault {} must be outside the workspace, and the workspace \
             outside it, so canonical state is never synchronized as notes",
            vault.display()
        )));
    }
    Ok(())
}

/// Check a managed prefix: one to [`MAX_PREFIX_COMPONENTS`] `/`-separated
/// folder names of ASCII letters, digits, spaces, `-`, `_` and `.`, none
/// hidden, empty, `..` or ending in a space or dot. Links to generated notes
/// start with it, so it holds nothing a link would break on.
pub fn check_managed_prefix(prefix: &str) -> Result<(), &'static str> {
    let components: Vec<&str> = prefix.split('/').collect();
    if prefix.is_empty() || components.len() > MAX_PREFIX_COMPONENTS {
        return Err("must name one to four nested folders");
    }
    for component in components {
        if component.is_empty() || component.len() > 64 {
            return Err("has an empty or overlong folder name");
        }
        if component.starts_with('.') || component.starts_with(' ') {
            return Err("names a hidden folder or starts with a space");
        }
        if component.ends_with(' ') || component.ends_with('.') {
            return Err("has a folder name ending with a space or dot");
        }
        if !component
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'_' | b'.'))
        {
            return Err("may hold only ASCII letters, digits, spaces, -, _ and .");
        }
    }
    Ok(())
}

impl WorkspaceConfig {
    fn initial(vault_enabled: bool) -> Self {
        Self {
            schema_version: WorkspaceConfigVersion::V1,
            import_roots: Vec::new(),
            actor: None,
            vault_policy: VaultPolicy {
                enabled: vault_enabled,
                ..VaultPolicy::default()
            },
            extensions: BTreeMap::new(),
        }
    }

    fn validate(&self) -> Result<(), WorkspaceError> {
        self.vault_policy.validate()?;
        for name in self.extensions.keys() {
            if !name.contains('.') || name.starts_with('.') || name.ends_with('.') {
                return Err(WorkspaceError::InvalidConfig(format!(
                    "extension key {name:?} must be namespaced"
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesystemKind {
    Local,
    Network,
    Fuse,
    Unknown,
    UnsupportedPlatform,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesystemInfo {
    pub kind: FilesystemKind,
    pub name: String,
    pub magic: Option<u64>,
}

/// How the support matrix (docs/support-matrix.md) treats a filesystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportLevel {
    /// Workspaces open and write.
    Enabled,
    /// Workspaces open and write, but the storage does not survive a reboot.
    TestUse,
    /// `init` and `open` refuse the workspace.
    Refused,
}

/// The support decision for one filesystem and the reason for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FilesystemSupport {
    pub level: SupportLevel,
    pub reason: &'static str,
}

impl FilesystemInfo {
    /// The support decision `init` and `open` enforce for this filesystem.
    pub fn support(&self) -> FilesystemSupport {
        let (level, reason) = match self.kind {
            FilesystemKind::Local if matches!(self.name.as_str(), "tmpfs" | "ramfs") => (
                SupportLevel::TestUse,
                "a RAM-backed filesystem: workspaces work but disappear on reboot",
            ),
            FilesystemKind::Local => (SupportLevel::Enabled, "a recognized local Linux filesystem"),
            FilesystemKind::Network => (
                SupportLevel::Refused,
                "a network filesystem: no-replace publication can fail with EINVAL and file locking is unreliable there, so canonical state could fork or be overwritten",
            ),
            FilesystemKind::Fuse => (
                SupportLevel::Refused,
                "a FUSE filesystem: its publication, locking and sync semantics depend on the userspace server and are not qualified for durable writes",
            ),
            FilesystemKind::Unknown => (
                SupportLevel::Refused,
                "an unrecognized filesystem: its publication, locking and sync semantics are unknown",
            ),
            FilesystemKind::UnsupportedPlatform => (
                SupportLevel::Refused,
                "durable writes are qualified on Linux only; this platform has no publication or sync test evidence",
            ),
        };
        FilesystemSupport { level, reason }
    }
}

/// Filesystem checks are injectable so refusal can be tested before init makes
/// any path. Production detection inspects the target or its nearest existing
/// ancestor (important when the requested workspace does not exist yet).
pub trait FilesystemDetector {
    fn detect(&self, target: &Path) -> io::Result<FilesystemInfo>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NativeFilesystemDetector;

impl FilesystemDetector for NativeFilesystemDetector {
    fn detect(&self, target: &Path) -> io::Result<FilesystemInfo> {
        #[cfg(target_os = "linux")]
        {
            let path = nearest_existing_ancestor(target)?;
            let stats = rustix::fs::statfs(path.as_path())
                .map_err(|error| io::Error::from_raw_os_error(error.raw_os_error()))?;
            let magic = stats.f_type as u64;
            Ok(classify_linux_filesystem(magic))
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = target;
            Ok(FilesystemInfo {
                kind: FilesystemKind::UnsupportedPlatform,
                name: std::env::consts::OS.to_owned(),
                magic: None,
            })
        }
    }
}

/// Store handle for one initialized workspace.
#[derive(Debug, Clone)]
pub struct Workspace {
    root: PathBuf,
    id: Id,
    state_dir: PathBuf,
    config: WorkspaceConfig,
    genesis_sequence: u64,
    demo: Option<DemoMarker>,
    fork: Option<ForkMarker>,
    format: WorkspaceFormat,
}

impl Workspace {
    /// Create a workspace. Filesystem refusal happens before creating the root
    /// or any child; the immutable workspace marker is published last.
    pub fn init(root: &Path, vault: bool) -> Result<Self, WorkspaceError> {
        Self::init_with_detector(root, vault, &NativeFilesystemDetector)
    }

    /// Create a workspace whose config names these read-only import roots.
    /// Each root must pass [`check_import_root`]; nothing else about the roots
    /// is checked or touched here.
    pub fn init_with_import_roots(
        root: &Path,
        vault: bool,
        import_roots: &[PathBuf],
    ) -> Result<Self, WorkspaceError> {
        Self::init_with_settings(root, vault, import_roots, None)
    }

    /// [`Self::init_with_import_roots`], optionally in existing-vault mode:
    /// `existing` is the vault and managed prefix written to
    /// `[vault_policy]` ([`VaultPolicy::existing`]), validated like a
    /// hand-written setting. In that mode the vault is enabled and the
    /// workspace's own `vault/` is not created. The vault must lie outside
    /// the workspace and the workspace outside it.
    pub fn init_with_settings(
        root: &Path,
        vault: bool,
        import_roots: &[PathBuf],
        existing: Option<(PathBuf, String)>,
    ) -> Result<Self, WorkspaceError> {
        for import_root in import_roots {
            check_import_root(import_root)?;
        }
        let mut config = WorkspaceConfig::initial(vault || existing.is_some());
        config.import_roots = import_roots.to_vec();
        if let Some((existing_vault, prefix)) = existing {
            let target = absolute_lexical(root)?;
            check_vault_apart(&existing_vault, &target)?;
            if let Ok(canonical) = fs::canonicalize(&target) {
                check_vault_apart(&existing_vault, &canonical)?;
            }
            config.vault_policy.existing_vault = Some(existing_vault);
            config.vault_policy.managed_prefix = Some(prefix);
        }
        config.validate()?;
        Self::init_inner(root, config, None, &NativeFilesystemDetector)
    }

    /// Render this workspace into `prefix` of the existing vault `vault`:
    /// write `[vault_policy]` `enabled = true`, `existing_vault` and
    /// `managed_prefix`, the settings a person would otherwise hand-edit.
    /// Returns whether the file changed. Like [`Self::add_import_roots`], the
    /// config is re-read and replaced atomically under the commit lock. The
    /// caller checks that the render manifest allows the new root; this
    /// writes only the config, never the vault.
    pub fn set_existing_vault(
        &mut self,
        vault: &Path,
        prefix: &str,
    ) -> Result<bool, WorkspaceError> {
        check_vault_apart(vault, &self.root)?;
        let _lock = self.config_lock()?;
        let config_path = self.root.join(CONFIG_FILE);
        let mut config = self.read_config()?;
        if config.vault_policy.enabled && config.vault_policy.existing() == Some((vault, prefix)) {
            self.config = config;
            return Ok(false);
        }
        config.vault_policy.enabled = true;
        config.vault_policy.existing_vault = Some(vault.to_path_buf());
        config.vault_policy.managed_prefix = Some(prefix.to_owned());
        config.validate()?;
        self.replace_config(&config_path, &config)?;
        self.config = config;
        Ok(true)
    }

    /// State, or with `None` remove, `[vault_policy] viewer_release`, the one
    /// setting `config set` changes. The caller has checked the release
    /// against the renderer's compatibility profile; the store keeps it as
    /// text. Returns the release stated before, and whether the file
    /// changed. Like [`Self::set_existing_vault`], the config is re-read and
    /// replaced atomically under the commit lock, so a concurrent update is
    /// not lost; nothing is written when the release is already the one
    /// asked for. The rewritten file keeps every setting but not hand-written
    /// comments.
    pub fn set_viewer_release(
        &mut self,
        release: Option<&str>,
    ) -> Result<(Option<String>, bool), WorkspaceError> {
        let _lock = self.config_lock()?;
        let config_path = self.root.join(CONFIG_FILE);
        let mut config = self.read_config()?;
        let before = config.vault_policy.viewer_release.clone();
        if before.as_deref() == release {
            self.config = config;
            return Ok((before, false));
        }
        config.vault_policy.viewer_release = release.map(str::to_owned);
        config.validate()?;
        self.replace_config(&config_path, &config)?;
        self.config = config;
        Ok((before, true))
    }

    /// `investigation.toml` as it is on disk now, parsed and validated. The
    /// settings this handle was opened with ([`Self::config`]) may be older:
    /// another process can change the file afterwards. A caller that must not
    /// act on a stale setting reads it again under its own lock.
    pub fn read_config(&self) -> Result<WorkspaceConfig, WorkspaceError> {
        let config_path = self.root.join(CONFIG_FILE);
        ensure_regular_file(&config_path)?;
        let config: WorkspaceConfig = toml::from_str(&read_text(&config_path)?)
            .map_err(|error| WorkspaceError::InvalidConfig(error.to_string()))?;
        config.validate()?;
        Ok(config)
    }

    fn config_lock(&self) -> Result<crate::durable::CommitLock, WorkspaceError> {
        let lock_path = self.root.join(LOCK_FILE);
        crate::durable::CommitLock::acquire_preferred(&lock_path, crate::store::lock_wait())
            .map_err(|error| match error {
                crate::durable::LockError::Io(error) => io_at(&lock_path, error),
                crate::durable::LockError::Busy { .. } => io_at(
                    &lock_path,
                    io::Error::new(io::ErrorKind::WouldBlock, "workspace is busy"),
                ),
            })
    }

    /// Replace `investigation.toml` atomically. Only a holder of the commit
    /// lock calls it, so a leftover stage is stale.
    fn replace_config(
        &self,
        config_path: &Path,
        config: &WorkspaceConfig,
    ) -> Result<(), WorkspaceError> {
        let bytes = config_text(config)?;
        // The stage lives on the workspace filesystem, so the rename is atomic.
        let stage = self.root.join("state/tmp/investigation-config");
        match fs::remove_file(&stage) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_at(&stage, error)),
        }
        write_new_file(&stage, bytes.as_bytes())?;
        fs::rename(&stage, config_path).map_err(|source| io_at(config_path, source))?;
        sync_directory(&self.root)?;
        sync_directory(&self.root.join("state/tmp"))?;
        Ok(())
    }

    /// Create a tutorial workspace for `demo`: the settings are the fixture's
    /// own `investigation.toml` text, validated like any config, and the
    /// immutable marker carries `demo`. Like [`Self::init`], it refuses a
    /// non-empty `root`. Unlike it, it creates no missing parent directory,
    /// so nothing is written outside `root`.
    pub fn init_demo(
        root: &Path,
        config_text: &str,
        demo: DemoMarker,
    ) -> Result<Self, WorkspaceError> {
        let config: WorkspaceConfig = toml::from_str(config_text)
            .map_err(|error| WorkspaceError::InvalidConfig(error.to_string()))?;
        config.validate()?;
        let absolute = absolute_lexical(root)?;
        if let Some(parent) = absolute.parent()
            && !parent.is_dir()
        {
            return Err(WorkspaceError::InvalidRoot(absolute));
        }
        Self::init_inner(root, config, Some(demo), &NativeFilesystemDetector)
    }

    /// The demo marker, when `demo` created this workspace.
    pub fn demo(&self) -> Option<&DemoMarker> {
        self.demo.as_ref()
    }

    /// Add read-only import roots to this workspace's config and return the
    /// roots that were not already configured. Each root must pass
    /// [`check_import_root`] and lie outside the workspace. The config is
    /// re-read and replaced atomically under the commit lock, so a concurrent
    /// update is not lost; nothing is written when every root is present.
    /// The rewritten file keeps every setting but not hand-written comments.
    pub fn add_import_roots(
        &mut self,
        import_roots: &[PathBuf],
    ) -> Result<Vec<PathBuf>, WorkspaceError> {
        for import_root in import_roots {
            check_import_root(import_root)?;
            if import_root.starts_with(&self.root) {
                return Err(WorkspaceError::InvalidImportRoot(format!(
                    "{} lies inside the workspace; an import root must be outside it",
                    import_root.display()
                )));
            }
        }
        let _lock = self.config_lock()?;
        let config_path = self.root.join(CONFIG_FILE);
        ensure_regular_file(&config_path)?;
        let mut config: WorkspaceConfig = toml::from_str(&read_text(&config_path)?)
            .map_err(|error| WorkspaceError::InvalidConfig(error.to_string()))?;
        config.validate()?;
        let configured: Vec<PathBuf> = config
            .import_roots
            .iter()
            .map(|root| {
                if root.is_absolute() {
                    root.clone()
                } else {
                    self.root.join(root)
                }
            })
            .collect();
        let mut added = Vec::new();
        for import_root in import_roots {
            let known = configured
                .iter()
                .chain(&added)
                .any(|root| fs::canonicalize(root).is_ok_and(|root| &root == import_root));
            if !known {
                added.push(import_root.clone());
            }
        }
        if added.is_empty() {
            self.config = config;
            return Ok(added);
        }
        config.import_roots.extend(added.iter().cloned());
        self.replace_config(&config_path, &config)?;
        self.config = config;
        Ok(added)
    }

    /// Test and integration seam for filesystem policy. The detector must be
    /// read-only; it runs before the first create operation.
    pub fn init_with_detector(
        root: &Path,
        vault: bool,
        detector: &impl FilesystemDetector,
    ) -> Result<Self, WorkspaceError> {
        Self::init_inner(root, WorkspaceConfig::initial(vault), None, detector)
    }

    fn init_inner(
        root: &Path,
        config: WorkspaceConfig,
        demo: Option<DemoMarker>,
        detector: &impl FilesystemDetector,
    ) -> Result<Self, WorkspaceError> {
        let vault = config.vault_policy.uses_workspace_vault();
        let root = absolute_lexical(root)?;
        preflight_target(&root)?;
        let filesystem =
            detector
                .detect(&root)
                .map_err(|source| WorkspaceError::FilesystemDetection {
                    path: root.clone(),
                    source,
                })?;
        require_supported_filesystem(&filesystem)?;

        let existed = root.exists();
        if existed && !is_empty_dir(&root)? {
            return Err(WorkspaceError::WorkspaceAlreadyExists(root));
        }
        if !existed {
            create_missing_parents(&root)?;
            create_private_dir(&root)?;
            if let Some(parent) = root.parent() {
                sync_directory(parent)?;
            }
            sync_directory(&root)?;
        }
        set_private_permissions(&root)?;
        let root = fs::canonicalize(&root).map_err(|source| io_at(&root, source))?;

        let state_dir = root.join("state");
        for relative in required_directories(vault) {
            create_layout_directory(&root, relative)?;
        }

        let id = SystemIdSource
            .next_id(Kind::Workspace)
            .map_err(|error| WorkspaceError::Identity(error.to_string()))?;
        let config_bytes = config_text(&config)?;

        // The persistent lock is created once. Neither init nor open replaces it.
        let lock_path = root.join(LOCK_FILE);
        write_new_file(&lock_path, b"")?;
        let _init_lock =
            crate::durable::CommitLock::acquire_preferred(&lock_path, crate::store::lock_wait())
                .map_err(|error| match error {
                    crate::durable::LockError::Io(error) => io_at(&lock_path, error),
                    crate::durable::LockError::Busy { .. } => io_at(
                        &lock_path,
                        std::io::Error::new(std::io::ErrorKind::WouldBlock, "workspace is busy"),
                    ),
                })?;
        write_new_file(&root.join(CONFIG_FILE), config_bytes.as_bytes())?;
        write_new_file(&root.join(POINTER_FILE), pointer_text().as_bytes())?;

        // Marker-last publication: every directory, lock and config exists and
        // its parent has been synced before this identity becomes discoverable.
        sync_directory(&root)?;
        let marker = WorkspaceGenesis {
            schema_version: WORKSPACE_VERSION,
            schema_family: RECORD_FAMILY,
            workspace_id: id,
            genesis_sequence: 0,
            demo,
            fork: None,
            // A new workspace starts at the format this program writes
            // (ADR 0014; format 2, bn-2gmb).
            format: Some(WorkspaceFormat::INITIAL),
        };
        let marker_bytes = serde_json::to_vec_pretty(&marker)
            .map_err(|error| WorkspaceError::Serialization(error.to_string()))?;
        let mut marker_bytes = marker_bytes;
        marker_bytes.push(b'\n');
        let stage = root.join("state/tmp/workspace-genesis");
        let target = root.join(GENESIS_FILE);
        write_new_file(&stage, &marker_bytes)?;
        fs::hard_link(&stage, &target).map_err(|source| io_at(&target, source))?;
        sync_directory(&state_dir)?;
        sync_directory(&root)?;
        let _ = fs::remove_file(stage);

        Ok(Self {
            root,
            id,
            state_dir,
            config,
            genesis_sequence: marker.genesis_sequence,
            demo: marker.demo,
            fork: None,
            format: WorkspaceFormat::INITIAL,
        })
    }

    /// Open and verify the immutable marker, strict config and required layout.
    pub fn open(root: &Path) -> Result<Self, WorkspaceError> {
        Self::open_checked(root, false, |root| Self::check_filesystem(root).map(|_| ()))
    }

    /// Read a checkout that may lack empty directories. This only selects
    /// layout validation; writers must still use `open`.
    pub fn open_for_read(root: &Path) -> Result<Self, WorkspaceError> {
        Self::open_checked(root, true, |root| Self::check_filesystem(root).map(|_| ()))
    }

    #[cfg(test)]
    pub(crate) fn open_lazyfs_fixture(root: &Path) -> Result<Self, WorkspaceError> {
        Self::open_checked(root, false, |root| {
            let info = NativeFilesystemDetector.detect(root).map_err(|source| {
                WorkspaceError::FilesystemDetection {
                    path: root.to_owned(),
                    source,
                }
            })?;
            if info.kind != FilesystemKind::Fuse {
                return Err(WorkspaceError::UnsupportedFilesystem {
                    name: info.name,
                    kind: info.kind,
                });
            }
            Ok(())
        })
    }

    fn open_checked(
        root: &Path,
        reading: bool,
        filesystem: impl FnOnce(&Path) -> Result<(), WorkspaceError>,
    ) -> Result<Self, WorkspaceError> {
        let root = absolute_lexical(root)?;
        reject_symlink(&root)?;
        let root = fs::canonicalize(&root).map_err(|source| io_at(&root, source))?;
        if !root.is_dir() {
            return Err(WorkspaceError::InvalidRoot(root));
        }
        filesystem(&root)?;

        let config_path = root.join(CONFIG_FILE);
        ensure_regular_file(&config_path)?;
        let config = read_bytes(&config_path)?;
        ensure_directory(&root.join("state"))?;
        let marker_path = root.join(GENESIS_FILE);
        ensure_regular_file(&marker_path)?;
        let bytes = read_bytes(&marker_path)?;
        let workspace = Self::from_layout_manifest(root, &config, &bytes)?;
        verify_layout(&workspace.root, &workspace.config.vault_policy, reading)?;
        Ok(workspace)
    }

    fn from_layout_manifest(
        root: PathBuf,
        config: &[u8],
        marker: &[u8],
    ) -> Result<Self, WorkspaceError> {
        let config_text = std::str::from_utf8(config)
            .map_err(|error| WorkspaceError::InvalidConfig(error.to_string()))?;
        let config: WorkspaceConfig = toml::from_str(config_text)
            .map_err(|error| WorkspaceError::InvalidConfig(error.to_string()))?;
        config.validate()?;
        let value = investigation_core::input::parse_request(marker)
            .map_err(|error| WorkspaceError::InvalidGenesis(error.to_string()))?;
        // The format is read before the strict decode, so a marker a newer
        // program wrote is explained instead of only rejected.
        let peeked = format::peek(&value)?;
        if peeked.read_requires > FORMAT_VERSION {
            return Err(WorkspaceError::FormatTooNew {
                version: peeked.version,
                read_requires: peeked.read_requires,
            });
        }
        let value = format::readable(value, &peeked);
        let marker: WorkspaceGenesis = investigation_core::input::decode(&value)
            .map_err(|error| WorkspaceError::InvalidGenesis(error.to_string()))?;
        let workspace_format = marker.format.clone().unwrap_or(WorkspaceFormat::BASELINE);
        workspace_format.validate()?;
        if marker.schema_version != WORKSPACE_VERSION {
            return Err(WorkspaceError::UnsupportedWorkspaceVersion);
        }
        if marker.schema_family != RECORD_FAMILY {
            return Err(WorkspaceError::UnsupportedRecordSchemaFamily);
        }
        if marker.workspace_id.kind() != Kind::Workspace {
            return Err(WorkspaceError::InvalidWorkspaceId);
        }
        if marker.genesis_sequence != 0 {
            return Err(WorkspaceError::InvalidGenesisSequence(
                marker.genesis_sequence,
            ));
        }
        if let Some(fork) = &marker.fork {
            fork.validate(marker.workspace_id)?;
        }
        if let Some(vault) = &config.vault_policy.existing_vault {
            check_vault_apart(vault, &root)?;
        }
        Ok(Self {
            state_dir: root.join("state"),
            root,
            id: marker.workspace_id,
            config,
            genesis_sequence: marker.genesis_sequence,
            demo: marker.demo,
            fork: marker.fork,
            format: workspace_format,
        })
    }

    /// Find the nearest ancestor containing `investigation.toml`; never walks
    /// descendants or scans the user's home directory.
    pub fn discover(start: &Path) -> Result<Self, WorkspaceError> {
        Self::open(&Self::locate(start)?)
    }

    /// The nearest ancestor of `start` holding `investigation.toml`, without
    /// opening it, so a caller can diagnose a workspace `open` would refuse.
    pub fn locate(start: &Path) -> Result<PathBuf, WorkspaceError> {
        let start = absolute_lexical(start)?;
        let mut candidate = if start.is_file() {
            start.parent().unwrap_or(Path::new("/")).to_path_buf()
        } else {
            start.clone()
        };
        loop {
            let config = candidate.join(CONFIG_FILE);
            if config.is_file() {
                return Ok(candidate);
            }
            match candidate.parent() {
                Some(parent) if parent != candidate => candidate = parent.to_path_buf(),
                _ => return Err(WorkspaceError::WorkspaceNotFound(start)),
            }
        }
    }

    /// Return a safe filesystem classification for doctor and init diagnostics.
    pub fn check_filesystem(root: &Path) -> Result<FilesystemInfo, WorkspaceError> {
        let info = NativeFilesystemDetector.detect(root).map_err(|source| {
            WorkspaceError::FilesystemDetection {
                path: root.to_path_buf(),
                source,
            }
        })?;
        require_supported_filesystem(&info)?;
        Ok(info)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub const fn id(&self) -> Id {
        self.id
    }

    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    pub fn config(&self) -> &WorkspaceConfig {
        &self.config
    }

    /// Genesis sequence only; this is not a workspace-wide event counter.
    pub const fn sequence(&self) -> u64 {
        self.genesis_sequence
    }
}

pub(crate) fn required_directories(vault: bool) -> Vec<&'static str> {
    let mut directories = vec![
        "state",
        "state/cases",
        "state/events",
        "state/blobs",
        "state/blobs/sha256",
        "state/checkpoints",
        "state/staging",
        "state/locks",
        "state/tmp",
        "cache",
        "local",
        "exports",
    ];
    if vault {
        directories.extend(["vault", "vault/Notes", "vault/Boards", "vault/Inbox"]);
    }
    directories
}

/// The workspace's own `vault/` is required only when the projection lives
/// there; in existing-vault mode a leftover `vault/` is allowed and unused.
fn verify_layout(root: &Path, vault: &VaultPolicy, reading: bool) -> Result<(), WorkspaceError> {
    for relative in required_directories(vault.uses_workspace_vault()) {
        let path = root.join(relative);
        // Git omits empty directories. Case journals live in state/cases,
        // not state/events. Retained blobs are checked by digest on read.
        // Only absence is optional: reject files and dangling symlinks too.
        let optional = reading
            && matches!(
                relative,
                "state/events"
                    | "state/checkpoints"
                    | "state/staging"
                    | "state/tmp"
                    | "state/blobs"
                    | "state/blobs/sha256"
                    | "cache"
                    | "local"
                    | "exports"
                    | "vault"
                    | "vault/Notes"
                    | "vault/Boards"
                    | "vault/Inbox"
            );
        match ensure_directory(&path) {
            Err(WorkspaceError::Io { source, .. })
                if optional && source.kind() == io::ErrorKind::NotFound => {}
            result => result?,
        }
    }
    ensure_regular_file(&root.join(LOCK_FILE))?;
    if !vault.enabled && root.join("vault").exists() {
        return Err(WorkspaceError::LayoutMismatch(
            "vault directory exists while vault policy is disabled".to_owned(),
        ));
    }
    Ok(())
}

/// Text of [`POINTER_FILE`]. It names commands with a `DIR` placeholder and
/// never an absolute local path, so the file can travel with the workspace.
#[must_use]
pub fn pointer_text() -> String {
    format!(
        "This directory is an investigation workspace. Read it with the {PROGRAM_NAME} command,\n\
         not by opening files under state/ or cache/, which hold large JSON events and raw bytes:\n\
         \n\
         \x20 {PROGRAM_NAME} --workspace DIR brief\n\
         \x20 {PROGRAM_NAME} --workspace DIR onboard --format json\n\
         \n\
         brief prints the handoff: the question, outcomes, cite lines for the evidence and open\n\
         questions. --level compact prints the shortest form; --format json prints the same as JSON.\n\
         \n\
         DIR is the path to this directory, for example ./casework. Inside it, --workspace\n\
         can be omitted. state/ holds the canonical journal and retained bytes; cache/ holds\n\
         a disposable index. To let the workspace retain files from another directory, run\n\
         {PROGRAM_NAME} init DIR --import-root SOURCE_DIR instead of editing investigation.toml.\n"
    )
}

/// Reject an import root that is not an absolute, canonical path to an
/// existing directory that ingest could open. Canonical means no symbolic
/// link or `..` component, so the stored root cannot be redirected later.
pub fn check_import_root(import_root: &Path) -> Result<(), WorkspaceError> {
    let invalid = |reason: &str| {
        Err(WorkspaceError::InvalidImportRoot(format!(
            "{} {reason}",
            import_root.display()
        )))
    };
    if !import_root.is_absolute() || !import_root.is_dir() {
        return invalid("must be an absolute path to an existing directory");
    }
    if fs::canonicalize(import_root).ok().as_deref() != Some(import_root) {
        return invalid("must be a canonical path without symbolic links or .. components");
    }
    if let Err(error) = crate::import_paths::ImportRoot::open(import_root) {
        return invalid(&format!(
            "cannot be opened as an import root: {:?}",
            error.reason
        ));
    }
    Ok(())
}

fn config_text(config: &WorkspaceConfig) -> Result<String, WorkspaceError> {
    let body = toml::to_string(config)
        .map_err(|error| WorkspaceError::Serialization(error.to_string()))?;
    Ok(format!(
        "# Investigation workspace configuration. Unknown top-level keys are rejected.\n\
         # Read this workspace with {PROGRAM_NAME} --workspace DIR brief, where DIR is this directory;\n\
         # do not read state/ or cache/ files directly. See README.txt.\n\
         # Add an import root with {PROGRAM_NAME} init DIR --import-root SOURCE_DIR, not by editing this file.\n\
         # state/ is canonical evidence and journal data; do not open or sync it as a notes vault.\n\
         # cache/ is rebuildable and can be deleted by cache maintenance.\n\
         # local/ stores machine-specific, noncanonical bookkeeping.\n\
         # vault/ is an optional child projection; Notes, Boards and Inbox are human-owned.\n\
         # Import roots are read-only inputs. They do not authorize writes or external actions.\n\
         {body}"
    ))
}

fn absolute_lexical(path: &Path) -> Result<PathBuf, WorkspaceError> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|source| io_at(path, source))?
            .join(path)
    };
    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return Err(WorkspaceError::InvalidRoot(path.to_path_buf()));
                }
            }
            Component::Normal(part) => normalized.push(part),
        }
    }
    Ok(normalized)
}

fn preflight_target(root: &Path) -> Result<(), WorkspaceError> {
    if !root.exists() {
        return Ok(());
    }
    reject_symlink(root)?;
    if !root.is_dir() {
        return Err(WorkspaceError::InvalidRoot(root.to_path_buf()));
    }
    Ok(())
}

fn create_missing_parents(root: &Path) -> Result<(), WorkspaceError> {
    let parent = root
        .parent()
        .ok_or_else(|| WorkspaceError::InvalidRoot(root.to_path_buf()))?;
    if parent.exists() {
        if !parent.is_dir() {
            return Err(WorkspaceError::InvalidRoot(parent.to_path_buf()));
        }
        return Ok(());
    }
    create_missing_parents(parent)?;
    create_private_dir(parent)?;
    sync_directory(parent.parent().unwrap_or(parent))?;
    sync_directory(parent)?;
    Ok(())
}

fn nearest_existing_ancestor(path: &Path) -> io::Result<PathBuf> {
    let mut current = path;
    loop {
        if fs::symlink_metadata(current).is_ok() {
            return fs::canonicalize(current);
        }
        current = current
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no existing path ancestor"))?;
    }
}

fn classify_linux_filesystem(magic: u64) -> FilesystemInfo {
    use rustix::fs::NFS_SUPER_MAGIC;

    let (kind, name) = if magic == NFS_SUPER_MAGIC as u64 {
        (FilesystemKind::Network, "nfs")
    } else if magic == 0xff53_4d42 || magic == 0xfe53_4d42 {
        (FilesystemKind::Network, "cifs/smb")
    } else if magic == 0x0102_1997 {
        (FilesystemKind::Network, "9p")
    } else if magic == 0x5346_414f {
        (FilesystemKind::Network, "afs")
    } else if magic == 0x7375_7245 {
        (FilesystemKind::Network, "coda")
    } else if magic == 0x0000_564c {
        (FilesystemKind::Network, "ncp")
    } else if magic == 0x00c3_6400 {
        (FilesystemKind::Network, "ceph")
    } else if magic == 0x0bd0_0bd0 {
        (FilesystemKind::Network, "lustre")
    } else if magic == 0x6573_5546 {
        (
            FilesystemKind::Fuse,
            "fuse (not qualified for durable writes)",
        )
    } else if is_known_local_magic(magic) {
        (FilesystemKind::Local, local_filesystem_name(magic))
    } else {
        (FilesystemKind::Unknown, "unknown")
    };
    FilesystemInfo {
        kind,
        name: name.to_owned(),
        magic: Some(magic),
    }
}

fn is_known_local_magic(magic: u64) -> bool {
    matches!(
        magic,
        0x0000_ef53 // ext2/3/4
            | 0x5846_5342 // XFS
            | 0x9123_683e // Btrfs
            | 0x0102_1994 // tmpfs
            | 0x794c_7630 // overlayfs
            | 0xf2f5_2010 // F2FS
            | 0x2fc1_2fc1 // ZFS
            | 0x8584_58f6 // ramfs
            | 0x2405_1905 // UBIFS
            | 0x72b6 // JFFS2
    )
}

fn local_filesystem_name(magic: u64) -> &'static str {
    match magic {
        0x0000_ef53 => "ext",
        0x5846_5342 => "xfs",
        0x9123_683e => "btrfs",
        0x0102_1994 => "tmpfs",
        0x794c_7630 => "overlayfs",
        0xf2f5_2010 => "f2fs",
        0x2fc1_2fc1 => "zfs",
        0x8584_58f6 => "ramfs",
        0x2405_1905 => "ubifs",
        0x72b6 => "jffs2",
        _ => "local",
    }
}

fn require_supported_filesystem(info: &FilesystemInfo) -> Result<(), WorkspaceError> {
    if info.support().level != SupportLevel::Refused {
        return Ok(());
    }
    Err(WorkspaceError::UnsupportedFilesystem {
        name: info.name.clone(),
        kind: info.kind,
    })
}

fn create_layout_directory(root: &Path, relative: &str) -> Result<(), WorkspaceError> {
    let path = root.join(relative);
    let parent = path
        .parent()
        .ok_or_else(|| WorkspaceError::InvalidRoot(path.clone()))?;
    create_private_dir(&path)?;
    sync_directory(parent)?;
    Ok(())
}

fn create_private_dir(path: &Path) -> Result<(), WorkspaceError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder
            .mode(0o700)
            .create(path)
            .map_err(|source| io_at(path, source))?;
    }
    #[cfg(not(unix))]
    fs::create_dir(path).map_err(|source| io_at(path, source))?;
    set_private_permissions(path)?;
    sync_directory(path)
}

fn set_private_permissions(path: &Path) -> Result<(), WorkspaceError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))
            .map_err(|source| io_at(path, source))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn write_new_file(path: &Path, contents: &[u8]) -> Result<(), WorkspaceError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|source| io_at(path, source))?;
    file.write_all(contents)
        .map_err(|source| io_at(path, source))?;
    file.sync_all().map_err(|source| io_at(path, source))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|source| io_at(path, source))?;
    }
    file.sync_all().map_err(|source| io_at(path, source))?;
    if let Some(parent) = path.parent() {
        sync_directory(parent)?;
    }
    Ok(())
}

fn sync_directory(path: &Path) -> Result<(), WorkspaceError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|source| io_at(path, source))
}

fn is_empty_dir(path: &Path) -> Result<bool, WorkspaceError> {
    let mut entries = fs::read_dir(path).map_err(|source| io_at(path, source))?;
    match entries.next() {
        None => Ok(true),
        Some(Ok(_)) => Ok(false),
        Some(Err(source)) => Err(io_at(path, source)),
    }
}

fn reject_symlink(path: &Path) -> Result<(), WorkspaceError> {
    let metadata = fs::symlink_metadata(path).map_err(|source| io_at(path, source))?;
    if metadata.file_type().is_symlink() {
        return Err(WorkspaceError::SymlinkRejected(path.to_path_buf()));
    }
    Ok(())
}

fn ensure_directory(path: &Path) -> Result<(), WorkspaceError> {
    let metadata = fs::symlink_metadata(path).map_err(|source| io_at(path, source))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(WorkspaceError::LayoutMismatch(format!(
            "{} is not a real directory",
            path.display()
        )));
    }
    Ok(())
}

fn ensure_regular_file(path: &Path) -> Result<(), WorkspaceError> {
    let metadata = fs::symlink_metadata(path).map_err(|source| io_at(path, source))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(WorkspaceError::LayoutMismatch(format!(
            "{} is not a regular file",
            path.display()
        )));
    }
    Ok(())
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, WorkspaceError> {
    let mut file = File::open(path).map_err(|source| io_at(path, source))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|source| io_at(path, source))?;
    Ok(bytes)
}

fn read_text(path: &Path) -> Result<String, WorkspaceError> {
    fs::read_to_string(path).map_err(|source| io_at(path, source))
}

pub(crate) fn io_at(path: &Path, source: io::Error) -> WorkspaceError {
    WorkspaceError::Io {
        path: path.to_path_buf(),
        source,
    }
}

#[derive(Debug)]
pub enum WorkspaceError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    FilesystemDetection {
        path: PathBuf,
        source: io::Error,
    },
    UnsupportedFilesystem {
        name: String,
        kind: FilesystemKind,
    },
    WorkspaceAlreadyExists(PathBuf),
    WorkspaceNotFound(PathBuf),
    InvalidRoot(PathBuf),
    SymlinkRejected(PathBuf),
    InvalidGenesis(String),
    InvalidConfig(String),
    InvalidImportRoot(String),
    Serialization(String),
    Identity(String),
    UnsupportedWorkspaceVersion,
    UnsupportedRecordSchemaFamily,
    InvalidWorkspaceId,
    InvalidGenesisSequence(u64),
    LayoutMismatch(String),
    /// The marker's format needs a newer program to read it.
    FormatTooNew {
        version: u32,
        read_requires: u32,
    },
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::FilesystemDetection { path, source } => {
                write!(
                    f,
                    "cannot identify filesystem for {}: {source}",
                    path.display()
                )
            }
            Self::UnsupportedFilesystem { name, kind } => {
                write!(
                    f,
                    "filesystem {name} ({kind:?}) is not supported for durable writes"
                )
            }
            Self::WorkspaceAlreadyExists(path) => {
                write!(f, "workspace path is not empty: {}", path.display())
            }
            Self::WorkspaceNotFound(path) => {
                write!(
                    f,
                    "no investigation.toml found from {} up to the filesystem root",
                    path.display()
                )
            }
            Self::InvalidRoot(path) => write!(f, "invalid workspace root: {}", path.display()),
            Self::SymlinkRejected(path) => {
                write!(f, "workspace root may not be a symlink: {}", path.display())
            }
            Self::InvalidGenesis(message) => write!(f, "invalid workspace genesis: {message}"),
            Self::InvalidConfig(message) => write!(f, "invalid investigation.toml: {message}"),
            Self::InvalidImportRoot(message) => write!(f, "invalid import root: {message}"),
            Self::Serialization(message) => {
                write!(f, "cannot serialize workspace metadata: {message}")
            }
            Self::Identity(message) => write!(f, "cannot create workspace identity: {message}"),
            Self::UnsupportedWorkspaceVersion => {
                f.write_str("unsupported workspace marker version")
            }
            Self::UnsupportedRecordSchemaFamily => f.write_str("unsupported record schema family"),
            Self::InvalidWorkspaceId => f.write_str("workspace marker ID has the wrong kind"),
            Self::InvalidGenesisSequence(sequence) => {
                write!(f, "workspace genesis sequence must be 0, got {sequence}")
            }
            Self::LayoutMismatch(message) => write!(f, "workspace layout is invalid: {message}"),
            Self::FormatTooNew {
                version,
                read_requires,
            } => write!(
                f,
                "WORKSPACE_FORMAT_NEWER: this workspace is at format {version} and a newer \
                 program wrote it; reading it needs a program that understands format \
                 {read_requires} or later, and this one understands up to format \
                 {FORMAT_VERSION}, so it reads and writes nothing here. Use the newer program"
            ),
        }
    }
}

impl std::error::Error for WorkspaceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } | Self::FilesystemDetection { source, .. } => Some(source),
            _ => None,
        }
    }
}

mod config_keys;
mod fork;
pub mod format;
pub mod layout_repair;
mod local_actor;
pub use config_keys::CONFIG_FILE_NAME;
pub use fork::{ForkMarker, MAX_FORK_CASES};
pub use format::{FORMAT_VERSION, FormatRefusal, FormatStatus, Migrating, WorkspaceFormat};
pub use local_actor::LOCAL_ACTOR_FILE;

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock after epoch")
                .as_nanos();
            let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "investigation-workspace-{}-{unique}-{sequence}",
                std::process::id()
            ));
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            if self.0.exists() {
                fs::remove_dir_all(&self.0).expect("remove test-owned directory");
            }
        }
    }

    #[derive(Clone)]
    struct FixedDetector(FilesystemInfo);

    impl FilesystemDetector for FixedDetector {
        fn detect(&self, _target: &Path) -> io::Result<FilesystemInfo> {
            Ok(self.0.clone())
        }
    }

    fn local_info() -> FilesystemInfo {
        FilesystemInfo {
            kind: FilesystemKind::Local,
            name: "test-local".to_owned(),
            magic: Some(1),
        }
    }

    #[test]
    fn init_with_import_roots_persists_only_absolute_existing_directories() {
        let temp = TempDir::new();
        fs::create_dir(&temp.0).unwrap();
        let inputs = fs::canonicalize(&temp.0).unwrap();
        let root = temp.0.join("casework");
        assert!(matches!(
            Workspace::init_with_import_roots(&root, false, &[PathBuf::from("relative")]),
            Err(WorkspaceError::InvalidImportRoot(_))
        ));
        assert!(!root.exists(), "a rejected import root creates nothing");
        let created =
            Workspace::init_with_import_roots(&root, false, std::slice::from_ref(&inputs)).unwrap();
        assert_eq!(created.config().import_roots, vec![inputs.clone()]);
        let reopened = Workspace::open(&root).unwrap();
        assert_eq!(reopened.config().import_roots, vec![inputs]);
    }

    #[test]
    fn init_demo_marks_the_workspace_and_writes_nothing_outside_it() {
        let temp = TempDir::new();
        fs::create_dir(&temp.0).unwrap();
        let marker = DemoMarker {
            scenario: "choice".into(),
            fixture: "fixtures/vault-goldens/scenario-c".into(),
            seed: 7,
        };
        let config = "schema_version = \"inv.workspace-config.v1\"\nimport_roots = [\".\"]\n\n[vault_policy]\nenabled = true\ninclude_approved_derivatives = false\npreserve_human_folders = true\n";
        let orphan = temp.0.join("missing/demo");
        assert!(matches!(
            Workspace::init_demo(&orphan, config, marker.clone()),
            Err(WorkspaceError::InvalidRoot(_))
        ));
        assert!(!temp.0.join("missing").exists());
        let root = temp.0.join("demo");
        let created = Workspace::init_demo(&root, config, marker.clone()).unwrap();
        assert_eq!(created.demo(), Some(&marker));
        assert_eq!(created.config().import_roots, vec![PathBuf::from(".")]);
        assert!(created.config().vault_policy.enabled);
        let reopened = Workspace::open(&root).unwrap();
        assert_eq!(reopened.demo(), Some(&marker));
        assert!(matches!(
            Workspace::init_demo(&root, config, marker),
            Err(WorkspaceError::WorkspaceAlreadyExists(_))
        ));
        let plain = Workspace::init(&temp.0.join("plain"), false).unwrap();
        assert_eq!(plain.demo(), None);
        let text = fs::read_to_string(temp.0.join("plain/state/workspace.json")).unwrap();
        assert!(!text.contains("demo"), "{text}");
    }

    #[test]
    fn init_leaves_a_pointer_to_the_brief_command_without_local_paths() {
        let temp = TempDir::new();
        fs::create_dir(&temp.0).unwrap();
        let root = temp.0.join("casework");
        Workspace::init_with_detector(&root, false, &FixedDetector(local_info())).unwrap();
        let pointer = fs::read_to_string(root.join(POINTER_FILE)).unwrap();
        let config = fs::read_to_string(root.join(CONFIG_FILE)).unwrap();
        let header: String = config
            .lines()
            .filter(|line| line.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        for text in [&pointer, &header] {
            assert!(
                text.contains("investigation --workspace DIR brief"),
                "{text}"
            );
            assert!(text.contains("--import-root"), "{text}");
            assert_eq!(
                investigation_core::local_path::elide_local_paths(text),
                text.as_str(),
                "the pointer names no absolute local path"
            );
            assert!(!text.contains(temp.0.to_str().unwrap()));
        }
        Workspace::open(&root).unwrap();
    }

    #[test]
    fn add_import_roots_rewrites_the_config_once_and_refuses_unsafe_roots() {
        let temp = TempDir::new();
        fs::create_dir(&temp.0).unwrap();
        let base = fs::canonicalize(&temp.0).unwrap();
        let inputs = base.join("inputs");
        fs::create_dir(&inputs).unwrap();
        let root = base.join("casework");
        let mut workspace =
            Workspace::init_with_detector(&root, false, &FixedDetector(local_info())).unwrap();
        assert!(workspace.config().import_roots.is_empty());

        for refused in [
            PathBuf::from("inputs"),
            base.join("missing"),
            inputs.join("..").join("inputs"),
            root.join("state"),
            root.clone(),
            PathBuf::from("/"),
        ] {
            assert!(
                matches!(
                    workspace.add_import_roots(std::slice::from_ref(&refused)),
                    Err(WorkspaceError::InvalidImportRoot(_))
                ),
                "{}",
                refused.display()
            );
        }
        #[cfg(unix)]
        {
            let link = base.join("link");
            std::os::unix::fs::symlink(&inputs, &link).unwrap();
            assert!(matches!(
                workspace.add_import_roots(std::slice::from_ref(&link)),
                Err(WorkspaceError::InvalidImportRoot(_))
            ));
        }
        let before = fs::read(root.join(CONFIG_FILE)).unwrap();
        assert_eq!(
            Workspace::open(&root).unwrap().config().import_roots,
            Vec::<PathBuf>::new()
        );

        let added = workspace
            .add_import_roots(&[inputs.clone(), inputs.clone()])
            .unwrap();
        assert_eq!(added, vec![inputs.clone()]);
        assert_eq!(workspace.config().import_roots, vec![inputs.clone()]);
        let reopened = Workspace::open(&root).unwrap();
        assert_eq!(reopened.config().import_roots, vec![inputs.clone()]);
        assert_eq!(reopened.config().vault_policy, VaultPolicy::default());
        assert_ne!(fs::read(root.join(CONFIG_FILE)).unwrap(), before);
        assert!(!root.join("state/tmp/investigation-config").exists());

        // A second handle sees the first handle's root and adds nothing.
        let mut other = Workspace::open(&root).unwrap();
        let unchanged = fs::read(root.join(CONFIG_FILE)).unwrap();
        assert!(
            other
                .add_import_roots(std::slice::from_ref(&inputs))
                .unwrap()
                .is_empty()
        );
        assert_eq!(fs::read(root.join(CONFIG_FILE)).unwrap(), unchanged);
    }

    #[test]
    fn init_open_verifies_immutable_marker_and_reports_genesis_sequence_zero() {
        let temp = TempDir::new();
        fs::create_dir(&temp.0).unwrap();
        let root = temp.0.join("casework");
        let created =
            Workspace::init_with_detector(&root, true, &FixedDetector(local_info())).unwrap();
        assert_eq!(created.sequence(), 0);
        assert_eq!(created.id().kind(), Kind::Workspace);
        assert!(root.join("state/cases").is_dir());
        assert!(root.join("state/events").is_dir());
        assert!(root.join("state/blobs/sha256").is_dir());
        assert!(root.join("state/checkpoints").is_dir());
        assert!(root.join("state/staging").is_dir());
        assert!(root.join("state/tmp").is_dir());
        assert!(root.join("cache").is_dir());
        assert!(root.join("local").is_dir());
        assert!(root.join("exports").is_dir());
        assert!(root.join("vault/Notes").is_dir());
        assert!(root.join("vault/Boards").is_dir());
        assert!(root.join("vault/Inbox").is_dir());

        let opened = Workspace::open(&root).unwrap();
        assert_eq!(opened.id(), created.id());
        assert_eq!(opened.sequence(), 0);
        assert!(opened.config().vault_policy.enabled);
        let marker_before_open = fs::read(root.join(GENESIS_FILE)).unwrap();
        assert_eq!(
            fs::read(root.join(GENESIS_FILE)).unwrap(),
            marker_before_open
        );
    }

    #[test]
    fn refused_filesystem_is_detected_before_any_directory_is_created() {
        let temp = TempDir::new();
        fs::create_dir(&temp.0).unwrap();
        let root = temp.0.join("must-not-exist");
        let detector = FixedDetector(FilesystemInfo {
            kind: FilesystemKind::Network,
            name: "nfs".to_owned(),
            magic: Some(0x6969),
        });
        let error = Workspace::init_with_detector(&root, true, &detector).unwrap_err();
        assert!(matches!(
            error,
            WorkspaceError::UnsupportedFilesystem { .. }
        ));
        assert!(!root.exists());
        assert!(fs::read_dir(&temp.0).unwrap().next().is_none());
    }

    #[test]
    fn unknown_and_fuse_filesystems_are_refused() {
        assert!(matches!(
            require_supported_filesystem(&FilesystemInfo {
                kind: FilesystemKind::Fuse,
                name: "fuse".into(),
                magic: None
            }),
            Err(WorkspaceError::UnsupportedFilesystem { .. })
        ));
        assert!(matches!(
            require_supported_filesystem(&FilesystemInfo {
                kind: FilesystemKind::Unknown,
                name: "other".into(),
                magic: None
            }),
            Err(WorkspaceError::UnsupportedFilesystem { .. })
        ));
    }

    #[test]
    fn support_levels_agree_with_the_refusal_init_and_open_enforce() {
        let info = |kind, name: &str| FilesystemInfo {
            kind,
            name: name.into(),
            magic: None,
        };
        for (info, level) in [
            (info(FilesystemKind::Local, "ext"), SupportLevel::Enabled),
            (info(FilesystemKind::Local, "tmpfs"), SupportLevel::TestUse),
            (info(FilesystemKind::Network, "nfs"), SupportLevel::Refused),
            (info(FilesystemKind::Fuse, "fuse"), SupportLevel::Refused),
            (
                info(FilesystemKind::Unknown, "unknown"),
                SupportLevel::Refused,
            ),
            (
                info(FilesystemKind::UnsupportedPlatform, "macos"),
                SupportLevel::Refused,
            ),
        ] {
            let support = info.support();
            assert_eq!(support.level, level, "{info:?}");
            assert!(!support.reason.is_empty());
            assert_eq!(
                require_supported_filesystem(&info).is_err(),
                level == SupportLevel::Refused,
                "{info:?}"
            );
        }
        assert_eq!(
            classify_linux_filesystem(0x0102_1994).support().level,
            SupportLevel::TestUse
        );
    }

    #[test]
    fn config_has_role_comments_and_rejects_unknown_top_level_keys() {
        let config = WorkspaceConfig::initial(true);
        let text = config_text(&config).unwrap();
        for role in [
            "state/ is canonical",
            "cache/ is rebuildable",
            "local/ stores",
            "vault/ is an optional",
        ] {
            assert!(text.contains(role));
        }
        let invalid = String::from(
            "schema_version = 'inv.workspace-config.v1'\nunknown = true\n\n[vault_policy]\nenabled = true\ninclude_approved_derivatives = false\npreserve_human_folders = true\n",
        );
        assert!(toml::from_str::<WorkspaceConfig>(&invalid).is_err());
    }

    #[test]
    fn discovery_uses_nearest_workspace_config() {
        let temp = TempDir::new();
        fs::create_dir(&temp.0).unwrap();
        let root = temp.0.join("workspace");
        Workspace::init_with_detector(&root, false, &FixedDetector(local_info())).unwrap();
        let nested = root.join("child").join("nested");
        fs::create_dir_all(&nested).unwrap();
        let discovered = Workspace::discover(&nested).unwrap();
        assert_eq!(discovered.root(), root.canonicalize().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn workspace_directories_and_marker_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let temp = TempDir::new();
        fs::create_dir(&temp.0).unwrap();
        let root = temp.0.join("workspace");
        Workspace::init_with_detector(&root, false, &FixedDetector(local_info())).unwrap();
        assert_eq!(
            fs::metadata(root.join("state"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        assert_eq!(
            fs::metadata(root.join(GENESIS_FILE))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(root.join(LOCK_FILE))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
}
