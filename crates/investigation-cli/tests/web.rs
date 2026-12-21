//! `investigation web` against the binary (ADR 0025): the token and cookie,
//! the Host check, GET only, no writes, every route of two scenario cases,
//! and the live event stream against commits made by another process. The
//! browser tests run when a Chromium is available.

use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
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
        // Writes need an attributed actor; do not depend on the caller's AGENT.
        .env("AGENT", "agent:web-test")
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
    session: std::sync::OnceLock<String>,
}

impl Server {
    fn start(workspace: &Path, extra: &[&str]) -> Self {
        Self::start_web(workspace, extra, &[])
    }

    fn start_web(workspace: &Path, extra: &[&str], options: &[&str]) -> Self {
        let mut child = Command::new(BIN)
            .arg("--workspace")
            .arg(workspace)
            .args(extra)
            .args(["web", "--no-open", "--format", "json"])
            .args(options)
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
            session: std::sync::OnceLock::new(),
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
        "/cases/",
        "/picker.js",
        "/picker.css",
        &format!("/case/{case}/"),
        &format!("/case/{case}/view.json"),
        &format!("/case/{case}/events"),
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
        "/cases/".to_owned(),
        "/picker.js".to_owned(),
        "/picker.css".to_owned(),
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
    for path in [
        "/app.js",
        "/app.css",
        "/picker.js",
        "/picker.css",
        &format!("/case/{case}/"),
    ] {
        let text = server.get(path).text();
        assert!(
            !text.contains("http://") && !text.contains("https://") && !text.contains("//fonts."),
            "{path}"
        );
    }
}

#[test]
fn checkout_without_empty_directories_serves_picker_and_case_without_writes() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("ws");
    let first = demo(&workspace, "research");
    investigation(&workspace, &["case", "new", "Second case"]);
    // Copy only files Git would retain, leaving out disposable and local data.
    let checkout = dir.path().join("checkout");
    fn copy_files(source: &Path, target: &Path) {
        if source.is_dir() {
            for entry in fs::read_dir(source).unwrap() {
                let entry = entry.unwrap();
                copy_files(&entry.path(), &target.join(entry.file_name()));
            }
        } else {
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(source, target).unwrap();
        }
    }
    for name in ["investigation.toml", "state"] {
        copy_files(&workspace.join(name), &checkout.join(name));
    }
    let server = Server::start(&checkout, &["--read-only"]);
    let home = server.get("/");
    assert_eq!(home.status, 200);
    assert!(home.text().contains(&format!("/case/{first}/")));
    assert_eq!(server.get(&format!("/case/{first}/view.json")).status, 200);
    drop(server);
    investigation(&checkout, &["--read-only", "workspace", "check"]);
    for path in [
        "state/events",
        "state/checkpoints",
        "state/staging",
        "state/tmp",
        "cache",
        "local",
        "exports",
    ] {
        assert!(!checkout.join(path).exists(), "created {path}");
    }
}

#[test]
fn several_cases_get_a_picker_with_escaped_titles() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("ws");
    let first = demo(&workspace, "research");
    let created = investigation(&workspace, &["case", "new", "<b>Second</b> & \"case\""]);
    let second = created["created"][0]["id"].as_str().unwrap();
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
    assert!(text.contains(second), "{text}");
    drop(server);
    // --case opens that case without the picker.
    let server = Server::start(&workspace, &["--case", &first]);
    assert_eq!(
        server.get("/").header("location"),
        Some(format!("/case/{first}/").as_str())
    );
    assert_eq!(server.get("/case/case-000000000000/").status, 404);
}

