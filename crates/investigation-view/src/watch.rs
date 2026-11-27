//! The head watcher (ADR 0025 item 3): keeps one case's view current while
//! an agent records into it.
//!
//! A [`Watch`] runs one thread per case. Every [`Config::poll`] it looks at
//! the case's head with the `stat` identity that the index freshness test
//! uses (ADR 0011, PERF.09): the head event file has the same device, inode,
//! size, modification and status-change times as when the view was built,
//! and no file exists at the next sequence. A look reads no file. When the
//! head has moved, and someone wants the view (a [`Subscription`] is open or
//! a [`Watch::current`] call waits), the thread rebuilds the view, at most
//! once per [`Config::min_rebuild`]. A burst of commits inside that interval
//! costs one rebuild after it. The build function holds the store's shared
//! lock only for its own reads; the watcher holds no lock while it waits.
//!
//! Each build that finds a new head publishes a [`Snapshot`] with the next
//! version. Subscribers wake on it; a frontend then lays out the new view.
//! This module has no HTTP, HTML or GUI dependency: the web server streams
//! versions as server-sent events, and a native frontend can wait on a
//! subscription directly.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant, SystemTime},
};

/// How often the watcher looks and how often it may rebuild.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// The interval between two looks at the head.
    pub poll: Duration,
    /// The shortest interval between the starts of two builds.
    pub min_rebuild: Duration,
}

impl Default for Config {
    /// A look every 500 ms and a build at most once a second (ADR 0025).
    fn default() -> Self {
        Self {
            poll: Duration::from_millis(500),
            min_rebuild: Duration::from_secs(1),
        }
    }
}

/// What can be seen of one file without reading it: the identity that the
/// index freshness test compares (device, inode, size, modification and
/// status-change times).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileStamp {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl FileStamp {
    /// The stamp of the file at `path`, following a final symlink.
    pub fn of(path: &Path) -> io::Result<Self> {
        let metadata = fs::metadata(path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            Ok(Self {
                device: metadata.dev(),
                inode: metadata.ino(),
                size: metadata.size(),
                modified: (metadata.mtime(), metadata.mtime_nsec()),
                changed: (metadata.ctime(), metadata.ctime_nsec()),
            })
        }
        #[cfg(not(unix))]
        {
            let nanos = |time: io::Result<SystemTime>| {
                time.ok()
                    .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
                    .map_or((0, 0), |since| {
                        (since.as_secs() as i64, i64::from(since.subsec_nanos()))
                    })
            };
            Ok(Self {
                device: 0,
                inode: 0,
                size: metadata.len(),
                modified: nanos(metadata.modified()),
                changed: nanos(metadata.created()),
            })
        }
    }
}

/// Where a built view's head is: its sequence, the event file published at
/// that sequence, and the file the next event would be published as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadFiles {
    pub sequence: u64,
    pub head: PathBuf,
    pub next: PathBuf,
}

impl HeadFiles {
    /// Whether the head is still the one stamped `built`: the head file has
    /// that stamp and nothing is published at the next sequence. Any error
    /// other than a missing next file counts as a change.
    pub fn is_current(&self, built: Option<FileStamp>) -> bool {
        built.is_some_and(|built| FileStamp::of(&self.head).is_ok_and(|now| now == built))
            && matches!(fs::metadata(&self.next), Err(error) if error.kind() == io::ErrorKind::NotFound)
    }
}

/// One build of a view, and the head it was built at.
pub struct Built<V> {
    pub view: V,
    pub files: HeadFiles,
}

/// One published view.
#[derive(Debug)]
pub struct Snapshot<V> {
    /// 1 for the first build; one more for each build at a new head.
    pub version: u64,
    /// The head sequence the view was built at.
    pub head: u64,
    /// When this version was built.
    pub built: SystemTime,
    pub view: V,
}

/// What [`Subscription::next`] found.
pub enum Next<V> {
    /// A version later than the one asked about.
    Changed(Arc<Snapshot<V>>),
    /// No new version within the timeout.
    Quiet,
    /// The watch was stopped.
    Stopped,
}

