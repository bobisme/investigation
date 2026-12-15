//! `investigation web`: a live, read-only case viewer in the browser
//! (ADR 0025).
//!
//! The command serves one page per case on `127.0.0.1`. Each load of a case
//! gathers the case's reads in-process, through the functions `brief`,
//! `next`, `frontier`, `blindspots`, `retrospective`, `show` and
//! `evidence read` run, all pinned to one snapshot, and turns them into a
//! [`investigation_view::CaseView`]. The page lays that view out and derives
//! nothing.
//!
//! Each opened case has one [`investigation_view::watch::Watch`]: it looks
//! at the case's head every 500 ms without reading a file and, while a page
//! follows the case, rebuilds the view after a commit, at most once a
//! second. `view.json` serves the watcher's current build. `events` is a
//! server-sent event stream that sends `changed` with the new head and
//! version after each new build, and a comment heartbeat every 15 s.
//!
//! The server is a minimal `std::net` HTTP/1.1 server (docs/dependencies.md):
//! one request per connection, `GET` only, a 128-bit token exchanged once for
//! an `HttpOnly`, `SameSite=Strict` cookie, a `Host` check against DNS
//! rebinding, a strict Content-Security-Policy and no CORS headers. Each
//! connection has its own thread. At most [`MAX_CONNECTIONS`] short requests
//! are served at once, with a 10 s timeout to read the request head; an event
//! stream leaves that pool once its request is admitted, has no read timeout,
//! and counts against [`MAX_STREAMS`] instead. On Ctrl-C or SIGTERM the
//! process ends with the default action, and the kernel closes every stream
//! with an orderly shutdown (FIN), so a page sees the stream end and retries.

