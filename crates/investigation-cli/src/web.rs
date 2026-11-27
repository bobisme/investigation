//! `investigation web`: a read-only case viewer in the browser (ADR 0025,
//! slice 1).
//!
//! The command serves one page per case on `127.0.0.1`. Each load of a case
//! gathers the case's reads in-process, through the functions `brief`,
//! `next`, `frontier`, `blindspots`, `retrospective`, `show` and
//! `evidence read` run, all pinned to one snapshot, and turns them into a
//! [`investigation_view::CaseView`]. The page lays that view out and derives
//! nothing. The page is static per load: slice 2 adds the head watcher.
//!
//! The server is a minimal `std::net` HTTP/1.1 server (docs/dependencies.md):
//! one request per connection, `GET` only, a 128-bit token exchanged once for
//! an `HttpOnly`, `SameSite=Strict` cookie, a `Host` check against DNS
//! rebinding, a strict Content-Security-Policy and no CORS headers.

use std::{
    collections::BTreeMap,
    env,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc,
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
use investigation_store::Store;
use investigation_view::{Options, Reads};
use serde_json::{Value, json};

use crate::{
    Cli, Format, Global, PROGRAM_NAME, dispatch, evidence, selection, snapshot, views::ViewDepth,
};

pub(crate) const AFTER_HELP: &str = "\
The server listens on 127.0.0.1 only and answers GET requests only. It records nothing; like every read command, it may fill the workspace's disposable verification cache. The printed URL carries a random one-time token: its first use gives that browser a session cookie, and the token is refused after that, so a request without the cookie is refused. To open the viewer in a second browser, stop the server and start it again with --no-open, then paste the new URL there.

Each load of a case reads it again, so reload the page to see later changes.

Examples:
  investigation web
  investigation web --case case_01H --no-open
  investigation web --port 8765 --format json

Next: investigation brief --format json";

/// The longest request head the server reads.
const MAX_HEAD: usize = 16 * 1024;
/// Connections served at once; more wait in the listener's backlog.
const MAX_CONNECTIONS: usize = 16;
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
}

struct Server {
    root: PathBuf,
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
}

/// Start the server and serve until the process is stopped. It returns
/// only when the server cannot start or stops listening.
pub(crate) fn run(global: &Global, args: Args) -> Result<crate::Output, Failure> {
    let workspace = selection::open_workspace(global.workspace.as_deref())?;
    let root = workspace.root().to_path_buf();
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
    let server = Arc::new(Server {
        root,
        port,
        cookie: format!("investigation_web_{port}"),
        token,
        token_used: AtomicBool::new(false),
        session,
        case,
    });
    let url = format!("http://127.0.0.1:{port}/?token={}", server.token);
    announce(&server, &url, cases.len())?;
    if !args.no_open {
        open_browser(&url);
    }
    let busy = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        if busy.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            busy.fetch_sub(1, Ordering::SeqCst);
            let _ = respond(
                stream,
                Response::text(503, "The viewer is busy. Reload the page."),
            );
            continue;
        }
        let server = Arc::clone(&server);
        let busy = Arc::clone(&busy);
        std::thread::spawn(move || {
            serve(&server, stream);
            busy.fetch_sub(1, Ordering::SeqCst);
        });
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