impl<V> fmt::Debug for Next<V> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Changed(snapshot) => write!(formatter, "Changed(v{})", snapshot.version),
            Self::Quiet => formatter.write_str("Quiet"),
            Self::Stopped => formatter.write_str("Stopped"),
        }
    }
}

type BuildFn<V> = Box<dyn FnMut() -> Result<Built<V>, String> + Send>;

struct State<V> {
    latest: Option<Arc<Snapshot<V>>>,
    /// The head has moved since `latest` was built, or nothing is built yet.
    stale: bool,
    /// The last build's failure, cleared by a successful build.
    error: Option<String>,
    /// Builds finished, failed or not.
    finished: u64,
    subscribers: usize,
    waiting: usize,
    stopping: bool,
}

struct Shared<V> {
    state: Mutex<State<V>>,
    /// Wakes the watcher thread: someone now wants the view, or stop.
    wake: Condvar,
    /// Wakes readers: a build finished, or stop.
    published: Condvar,
}

impl<V> Shared<V> {
    fn lock(&self) -> MutexGuard<'_, State<V>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The watcher of one case. Dropping the last handle stops its thread.
pub struct Watch<V> {
    shared: Arc<Shared<V>>,
}

impl<V: Send + Sync + 'static> Watch<V> {
    /// Start watching. `build` reads the case and returns its view and head;
    /// it runs on the watcher's thread, first when someone wants the view.
    pub fn start(
        config: Config,
        build: impl FnMut() -> Result<Built<V>, String> + Send + 'static,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                latest: None,
                stale: true,
                error: None,
                finished: 0,
                subscribers: 0,
                waiting: 0,
                stopping: false,
            }),
            wake: Condvar::new(),
            published: Condvar::new(),
        });
        let thread_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("investigation-view-watch".into())
            .spawn(move || run(&thread_shared, config, Box::new(build)))?;
        Ok(Self { shared })
    }

    /// The current view: the latest version when the head has not moved
    /// since it was built, or else the next build, waited for up to
    /// `timeout`. A failed build is returned as its message.
    pub fn current(&self, timeout: Duration) -> Result<Arc<Snapshot<V>>, String> {
        let deadline = Instant::now() + timeout;
        let mut state = self.shared.lock();
        let asked = state.finished;
        state.waiting += 1;
        self.shared.wake.notify_all();
        let result = loop {
            if let (false, Some(latest)) = (state.stale, &state.latest) {
                break Ok(Arc::clone(latest));
            }
            if state.finished > asked
                && let Some(error) = &state.error
            {
                break Err(error.clone());
            }
            if state.stopping {
                break Err("The viewer is stopping.".to_owned());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break Err("The case took too long to read.".to_owned());
            }
            state = self
                .shared
                .published
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        };
        state.waiting -= 1;
        result
    }

    /// Follow the case: while a subscription is open, the watcher rebuilds
    /// the view whenever the head moves.
    pub fn subscribe(&self) -> Subscription<V> {
        self.shared.lock().subscribers += 1;
        self.shared.wake.notify_all();
        Subscription {
            shared: Arc::clone(&self.shared),
        }
    }

    /// The latest published version, built or not current.
    pub fn latest(&self) -> Option<Arc<Snapshot<V>>> {
        self.shared.lock().latest.clone()
    }

    /// Builds finished so far, failed or not.
    pub fn builds(&self) -> u64 {
        self.shared.lock().finished
    }

    /// Stop the thread and wake every subscriber with [`Next::Stopped`].
    pub fn stop(&self) {
        self.shared.lock().stopping = true;
        self.shared.wake.notify_all();
        self.shared.published.notify_all();
    }
}

impl<V> Drop for Watch<V> {
    fn drop(&mut self) {
        self.shared.lock().stopping = true;
        self.shared.wake.notify_all();
        self.shared.published.notify_all();
    }
}

/// An open interest in one case's view.
pub struct Subscription<V> {
    shared: Arc<Shared<V>>,
}

