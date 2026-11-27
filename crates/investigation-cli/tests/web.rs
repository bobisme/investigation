//! `investigation web` against the binary (ADR 0025, slice 1): the token and
//! cookie, the Host check, GET only, no writes, and every route of two
//! scenario cases. A browser smoke test runs when a Chromium is available.

use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_investigation");

fn investigation(workspace: &Path, args: &[&str]) -> Value {
    let output = Command::new(BIN)
        .arg("--workspace")
        .arg(workspace)
        .args(args)
        .args(["--format", "json"])
        .env_remove("INVESTIGATION_SESSION")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

/// A scenario fixture built with `demo`; returns its case ID.
fn demo(path: &Path, scenario: &str) -> String {
    let output = Command::new(BIN)
        .args([
            "demo",
            path.to_str().unwrap(),
            "--scenario",
            scenario,
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    value["case_id"].as_str().unwrap().to_owned()
}

struct Server {
    child: Child,
    port: u16,
    token: String,
    start: Value,
    /// `name=value` of the session cookie, once the token has been spent.
    session: std::cell::OnceCell<String>,
}

impl Server {
    fn start(workspace: &Path, extra: &[&str]) -> Self {
        let mut child = Command::new(BIN)
            .arg("--workspace")
            .arg(workspace)
            .args(extra)
            .args(["web", "--no-open", "--format", "json"])
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let start: Value =
            serde_json::from_str(&line).unwrap_or_else(|_| panic!("not JSON: {line:?}"));
        let url = start["url"].as_str().unwrap();
        let token = url.split_once("token=").unwrap().1.to_owned();
        let port = u16::try_from(start["port"].as_u64().unwrap()).unwrap();
        Self {
            child,
            port,
            token,
            start,
            session: std::cell::OnceCell::new(),
        }
    }

    fn host(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// The session cookie, spending the one-time token on first use.
    fn cookie(&self) -> String {
        self.session
            .get_or_init(|| {
                let first = self.request(
                    "GET",
                    &format!("/?token={}", self.token),
                    &[("Host", self.host())],
                );
                assert_eq!(first.status, 303, "the token's first use");
                session_pair(first.header("set-cookie").unwrap())
            })
            .clone()
    }

    fn request(&self, method: &str, path: &str, headers: &[(&str, String)]) -> Response {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let mut text = format!("{method} {path} HTTP/1.1\r\n");
        for (key, value) in headers {
            text.push_str(&format!("{key}: {value}\r\n"));
        }
        text.push_str("\r\n");
        stream.write_all(text.as_bytes()).unwrap();
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).unwrap();
        Response::parse(&bytes)
    }

    /// A GET with the right Host and the cookie.
    fn get(&self, path: &str) -> Response {
        self.request(
            "GET",
            path,
            &[("Host", self.host()), ("Cookie", self.cookie())],
        )
    }
}

/// `name=value` from a Set-Cookie header.
fn session_pair(set_cookie: &str) -> String {
    set_cookie.split(';').next().unwrap().to_owned()
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Response {
    fn parse(bytes: &[u8]) -> Self {
        let end = bytes
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("a response head");
        let head = std::str::from_utf8(&bytes[..end]).unwrap();
        let mut lines = head.split("\r\n");
        let status = lines
            .next()
            .unwrap()
            .split(' ')
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let headers = lines
            .map(|line| {
                let (key, value) = line.split_once(':').unwrap();
                (key.trim().to_ascii_lowercase(), value.trim().to_owned())
            })
            .collect();
        Self {
            status,
            headers,
            body: bytes[end + 4..].to_vec(),
        }
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    fn text(&self) -> String {
        String::from_utf8(self.body.clone()).unwrap()
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
}

fn scenario_server(scenario: &str) -> (tempfile::TempDir, PathBuf, String, Server) {
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("ws");
    let case = demo(&workspace, scenario);
    let server = Server::start(&workspace, &[]);
    (dir, workspace, case, server)
}

#[test]
fn the_printed_url_names_loopback_and_the_token() {
    let (_dir, workspace, _case, server) = scenario_server("research");
    let start = &server.start;
    assert_eq!(start["ok"], true);
    assert_eq!(start["result"], "web_serving");
    assert_eq!(start["host"], "127.0.0.1");
    assert_eq!(server.token.len(), 32, "a 128-bit token in hex");
    assert_eq!(
        start["url"].as_str().unwrap(),
        format!("http://127.0.0.1:{}/?token={}", server.port, server.token)
    );
    assert_eq!(
        start["workspace"].as_str().unwrap(),
        fs::canonicalize(&workspace).unwrap().to_str().unwrap()
    );
}

#[test]
fn a_request_without_the_token_or_cookie_gets_403() {
    let (_dir, _workspace, case, server) = scenario_server("research");
    let host = ("Host", server.host());
    for path in [
        "/",
        "/app.js",
        "/app.css",
        &format!("/case/{case}/"),
        &format!("/case/{case}/view.json"),
    ] {
        assert_eq!(
            server
                .request("GET", path, std::slice::from_ref(&host))
                .status,
            403,
            "{path}"
        );
        let wrong = format!("investigation_web_{}={}", server.port, "0".repeat(32));
        assert_eq!(
            server
                .request("GET", path, &[host.clone(), ("Cookie", wrong)])
                .status,
            403,
            "{path}"
        );
        // The cookie of another port's viewer is not this one's.
        let other = format!(
            "investigation_web_{}={}",
            server.port.wrapping_add(1),
            server.token
        );
        assert_eq!(
            server
                .request("GET", path, &[host.clone(), ("Cookie", other)])
                .status,
            403,
            "{path}"
        );
    }
    let wrong_token = server.request(
        "GET",
        &format!("/?token={}", "f".repeat(32)),
        std::slice::from_ref(&host),
    );
    assert_eq!(wrong_token.status, 403);
    assert!(wrong_token.header("set-cookie").is_none());

    // The token, once, gives a session cookie that is not the token.
    let first = server.request(
        "GET",
        &format!("/?token={}", server.token),
        std::slice::from_ref(&host),
    );
    assert_eq!(first.status, 303);
    assert_eq!(first.header("location"), Some("/"));
    let cookie = first.header("set-cookie").unwrap();
    let pair = session_pair(cookie);
    assert_eq!(cookie, format!("{pair}; HttpOnly; SameSite=Strict; Path=/"));
    let (name, value) = pair.split_once('=').unwrap();
    assert_eq!(name, format!("investigation_web_{}", server.port));
    assert_eq!(value.len(), 32);
    assert_ne!(
        value, server.token,
        "the cookie never carries the URL token"
    );
    server.session.set(pair).unwrap();
    let home = server.get("/");
    assert_eq!(home.status, 303, "one case: the home page opens it");
    assert_eq!(
        home.header("location"),
        Some(format!("/case/{case}/").as_str())
    );
}

#[test]
fn the_token_works_once_and_its_second_use_gets_403() {
    let (_dir, _workspace, _case, server) = scenario_server("research");
    let host = ("Host", server.host());
    let url = format!("/?token={}", server.token);
    let first = server.request("GET", &url, std::slice::from_ref(&host));
    assert_eq!(first.status, 303);
    let pair = session_pair(first.header("set-cookie").unwrap());
    // Read from another browser's argv, the same URL is now refused.
    let second = server.request("GET", &url, std::slice::from_ref(&host));
    assert_eq!(second.status, 403);
    assert!(second.header("set-cookie").is_none());
    assert!(String::from_utf8_lossy(&second.body).contains("--no-open"));
    // Even with the session cookie, the spent token gets no new cookie.
    let again = server.request("GET", &url, &[host.clone(), ("Cookie", pair.clone())]);
    assert_eq!(again.status, 403);
    // The token is no cookie either; the session cookie still works.
    let as_cookie = format!("investigation_web_{}={}", server.port, server.token);
    assert_eq!(
        server
            .request("GET", "/app.js", &[host.clone(), ("Cookie", as_cookie)])
            .status,
        403
    );
    assert_eq!(
        server
            .request("GET", "/app.js", &[host, ("Cookie", pair)])
            .status,
        200
    );
}

#[test]
fn a_foreign_host_is_refused() {
    let (_dir, _workspace, case, server) = scenario_server("research");
    let cookie = ("Cookie", server.cookie());
    let port = server.port;
    for host in [
        format!("attacker.example:{port}"),
        format!("127.0.0.1:{}", port.wrapping_add(1)),
        "127.0.0.1".to_owned(),
        format!("localhost.attacker.example:{port}"),
    ] {
        let response = server.request(
            "GET",
            &format!("/case/{case}/view.json"),
            &[("Host", host.clone()), cookie.clone()],
        );
        assert_eq!(response.status, 403, "{host}");
        assert!(!response.text().contains("\"summary\""), "{host}");
    }
    assert_eq!(
        server
            .request("GET", "/case/x/view.json", std::slice::from_ref(&cookie))
            .status,
        403,
        "no Host at all"
    );
    let local = server.request(
        "GET",
        &format!("/case/{case}/"),
        &[("Host", format!("localhost:{port}")), cookie],
    );
    assert_eq!(local.status, 200);
}

#[test]
fn every_method_but_get_is_refused() {
    let (_dir, _workspace, case, server) = scenario_server("research");
    let headers = [
        ("Host", server.host()),
        ("Cookie", server.cookie()),
        ("Content-Length", "0".to_owned()),
    ];
    for method in [
        "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "TRACE", "CONNECT",
    ] {
        for path in ["/".to_owned(), format!("/case/{case}/view.json")] {
            let response = server.request(method, &path, &headers);
            assert_eq!(response.status, 405, "{method} {path}");
            assert_eq!(response.header("allow"), Some("GET"), "{method} {path}");
        }
    }
}

#[test]
fn responses_carry_a_strict_policy_and_no_cors_headers() {
    let (_dir, _workspace, case, server) = scenario_server("research");
    for path in [
        "/app.js".to_owned(),
        "/app.css".to_owned(),
        format!("/case/{case}/"),
        format!("/case/{case}/view.json"),
    ] {
        let response = server.get(&path);
        assert_eq!(response.status, 200, "{path}");
        let policy = response.header("content-security-policy").unwrap();
        assert!(policy.starts_with("default-src 'self'"), "{path}: {policy}");
        assert_eq!(response.header("x-content-type-options"), Some("nosniff"));
        assert!(
            response
                .headers
                .iter()
                .all(|(key, _)| !key.starts_with("access-control-")),
            "{path}"
        );
    }
    // The page loads nothing from the network: no web fonts, no CDN.
    for path in ["/app.js", "/app.css", &format!("/case/{case}/")] {
        let text = server.get(path).text();
        assert!(
            !text.contains("http://") && !text.contains("https://") && !text.contains("//fonts."),
            "{path}"
        );
    }
}

#[test]
fn several_cases_get_a_picker_with_escaped_titles() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("ws");
    let first = demo(&workspace, "research");
    let created = investigation(&workspace, &["case", "new", "<b>Second</b> & \"case\""]);
    let second = created["case_id"]
        .as_str()
        .map_or_else(|| created.to_string(), str::to_owned);
    let server = Server::start(&workspace, &[]);
    let home = server.get("/");
    assert_eq!(home.status, 200);
    let text = home.text();
    assert!(text.contains(&format!("href=\"/case/{first}/\"")));
    assert!(
        text.contains("&lt;b&gt;Second&lt;/b&gt; &amp; &quot;case&quot;"),
        "{text}"
    );
    assert!(!text.contains("<b>Second"));
    assert!(text.contains(&second) || second.starts_with('{'), "{text}");
    drop(server);
    // --case opens that case without the picker.
    let server = Server::start(&workspace, &["--case", &first]);
    assert_eq!(
        server.get("/").header("location"),
        Some(format!("/case/{first}/").as_str())
    );
    assert_eq!(
        server
            .get("/case/case_00000000-0000-7000-8000-000000000000/")
            .status,
        404
    );
}

/// Every file of the workspace, by path.
fn tree(root: &Path, skip_cache: bool) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            if skip_cache && relative.starts_with("cache") {
                continue;
            }
            if path.is_dir() {
                pending.push(path);
            } else {
                out.insert(relative, fs::read(&path).unwrap());
            }
        }
    }
    out
}

/// Every server route, then every screen the view names.
fn crawl(server: &Server, case: &str) -> Value {
    for path in [
        "/",
        "/app.css",
        "/app.js",
        "/favicon.ico",
        &format!("/case/{case}/"),
        &format!("/case/{case}"),
    ] {
        let response = server.get(path);
        assert!(
            matches!(response.status, 200 | 204 | 303),
            "{path}: {}",
            response.status
        );
    }
    let view = server.get(&format!("/case/{case}/view.json"));
    assert_eq!(view.status, 200);
    assert!(
        view.header("content-type")
            .unwrap()
            .starts_with("application/json")
    );
    view.json()
}

#[test]
fn every_route_of_two_scenario_cases_returns_its_content_and_writes_nothing() {
    for scenario in ["debug", "choice"] {
        let (_dir, workspace, case, server) = scenario_server(scenario);
        let before = tree(&workspace, true);
        let view = crawl(&server, &case);
        // Reads may fill the disposable verification cache, and nothing else.
        assert_eq!(
            tree(&workspace, true),
            before,
            "{scenario}: a route wrote outside cache/"
        );
        let settled = tree(&workspace, false);
        let again = crawl(&server, &case);
        assert_eq!(
            tree(&workspace, false),
            settled,
            "{scenario}: a second crawl wrote"
        );
        assert_eq!(again["records"], view["records"]);

        let shell = server.get(&format!("/case/{case}/")).text();
        assert!(shell.contains("<script src=\"/app.js\"></script>"));
        assert!(
            view["meta"]["title"]
                .as_str()
                .is_some_and(|title| !title.is_empty())
        );
        assert_eq!(view["meta"]["case"], case.as_str());
        let records = view["records"].as_object().unwrap();
        assert!(records.len() > 20, "{scenario}: {} screens", records.len());
        for (route, record) in records {
            assert!(
                record["title"]
                    .as_str()
                    .is_some_and(|title| !title.is_empty()),
                "{scenario} {route}: no title"
            );
            assert!(
                record["blocks"]
                    .as_array()
                    .is_some_and(|blocks| !blocks.is_empty()),
                "{scenario} {route}: no content"
            );
        }
        let sections = view["sections"].as_object().unwrap();
        for name in [
            "conclusions",
            "explanations",
            "tests",
            "evidence",
            "synopses",
            "reviews",
            "retrospectives",
            "gaps",
            "next",
            "blocked",
            "sources",
        ] {
            let section = &sections[name];
            assert!(
                section["name"].is_string() && section["intro"].is_string(),
                "{scenario} {name}"
            );
        }
        let summary = &view["summary"];
        assert!(
            summary["conclusion"]
                .as_array()
                .is_some_and(|ids| !ids.is_empty()),
            "{scenario}"
        );
        assert!(
            summary["trust"]["rows"]
                .as_array()
                .is_some_and(|rows| !rows.is_empty()),
            "{scenario}"
        );
        assert!(
            summary["open"]
                .as_array()
                .is_some_and(|items| !items.is_empty()),
            "{scenario}"
        );
    }
}

#[test]
fn evidence_reaches_the_page_only_as_json_text() {
    let (_dir, _workspace, case, server) = scenario_server("debug");
    let view = server.get(&format!("/case/{case}/view.json"));
    // JSON with nosniff: a browser never renders an excerpt as a document.
    assert_eq!(
        view.header("content-type"),
        Some("application/json; charset=utf-8")
    );
    assert_eq!(view.header("x-content-type-options"), Some("nosniff"));
    let value = view.json();
    let quoted = value["records"]
        .as_object()
        .unwrap()
        .values()
        .filter(|record| {
            record["excerpt"]["text"].is_string() || record["excerpt"]["lines"].is_array()
        })
        .count();
    assert!(quoted > 0, "the case's observations carry excerpts");
    // The page sets record text with textContent and never parses it as HTML.
    let script = server.get("/app.js").text();
    assert!(
        !script.contains("innerHTML")
            && !script.contains("insertAdjacentHTML")
            && !script.contains("eval(")
    );
}

#[test]
fn sigterm_stops_the_server() {
    let (_dir, _workspace, _case, mut server) = scenario_server("research");
    let pid = server.child.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-TERM", &pid])
            .status()
            .unwrap()
            .success()
    );
    let status = server.child.wait().unwrap();
    assert_eq!(status.signal(), Some(15), "{status:?}");
    assert!(
        TcpStream::connect(("127.0.0.1", server.port)).is_err(),
        "the port is released"
    );
}

// ---- browser smoke test ---------------------------------------------------

/// A Chromium to drive: `INVESTIGATION_TEST_CHROME`, or Playwright's
/// download under the home folder. `None` skips the browser test.
fn chromium() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("INVESTIGATION_TEST_CHROME") {
        return Some(PathBuf::from(path));
    }
    let cache = Path::new(&std::env::var_os("HOME")?).join(".cache/ms-playwright");
    let mut found: Vec<PathBuf> = fs::read_dir(cache)
        .ok()?
        .filter_map(|entry| {
            entry
                .ok()
                .map(|entry| entry.path().join("chrome-linux64/chrome"))
        })
        .filter(|path| path.is_file())
        .collect();
    found.sort();
    found.pop()
}

