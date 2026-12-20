mod a2a;
mod active;
mod auth;
mod commerce;
mod discovery;
mod dns;
mod poppy;
mod report;
mod search;
mod spec;

use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    Url, Version,
    blocking::{Client, RequestBuilder},
    header::{ACCEPT, HeaderMap},
    redirect::Policy,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{io::Read, time::Duration};

const LIMIT: u64 = 4_000_000;
const DISCOVERY: [&str; 10] = [
    "/robots.txt",
    "/sitemap.xml",
    "/llms.txt",
    "/llms-full.txt",
    "/.well-known/search?q=about",
    "/.well-known/agent-readiness.json",
    "/.well-known/api-catalog",
    "/.well-known/ai-catalog.json",
    "/.well-known/mcp/server-card.json",
    "/.well-known/agent-skills/index.json",
];
struct Audit {
    base: Url,
    client: Client,
}
struct Reply {
    status: u16,
    version: Version,
    headers: HeaderMap,
    body: Vec<u8>,
}
impl Reply {
    fn header(&self, k: &str) -> &str {
        self.headers
            .get(k)
            .and_then(|h| h.to_str().ok())
            .unwrap_or_default()
    }
    fn mime(&self) -> &str {
        self.header("content-type")
    }
    fn text(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.body)
    }
    fn html(&self) -> bool {
        let t = self.text();
        let start = t
            .trim_start()
            .chars()
            .take(10)
            .collect::<String>()
            .to_ascii_lowercase();
        start.starts_with("<html") || start.starts_with("<!doctype")
    }
    /// An optional JSON document. Any status but 200, an HTML page or a body that is not
    /// JSON means it is not there. Only a 200 that claims JSON, by its type or its first
    /// character, and does not parse is an error.
    fn document(&self) -> Result<Option<Value>> {
        if self.status != 200 || self.html() {
            return Ok(None);
        }
        match serde_json::from_slice(&self.body) {
            Ok(v) => Ok(Some(v)),
            Err(e) if self.claims_json() => bail!("invalid JSON: {e}"),
            Err(_) => Ok(None),
        }
    }
    fn varies_by_accept(&self) -> bool {
        self.headers
            .get_all("vary")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .any(|s| s.trim().eq_ignore_ascii_case("accept"))
    }
    fn json_type(&self) -> bool {
        let mime = self
            .mime()
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        mime.ends_with("/json") || mime.ends_with("+json")
    }
    fn claims_json(&self) -> bool {
        self.json_type() || self.text().trim_start().starts_with(['{', '['])
    }
}
/// Extracts the target URI of the first RFC 8288 Link entry with
/// `rel="alternate"` and `type="text/markdown"`, regardless of parameter order.
fn markdown_alternate(header: &str) -> Option<&str> {
    for entry in split_link_parts(header, ',') {
        let entry = entry.trim();
        let Some(rest) = entry.strip_prefix('<') else {
            continue;
        };
        let Some((target, params)) = rest.split_once('>') else {
            continue;
        };
        let target = target.trim();
        if target.is_empty() {
            continue;
        }
        let mut has_alternate = false;
        let mut is_markdown = false;
        for param in split_link_parts(params, ';') {
            let Some((name, raw_val)) = param.split_once('=') else {
                continue;
            };
            let name = name.trim();
            let val = raw_val.trim();
            let val = val
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(val)
                .trim();
            if name.eq_ignore_ascii_case("rel")
                && val
                    .split_ascii_whitespace()
                    .any(|token| token.eq_ignore_ascii_case("alternate"))
            {
                has_alternate = true;
            } else if name.eq_ignore_ascii_case("type")
                && val
                    .split(';')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .eq_ignore_ascii_case("text/markdown")
            {
                is_markdown = true;
            }
        }
        if has_alternate && is_markdown {
            return Some(target);
        }
    }
    None
}
fn split_link_parts(input: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    let mut in_angle = false;
    let mut escaped = false;
    for (i, ch) in input.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => escaped = true,
            '"' if !in_angle => in_quotes = !in_quotes,
            '<' if !in_quotes => in_angle = true,
            '>' if !in_quotes => in_angle = false,
            c if c == sep && !in_quotes && !in_angle => {
                parts.push(&input[start..i]);
                start = i + ch.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&input[start..]);
    parts
}
/// The tool's own machine, where a site is developed under its public name.
fn is_local(base: &Url) -> bool {
    matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}