impl<V> Subscription<V> {
    /// Wait up to `timeout` for a version later than `after`. Versions
    /// published in between are skipped: the latest one is returned.
    pub fn next(&self, after: u64, timeout: Duration) -> Next<V> {
        let deadline = Instant::now() + timeout;
        let mut state = self.shared.lock();
        loop {
            if state.stopping {
                return Next::Stopped;
            }
            if let Some(latest) = state
                .latest
                .as_ref()
                .filter(|latest| latest.version > after)
            {
                return Next::Changed(Arc::clone(latest));
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Next::Quiet;
            }
            state = self
                .shared
                .published
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

impl<V> Drop for Subscription<V> {
    fn drop(&mut self) {
        self.shared.lock().subscribers -= 1;
    }
}

/// The watcher thread: look every `poll`, build when the head has moved and
/// someone wants the view, at most once per `min_rebuild`.
fn run<V>(shared: &Shared<V>, config: Config, mut build: BuildFn<V>) {
    let mut files: Option<HeadFiles> = None;
    let mut stamp: Option<FileStamp> = None;
    let mut last_build: Option<Instant> = None;
    let mut version = 0;
    let mut state = shared.lock();
    loop {
        if state.stopping {
            return;
        }
        let wanted = state.subscribers > 0 || state.waiting > 0;
        let mut pause = config.poll;
        if state.stale && wanted {
            let since = last_build.map_or(config.min_rebuild, |at| at.elapsed());
            let wait = config.min_rebuild.saturating_sub(since);
            if wait.is_zero() {
                drop(state);
                last_build = Some(Instant::now());
                let result = build();
                state = shared.lock();
                state.finished += 1;
                match result {
                    Ok(built) => {
                        let new_stamp = FileStamp::of(&built.files.head).ok();
                        let moved = files.as_ref() != Some(&built.files) || stamp != new_stamp;
                        if moved || state.latest.is_none() {
                            version += 1;
                            state.latest = Some(Arc::new(Snapshot {
                                version,
                                head: built.files.sequence,
                                built: SystemTime::now(),
                                view: built.view,
                            }));
                        }
                        // A commit between the build's read and this look
                        // leaves the view stale at once.
                        state.stale = !built.files.is_current(new_stamp);
                        state.error = None;
                        files = Some(built.files);
                        stamp = new_stamp;
                    }
                    Err(error) => state.error = Some(error),
                }
                shared.published.notify_all();
                continue;
            }
            pause = pause.min(wait);
        }
        state = shared
            .wake
            .wait_timeout(state, pause)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
        if state.stopping || state.stale {
            continue;
        }
        drop(state);
        let current = files.as_ref().is_some_and(|files| files.is_current(stamp));
        state = shared.lock();
        if !current {
            state.stale = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// A fake journal: events/000001.json … in a temporary directory.
    struct Journal {
        dir: tempfile::TempDir,
    }

    impl Journal {
        fn new() -> Self {
            let journal = Self {
                dir: tempfile::tempdir().unwrap(),
            };
            journal.commit();
            journal
        }
        fn path(&self, sequence: u64) -> PathBuf {
            self.dir.path().join(format!("{sequence:012}.json"))
        }
        fn head(&self) -> u64 {
            (1..)
                .find(|sequence| !self.path(*sequence).exists())
                .unwrap()
                - 1
        }
        fn commit(&self) {
            let next = self.head() + 1;
            fs::write(self.path(next), format!("{{\"sequence\":{next}}}")).unwrap();
        }
        fn files(&self) -> HeadFiles {
            let sequence = self.head();
            HeadFiles {
                sequence,
                head: self.path(sequence),
                next: self.path(sequence + 1),
            }
        }
    }

    fn fast() -> Config {
        Config {
            poll: Duration::from_millis(20),
            min_rebuild: Duration::from_millis(200),
        }
    }

    fn watch(journal: &Arc<Journal>, config: Config) -> (Watch<u64>, Arc<AtomicU64>) {
        let builds = Arc::new(AtomicU64::new(0));
        let (j, b) = (Arc::clone(journal), Arc::clone(&builds));
        let watch = Watch::start(config, move || {
            b.fetch_add(1, Ordering::SeqCst);
            let files = j.files();
            Ok(Built {
                view: files.sequence,
                files,
            })
        })
        .unwrap();
        (watch, builds)
    }

    #[test]
    fn a_head_is_current_until_the_next_event_or_a_rewrite() {
        let journal = Journal::new();
        let files = journal.files();
        let stamp = FileStamp::of(&files.head).ok();
        assert!(files.is_current(stamp));
        assert!(!files.is_current(None));
        journal.commit();
        assert!(!files.is_current(stamp), "an event at the next sequence");
        let files = journal.files();
        let stamp = FileStamp::of(&files.head).ok();
        assert!(files.is_current(stamp));
        // The same sequence published again after a lost write.
        fs::remove_file(&files.head).unwrap();
        fs::write(&files.head, "{\"sequence\":2,\"again\":true}").unwrap();
        assert!(
            !files.is_current(stamp),
            "another file at the same sequence"
        );
    }

    #[test]
    fn nothing_is_built_until_someone_wants_the_view() {
        let journal = Arc::new(Journal::new());
        let (watch, builds) = watch(&journal, fast());
        thread::sleep(Duration::from_millis(100));
        assert_eq!(builds.load(Ordering::SeqCst), 0);
        let first = watch.current(Duration::from_secs(5)).unwrap();
        assert_eq!((first.version, first.head, first.view), (1, 1, 1));
        // A second call with no change reuses the build.
        let again = watch.current(Duration::from_secs(5)).unwrap();
        assert_eq!(again.version, 1);
        assert_eq!(builds.load(Ordering::SeqCst), 1);
        // With no subscriber, a commit is noticed but not built.
        journal.commit();
        thread::sleep(Duration::from_millis(400));
        assert_eq!(builds.load(Ordering::SeqCst), 1);
        assert_eq!(watch.current(Duration::from_secs(5)).unwrap().head, 2);
    }

    #[test]
    fn a_subscriber_sees_each_new_head_and_quiet_otherwise() {
        let journal = Arc::new(Journal::new());
        let (watch, _builds) = watch(&journal, fast());
        let first = watch.current(Duration::from_secs(5)).unwrap();
        let subscription = watch.subscribe();
        assert!(matches!(
            subscription.next(first.version, Duration::from_millis(150)),
            Next::Quiet
        ));
        let at = Instant::now();
        journal.commit();
        let Next::Changed(next) = subscription.next(first.version, Duration::from_secs(5)) else {
            panic!("no new version");
        };
        assert_eq!((next.version, next.head), (2, 2));
        assert!(
            at.elapsed() < Duration::from_millis(500),
            "{:?}",
            at.elapsed()
        );
        watch.stop();
        assert!(matches!(
            subscription.next(next.version, Duration::from_secs(5)),
            Next::Stopped
        ));
    }

    #[test]
    fn a_burst_of_commits_costs_one_or_two_builds() {
        let journal = Arc::new(Journal::new());
        // The production pacing: a look every 500 ms, a build at most once a second.
        let (watch, builds) = watch(&journal, Config::default());
        watch.current(Duration::from_secs(5)).unwrap();
        let _subscription = watch.subscribe();
        // Let the first build's pacing interval pass, as after a quiet spell.
        thread::sleep(Duration::from_millis(1100));
        let before = builds.load(Ordering::SeqCst);
        for _ in 0..10 {
            journal.commit();
            thread::sleep(Duration::from_millis(100));
        }
        thread::sleep(Duration::from_millis(2600));
        let during = builds.load(Ordering::SeqCst) - before;
        assert!((1..=2).contains(&during), "{during} builds for 10 commits");
        let latest = watch.latest().unwrap();
        assert_eq!(latest.head, 11, "the last build saw the whole burst");
    }

    #[test]
    fn a_failed_build_is_reported_and_retried() {
        let journal = Arc::new(Journal::new());
        let calls = Arc::new(AtomicU64::new(0));
        let (j, c) = (Arc::clone(&journal), Arc::clone(&calls));
        let watch = Watch::start(fast(), move || {
            if c.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err("locked".to_owned());
            }
            let files = j.files();
            Ok(Built { view: (), files })
        })
        .unwrap();
        assert_eq!(watch.current(Duration::from_secs(5)).unwrap_err(), "locked");
        assert_eq!(watch.current(Duration::from_secs(5)).unwrap().version, 1);
    }
}