use std::{
    collections::BTreeMap,
    env,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use clap::Parser;
use investigation_core::{
    classification::{AudiencePolicy, Classifier, Field},
    identity::Id,
    wire::{ErrorCode, Failure},
};
use investigation_store::{Store, store::exposure::event_path};
use investigation_view::{
    Options, Reads,
    watch::{Built, Config, HeadFiles, Next, Watch},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    Cli, Format, Global, PROGRAM_NAME, dispatch, evidence, selection, snapshot, views::ViewDepth,
};

mod guide;
mod picker;
pub(crate) use picker::progress_visible;

pub(crate) const AFTER_HELP: &str = "\
The server listens on 127.0.0.1 only and answers GET requests only. It records nothing; like every read command, it may fill the workspace's disposable verification cache. The printed URL carries a random one-time token: its first use gives that browser a session cookie, and the token is refused after that, so a request without the cookie is refused. To open the viewer in a second browser, stop the server and start it again with --no-open, then paste the new URL there.

The page follows the case live. While it is open, the server looks at the case's head every half second without reading the journal; after a commit it reads the case again, at most once a second, and the page updates in place. It keeps the screen, the scroll position and open sections, and marks for a few seconds what was added or changed. A page that loses the server says so, greys its timestamp and retries.

Examples:
  investigation web
  investigation web --case case-4fq --no-open
  investigation web --port 8765

Next: investigation brief";

/// The longest request head the server reads.
const MAX_HEAD: usize = 16 * 1024;
/// Short requests served at once; more get 503.
const MAX_CONNECTIONS: usize = 16;
/// Event streams open at once (one per open page); more get 503.
const MAX_STREAMS: usize = 32;
/// How long a short request may take to send its head.
const READ_TIMEOUT: Duration = Duration::from_secs(10);
/// The interval of the comment line an idle event stream sends.
const HEARTBEAT: Duration = Duration::from_secs(15);
/// How long `view.json` waits for a build of the case.
const BUILD_TIMEOUT: Duration = Duration::from_secs(120);
/// The reconnection delay an event stream asks the browser for, in ms.
const RETRY_MS: u32 = 2000;
/// The bound `brief` reads under, as large as the page needs.
const BRIEF_MAX_BYTES: &str = "8000000";
const FRONTIER_PAGE: &str = "500";
/// Lines of a CSV source the page shows as its header.
const CSV_HEADER_LINES: u64 = 10;

#[derive(clap::Args, Debug)]
pub(crate) struct Args {
    /// Listen on this port of 127.0.0.1; 0 or none picks a free port.
    #[arg(long, value_name = "N", default_value_t = 0)]
    port: u16,
    /// Print the URL without opening a browser.
    #[arg(long)]
    no_open: bool,
    /// Add a trusted local JSON reading guide to the workspace overview.
    #[arg(long, value_name = "FILE")]
    reading_guide: Option<PathBuf>,
}

struct Server {
    root: PathBuf,
    workspace_id: Id,
    port: u16,
    /// The one-time token in the printed URL. Its first use sets the
    /// session cookie; after that it is refused, because the URL is in the
    /// browser's argv, where other local users can read it (ADR 0025 item 6).
    token: String,
    token_used: AtomicBool,
    /// The cookie's value: a second secret that never appears in a URL.
    session: String,
    cookie: String,
    case: Option<Id>,
    picker: Mutex<picker::Cache>,
    guide_path: Option<PathBuf>,
    /// One head watcher per case opened since the server started.
    watches: Mutex<BTreeMap<Id, Arc<Watch<Vec<u8>>>>>,
    streams: Arc<AtomicUsize>,
}

impl Server {
    // Pick up an atomic replacement on page load. If the guide disappears
    // or becomes invalid, keep the original case data available.
    fn reading_guide(&self) -> Option<guide::Guide> {
        guide::Guide::load(self.guide_path.as_deref()?).ok()
    }
}

/// Start the server and serve until the process is stopped. It returns
/// only when the server cannot start or stops listening.
pub(crate) fn run(global: &Global, args: Args) -> Result<crate::Output, Failure> {
    if global.case.is_some() && args.reading_guide.is_some() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "The reading guide groups multiple cases. Omit --case or --reading-guide.",
        )
        .at("--reading-guide"));
    }
    let workspace = selection::open_workspace(global.workspace.as_deref())?;
    let root = workspace.root().to_path_buf();
    let workspace_id = workspace.id();
    let mut store = Store::open(workspace);
    let case = match global.case.as_deref() {
        Some(selector) => Some(selection::select_case(&mut store, Some(selector))?),
        None => None,
    };
    let cases = store.case_ids()?;
    drop(store);
    let listener = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, args.port)).map_err(|error| {
        Failure::new(
            ErrorCode::IoFailure,
            format!("Could not listen on 127.0.0.1:{}: {error}. Choose another port with --port N, or omit --port.", args.port),
        )
        .at("--port")
    })?;
    let port = listener
        .local_addr()
        .map_err(|error| Failure::new(ErrorCode::IoFailure, error.to_string()))?
        .port();
    let token = random_token()?;
    let session = random_token()?;
    if let Some(path) = &args.reading_guide {
        guide::Guide::load(path)?;
    }
    let server = Arc::new(Server {
        root,
        workspace_id,
        port,
        cookie: format!("investigation_web_{port}"),
        token,
        token_used: AtomicBool::new(false),
        session,
        case,
        guide_path: args.reading_guide,
        picker: Mutex::default(),
        watches: Mutex::new(BTreeMap::new()),
        streams: Arc::new(AtomicUsize::new(0)),
    });
    let url = format!("http://127.0.0.1:{port}/?token={}", server.token);
    announce(&server, &url, cases.len())?;
    if !args.no_open {
        open_browser(&url);
    }
    let busy = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        // The thread gives the place back when it ends, or when the
        // request turns out to be an event stream.
        let Some(short) = Slot::take(&busy, MAX_CONNECTIONS) else {
            let _ = respond(
                stream,
                Response::text(503, "The viewer is busy. Reload the page."),
            );
            continue;
        };
        let server = Arc::clone(&server);
        std::thread::spawn(move || serve(&server, stream, short));
    }
    Err(Failure::new(
        ErrorCode::IoFailure,
        "The viewer stopped listening.",
    ))
}

/// Print the URL before serving: the command does not return while it serves.
fn announce(server: &Server, url: &str, cases: usize) -> Result<(), Failure> {
    let format = crate::requested_format(&env::args_os().collect::<Vec<_>>());
    let line = match format {
        Format::Json => json!({
            "schema_version": "inv.response.v1",
            "ok": true,
            "result": "web_serving",
            "url": url,
            "host": "127.0.0.1",
            "port": server.port,
            "workspace": server.root.to_string_lossy(),
            "case": server.case.map(|case| case.to_string()),
            "cases": cases,
            "stop": "Press Ctrl-C or send SIGTERM.",
        })
        .to_string(),
        Format::Text | Format::Pretty => format!(
            "web  serving  {url}\nworkspace  {}  {cases} case(s)\nstop  Ctrl-C or SIGTERM",
            server.root.display()
        ),
    };
    let mut out = io::stdout().lock();
    writeln!(out, "{line}")
        .and_then(|()| out.flush())
        .map_err(|error| Failure::new(ErrorCode::IoFailure, error.to_string()))
}

fn open_browser(url: &str) {
    let mut command = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", ""]);
        command
    } else {
        Command::new("xdg-open")
    };
    command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // A missing opener is not an error: the URL is printed.
    if let Ok(mut child) = command.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