/// The page's DOM after it has fetched and laid out the view.
fn rendered(chrome: &Path, profile: &Path, url: &str) -> String {
    let output = Command::new(chrome)
        .args([
            "--headless=old",
            "--no-sandbox",
            "--disable-gpu",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-networking",
            "--disable-component-update",
            "--disable-default-apps",
            "--disable-extensions",
            "--disable-sync",
            "--disable-field-trial-config",
            "--disable-client-side-phishing-detection",
            "--metrics-recording-only",
            "--password-store=basic",
            "--use-mock-keychain",
            "--disable-features=OptimizationHints,MediaRouter,Translate,AutofillServerCommunication",
            "--virtual-time-budget=3000",
            "--dump-dom",
        ])
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg(url)
        .stderr(Stdio::null())
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn every_section_and_a_record_of_each_kind_renders_in_a_browser() {
    let Some(chrome) = chromium() else {
        eprintln!(
            "skipped: no Chromium (set INVESTIGATION_TEST_CHROME to run the browser smoke test)"
        );
        return;
    };
    for scenario in ["debug", "choice"] {
        let (dir, workspace, case, server) = scenario_server(scenario);
        let view = server.get(&format!("/case/{case}/view.json")).json();
        let mut routes: Vec<String> = ["summary", "key", "about"].map(str::to_owned).to_vec();
        routes.extend(view["sections"].as_object().unwrap().keys().cloned());
        let mut kinds = std::collections::BTreeSet::new();
        for route in view["records"].as_object().unwrap().keys() {
            if kinds.insert(route.split('-').next().unwrap().to_owned()) {
                routes.push(route.clone());
            }
        }
        drop(server);
        let failures: Vec<String> = std::thread::scope(|scope| {
            let handles: Vec<_> = routes
                .chunks(routes.len().div_ceil(4))
                .enumerate()
                .map(|(n, chunk)| {
                    let profile = dir.path().join(format!("profile-{n}"));
                    let (chrome, workspace) = (&chrome, &workspace);
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .filter_map(|route| {
                                // Each page load spends a one-time token, so each gets its own server.
                                let server = Server::start(workspace, &[]);
                                let url = server.start["url"].as_str().unwrap();
                                let dom = rendered(chrome, &profile, &format!("{url}#{route}"));
                                let ok = dom.contains("<main id=\"view\"")
                                    && dom.contains("<h2")
                                    && !dom.contains("class=\"load-error\"");
                                (!ok).then(|| {
                                    format!("{scenario} #{route}: {}", &dom[..dom.len().min(300)])
                                })
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|handle| handle.join().unwrap())
                .collect()
        });
        assert!(failures.is_empty(), "{failures:#?}");
    }
}