fn resolve(base: &Url, path: &str) -> Result<Url> {
    let u = base.join(path)?;
    ensure!(
        matches!(u.scheme(), "http" | "https")
            && u.origin() == base.origin()
            && u.username().is_empty()
            && u.password().is_none(),
        "Expected same-origin HTTP(S) without credentials"
    );
    Ok(u)
}
fn pause(headers: &HeaderMap) -> Option<Duration> {
    let seconds = headers
        .get("retry-after")?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    (seconds <= 60).then(|| Duration::from_secs(seconds + 1))
}
fn fingerprint(body: &[u8]) -> String {
    let hex: String = Sha256::digest(body)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256:{hex}")
}
fn bounded(reader: impl Read) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    reader.take(LIMIT + 1).read_to_end(&mut body)?;
    ensure!(body.len() as u64 <= LIMIT, "Over 4MB scan limit");
    Ok(body)
}
impl Audit {
    fn local(&self) -> bool {
        is_local(&self.base)
    }
    /// The path of an address the site advertises. Another host is refused, except on this machine.
    fn here(&self, url: &Value) -> Result<String> {
        let url = Url::parse(url.as_str().context("An address is missing")?)?;
        ensure!(
            self.local() || url.origin() == self.base.origin(),
            "{url} is on another host and was not called"
        );
        Ok(url.path().to_owned())
    }
    fn post(&self, path: &str, headers: &[(&str, &str)], body: String) -> Result<Reply> {
        let mut req = self.client.post(resolve(&self.base, path)?).body(body);
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        self.send(req)
    }
    fn read(&self, path: &str, accept: &str, msg: Option<Value>) -> Result<Reply> {
        let u = resolve(&self.base, path)?;
        let req = match msg {
            Some(v) => self.client.post(u).json(&v),
            None => self.client.get(u),
        };
        self.send(req.header(ACCEPT, accept))
    }
    /// Sends a request. When the site asks for a pause of up to a minute, waits and tries again.
    fn send(&self, req: RequestBuilder) -> Result<Reply> {
        for _ in 0..3 {
            let again = req.try_clone().context("The request cannot be repeated")?;
            let r = again.send()?;
            if r.status().as_u16() != 429 {
                return Ok(Reply {
                    status: r.status().as_u16(),
                    version: r.version(),
                    headers: r.headers().clone(),
                    body: bounded(r)?,
                });
            }
            let Some(pause) = pause(r.headers()) else {
                break;
            };
            std::thread::sleep(pause);
        }
        bail!("the site answers 429, too many requests. Try again later")
    }
    fn page(&self, path: &str) -> Result<Value> {
        let h = self.read(path, "text/html", None)?;
        let m = self.read(path, "text/markdown", None)?;
        let again = self.read(path, "text/html,text/markdown;q=0", None)?;

        let mut info = json!({"status":[h.status,m.status,again.status],"types":[h.mime(),m.mime(),again.mime()],"htmlRestored":again.mime().starts_with("text/html"),"markdown":m.status==200 && m.mime().starts_with("text/markdown") && !m.html(),"varies":m.varies_by_accept(),"htmlVaries":h.varies_by_accept() && again.varies_by_accept(),"alternateMatches":false,"searchAdvertised":h.text().contains("agent:endpoint"),"webmcpHint":regex::Regex::new("(?i)webmcp|modelContext")?.is_match(&h.text())});
        let server = h.header("server").to_ascii_lowercase();
        let mut detected = Vec::new();
        if h.headers.contains_key("cf-ray") || server.contains("cloudflare") {
            detected.push("cloudflare");
        }
        if server.contains("nginx") {
            detected.push("nginx");
        }
        if server.contains("apache") {
            detected.push("apache");
        }
        info["server"] = json!(h.header("server"));
        info["cfRay"] = json!(h.headers.contains_key("cf-ray"));
        let discovery_link = regex::Regex::new(
            r#"(?i)<[^>]+>\s*;[^,]*\brel\s*=\s*"?(?:alternate|service-doc|service-desc|api-catalog|ai-catalog|describedby)(?:"|;|,|\s|$)"#,
        )?;
        info["discoveryLink"] = json!(
            h.headers
                .get_all("link")
                .iter()
                .any(|v| discovery_link.is_match(v.to_str().unwrap_or_default()))
        );
        info["infrastructure"] = json!(detected);
        if !m.header("content-signal").trim().is_empty() {
            info["policy"] = json!(m.header("content-signal"))
        }
        for link in m.headers.get_all("link") {
            if let Some(alt) = markdown_alternate(link.to_str().unwrap_or_default()) {
                info["alternate"] = json!(alt);
                if resolve(&self.base, alt).is_ok() {
                    let a = self.read(alt, "*/*", None)?;
                    info["alternateMatches"] = json!(a.status == 200 && a.body == m.body)
                }
                break;
            }
        }
        Ok(info)
    }
    // Explicit opt-in. No tool name, host or argument comes from remote content.
    fn research(&self) -> Result<Value> {
        let requests = match self.base.as_str() {
            "https://erkamyaman.dev/" => vec![
                ("list_events", json!({"scope":"upcoming"})),
                ("list_events", json!({"scope":"past"})),
                ("get_project_metrics", json!({})),
            ],
            "https://rustanything.ai/" => vec![
                ("get_github_release", json!({})),
                ("get_language_support", json!({"language":"Swift"})),
            ],
            _ => bail!("Research is only available for the two published sites"),
        };
        let mut results = Vec::new();
        for (i, (name, args)) in requests.into_iter().enumerate() {
            let msg = json!({
                "jsonrpc":"2.0", "id":i+3, "method":"tools/call",
                "params":{"name":name, "arguments":args}
            });
            let reply = self.read("/mcp", "application/json, text/event-stream", Some(msg))?;
            let response: Value = serde_json::from_slice(&reply.body)?;
            let data = &response["result"]["structuredContent"];
            ensure!(
                reply.status == 200
                    && response["id"] == i + 3
                    && data.is_object()
                    && response["result"]["isError"] != true,
                "{name} did not return a structured result"
            );
            results.push(json!({"tool":name,"arguments":args,"data":data}));
        }
        Ok(Value::Array(results))
    }
    fn mcp(&self) -> Result<Value> {
        let rpc = |msg| self.read("/mcp", "application/json, text/event-stream", Some(msg));
        let init:Value=serde_json::from_slice(&rpc(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","clientInfo":{"name":"is-agent-ready","version":"1"},"capabilities":{}}}))?.body)?;
        let version = init["result"]["protocolVersion"]
            .as_str()
            .context("Initialization failed")?;
        let notification =
            rpc(json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}}))?;
        let listed: Value = serde_json::from_slice(
            &rpc(json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}))?.body,
        )?;
        let tools = listed["result"]["tools"]
            .as_array()
            .context("Missing tools")?
            .iter()
            .map(|t| &t["name"])
            .collect::<Vec<_>>();
        Ok(json!({"version":version,"notification":notification.status,"tools":tools}))
    }
    /// DNS-AID: the discovery records at two public resolvers, held against what the site serves.
    fn dns(&self) -> Result<Value> {
        let host = self.base.domain().context("DNS needs a domain name")?;
        let mut views = Vec::new();
        for (resolver, url) in dns::RESOLVERS {
            let doh = dns::Doh {
                client: &self.client,
                url,
            };
            views.push((resolver, look(&doh, host)?));
        }
        let agree = views[0].1.seen == views[1].1.seen;
        let first = views.swap_remove(0).1;
        let mut issues = first.issues.clone();
        if !agree {
            issues.push("the two resolvers do not give the same records yet".into());
        }
        let home = self.read("/", "text/html", None)?;
        let served = Served {
            h2: home.version == Version::HTTP_2,
            h3: home.header("alt-svc").contains("h3="),
        };
        let catalog = self.read("/.well-known/ai-catalog.json", "*/*", None)?;
        let has_catalog = catalog.status == 200
            && serde_json::from_slice::<Value>(&catalog.body)
                .is_ok_and(|v| v["entries"].as_array().is_some_and(|e| !e.is_empty()));
        let card: Value = self
            .read("/.well-known/mcp/server-card.json", "*/*", None)
            .ok()
            .filter(|r| r.status == 200)
            .and_then(|r| serde_json::from_slice(&r.body).ok())
            .unwrap_or_default();
        let (found, notes) = matches_site(
            &first,
            host,
            &served,
            has_catalog,
            card["transport"]["endpoint"].as_str(),
        );
        issues.extend(found);
        Ok(json!({
            "found": !first.entries.is_empty(),
            "ok": !first.entries.is_empty() && issues.is_empty(),
            "entries": first.seen,
            "issues": issues,
            "notes": notes,
            "resolvers": dns::RESOLVERS.map(|(name, _)| name),
            "resolversAgree": agree,
            "dnssecValidated": !first.entries.is_empty() && first.entries.iter().all(|e| e.signed),
            "served": {"h2": served.h2, "h3Advertised": served.h3, "catalog": has_catalog},
        }))
    }
}
struct Served {
    h2: bool,
    h3: bool,
}
struct View {
    entries: Vec<dns::Entry>,
    seen: Value,
    issues: Vec<String>,
}
const ENTRY_POINTS: [&str; 4] = ["_index", "_mcp", "_a2a", "_entries"];
fn look(dns: &impl dns::Lookup, host: &str) -> Result<View> {
    let (mut entries, mut seen, mut issues) = (Vec::new(), json!({}), Vec::new());
    for label in ENTRY_POINTS {
        let name = format!("{label}._agents.{host}");
        let Some(e) = dns::entry(dns, &name)? else {
            seen[&name] = Value::Null;
            continue;
        };
        seen[&name] = e.json();
        issues.extend(e.issues.iter().cloned());
        if matches!(label, "_index" | "_entries") {
            issues.extend(dns::index_issues(&e));
        }
        entries.push(e);
    }
    Ok(View {
        entries,
        seen,
        issues,
    })
}
fn matches_site(
    view: &View,
    host: &str,
    served: &Served,
    has_catalog: bool,
    endpoint: Option<&str>,
) -> (Vec<String>, Vec<String>) {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    for e in &view.entries {
        let label = e.name.split('.').next().unwrap_or_default();
        for r in &e.service {
            let target = if r.target == "." {
                &e.owner
            } else {
                r.target.trim_end_matches('.')
            };
            if target != host {
                notes.push(format!(
                    "{}: {target} is another host and was not checked",
                    e.name
                ));
                continue;
            }
            for a in r.alpn().unwrap_or_default() {
                if (a == "h2" && !served.h2) || (a == "h3" && !served.h3) {
                    out.push(format!(
                        "{}: {a} is in DNS but the site does not offer it",
                        e.name
                    ));
                }
            }
            if matches!(label, "_index" | "_entries") && !has_catalog {
                out.push(format!("{}: the site has no readable catalog", e.name));
            }
        }
        if label == "_mcp" {
            let url = e.hints.get("path").map(|p| format!("https://{host}{p}"));
            match (url, endpoint) {
                (_, None) => out.push(format!("{}: the site has no MCP server card", e.name)),
                (Some(url), Some(card)) if url != card => out.push(format!(
                    "{}: DNS gives {url}, the server card gives {card}",
                    e.name
                )),
                _ => {}
            }
        }
        if label == "_a2a" {
            notes.push(format!(
                "{}: compare this with --a2a, which reads the agent card",
                e.name
            ));
        }
    }
    (out, notes)
}
const USAGE: &str = "\
Check whether a website is ready for AI agents. Prints JSON.