fn random_token() -> Result<String, Failure> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(|error| {
            Failure::new(
                ErrorCode::IoFailure,
                format!("Could not read random bytes for the viewer token: {error}."),
            )
        })?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

// ---- HTTP -----------------------------------------------------------------

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

struct Response {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
    headers: Vec<(&'static str, String)>,
}

impl Response {
    fn new(status: u16, content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            content_type,
            body: body.into(),
            headers: Vec::new(),
        }
    }

    fn text(status: u16, body: &str) -> Self {
        Self::new(status, "text/plain; charset=utf-8", format!("{body}\n"))
    }

    fn json(status: u16, value: &Value) -> Self {
        Self::new(status, "application/json; charset=utf-8", value.to_string())
    }

    fn redirect(location: &str) -> Self {
        let mut response = Self::new(303, "text/plain; charset=utf-8", "See the new location.\n");
        response.headers.push(("Location", location.to_owned()));
        response
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        303 => "See Other",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    }
}

/// One taken place in a connection pool, given back on drop.
struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(pool: &Arc<AtomicUsize>, limit: usize) -> Option<Self> {
        if pool.fetch_add(1, Ordering::SeqCst) >= limit {
            pool.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(Self(Arc::clone(pool)))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Serve one connection. `short` is its place among the short requests; an
/// admitted event stream gives it back and takes a stream place instead.
fn serve(server: &Server, mut stream: TcpStream, short: Slot) {
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let request = match read_request(&mut stream) {
        Ok(request) => request,
        Err(response) => {
            let _ = respond(stream, response);
            return;
        }
    };
    if let Some(refused) = admit(server, &request) {
        let _ = respond(stream, refused);
        return;
    }
    let events = request
        .path
        .strip_prefix("/case/")
        .and_then(|rest| rest.strip_suffix("/events"));
    let Some(case) = events else {
        let _ = respond(stream, route(server, &request));
        return;
    };
    let watch = match known_case(server, case)
        .and_then(|known| known.map(|case| watch(server, case)).transpose())
    {
        Ok(Some(watch)) => watch,
        Ok(None) => {
            let _ = respond(
                stream,
                Response::text(404, "This workspace has no such case."),
            );
            return;
        }
        Err(failure) => {
            let _ = respond(stream, Response::text(500, &failure.to_string()));
            return;
        }
    };
    drop(short);
    let Some(_slot) = Slot::take(&server.streams, MAX_STREAMS) else {
        let _ = respond(
            stream,
            Response::text(503, "Too many pages follow this viewer. Close one."),
        );
        return;
    };
    let _ = stream_events(stream, &watch);
}

/// The case's head watcher, started on first use. Its build reads the case
/// as `view.json` used to on every load.
fn watch(server: &Server, case: Id) -> Result<Arc<Watch<Vec<u8>>>, Failure> {
    let mut watches = server
        .watches
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(watch) = watches.get(&case) {
        return Ok(Arc::clone(watch));
    }
    let root = server.root.clone();
    let options = Options {
        display_workspace: root.to_string_lossy().into_owned(),
    };
    let watch = Watch::start(Config::default(), move || {
        let reads = gather(&root, case).map_err(|failure| failure.to_string())?;
        let sequence = reads.meta["snapshot"]["sequence"]
            .as_u64()
            .ok_or("The case's reads name no snapshot.")?;
        let file = |sequence: u64| {
            event_path(case, sequence)
                .map(|path| root.join(path))
                .unwrap_or_default()
        };
        let view = investigation_view::build(&reads, &options);
        Ok(Built {
            view: serde_json::to_vec(&view).map_err(|error| error.to_string())?,
            files: HeadFiles {
                sequence,
                head: file(sequence),
                next: file(sequence.saturating_add(1)),
            },
        })
    })
    .map_err(|error| Failure::new(ErrorCode::IoFailure, error.to_string()))?;
    let watch = Arc::new(watch);
    watches.insert(case, Arc::clone(&watch));
    Ok(watch)
}

/// Follow one case as server-sent events until the page goes away or the
/// watch stops: `changed` with the head and version of each new build (the
/// current one first), and a comment line after each quiet [`HEARTBEAT`].
fn stream_events(mut stream: TcpStream, watch: &Watch<Vec<u8>>) -> io::Result<()> {
    // The stream reads nothing more; it waits only on the watcher.
    stream.set_read_timeout(None)?;
    let _ = stream.set_nodelay(true);
    let subscription = watch.subscribe();
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nConnection: close\r\n{SECURITY_HEADERS}\r\nretry: {RETRY_MS}\n\n"
    );
    stream.write_all(head.as_bytes())?;
    stream.flush()?;
    let mut version = 0;
    loop {
        match subscription.next(version, HEARTBEAT) {
            Next::Changed(snapshot) => {
                version = snapshot.version;
                stream.write_all(changed_event(snapshot.head, snapshot.version).as_bytes())?;
            }
            Next::Quiet => stream.write_all(b": heartbeat\n\n")?,
            Next::Stopped => return Ok(()),
        }
        stream.flush()?;
    }
}

/// One `changed` event, as the page reads it.
fn changed_event(head: u64, version: u64) -> String {
    format!(
        "event: changed\ndata: {}\n\n",
        json!({"head": head, "version": version})
    )
}

fn read_request(stream: &mut TcpStream) -> Result<Request, Response> {
    let mut head = Vec::new();
    let mut buffer = [0u8; 2048];
    loop {
        if let Some(end) = head.windows(4).position(|window| window == b"\r\n\r\n") {
            head.truncate(end);
            break;
        }
        if head.len() > MAX_HEAD {
            return Err(Response::text(431, "The request head is too large."));
        }
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => return Err(Response::text(400, "The request ended early.")),
            Ok(read) => head.extend_from_slice(&buffer[..read]),
        }
    }
    let text =
        std::str::from_utf8(&head).map_err(|_| Response::text(400, "The request is not UTF-8."))?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (first.next(), first.next(), first.next(), first.next())
    else {
        return Err(Response::text(400, "The request line is malformed."));
    };
    if !version.starts_with("HTTP/1.") {
        return Err(Response::text(400, "Only HTTP/1 is served."));
    }
    let mut headers = Vec::new();
    for line in lines {
        let Some((key, value)) = line.split_once(':') else {
            return Err(Response::text(400, "A header line is malformed."));
        };
        headers.push((key.trim().to_owned(), value.trim().to_owned()));
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    Ok(Request {
        method: method.to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        headers,
    })
}

/// The headers of every response, the event stream's included.
const SECURITY_HEADERS: &str = "Content-Security-Policy: default-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\
     X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\n";

fn respond(mut stream: TcpStream, response: Response) -> io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n{SECURITY_HEADERS}",
        response.status,
        reason(response.status),
        response.content_type,
        response.body.len(),
    );
    if response.status == 405 {
        head.push_str("Allow: GET\r\n");
    }
    for (key, value) in &response.headers {
        head.push_str(&format!("{key}: {value}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(&response.body)?;
    stream.flush()
}

/// Equal-length comparison that does not stop at the first differing byte.
fn same_secret(given: &str, token: &str) -> bool {
    given.len() == token.len()
        && given
            .bytes()
            .zip(token.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// The refusal or the token exchange that answers a request before any
/// route: a foreign `Host`, a method other than `GET`, the token, or a
/// missing or wrong session cookie. `None` admits the request.
fn admit(server: &Server, request: &Request) -> Option<Response> {
    // DNS rebinding: a page on another name that resolves to 127.0.0.1.
    let host = request.header("Host").unwrap_or_default();
    let port = server.port;
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return Some(Response::text(
            403,
            "This viewer answers only for 127.0.0.1 and localhost on its own port.",
        ));
    }
    if request.method != "GET" {
        return Some(Response::text(
            405,
            "This viewer is read-only and answers GET requests only.",
        ));
    }
    let given = request
        .query
        .split('&')
        .find_map(|pair| pair.strip_prefix("token="));
    if let Some(given) = given {
        if !same_secret(given, &server.token) {
            return Some(Response::text(
                403,
                "The token does not match. Open the URL the web command printed.",
            ));
        }
        if server.token_used.swap(true, Ordering::SeqCst) {
            return Some(Response::text(
                403,
                "This token was already used; it works once. To open the viewer in another browser, stop this server and start it again with --no-open, then open the new URL there.",
            ));
        }
        let mut response = Response::redirect(&request.path);
        response.headers.push((
            "Set-Cookie",
            format!(
                "{}={}; HttpOnly; SameSite=Strict; Path=/",
                server.cookie, server.session
            ),
        ));
        return Some(response);
    }
    let cookie = request
        .header("Cookie")
        .unwrap_or_default()
        .split(';')
        .find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            (key == server.cookie).then_some(value)
        });
    if !cookie.is_some_and(|value| same_secret(value, &server.session)) {
        return Some(Response::text(
            403,
            "Open the URL the web command printed; it carries the token this viewer needs.",
        ));
    }
    None
}

fn route(server: &Server, request: &Request) -> Response {
    match request.path.as_str() {
        "/" => picker::home(server, true),
        "/cases/" => picker::home(server, false),
        "/time.js" => Response::new(
            200,
            "text/javascript; charset=utf-8",
            include_str!("web/time.js"),
        ),
        "/picker.js" => Response::new(
            200,
            "text/javascript; charset=utf-8",
            include_str!("web/picker.js"),
        ),
        "/picker.css" => Response::new(
            200,
            "text/css; charset=utf-8",
            include_str!("web/picker.css"),
        ),
        "/app.css" => Response::new(
            200,
            "text/css; charset=utf-8",
            [
                include_str!("web/app.css"),
                investigation_render::export::web::chart::CSS,
            ]
            .concat(),
        ),
        // The page names no icon; this keeps the browser from logging a 404.
        "/favicon.ico" => Response::new(204, "text/plain; charset=utf-8", ""),
        "/visits.js" => Response::new(
            200,
            "text/javascript; charset=utf-8",
            include_str!("web/visits.js"),
        ),
        "/app.js" => Response::new(
            200,
            "text/javascript; charset=utf-8",
            include_str!("web/app.js"),
        ),
        path => {
            let Some(rest) = path.strip_prefix("/case/") else {
                return Response::text(404, "There is no such page.");
            };
            match rest.split_once('/') {
                Some((case, "")) => case_page(server, case),
                Some((case, "view.json")) => case_view(server, case),
                Some((case, "report.md")) => report_markdown(server, case),
                None => Response::redirect(&format!("{path}/")),
                Some(_) => Response::text(404, "There is no such page."),
            }
        }
    }
}

fn open_store(server: &Server) -> Result<Store, Failure> {
    Ok(Store::open(selection::open_workspace(Some(&server.root))?))
}

/// The case a route names, when the workspace publishes it.
fn known_case(server: &Server, text: &str) -> Result<Option<Id>, Failure> {
    let mut store = open_store(server)?;
    Ok(store
        .case_ids()?
        .into_iter()
        .find(|case| case.to_string() == text))
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(character),
        }
    }
    out
}