fn serve(server: &Server, mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let response = match read_request(&mut stream) {
        Ok(request) => route(server, &request),
        Err(response) => response,
    };
    let _ = respond(stream, response);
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

fn respond(mut stream: TcpStream, response: Response) -> io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\
         Content-Security-Policy: default-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\n",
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

fn route(server: &Server, request: &Request) -> Response {
    // DNS rebinding: a page on another name that resolves to 127.0.0.1.
    let host = request.header("Host").unwrap_or_default();
    let port = server.port;
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return Response::text(
            403,
            "This viewer answers only for 127.0.0.1 and localhost on its own port.",
        );
    }
    if request.method != "GET" {
        return Response::text(
            405,
            "This viewer is read-only and answers GET requests only.",
        );
    }
    let given = request
        .query
        .split('&')
        .find_map(|pair| pair.strip_prefix("token="));
    if let Some(given) = given {
        if !same_secret(given, &server.token) {
            return Response::text(
                403,
                "The token does not match. Open the URL the web command printed.",
            );
        }
        if server.token_used.swap(true, Ordering::SeqCst) {
            return Response::text(
                403,
                "This token was already used; it works once. To open the viewer in another browser, stop this server and start it again with --no-open, then open the new URL there.",
            );
        }
        let mut response = Response::redirect(&request.path);
        response.headers.push((
            "Set-Cookie",
            format!(
                "{}={}; HttpOnly; SameSite=Strict; Path=/",
                server.cookie, server.session
            ),
        ));
        return response;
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
        return Response::text(
            403,
            "Open the URL the web command printed; it carries the token this viewer needs.",
        );
    }
    match request.path.as_str() {
        "/" => home(server),
        "/app.css" => Response::new(200, "text/css; charset=utf-8", include_str!("web/app.css")),
        // The page names no icon; this keeps the browser from logging a 404.
        "/favicon.ico" => Response::new(204, "text/plain; charset=utf-8", ""),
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

fn home(server: &Server) -> Response {
    if let Some(case) = server.case {
        return Response::redirect(&format!("/case/{case}/"));
    }
    let listed = open_store(server).and_then(|mut store| {
        let cases = store.case_ids()?;
        Ok(cases
            .into_iter()
            .map(|case| (case, case_title(&mut store, case)))
            .collect::<Vec<_>>())
    });
    match listed {
        Ok(cases) if cases.len() == 1 => Response::redirect(&format!("/case/{}/", cases[0].0)),
        Ok(cases) => Response::new(200, "text/html; charset=utf-8", picker(server, &cases)),
        Err(failure) => Response::text(500, &failure.to_string()),
    }
}

/// The case's title as `show` would disclose it, or `None` when the audience
/// policy restricts it or the case cannot be read.
fn case_title(store: &mut Store, case: Id) -> Option<String> {
    let replay = store.case(case).ok()?;
    let record = replay.state.current(case)?;
    if !Classifier::new(&replay.state).may_show(record, Field::Title, &AudiencePolicy::default()) {
        return None;
    }
    record.body.get("title")?.as_str().map(str::to_owned)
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

fn shell(title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>{}</title><link rel=\"stylesheet\" href=\"/app.css\"></head>\
         <body><div id=\"app\">{body}</div></body></html>\n",
        escape_html(title)
    )
}

fn picker(server: &Server, cases: &[(Id, Option<String>)]) -> String {
    let mut body = format!(
        "<header class=\"top\"><p class=\"kicker\">Case viewer · read only</p><h1>{}</h1></header>\
         <section class=\"picker\"><h2>Cases in this workspace</h2>",
        escape_html(&server.root.to_string_lossy())
    );
    if cases.is_empty() {
        body.push_str(
            "<p>This workspace has no case yet. Create one with <code>investigation start QUESTION --attach FILE</code>, then reload this page.</p>",
        );
    } else {
        body.push_str("<p class=\"intro\">Choose a case to read.</p><ul>");
        for (case, title) in cases {
            let title = title.as_deref().unwrap_or("(title not shown)");
            body.push_str(&format!(
                "<li><a href=\"/case/{case}/\">{}<span class=\"handle\">{case}</span></a></li>",
                escape_html(title)
            ));
        }
        body.push_str("</ul>");
    }
    body.push_str("</section>");
    shell("Cases", &body)
}

fn case_page(server: &Server, case: &str) -> Response {
    match known_case(server, case) {
        Ok(Some(_)) => Response::new(
            200,
            "text/html; charset=utf-8",
            "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
                 <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
                 <title>Case viewer</title><link rel=\"stylesheet\" href=\"/app.css\"></head>\
                 <body><div id=\"app\"><noscript>This page needs JavaScript to show the case.</noscript>\
                 <p class=\"secondary\">Reading the case…</p></div><script src=\"/app.js\"></script></body></html>\n",
        ),
        Ok(None) => Response::text(404, "This workspace has no such case."),
        Err(failure) => Response::text(500, &failure.to_string()),
    }
}

fn case_view(server: &Server, case: &str) -> Response {
    let built = known_case(server, case).and_then(|known| {
        let Some(case) = known else { return Ok(None) };
        let reads = gather(&server.root, case)?;
        let options = Options {
            display_workspace: server.root.to_string_lossy().into_owned(),
        };
        Ok(Some(investigation_view::build(&reads, &options)))
    });
    match built {
        Ok(Some(view)) => Response::json(200, &json!(view)),
        Ok(None) => Response::json(404, &json!({"message": "This workspace has no such case."})),
        Err(failure) => Response::json(500, &json!({"message": failure.to_string()})),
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
    let blindspots = read(root, case, &["blindspots"], &pin)?;
    let retrospective = read(root, case, &["retrospective"], &pin)?;
    let mut gaps = Vec::new();
    let mut cursor: Option<String> = None;
    let limits = loop {
        let page = match &cursor {
            // A cursor carries its snapshot.
            Some(cursor) => read(
                root,
                case,
                &["frontier", "--limit", FRONTIER_PAGE, "--cursor", cursor],
                &[],
            )?,
            None => read(root, case, &["frontier", "--limit", FRONTIER_PAGE], &pin)?,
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
        if let Ok(shown) = crate::show_pinned(&mut store, &pinned, case, &id, ViewDepth::Full, None)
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
            rid.starts_with("obs_") && basis["selector"].is_object(),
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
        let selector = &basis["selector"];
        let request: serde_json::Map<String, Value> =
            ["artifact_digest", "schema_version", "selector"]
                .into_iter()
                .filter_map(|key| Some((key.to_owned(), selector.get(key)?.clone())))
                .collect();
        if let Ok(excerpt) =
            evidence::read_selector(&store, replay, artifact, &Value::Object(request))
        {
            excerpts.insert(rid.clone(), excerpt);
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
        vec!["frontier", "--limit", FRONTIER_PAGE],
        vec!["blindspots"],
        vec!["retrospective"],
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
    commands.push(json!({"argv": ["--workspace", root, "--read-only", "evidence", "read", "ARTIFACT", "--selector-file", "SELECTOR.json"]}));
    Ok(Reads {
        meta: json!({
            "workspace": root,
            "snapshot": {"sequence": sequence, "head_hash": head_hash},
            "version": format!("{PROGRAM_NAME} {}", env!("CARGO_PKG_VERSION")),
            "generated_at": generated_at(),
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