Usage: is-agent-ready URL [PATH...] [OPTIONS]
       is-agent-ready audit URL [PATH...] [AUDIT OPTIONS]

Options:
  --mcp       List the tools of the site's public MCP server, without calling them
  --dns       Check the DNS discovery records at two public resolvers
  --research  Call fixed read-only tools, on erkamyaman.dev and rustanything.ai only
  --help      Show this text
  --version   Show the version

An audit only reads, and prints a short list of what is fine, missing or wrong.
It ends with exit code 1 when something is wrong, or when --level 5 finds a gap.
With no category selected it reads pages, the agent card, Poppy and sign-up metadata.

Audit options:
  --seo       Check titles, canonical URLs, indexing directives and sitemap entries
  --aeo       Check answer passages, JSON-LD and answer crawler rules
  --geo       Inspect attribution, freshness and external link signals
  --commerce  Inspect page offers, Polar links and UCP/ACP discovery (GET only)
  --poppy     Check optional Personal Agent Protocol discovery and issuer binding
  --level 5   Check everything we know Level 5 needs
  --profile content  With --level 5, require static content checks only
  --a2a       Check the A2A agent card
  --auth      Check /auth.md and the OAuth metadata
  --dns       Check the DNS discovery records at two public resolvers
  --json      Print JSON
  --active    Also make real calls: sign up twice, save a task, delete both sign-ups.
              Needs --authorized HOST, naming a site you own or may test";