/// Scope browser visit history to this location and identity, including when
/// another workspace later uses the same address or is copied from this one.
fn visit_key(root: &Path, workspace: Id, case: Id) -> String {
    let mut hash = Sha256::new();
    hash.update(b"investigation web visits\0");
    hash.update(root.as_os_str().as_encoded_bytes());
    hash.update(b"\0");
    hash.update(workspace.to_string());
    hash.update(b"\0");
    hash.update(case.to_string());
    format!("{:x}", hash.finalize())
}

fn case_page(server: &Server, case: &str) -> Response {
    match known_case(server, case) {
        Ok(Some(id)) => Response::new(
            200,
            "text/html; charset=utf-8",
            format!(
                "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
                 <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
                 <title>Case viewer</title><link rel=\"stylesheet\" href=\"/app.css\"></head>\
                 <body>{}<div id=\"app\" data-visit-key=\"{}\"{}><noscript>This page needs JavaScript to show the case.</noscript>\
                 <p class=\"secondary\">Reading the case…</p></div><script src=\"/time.js\"></script><script src=\"/visits.js\"></script><script src=\"/app.js\"></script></body></html>\n",
                server
                    .reading_guide()
                    .and_then(|guide| guide.case_intro(server, id))
                    .unwrap_or_default(),
                visit_key(&server.root, server.workspace_id, id),
                if server.case.is_some() {
                    " data-single-case"
                } else {
                    ""
                }
            ),
        ),
        Ok(None) => Response::text(404, "This workspace has no such case."),
        Err(failure) => Response::text(500, &failure.to_string()),
    }
}