#[test]
fn picker_orders_by_last_change_and_refreshes_changed_rows() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("ws");
    demo(&workspace, "choice");
    let server = Server::start(&workspace, &[]);
    assert_eq!(server.get("/").status, 303);
    let one = server.get("/cases/").text();
    assert!(
        one.contains("Latest decision · Needs review</strong>"),
        "{one}"
    );
    assert!(one.contains("<time datetime=\""), "{one}");
    let make = |title| {
        investigation(&workspace, &["case", "new", title])["created"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let second = make("Request timing");
    let third = make("Throughput");
    let newest_first = server.get("/").text();
    assert!(newest_first.find(&third).unwrap() < newest_first.find(&second).unwrap());
    investigation(
        &workspace,
        &[
            "--case",
            &second,
            "case",
            "close",
            "--outcome",
            "inconclusive",
            "--reason",
            "No more evidence",
            "--retrospective-waived",
            "One-file case",
        ],
    );
    let before = tree(&workspace, true);
    let updated = server.get("/cases/").text();
    assert!(updated.find(&second).unwrap() < updated.find(&third).unwrap());
    assert!(updated.contains(&format!(
        "data-state=\"Closed\"><a href=\"/case/{second}/\""
    )));
    let detail = server.get(&format!("/case/{second}/view.json")).json();
    assert_eq!(detail["meta"]["casePhase"], "Closed");
    assert_eq!(detail["meta"]["caseLifecycle"], "Closed");
    assert!(
        detail["meta"]["caseChanged"]
            .as_str()
            .unwrap()
            .ends_with('Z')
    );
    assert_eq!(updated, server.get("/").text());
    assert_eq!(tree(&workspace, true), before);

    let scoped = Server::start(&workspace, &["--case", &third]);
    assert_eq!(
        scoped.get("/cases/").header("location"),
        Some(format!("/case/{third}/").as_str())
    );
    assert!(
        scoped
            .get(&format!("/case/{third}/"))
            .text()
            .contains("data-single-case")
    );
}

#[test]
fn picker_drops_cached_titles_and_previews_when_the_case_becomes_restricted() {
    use investigation_store::{Store, Workspace};

    let (_dir, workspace, case, server) = scenario_server("choice");
    let open = server.get("/cases/").text();
    assert!(open.contains("Queue architecture choice") && open.contains("Latest decision"));
    let mut store = Store::open(Workspace::open(&workspace).unwrap());
    let id = case.parse().unwrap();
    let replay = store.case(id).unwrap();
    let subject = replay.state.current(id).unwrap().reference();
    let input = serde_json::json!({
        "schema_version":"inv.command.v1", "command_id":"restrict-case",
        "case_id":case, "actor":"agent:web-test", "preconditions":[],
        "operations":[{"op":"classification.raise", "payload":{
            "subject_ref":subject, "level":"restricted", "reason":"Private."}}]
    });
    store.record(&serde_json::to_vec(&input).unwrap()).unwrap();
    let hidden = server.get("/cases/").text();
    assert!(hidden.contains("Title withheld"));
    assert!(!hidden.contains("Queue architecture choice"));
    assert!(!hidden.contains("Latest decision"));
    assert!(!hidden.contains("<time"));
}

#[test]
fn guide_tracks_only_the_verified_head_and_preserves_the_ordinary_picker() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("ws");
    let case = demo(&workspace, "research");
    let brief = investigation(&workspace, &["brief"]);
    let record = &brief["outcomes"][0]["id"];
    assert!(record.is_string());
    let path = dir.path().join("guide.json");
    let guide = serde_json::json!({
        "goal":"Compare <alternatives>",
        "terms":[["A","A & B"]],
        "topics":[{"title":"Is it working?", "context":"An example", "entries":[{
            "case":case, "record":record, "head_hash":brief["snapshot"]["head_hash"],
            "heading":"What changed <here>?",
            "finding_headings":{(record.as_str().unwrap()):"A <small> change"},
            "text":"Editorial <b>claim</b>", "outcome":"Tradeoff", "highlight":true,
            "comparison":{"caption":"Units <per run>", "values":[["A",22],["B",5]]}
        }]}]
    });
    fs::write(&path, guide.to_string()).unwrap();
    let server = Server::start_web(
        &workspace,
        &[],
        &["--reading-guide", path.to_str().unwrap()],
    );
    let original = tree(&workspace, true);
    let home = server.get("/").text();
    assert!(
        home.contains("Editorial &lt;b&gt;claim&lt;/b&gt;"),
        "{home}"
    );
    assert!(home.contains(&format!("/case/{case}/#{}", record.as_str().unwrap())));
    assert!(home.contains("Units &lt;per run&gt;"));
    assert_eq!(home.matches("<meter ").count(), 2);
    let detail = format!("/case/{case}/");
    assert!(server.get(&detail).text().contains("guide-note"));
    assert!(
        !server
            .get(&format!("{detail}view.json"))
            .text()
            .contains("Editorial")
    );
    assert_eq!(tree(&workspace, true), original);
    let extra = investigation(&workspace, &["case", "new", "Another case"]);
    let other = extra["created"][0]["id"].as_str().unwrap();
    let expanded = server.get("/cases/").text();
    assert!(expanded.contains("New or missing from this guide (1)"));
    assert!(expanded.contains(&format!("href=\"/case/{other}/\"")));
    if let Some(chrome) = chromium() {
        let server2 = Server::start_web(
            &workspace,
            &[],
            &["--reading-guide", path.to_str().unwrap()],
        );
        let mut browser = Browser::launch(&chrome, &dir.path().join("guide-profile"), 390, 700);
        browser.open(server2.start["url"].as_str().unwrap());
        let limit = Duration::from_secs(15);
        assert!(browser.wait("!!document.querySelector('.highlight')", limit));
        browser.eval("document.querySelector('.highlight').click()");
        assert!(browser.wait(
            "!!document.querySelector('.story[open] article:target')",
            limit
        ));
        assert_eq!(
            browser.eval("document.documentElement.scrollWidth <= innerWidth"),
            true
        );
        browser.eval("document.querySelector('article a').click()");
        assert!(browser.wait("!!document.querySelector('#app .guide-note')", limit));
        assert_eq!(
            browser.eval("document.querySelector('h1').textContent"),
            "What changed <here>?"
        );
        assert_eq!(
            browser.eval(
                "document.querySelector('.guide-note figure').querySelectorAll('meter').length"
            ),
            2
        );
        assert_eq!(
            browser.eval("document.querySelector('.answer-heading').textContent"),
            "A <small> change"
        );
        assert_eq!(
            browser.eval(
                "document.querySelector('.guide-background').textContent.includes('An example')"
            ),
            true
        );
        // The guide follows its own source. The evidence disclosure on
        // the underlying finding is independent, even on a narrow screen.
        assert_eq!(
            browser.eval("document.querySelector('.guide-credit a').hash"),
            format!("#{record_id}", record_id = record.as_str().unwrap())
        );
        assert_eq!(browser.eval("document.querySelector('.guide-focus .basis').dataset.key !== document.querySelector('.answer .basis').dataset.key"), true);
        browser.eval("document.querySelector('.basis summary').click()");
        assert!(browser.wait(
            "!!document.querySelector('.basis[open] .evidence-label a')",
            limit
        ));
        browser.eval("document.querySelector('.basis .evidence-label a').click()");
        assert!(browser.wait("!!document.querySelector('.record')", limit));
        browser.eval("document.querySelector('button.back').click()");
        assert!(browser.wait("!!document.querySelector('.summary .basis[open]')", limit));
        assert_eq!(browser.eval("document.activeElement === document.querySelector('.guide-focus .basis .evidence-label a')"),true);
        assert_eq!(
            browser.eval("document.querySelector('.answer .basis').open"),
            false
        );
        assert_eq!(
            browser.eval("document.documentElement.scrollWidth <= innerWidth"),
            true
        );
        browser.eval("document.querySelector('.answer .inspect').click()");
        assert!(browser.wait("!!document.querySelector('.record .contents')", limit));
        browser.eval("document.querySelector('.contents summary').click(); document.querySelector('.contents li:nth-child(3) button').click()");
        assert_eq!(
            browser.eval(
                "document.querySelector('.contents li:nth-child(3)').getAttribute('aria-current')"
            ),
            "location"
        );
        browser.eval("document.querySelector('.contents > button').click()");
        assert_eq!(
            browser.eval(
                "document.querySelector('.contents li:nth-child(2)').getAttribute('aria-current')"
            ),
            "location"
        );
        browser.eval("document.querySelector('button.back').click()");
        assert!(browser.wait("!!document.querySelector('.summary .basis[open]')", limit));
        browser.eval("document.querySelector('.guide-note a').click()");
        assert!(browser.wait(
            "!!document.querySelector('.story[open] article:target')",
            limit
        ));
    }
    investigation(
        &workspace,
        &["--case", &case, "note", "add", "An intervening observation"],
    );
    let updated = server.get("/cases/").text();
    assert!(!updated.contains("Editorial"));
    assert!(updated.contains("No guide entries") && updated.contains(&case));
    assert!(!server.get(&detail).text().contains("guide-note"));

    // A guide replacement alone must invalidate the cached citation check.
    let mut revised = guide.clone();
    let entry = &mut revised["topics"][0]["entries"][0];
    entry["head_hash"] =
        investigation(&workspace, &["--case", &case, "brief"])["snapshot"]["head_hash"].clone();
    entry["text"] = serde_json::json!("Updated explanation");
    let save = |value: &serde_json::Value| {
        let tmp = dir.path().join("replacement");
        fs::write(&tmp, value.to_string()).unwrap();
        fs::rename(tmp, &path).unwrap();
    };
    save(&revised);
    assert!(server.get("/cases/").text().contains("Updated explanation"));
    assert!(server.get(&detail).text().contains("Updated explanation"));
    revised["topics"][0]["entries"][0]["record"] = serde_json::json!(other);
    save(&revised);
    assert!(!server.get("/cases/").text().contains("Updated explanation"));
    fs::write(&path, "{").unwrap();
    assert!(server.get("/cases/").text().contains(&case));
    assert!(!server.get(&detail).text().contains("guide-note"));
}