struct Asked {
    target: Url,
    paths: Vec<String>,
    mcp: bool,
    dns: bool,
    research: bool,
}
fn asked(args: impl IntoIterator<Item = String>) -> Result<Asked> {
    let mut args = args.into_iter();
    let target = Url::parse(&args.next().context(USAGE)?)
        .context("The first argument is a full address, such as https://example.com")?;
    resolve(&target, target.as_str())?;
    let mut a = Asked {
        paths: vec!["/".into()],
        target,
        mcp: false,
        dns: false,
        research: false,
    };
    for arg in std::iter::once(a.target.path().to_owned()).chain(args) {
        match arg.as_str() {
            "--mcp" => a.mcp = true,
            "--dns" => a.dns = true,
            "--research" => (a.mcp, a.research) = (true, true),
            flag if flag.starts_with('-') => bail!("Unknown option {flag}. See --help"),
            _ if a.paths.contains(&arg) => {}
            _ => a.paths.push(arg),
        }
    }
    Ok(a)
}
fn open(target: &Url) -> Result<Audit> {
    Ok(Audit {
        base: Url::parse(&target.origin().ascii_serialization())?,
        client: Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(Policy::none())
            .build()?,
    })
}
fn report(v: Result<Value>) -> Value {
    v.unwrap_or_else(|e| json!({"error":e.to_string()}))
}
fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--help" | "-h") => {
            println!("{USAGE}");
            return Ok(());
        }
        Some("audit") => return report::run(std::env::args().skip(2)),
        Some("--version" | "-V") => {
            println!("is-agent-ready {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => {}
    }
    let Asked {
        target,
        paths,
        mcp,
        dns,
        research,
    } = asked(std::env::args().skip(1))?;
    let base = target.origin().ascii_serialization();
    let a = open(&target)?;
    let mut out =
        json!({"base":base,"checked":chrono::Utc::now().to_rfc3339(),"pages":[],"discovery":{}});
    for path in paths {
        let mut page = report(a.page(&path));
        page["path"] = json!(path);
        out["pages"].as_array_mut().unwrap().push(page)
    }
    out["discovery"] = a.discovery();
    if dns {
        out["dnsAid"] = report(a.dns());
    }
    if mcp {
        out["mcp"] = report(a.mcp());
        if research {
            ensure!(out["mcp"]["tools"].is_array(), "MCP handshake failed");
            out["research"] = a.research()?;
        }
    }
    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A reply as a site could send it, for checks that need no network.
    pub fn reply(status: u16, mime: &str, body: &str) -> Reply {
        let mut headers = HeaderMap::new();
        if !mime.is_empty() {
            headers.insert("content-type", mime.parse().unwrap());
        }
        Reply {
            status,
            version: Version::HTTP_11,
            headers,
            body: body.into(),
        }
    }
    #[test]
    fn only_a_document_that_claims_json_can_be_invalid() {
        for (status, mime, body) in [
            (200, "text/html", "<!doctype html><div id=app></div>"),
            (200, "text/html", "<div id=app></div>"),
            (200, "text/plain", ""),
            (200, "text/plain", "Not found"),
            (
                403,
                "application/xml",
                "<Error><Code>AccessDenied</Code></Error>",
            ),
            (308, "text/plain", "Redirecting..."),
            (404, "application/json", "{\"error\":\"not found\"}"),
            (500, "application/json", "{"),
        ] {
            let found = reply(status, mime, body).document();
            assert!(matches!(found, Ok(None)), "{status} {mime} {body}");
        }
        for (mime, body) in [
            ("application/json", ""),
            ("Application/JSON; charset=utf-8", ""),
            ("text/plain", "{\"a\":"),
        ] {
            assert!(reply(200, mime, body).document().is_err(), "{mime} {body}");
        }
        let doc = reply(200, "text/plain", "{\"a\":1}").document().unwrap();
        assert_eq!(doc, Some(json!({"a": 1})));
    }
    #[test]
    fn scope() {
        let base = Url::parse("https://example.org").unwrap();
        for p in [
            "//other.test",
            "http://example.org",
            "https://user@example.org",
            "https://example.org:444",
            "data:,x",
        ] {
            assert!(resolve(&base, p).is_err())
        }
        assert!(resolve(&base, "/talks/").is_ok())
    }
    #[test]
    fn research_rejects_unlisted_origins_before_fetching() {
        for origin in [
            "https://rustanything.ai.example.org",
            "http://erkamyaman.dev",
            "https://rustanything.ai:444",
        ] {
            let audit = Audit {
                base: Url::parse(origin).unwrap(),
                client: Client::new(),
            };
            assert!(
                audit
                    .research()
                    .unwrap_err()
                    .to_string()
                    .contains("only available")
            );
        }
    }
    #[test]
    fn records_that_do_not_match_the_site_are_reported() {
        use dns::tests::{Zone, alias, service};
        let zone = |path: &str| {
            Zone::default()
                .svcb(
                    "_index._agents.example.com",
                    service("example.com.", &["h3", "h2"]),
                )
                .svcb("_mcp._agents.example.com", alias("public-mcp.example.com."))
                .svcb(
                    "public-mcp.example.com",
                    service("example.com.", &["h3", "h2"]),
                )
                .txt("public-mcp.example.com", path)
        };
        let check = |path: &str, h3, catalog, card| {
            let view = look(&zone(path), "example.com").unwrap();
            assert!(view.issues.is_empty(), "{:?}", view.issues);
            matches_site(
                &view,
                "example.com",
                &Served { h2: true, h3 },
                catalog,
                card,
            )
            .0
        };
        let card = Some("https://example.com/mcp");
        assert!(check("path=/mcp", true, true, card).is_empty());
        assert_eq!(check("path=/mcp", false, true, card).len(), 2);
        assert_eq!(check("path=/mcp", true, false, card).len(), 1);
        assert_eq!(check("path=/old", true, true, card).len(), 1);
        assert_eq!(check("path=/mcp", true, true, None).len(), 1);
    }
    #[test]
    fn unchecked_records_are_notes() {
        use dns::tests::{Zone, service};
        let zone = Zone::default()
            .svcb("_a2a._agents.example.com", service("example.com.", &["h2"]))
            .svcb(
                "_mcp._agents.example.com",
                service("mcp.example.net.", &["h2"]),
            );
        let view = look(&zone, "example.com").unwrap();
        let served = Served {
            h2: true,
            h3: false,
        };
        let card = Some("https://example.com/mcp");
        let (issues, notes) = matches_site(&view, "example.com", &served, true, card);
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes[0].contains("mcp.example.net is another host"));
        assert!(notes[1].contains("compare this with --a2a"));
    }
    #[test]
    fn arguments() {
        let ask = |line: &str| asked(line.split_whitespace().map(String::from));
        let a = ask("https://example.com/docs /docs /blog --research").unwrap();
        assert_eq!(a.paths, ["/", "/docs", "/blog"]);
        assert!(a.mcp && a.research && !a.dns);
        assert!(ask("https://example.com --msp").is_err());
        assert!(ask("example.com").is_err());
        assert!(ask("").is_err());
    }
    #[test]
    fn fingerprint_is_lowercase_hex() {
        assert_eq!(
            fingerprint(b"abc"),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
    #[test]
    fn only_short_pauses_are_waited_for() {
        let ask = |v: &str| {
            let mut h = HeaderMap::new();
            h.insert("retry-after", v.parse().unwrap());
            pause(&h)
        };
        assert_eq!(ask("6"), Some(Duration::from_secs(7)));
        for long in ["3600", "soon", "-1"] {
            assert_eq!(ask(long), None);
        }
        assert_eq!(pause(&HeaderMap::new()), None);
    }
    #[test]
    fn body_limit() {
        assert!(bounded(std::io::repeat(1).take(LIMIT)).is_ok());
        assert!(bounded(std::io::repeat(1)).is_err())
    }
    #[test]
    fn link_header_detects_markdown_alternate_regardless_of_param_order() {
        assert_eq!(
            markdown_alternate(r#"</file.md>; rel="alternate"; type="text/markdown""#),
            Some("/file.md")
        );
        assert_eq!(
            markdown_alternate(r#"</file.md>; type="text/markdown"; rel="alternate""#),
            Some("/file.md")
        );
        assert_eq!(
            markdown_alternate(
                r#"</other>; title="a, b"; rel="canonical", </file.md>; type="text/markdown; charset=utf-8"; title="Markdown"; rel="alternate""#
            ),
            Some("/file.md")
        );
        assert_eq!(
            markdown_alternate(r#"</file.md>; type="text/markdown-extra"; rel="alternate""#),
            None
        );
        assert_eq!(
            markdown_alternate(r#"</file.md>; type="text/markdown"; rel="canonical""#),
            None
        );
    }
    #[test]
    fn page_matches_alternate_markdown_for_both_link_param_orders() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        let check = |link_header: &'static str| -> Value {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let handle = std::thread::spawn(move || {
                for _ in 0..4 {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut req_line = String::new();
                    reader.read_line(&mut req_line).unwrap();
                    let path = req_line.split_whitespace().nth(1).unwrap_or("/");
                    let mut accept = String::new();
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                            break;
                        }
                        if let Some((k, v)) = line.split_once(':')
                            && k.trim().eq_ignore_ascii_case("accept")
                        {
                            accept = v.trim().to_owned();
                        }
                    }
                    let resp = if path == "/file.md" {
                        let body = "# Hello\n";
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/markdown\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                    } else if accept == "text/markdown" {
                        let body = "# Hello\n";
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/markdown\r\nVary: Accept\r\nLink: {link_header}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                    } else {
                        let body = "<!doctype html><p>Hello</p>";
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nVary: Accept\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                    };
                    stream.write_all(resp.as_bytes()).unwrap();
                }
            });
            let target = Url::parse(&format!("http://{addr}/")).unwrap();
            let audit = open(&target).unwrap();
            let page = audit.page("/").unwrap();
            handle.join().unwrap();
            page
        };

        for header in [
            r#"</file.md>; rel="alternate"; type="text/markdown""#,
            r#"</file.md>; type="text/markdown"; rel="alternate""#,
        ] {
            let page = check(header);
            assert_eq!(page["alternate"], json!("/file.md"), "{header}");
            assert_eq!(page["alternateMatches"], json!(true), "{header}");
        }
    }
}