/// The case's written report, as the exact bytes submitted (bn-25cg), for
/// the viewer's Copy as Markdown. Nothing else is read or written.
fn report_markdown(server: &Server, case: &str) -> Response {
    let found = known_case(server, case).and_then(|known| {
        let Some(case) = known else { return Ok(None) };
        let mut store = open_store(server)?;
        let replay = store.case(case)?;
        Ok(shown_report(&replay.state, case)
            .map(|record| record.body["text"].as_str().unwrap_or_default().to_owned()))
    });
    match found {
        Ok(Some(text)) => Response::new(200, "text/markdown; charset=utf-8", text),
        Ok(None) => Response::text(404, "This case has no submitted report."),
        Err(failure) => Response::text(500, &failure.to_string()),
    }
}

fn case_view(server: &Server, case: &str) -> Response {
    let built = known_case(server, case).and_then(|known| {
        let Some(case) = known else { return Ok(None) };
        Ok(Some(watch(server, case)?))
    });
    let watch = match built {
        Ok(Some(watch)) => watch,
        Ok(None) => {
            return Response::json(404, &json!({"message": "This workspace has no such case."}));
        }
        Err(failure) => return Response::json(500, &json!({"message": failure.to_string()})),
    };
    match watch.current(BUILD_TIMEOUT) {
        Ok(snapshot) => {
            let mut response = Response::new(
                200,
                "application/json; charset=utf-8",
                snapshot.view.clone(),
            );
            // The page compares these with the `changed` events it is sent.
            response
                .headers
                .push(("X-View-Version", snapshot.version.to_string()));
            response
                .headers
                .push(("X-View-Head", snapshot.head.to_string()));
            response
        }
        Err(message) => Response::json(500, &json!({"message": message})),
    }
}