#[test]
fn picker_preserves_filter_and_place_when_returning_to_the_list() {
    let Some(chrome) = chromium() else {
        eprintln!("skipped: no Chromium");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("ws");
    demo(&workspace, "research");
    for i in 0..10 {
        investigation(
            &workspace,
            &[
                "case",
                "new",
                &format!("When does telemetry take longer? (bn-work{i})"),
            ],
        );
    }
    let server = Server::start(&workspace, &[]);
    let mut browser = Browser::launch(&chrome, &dir.path().join("profile"), 390, 640);
    browser.open(server.start["url"].as_str().unwrap());
    let ready = "document.querySelector('#count')?.textContent.length > 0";
    let limit = Duration::from_secs(15);
    assert!(browser.wait(ready, limit));
    assert_eq!(
        browser.eval("document.documentElement.scrollWidth <= innerWidth"),
        true
    );
    assert_eq!(browser.eval("[...document.querySelectorAll('#picker time')].every(t => t.textContent.includes('Last change: ') && t.getAttribute('aria-label').includes(t.dateTime))"), true);
    let count = "document.querySelectorAll('#picker li:not([hidden])').length";
    browser.eval("const search = document.querySelector('#find'); const filter = document.querySelector('#state'); const find = q => { search.value = q; search.dispatchEvent(new Event('input')); }; find('TELEMETRY bn-work8')");
    assert_eq!(browser.eval(count), 1);
    browser.eval("find(document.querySelector('#picker li:not([hidden]) code').textContent)");
    assert_eq!(browser.eval(count), 1);
    browser.eval(
        "find('telemetry'); filter.value = 'Closed'; filter.dispatchEvent(new Event('change'))",
    );
    assert_eq!(browser.eval(count), 0);
    assert_eq!(
        browser.eval("!document.querySelector('#empty').hidden"),
        true
    );
    browser.eval("document.querySelector('#reset').click()");
    assert_eq!(browser.eval(count), 11);
    // Filtering by lifecycle still includes all active research cases.
    browser.eval("filter.value = 'Active'; find('telemetry')");
    assert_eq!(browser.eval(count), 10);
    browser.eval("filter.value = 'Research'; find('telemetry'); const target = document.querySelectorAll('li:not([hidden]) a')[5]; target.scrollIntoView({block:'center'})");
    let y = browser.eval("window.scrollY");
    assert!(y.as_f64().unwrap() > 0.0);
    browser.eval("target.click()");
    assert!(browser.wait("location.pathname.startsWith('/case/')", limit));
    browser.eval("history.back()");
    assert!(browser.wait(ready, limit));
    assert_eq!(browser.eval(count), 10);
    assert_eq!(browser.eval("window.scrollY"), y);
    browser.eval("document.activeElement.click()");
    assert!(browser.wait("location.pathname.startsWith('/case/')", limit));
    browser.open(&format!("http://{}/cases/", server.host()));
    assert!(browser.wait(ready, limit));
    assert_eq!(browser.eval(count), 10);
    assert_eq!(
        browser.eval("document.querySelector('#state').value"),
        "Research"
    );
    assert_eq!(
        browser.eval("document.querySelector('#find').value"),
        "telemetry"
    );
    assert_eq!(browser.eval("window.scrollY"), y);
    assert_eq!(browser.eval("document.activeElement.tagName"), "A");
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

// ---- live updates ----------------------------------------------------------

/// One open event stream, read as the page's EventSource reads it.
struct Events {
    reader: BufReader<TcpStream>,
    /// Comment lines (heartbeats) seen so far.
    comments: usize,
}

impl Events {
    fn open(server: &Server, case: &str) -> Self {
        let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        write!(
            stream,
            "GET /case/{case}/events HTTP/1.1\r\nHost: {}\r\nCookie: {}\r\nAccept: text/event-stream\r\n\r\n",
            server.host(),
            server.cookie()
        )
        .unwrap();
        let mut reader = BufReader::new(stream);
        let mut head = String::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" || line.is_empty() {
                break;
            }
            head.push_str(&line);
        }
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        assert!(
            head.to_ascii_lowercase()
                .contains("content-type: text/event-stream"),
            "{head}"
        );
        assert!(head.contains("Content-Security-Policy: default-src 'self'"));
        assert!(!head.to_ascii_lowercase().contains("content-length"));
        Self {
            reader,
            comments: 0,
        }
    }

    /// The next `changed` event's data within `timeout`, or `None`. Panics
    /// if the stream ends.
    fn changed(&mut self, timeout: Duration) -> Option<Value> {
        let deadline = Instant::now() + timeout;
        let mut event = String::new();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            self.reader.get_ref().set_read_timeout(Some(left)).unwrap();
            let mut line = String::new();
            match self.reader.read_line(&mut line) {
                Ok(0) => panic!("the event stream ended"),
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return None;
                }
                Err(error) => panic!("{error}"),
            }
            let line = line.trim_end_matches('\n');
            if line.starts_with(':') {
                self.comments += 1;
            } else if let Some(name) = line.strip_prefix("event: ") {
                event = name.to_owned();
            } else if let Some(data) = line.strip_prefix("data: ")
                && event == "changed"
            {
                return Some(serde_json::from_str(data).unwrap());
            }
        }
    }

    /// Every `changed` event until the stream is quiet for `quiet`.
    fn drain(&mut self, quiet: Duration) -> Vec<Value> {
        std::iter::from_fn(|| self.changed(quiet)).collect()
    }
}

/// The case's last event sequence, from its journal directory.
fn head(workspace: &Path, case: &str) -> u64 {
    fs::read_dir(workspace.join("state/cases").join(case).join("events"))
        .unwrap()
        .filter_map(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_str()?
                .strip_suffix(".json")?
                .parse()
                .ok()
        })
        .max()
        .unwrap()
}

/// Whether the one-minute load average exceeds the cores, so wall-clock bounds measure the
/// machine rather than the code. Where the load cannot be read, the machine is not
/// oversubscribed and the bounds hold.
fn oversubscribed() -> bool {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|text| text.split_whitespace().next()?.parse::<f64>().ok())
        .is_some_and(|load| load > cores)
}

/// A note committed by another process, and how long the commit took.
fn note(workspace: &Path, text: &str) -> Duration {
    let at = Instant::now();
    investigation(workspace, &["note", "add", text]);
    at.elapsed()
}

#[test]
fn a_commit_by_another_process_reaches_a_stream_older_than_the_read_timeout_within_2_s() {
    let (_dir, workspace, case, server) = scenario_server("research");
    let mut events = Events::open(&server, &case);
    let first = events
        .changed(Duration::from_secs(60))
        .expect("the current version first");
    assert_eq!(first["version"], 1);
    assert_eq!(first["head"], head(&workspace, &case));
    // Longer than the 10 s read timeout a short request gets: the stream reads nothing.
    std::thread::sleep(Duration::from_secs(11));
    assert!(
        events.changed(Duration::from_millis(10)).is_none(),
        "no change, no event"
    );
    // Timed from the end of the commit, not the start of the CLI process: spawning and committing
    // under a loaded machine is not the latency under test (bn-1bnq). The event may arrive while
    // the process is still exiting, so the latency saturates at zero.
    let at = Instant::now();
    let commit = note(&workspace, "A commit while the viewer follows the case");
    let changed = events
        .changed(Duration::from_secs(10))
        .expect("a changed event");
    let took = at.elapsed().saturating_sub(commit);
    eprintln!("commit took {commit:?}; commit to changed event: {took:?}");
    // The server rebuilds the view before it sends the event, so on an oversubscribed machine the
    // rebuild itself can pass 2 s (2.2 s at load 120 on 64 cores, bn-1bnq). The bound holds
    // wherever the machine has a core to spare; the event must arrive within 10 s regardless.
    if oversubscribed() {
        eprintln!("load exceeds the cores: the 2 s bound is reported, not asserted");
    } else {
        assert!(
            took < Duration::from_secs(2),
            "{took:?} after a {commit:?} commit"
        );
    }
    assert_eq!(changed["version"], 2);
    assert_eq!(changed["head"], head(&workspace, &case));
    // view.json serves that version.
    let view = server.get(&format!("/case/{case}/view.json"));
    assert_eq!(view.header("x-view-version"), Some("2"));
    assert_eq!(
        view.header("x-view-head").map(str::to_owned),
        Some(head(&workspace, &case).to_string())
    );
    assert_eq!(view.json()["meta"]["sequence"], changed["head"]);
}

#[test]
fn a_burst_of_commits_costs_a_few_rebuilds() {
    let (_dir, workspace, case, server) = scenario_server("research");
    let mut events = Events::open(&server, &case);
    let first = events.changed(Duration::from_secs(60)).unwrap();
    let at = Instant::now();
    for n in 0..10 {
        note(&workspace, &format!("Burst note {n}"));
    }
    let burst = at.elapsed();
    let seen = events.drain(Duration::from_secs(3));
    let last = seen.last().expect("at least one changed event");
    let rebuilds = last["version"].as_u64().unwrap() - first["version"].as_u64().unwrap();
    eprintln!(
        "10 commits in {burst:?}: {rebuilds} rebuilds, {} events",
        seen.len()
    );
    // One rebuild per second at most, plus the one after the burst. The count follows the burst's
    // duration, so a burst stretched by an oversubscribed machine (59 s at load 100+, 58
    // rebuilds, bn-3pv4) measures the machine, not the code: there the bound is reported, not
    // asserted, as in bn-1bnq. At least one rebuild, and a last build that saw every commit,
    // hold regardless.
    let bound = burst.as_secs() + 2;
    assert!(
        rebuilds >= 1,
        "{rebuilds} rebuilds for 10 commits in {burst:?}"
    );
    if oversubscribed() {
        eprintln!("load exceeds the cores: the rebuild bound is reported, not asserted");
    } else {
        assert!(
            rebuilds <= bound && rebuilds <= 4,
            "{rebuilds} rebuilds for 10 commits in {burst:?}"
        );
    }
    assert_eq!(
        last["head"],
        head(&workspace, &case),
        "the last build saw every commit"
    );
}