// ---- the reads ------------------------------------------------------------

/// One read command, run in-process as the CLI runs it, as its JSON.
fn read(root: &str, case: Id, args: &[&str], pin: &[String]) -> Result<Value, Failure> {
    let case = case.to_string();
    let mut argv: Vec<&str> = vec![
        PROGRAM_NAME,
        "--workspace",
        root,
        "--read-only",
        "--case",
        &case,
    ];
    argv.extend(args);
    argv.extend(pin.iter().map(String::as_str));
    argv.extend(["--format", "json"]);
    let cli = Cli::try_parse_from(&argv)
        .map_err(|error| Failure::new(ErrorCode::InvalidInput, error.to_string()))?;
    Ok(dispatch(cli)?.value)
}

/// Every read the view needs, at one snapshot (the `brief` snapshot).
pub(crate) fn gather(root: &std::path::Path, case: Id) -> Result<Reads, Failure> {
    let root_text = root.to_string_lossy().into_owned();
    let root = root_text.as_str();
    let brief = read(
        root,
        case,
        &["brief", "--level", "deep", "--max-bytes", BRIEF_MAX_BYTES],
        &[],
    )?;
    let sequence = brief["snapshot"]["sequence"].as_u64().unwrap_or_default();
    let head_hash = brief["snapshot"]["head_hash"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let pin = vec![
        "--snapshot".to_owned(),
        sequence.to_string(),
        "--head-hash".to_owned(),
        head_hash.clone(),
    ];
    let next = read(root, case, &["next"], &pin)?;
    let blindspots = read(root, case, &["gaps", "audit"], &pin)?;
    let retrospective = read(root, case, &["review", "retrospective"], &pin)?;
    let mut gaps = Vec::new();
    let mut cursor: Option<String> = None;
    let limits = loop {
        let page = match &cursor {
            // A cursor carries its snapshot.
            Some(cursor) => read(
                root,
                case,
                &["gaps", "list", "--limit", FRONTIER_PAGE, "--cursor", cursor],
                &[],
            )?,
            None => read(
                root,
                case,
                &["gaps", "list", "--limit", FRONTIER_PAGE],
                &pin,
            )?,
        };
        gaps.extend(page["gaps"].as_array().cloned().unwrap_or_default());
        match page["next_cursor"].as_str() {
            Some(next) => cursor = Some(next.to_owned()),
            None => break page["limits"].clone(),
        }
    };
    let mut store = Store::open(selection::open_workspace(Some(std::path::Path::new(root)))?);
    let pinned = snapshot::resolve(
        store.case(case)?,
        &snapshot::SnapshotArgs {
            snapshot: Some(sequence),
            head_hash: Some(head_hash.clone()),
        },
        Vec::new(),
    )?;
    let ids: Vec<Id> = pinned
        .read()
        .state
        .records()
        .map(|record| record.header.id)
        .collect();
    let mut records = BTreeMap::new();
    for id in ids {
        let id = id.to_string();
        // A record show refuses (a restricted one) is left out, as the page
        // would show nothing of it.
        if let Ok(shown) =
            crate::show_pinned(&mut store, &pinned, case, &id, ViewDepth::Full, None, false)
        {
            records.insert(id, shown.value);
        }
    }
    let mut history = BTreeMap::new();
    for shown in records.values() {
        for binding in synopsis_bindings(shown) {
            let (Some(id), Some(revision)) = (
                binding["subject_ref"]["id"].as_str(),
                binding["subject_ref"]["revision"].as_u64(),
            ) else {
                continue;
            };
            if Some(revision) == binding["subject_current"]["revision"].as_u64() {
                continue;
            }
            let key = format!("{id}@{revision}");
            if history.contains_key(&key) {
                continue;
            }
            if let Ok(old) = crate::show_pinned(
                &mut store,
                &pinned,
                case,
                id,
                ViewDepth::Full,
                Some(revision),
                false,
            ) {
                history.insert(key, old.value);
            }
        }
    }
    let replay = pinned.read();
    let mut excerpts = BTreeMap::new();
    let mut csv_headers = BTreeMap::new();
    for (rid, shown) in &records {
        let basis = &shown["record"]["body"]["basis"];
        let (true, Some(art)) = (
            rid.starts_with("obs-") && basis["selector"].is_object(),
            basis["artifact_ref"]["id"].as_str(),
        ) else {
            continue;
        };
        let Some(artifact) = art
            .parse::<Id>()
            .ok()
            .and_then(|id| replay.state.current(id))
        else {
            continue;
        };
        // Each quoted passage, the first then each of more_quotes (ADR
        // 0034), keyed `obs-…` then `obs-…#1`, `obs-…#2`.
        let passages = std::iter::once(&basis["selector"]).chain(
            basis["more_quotes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|passage| &passage["selector"]),
        );
        for (at, selector) in passages.enumerate() {
            let request: serde_json::Map<String, Value> =
                ["artifact_digest", "schema_version", "selector"]
                    .into_iter()
                    .filter_map(|key| Some((key.to_owned(), selector.get(key)?.clone())))
                    .collect();
            if let Ok(excerpt) =
                evidence::read_selector(&store, replay, artifact, &Value::Object(request))
            {
                let key = if at == 0 {
                    rid.clone()
                } else {
                    format!("{rid}#{at}")
                };
                excerpts.insert(key, excerpt);
            }
        }
        if !csv_headers.contains_key(art)
            && is_csv(&records, art)
            && let Ok(lines) =
                evidence::read_first_lines(&store, replay, case, artifact, CSV_HEADER_LINES)
        {
            csv_headers.insert(art.to_owned(), lines);
        }
    }
    let mut commands: Vec<Value> = [
        vec!["brief", "--level", "deep"],
        vec!["next"],
        vec!["gaps", "list", "--limit", FRONTIER_PAGE],
        vec!["gaps", "audit"],
        vec!["review", "retrospective"],
        vec!["show", "ID", "--depth", "full"],
    ]
    .into_iter()
    .map(|args| {
        let mut argv: Vec<String> = [
            "--workspace",
            root,
            "--read-only",
            "--case",
            &case.to_string(),
        ]
        .map(str::to_owned)
        .to_vec();
        argv.extend(args.into_iter().map(str::to_owned));
        argv.extend(pin.iter().cloned());
        json!({"argv": argv})
    })
    .collect();
    commands.push(json!({"argv": ["--workspace", root, "--read-only", "source", "read", "ARTIFACT", "--selector-file", "SELECTOR.json"]}));
    let report = report_data(&store, &replay.state, case, &records, &next);
    let root_record = replay.state.current(case);
    let visible = root_record.is_some_and(|r| {
        Classifier::new(&replay.state).may_show(r, Field::Metadata, &AudiencePolicy::default())
    });
    let lifecycle = if visible {
        root_record.and_then(|r| r.body["lifecycle"].as_str())
    } else {
        None
    };
    let lifecycle = match lifecycle {
        Some("active") => "Active",
        Some("paused") => "Paused",
        Some("closed") => "Closed",
        _ => "Unknown",
    };
    // `next` omits finishing when there are no steps.
    use investigation_core::finishing::FinishingStatus;
    let status = match next["finishing"]["status"].as_str() {
        Some("draft") => Some(FinishingStatus::Draft),
        Some("no_answer") => Some(FinishingStatus::NoAnswer),
        Some("final") => Some(FinishingStatus::Final),
        Some("reopen") => Some(FinishingStatus::Reopen),
        None if lifecycle == "Active" => Some(FinishingStatus::NoAnswer),
        None if lifecycle == "Closed" => Some(FinishingStatus::Final),
        _ => None,
    };
    let first_step = next["finishing"]["steps"][0]["step"].as_str();
    let phase = if picker::progress_visible(&replay.state) {
        picker::phase(lifecycle, status, first_step)
    } else {
        "Status unavailable"
    };
    let changed = visible
        .then(|| {
            replay
                .events
                .last()
                .map(|e| e.event.recorded_at.to_string())
        })
        .flatten();
    Ok(Reads {
        meta: json!({
            "workspace": root,
            "snapshot": {"sequence": sequence, "head_hash": head_hash},
            "version": format!("{PROGRAM_NAME} {}", env!("CARGO_PKG_VERSION")),
            "generated_at": generated_at(),
            "case_lifecycle": lifecycle,
            "case_phase": phase,
            "case_changed": changed,
            "commands": commands,
        }),
        brief,
        next,
        blindspots,
        retrospective,
        frontier: json!({"gaps": gaps, "limits": limits}),
        records,
        history,
        excerpts,
        csv_headers,
        report,
    })
}

/// The viewer's audience for the written report: the one `show` uses when
/// no audience is named.
const REPORT_LEVEL: investigation_core::header::ClassificationLevel =
    investigation_core::header::ClassificationLevel::Internal;

/// The case's current written report for the viewer's audience, when the
/// audience may read its text.
fn shown_report(
    state: &investigation_core::state::State,
    case: Id,
) -> Option<&investigation_core::state::Record> {
    let record = investigation_core::report_ops::current_report(state, case, REPORT_LEVEL)?;
    Classifier::new(state)
        .may_show(record, Field::Content, &AudiencePolicy::default())
        .then_some(record)
}

/// What the Report screen shows (bn-25cg): the latest submitted report,
/// rendered by the export's renderer, with its check line, standing and
/// warnings; or, with none, what `next` says the case still lacks.
fn report_data(
    store: &Store,
    state: &investigation_core::state::State,
    case: Id,
    records: &BTreeMap<String, Value>,
    next: &Value,
) -> Value {
    use investigation_render::export::web::{chart, check_line, viewer_charts_html};
    let Some(record) = shown_report(state, case) else {
        let steps: Vec<Value> = next["finishing"]["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|step| json!({"position": step["position"], "summary": step["summary"]}))
            .collect();
        return json!({
            "present": false,
            "audience": "internal",
            "lead": next["finishing"]["status"],
            "reason": next["report_step"]["reason"],
            "steps": steps,
        });
    };
    let body = &record.body;
    let shown: std::collections::BTreeSet<Id> =
        records.keys().filter_map(|id| id.parse().ok()).collect();
    let classifier = Classifier::new(state);
    let policy = crate::report_check::strict_policy(investigation_render::Audience::Internal);
    let charts = chart::Evidence {
        state,
        case,
        submitted: Some(record),
        visible: &|r| {
            shown.contains(&r.header.id) && classifier.may_show(r, Field::Content, &policy)
        },
        text: &|r| crate::report_check::retained_text(store, Some(r)),
    };
    let freshness =
        investigation_core::freshness::FreshnessIndex::build(state, case).assess(state, record);
    json!({
        "present": true,
        "id": record.header.id.to_string(),
        "revision": record.header.revision.0,
        "stance": body["stance"],
        "audience": body["audience"],
        "snapshot": body["snapshot"],
        "digest": body["digest"],
        "check": check_line(body, true).trim_end().trim_end_matches('.'),
        "summary": investigation_core::report_ops::plain_summary(body),
        "warnings": body["warnings"],
        "freshness": freshness.label(),
        "needs_review": freshness.needs_review(),
        "reasons": freshness.reasons.iter().map(|reason| reason.describe()).collect::<Vec<_>>(),
        "html": viewer_charts_html(body["text"].as_str().unwrap_or_default(), &shown, &charts),
    })
}

/// The synopsis bindings a shown record carries: what each was written about.
fn synopsis_bindings(shown: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    if shown["synopsis_binding"].is_object() {
        out.push(&shown["synopsis_binding"]);
    }
    let synopsis = &shown["authored_synopsis"];
    if synopsis["latest"].is_object() {
        out.push(&synopsis["latest"]);
    }
    out.extend(synopsis["history"].as_array().into_iter().flatten());
    out
}

/// Whether an artifact, or the artifact it was derived from, is CSV.
fn is_csv(records: &BTreeMap<String, Value>, art: &str) -> bool {
    let origins = records
        .get(art)
        .and_then(|shown| shown["lineage"]["origins"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|origin| origin["artifact_ref"]["id"].as_str());
    std::iter::once(art).chain(origins).any(|id| {
        records
            .get(id)
            .and_then(|shown| shown["record"]["body"]["format"].as_str())
            .is_some_and(|format| format.starts_with("text/csv"))
    })
}

/// The time of this load, as the page prints it: `2026-11-27 16:45 UTC`.
fn generated_at() -> String {
    use investigation_core::header::{Clock, SystemClock};
    let now = SystemClock.now_utc().to_string();
    match (now.get(..10), now.get(11..16)) {
        (Some(day), Some(time)) => format!("{day} {time} UTC"),
        _ => now,
    }
}

#[cfg(test)]
mod tests;