#[test]
fn a_viewer_that_follows_the_case_does_not_delay_a_commit_beyond_one_read() {
    let (_dir, workspace, case, server) = scenario_server("research");
    let commits = |label: &str| {
        let mut times: Vec<Duration> = (0..6)
            .map(|n| {
                let took = note(&workspace, &format!("{label} {n}"));
                // Let the viewer rebuild between commits, as an agent's pace does.
                std::thread::sleep(Duration::from_millis(700));
                took
            })
            .collect();
        times.sort();
        times
    };
    let alone = commits("Alone");
    // One read of the case, as the viewer makes it after a commit.
    let read = {
        let at = Instant::now();
        assert_eq!(server.get(&format!("/case/{case}/view.json")).status, 200);
        at.elapsed()
    };
    let mut events = Events::open(&server, &case);
    events.changed(Duration::from_secs(60)).unwrap();
    // A page that follows the case and a second one that polls the view.
    let stop = std::sync::atomic::AtomicBool::new(false);
    let followed = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                assert_eq!(server.get(&format!("/case/{case}/view.json")).status, 200);
                std::thread::sleep(Duration::from_millis(200));
            }
        });
        let times = commits("Followed");
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        times
    });
    let rebuilds = events.drain(Duration::from_secs(2)).len();
    eprintln!(
        "commit alone {alone:?}; one read {read:?}; commit with a viewer {followed:?}; {rebuilds} rebuilds"
    );
    assert!(rebuilds >= 1, "the viewer rebuilt while it followed");
    let worst = *followed.last().unwrap();
    let bound = *alone.last().unwrap() + read + Duration::from_millis(500);
    assert!(
        worst <= bound,
        "a commit took {worst:?} with a viewer; alone at most {:?}, one read {read:?}",
        alone.last().unwrap()
    );
}

#[test]
fn sigterm_ends_an_open_stream_cleanly() {
    let (_dir, _workspace, case, mut server) = scenario_server("research");
    let mut events = Events::open(&server, &case);
    events.changed(Duration::from_secs(60)).unwrap();
    let pid = server.child.id().to_string();
    assert!(sigterm(&pid).status().unwrap().success());
    server.child.wait().unwrap();
    // An orderly end of stream (FIN), not a reset: the page sees it end and retries.
    events
        .reader
        .get_ref()
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut rest = Vec::new();
    events
        .reader
        .read_to_end(&mut rest)
        .expect("an end of stream, not a reset");
    // Only the blank line that ended the last event was left unread.
    assert!(rest.iter().all(u8::is_ascii_whitespace), "{rest:?}");
}

#[test]
fn sigterm_stops_the_server() {
    let (_dir, _workspace, _case, mut server) = scenario_server("research");
    let pid = server.child.id().to_string();
    assert!(sigterm(&pid).status().unwrap().success());
    let status = server.child.wait().unwrap();
    assert_eq!(status.signal(), Some(15), "{status:?}");
    assert!(
        TcpStream::connect(("127.0.0.1", server.port)).is_err(),
        "the port is released"
    );
}

// ---- browser tests ---------------------------------------------------------
//
// The page holds an event stream open, so `--dump-dom` (which waits for the
// network to settle) never finishes. The tests drive the browser through
// the DevTools protocol instead, over a minimal WebSocket client.

use crate::support::browser;
use browser::{Browser, chromium};

/// The page has laid out a screen, or said it could not.
const LAID_OUT: &str =
    "document.querySelector('main#view h2') || document.querySelector('.load-error')";

#[test]
fn every_section_and_a_record_of_each_kind_renders_in_a_browser() {
    let Some(chrome) = chromium() else {
        eprintln!("skipped: no Chromium (set INVESTIGATION_TEST_CHROME to run the browser tests)");
        return;
    };
    for scenario in ["debug", "choice"] {
        let (dir, workspace, case, server) = scenario_server(scenario);
        let view = server.get(&format!("/case/{case}/view.json")).json();
        let mut routes: Vec<String> = ["summary", "key", "about", "report"]
            .map(str::to_owned)
            .to_vec();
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
                        // The token works once: one browser spends it, then moves between screens.
                        let server = Server::start(workspace, &[]);
                        let mut browser = Browser::launch(chrome, &profile, 1280, 900);
                        let url = server.start["url"].as_str().unwrap();
                        chunk
                            .iter()
                            .enumerate()
                            .filter_map(|(i, route)| {
                                if i == 0 {
                                    browser.open(&format!("{url}#{route}"));
                                } else {
                                    browser.eval(&format!(
                                        "location.hash = {}",
                                        Value::from(route.as_str())
                                    ));
                                }
                                let at = Value::from(format!("#{route}"));
                                let ready = browser.wait(
                                    &format!("location.hash === {at} && ({LAID_OUT})"),
                                    Duration::from_secs(30),
                                );
                                let dom = browser.eval("document.documentElement.outerHTML");
                                let dom = dom.as_str().unwrap_or_default();
                                let ok = ready
                                    && dom.contains("<main id=\"view\"")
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

#[test]
fn paired_passages_keep_the_source_and_expand_to_both_exact_quotes() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("ws");
    let source = workspace.join("pairs.log");
    let case = demo(&workspace, "debug");
    let first = "# same input\nbase 1 102 200\nvariant 1 100 216";
    let second = "base 2 108 201\nvariant 2 97 192";
    fs::write(&source, format!("{first}\nother output\n{second}\n")).unwrap();
    let added = investigation(&workspace, &["source", "add", source.to_str().unwrap()]);
    let created = |receipt: &Value, kind: &str| {
        receipt["created"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|r| r["id"].as_str())
            .find(|id| id.starts_with(kind))
            .unwrap()
            .to_owned()
    };
    let src = created(&added, "src-");
    let obs = created(
        &investigation(
            &workspace,
            &[
                "observation",
                "add",
                "Two pairs of readings.",
                "--source",
                &src,
                "--lines",
                "1-3",
                "--lines",
                "5-6",
                "--caveat",
                "The host was busy.",
            ],
        ),
        "obs-",
    );
    let server = Server::start(&workspace, &[]);
    let view = server.get(&format!("/case/{case}/view.json")).json();
    let record = &view["records"][&obs];
    assert_eq!(record["pairs"]["rows"][3][1][1]["v"], "192", "{record}");
    assert_eq!(record["pairs"]["changes"]["rows"][0][1][0]["v"], "−1.96%");
    assert_eq!(record["pairs"]["changes"]["rows"][0][1][1]["v"], "+8.00%");
    assert_eq!(record["excerpt"]["src"], src);
    assert_eq!(record["excerpt"]["more"][0]["where"], "lines 5–6");
    drop(server);
    let Some(chrome) = chromium() else {
        eprintln!("Chromium unavailable, checked the paired view model only");
        return;
    };
    let server = Server::start(&workspace, &[]);
    let mut browser = Browser::launch(&chrome, &dir.path().join("profile"), 390, 844);
    browser.open(&format!("{}#{obs}", server.start["url"].as_str().unwrap()));
    assert!(browser.wait(LAID_OUT, Duration::from_secs(30)));
    let dom = browser.eval(
        r#"(() => {
        const group = document.querySelector('#view .passages');
        const folded = group.querySelector('details.passage-text:not(.compare-pairs)');
        const comparison = group.querySelector('.compare-pairs');
        const closed = !folded.open;
        comparison.querySelector('summary').click();
        folded.querySelector('summary').click();
        return { closed, open: folded.open, source: group.querySelector('a').hash,
            rows: group.querySelector('table.readings').tBodies[0].rows.length,
            meters: comparison.open && comparison.querySelectorAll('meter').length,
            changes: comparison.innerText,
            excerpts: Array.from(folded.querySelectorAll('pre'), x => x.textContent.trim()),
            withinPage: document.documentElement.scrollWidth <= innerWidth };
    })()"#,
    );
    assert_eq!(dom["closed"], true, "{dom}");
    assert_eq!(dom["open"], true);
    assert_eq!(dom["source"], format!("#{src}"));
    assert_eq!(dom["rows"], 4);
    assert_eq!(dom["meters"], 4);
    assert!(dom["changes"].as_str().unwrap().contains("−1.96%"));
    assert_eq!(dom["excerpts"], serde_json::json!([first, second]));
    assert_eq!(dom["withinPage"], true);
}

#[test]
fn a_live_update_keeps_the_screen_the_scroll_and_open_disclosures() {
    let Some(chrome) = chromium() else {
        eprintln!("skipped: no Chromium (set INVESTIGATION_TEST_CHROME to run the browser tests)");
        return;
    };
    let (dir, workspace, case, server) = scenario_server("debug");
    let view = server.get(&format!("/case/{case}/view.json")).json();
    let route = view["records"]
        .as_object()
        .unwrap()
        .keys()
        .find(|route| route.starts_with("obs-"))
        .unwrap()
        .clone();
    // A short window, so the record screen scrolls.
    let mut browser = Browser::launch(&chrome, &dir.path().join("profile"), 900, 420);
    // The test's own GET spent the token: the browser gets a second server.
    drop(server);
    let server = Server::start(&workspace, &[]);
    let url = server.start["url"].as_str().unwrap().to_owned();
    browser.open(&format!("{url}#{route}"));
    assert!(browser.wait(LAID_OUT, Duration::from_secs(60)));
    assert!(browser.wait(
        "document.getElementById('app').getAttribute('data-version') === '1' && document.getElementById('live').dataset.state === 'live'",
        Duration::from_secs(10)
    ));
    // Open the record's "ID and commands" and scroll to it.
    let before = browser.eval(
        "(() => { const d = document.querySelector('#view details.ids'); d.open = true; d.scrollIntoView(); \
         return { y: Math.round(scrollY), heading: document.querySelector('#view h2').textContent }; })()",
    );
    assert!(
        before["y"].as_u64().unwrap() > 0,
        "the screen scrolls: {before}"
    );
    let at = Instant::now();
    note(&workspace, "A note while the page is open");
    assert!(
        browser.wait(
            "document.getElementById('app').getAttribute('data-version') === '2'",
            Duration::from_secs(10)
        ),
        "the page did not update"
    );
    eprintln!("commit to re-rendered page: {:?}", at.elapsed());
    let after = browser.eval(
        "({ y: Math.round(scrollY), hash: location.hash, heading: document.querySelector('#view h2').textContent, \
           open: document.querySelector('#view details.ids').open, live: document.getElementById('live').textContent })",
    );
    assert_eq!(after["hash"], format!("#{route}"), "{after}");
    assert_eq!(after["heading"], before["heading"], "{after}");
    assert_eq!(after["y"], before["y"], "{after}");
    assert_eq!(after["open"], true, "{after}");
    assert!(after["live"].as_str().unwrap().contains("Live"), "{after}");
    // Without the server, the page says it is disconnected and greys what it shows.
    drop(server);
    assert!(
        browser.wait(
            "document.getElementById('live').dataset.state !== 'live' && !document.getElementById('stale-banner').hidden \
             && document.body.classList.contains('is-stale')",
            Duration::from_secs(10)
        ),
        "no disconnected state"
    );
    let live = browser.eval("document.getElementById('live').textContent");
    assert!(live.as_str().unwrap().contains("Disconnected"), "{live}");
}

#[test]
fn reader_keeps_record_routes_and_restores_history_position() {
    let Some(chrome) = chromium() else {
        eprintln!("skipped: set INVESTIGATION_TEST_CHROME to run the browser tests");
        return;
    };
    let (dir, workspace, _, server) = scenario_server("debug");
    drop(server);
    let server = Server::start(&workspace, &[]);
    let mut page = Browser::launch(&chrome, &dir.path().join("profile"), 390, 844);
    let timeout = Duration::from_secs(20);
    page.open(server.start["url"].as_str().unwrap());
    assert!(page.wait("document.querySelector('main .summary')", timeout));
    assert_eq!(
        page.eval(
            "Array.from(document.querySelectorAll('nav.side a'), a => a.firstChild.textContent)"
        ),
        serde_json::json!(["Overview", "Findings", "Evidence", "History", "Records"])
    );
    assert_eq!(page.eval("document.querySelector('.journal').textContent.includes('Last change: ') && !document.querySelector('.live').textContent.includes('updated')"), true);
    assert_eq!(
        page.eval("document.documentElement.scrollWidth <= innerWidth"),
        true
    );
    page.eval("document.querySelector('[data-section=records]').click()");
    assert!(page.wait(
        "document.querySelector('.directory a[href=\"#tests\"]')",
        timeout
    ));
    page.eval("document.querySelector('[data-section=history]').click()");
    assert!(page.wait("document.querySelector('.history li a')", timeout));
    let y = page.eval("(() => {const a = document.querySelector('.history li:last-child a'); a.scrollIntoView(); const y=scrollY; a.click(); return y;})()");
    assert!(y.as_f64().unwrap() > 0.0);
    assert!(page.wait("document.querySelector('.record')", timeout));
    page.eval("document.querySelector('button.back').click()");
    assert!(page.wait(
        &format!("document.querySelector('.history') && scrollY === {y}"),
        timeout
    ));
    page.eval("document.querySelector('[data-section=overview]').click()");
    assert!(page.wait("document.querySelector('main .summary')", timeout));
}

#[test]
fn single_conclusion_keeps_its_exact_words_and_limit_in_the_narrow_overview() {
    let Some(chrome) = chromium() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("ws");
    let log = dir.path().join("timing.txt");
    fs::write(
        &log,
        "slow   trial +0.350%  control +0.001%\nfast   trial -1.690%  control +0.000%\n",
    )
    .unwrap();
    let question = "Can we remove work in the common path without letting a less common path cost more than 0.3% extra instructions over the baseline?";
    let started = investigation(
        &workspace,
        &["start", question, "--attach", log.to_str().unwrap()],
    );
    let src = started["created"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["client_ref"] == "source:0")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    let observation = investigation(
        &workspace,
        &[
            "observation",
            "add",
            "The increase is 0.35%.",
            "--source",
            src,
            "--lines",
            "1-2",
        ],
    );
    let obs = observation["created"][0]["id"].as_str().unwrap();
    let old = investigation(
        &workspace,
        &[
            "conclusion",
            "add",
            "Proceed with the change.",
            "--scope",
            "Old run",
            "--support",
            obs,
            "--caveat",
            "Early reading",
        ],
    );
    let claim = "Wait for another run. This change misses the target. ".to_owned()
        + &"The run took 3.14 seconds. ".repeat(12)
        + "The difference is small.";
    let current = investigation(
        &workspace,
        &[
            "conclusion",
            "add",
            &claim,
            "--scope",
            "Same machine",
            "--support",
            observation["created"][0]["id"].as_str().unwrap(),
            "--caveat",
            "A single run",
            "--caveat",
            "Only two workloads",
            "--significance",
            "Leave the fast path alone.",
            "--would-change",
            "A rerun under the limit.",
        ],
    );
    investigation(
        &workspace,
        &[
            "conclusion",
            "supersede",
            old["created"][0]["id"].as_str().unwrap(),
            "--by",
            current["created"][0]["id"].as_str().unwrap(),
            "--reason",
            "The control missed a regression.",
            "--evidence",
            obs,
        ],
    );
    let server = Server::start(&workspace, &[]);
    let mut browser = Browser::launch(&chrome, &dir.path().join("profile"), 390, 844);
    browser.open(server.start["url"].as_str().unwrap());
    assert!(browser.wait(LAID_OUT, Duration::from_secs(30)));
    assert_eq!(
        browser.eval("document.querySelector('h1').textContent"),
        question
    );
    assert_eq!(
        browser.eval("document.querySelector('.solo .big').textContent"),
        claim
    );
    assert_eq!(
        browser.eval("document.querySelector('.opening').textContent"),
        "Wait for another run."
    );
    assert_eq!(
        browser.eval(
            "document.querySelector('.solo .big + .but').textContent.includes('A single run')"
        ),
        true
    );
    assert_eq!(
        browser.eval("document.documentElement.scrollWidth <= innerWidth"),
        true
    );
    for (selector, expected) in [
        (".solo .reconsider", "A rerun under the limit."),
        (".solo .meaning", "Leave the fast path alone."),
        (".solo .other-limits", "Only two workloads"),
        (".solo .history-trail", "Proceed with the change."),
        (".solo .history-trail", "The control missed a regression."),
        (".solo .case-scope", "Same machine"),
        (".solo .changes", "-1.690%"),
    ] {
        assert_eq!(
            browser.eval(&format!(
                "document.querySelector('{selector}')?.textContent.includes('{expected}')"
            )),
            true,
            "{selector}"
        );
    }
    assert_eq!(
        browser.eval("document.querySelector('.changes tbody a').hash"),
        format!("#{obs}")
    );
    assert_eq!(
        browser.eval("document.querySelectorAll('.solo .changes .track').length"),
        4
    );
    browser.eval("document.querySelector('.solo .basis summary').click()");
    assert_eq!(
        browser.eval("!!document.querySelector('.solo .basis[open] .evidence-label a')"),
        true
    );
}

#[test]
fn multi_finding_overview_follows_review_and_compares_visible_visits() {
    let Some(chrome) = chromium() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("ws");
    let log = dir.path().join("sample.txt");
    fs::write(&log, "The cache skipped two reads.\n").unwrap();
    let started = investigation(
        &workspace,
        &[
            "start",
            "Which reads can we skip?",
            "--attach",
            log.to_str().unwrap(),
        ],
    );
    let src = started["created"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["client_ref"] == "source:0")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    let observation = investigation(
        &workspace,
        &[
            "observation",
            "add",
            "Two reads skipped.",
            "--source",
            src,
            "--lines",
            "1",
        ],
    );
    let obs = observation["created"][0]["id"].as_str().unwrap();
    let finding = |text: &str| {
        investigation(
            &workspace,
            &[
                "conclusion",
                "add",
                text,
                "--scope",
                "Measured sample",
                "--support",
                obs,
                "--caveat",
                "Only one run.",
            ],
        )["created"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let lead = "A cache hit saved two reads when the same file was opened again on the same machine during the measured run.";
    let claim = format!("{lead} {}", "Measured on this build. ".repeat(10));
    let first = finding(&claim);
    finding("The cache may help on other builds.");
    investigation(&workspace, &["question", "add", "Can it work offline?"]);
    let server = Server::start(&workspace, &[]);
    let mut browser = Browser::launch(&chrome, &dir.path().join("profile"), 390, 720);
    let limit = Duration::from_secs(15);
    browser.open(server.start["url"].as_str().unwrap());
    assert!(browser.wait(
        "document.querySelectorAll('.digest .finding').length === 2 && localStorage.length",
        limit
    ));
    assert_eq!(
        browser.eval("!!document.querySelector('.since-visit, .finding[open], #g-what-we-know')"),
        false
    );
    assert_eq!(
        browser.eval("document.querySelector('.pending-questions summary').textContent"),
        "1 open question"
    );
    assert_eq!(
        browser.eval("JSON.stringify(localStorage).includes('cache')"),
        false
    );
    assert_eq!(
        browser.eval("document.querySelector('.finding .preview').textContent"),
        format!("{lead} …")
    );
    browser.eval("document.querySelector('.finding summary').click()");
    assert_eq!(
        browser.eval("document.querySelector('.finding[open] .big').textContent"),
        claim
    );
    assert_eq!(
        browser.eval("!!document.querySelector('.finding[open] .basis[open] .evidence-label a')"),
        true
    );
    browser.eval("location.hash='history'");
    assert!(browser.wait("!document.querySelector('.digest')", limit));
    investigation(&workspace, &["conclusion", "request-review", &first]);
    let review = investigation(
        &workspace,
        &[
            "review",
            "submit",
            &first,
            "--verdict",
            "supports",
            "--method",
            "Read both counts",
            "--isolation",
            "same_session_self_review",
        ],
    );
    investigation(
        &workspace,
        &[
            "conclusion",
            "validate",
            &first,
            "--review",
            review["created"][0]["id"].as_str().unwrap(),
        ],
    );
    browser.eval("history.replaceState({}, '', location.pathname);location.reload()");
    assert!(browser.wait(
        "document.querySelector('#g-what-we-know') && document.querySelector('.since-visit a')",
        limit
    ));
    assert_eq!(
        browser.eval("document.querySelector('.since-visit a').hash"),
        format!("#{first}")
    );
    assert_eq!(
        browser.eval("document.querySelector('.since-visit strong').textContent.trim()"),
        "Finding validated ·"
    );
    assert_eq!(
        browser.eval("document.querySelectorAll('#g-what-we-know + ul .finding').length"),
        1
    );
    assert_eq!(browser.eval("document.querySelector('.finding-index button:last-child').click();document.activeElement.id"),"g-still-being-tested");
    browser.eval("document.querySelector('.finding summary').click()");
    // Simulate the tab being in the background while a new result arrives.
    browser.eval("Object.defineProperty(document,'visibilityState',{configurable:true, value:'hidden'}); true");
    browser.eval("window.priorVisit = JSON.stringify(localStorage); true");
    finding("Cold starts remain unmeasured.");
    assert!(browser.wait(
        "document.querySelectorAll('.digest .finding').length === 3",
        limit
    ));
    assert_eq!(
        browser.eval("JSON.stringify(localStorage) === priorVisit"),
        true
    );
    browser.eval("delete document.visibilityState; document.dispatchEvent(new Event('visibilitychange')); true");
    assert!(browser.wait("JSON.stringify(localStorage) !== priorVisit", limit));
    assert_eq!(
        browser.eval("document.querySelectorAll('.since-visit').length"),
        1
    );
    assert_eq!(
        browser.eval("document.querySelectorAll('.contents li button').length >= 4"),
        true
    );
    assert_eq!(
        browser.eval("document.querySelectorAll('.since-visit a').length"),
        2
    );
    assert_eq!(
        browser.eval("document.querySelector('.finding[open] .big').textContent"),
        claim
    );
    assert_eq!(
        browser.eval("document.documentElement.scrollWidth <= innerWidth"),
        true
    );
}

/// `kill -TERM PID` with the shell's builtin, so the test needs no `kill` on
/// PATH (the Milestone B proof runs tests with python3 and openssl only).
fn sigterm(pid: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "kill -TERM \"$1\"", "sigterm", pid]);
    command
}
