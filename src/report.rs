use crate::{Audit, open, report, resolve, served};
use anyhow::{Context, Result, bail, ensure};
use reqwest::Url;
use serde_json::{Value, json};

struct Plan {
    target: Url,
    paths: Vec<String>,
    categories: Vec<&'static str>,
    pages: bool,
    a2a: bool,
    auth: bool,
    poppy: bool,
    commerce: bool,
    dns: bool,
    level: bool,
    active: bool,
    json: bool,
}

fn plan(args: impl IntoIterator<Item = String>) -> Result<Plan> {
    let mut args = args.into_iter();
    let target = Url::parse(&args.next().context("audit needs an address")?)
        .context("The address must be complete, such as https://example.com")?;
    resolve(&target, target.as_str())?;
    let mut p = Plan {
        paths: vec!["/".into()],
        target,
        categories: vec![],
        pages: false,
        a2a: false,
        auth: false,
        poppy: false,
        commerce: false,
        dns: false,
        level: false,
        active: false,
        json: false,
    };
    let mut authorized = None;
    let own = p.target.path().to_owned();
    if own != "/" {
        p.paths.push(own);
    }
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seo" => p.categories.push("seo"),
            "--aeo" => p.categories.push("aeo"),
            "--geo" => p.categories.push("geo"),
            "--a2a" => p.a2a = true,
            "--commerce" => p.commerce = true,
            "--poppy" => p.poppy = true,
            "--auth" => p.auth = true,
            "--dns" => p.dns = true,
            "--json" => p.json = true,
            "--active" => p.active = true,
            "--authorized" => authorized = Some(args.next().context("--authorized needs a host")?),
            "--level" => {
                ensure!(
                    args.next().as_deref() == Some("5"),
                    "Only --level 5 is supported"
                );
                p.level = true;
            }
            flag if flag.starts_with('-') => bail!("Unknown audit option {flag}. See --help"),
            _ if p.paths.contains(&arg) => {}
            _ => p.paths.push(arg),
        }
    }
    if p.active {
        let host = p.target.host_str().unwrap_or_default();
        ensure!(
            authorized.as_deref() == Some(host),
            "--active makes real calls. Add --authorized {host} if you own this site or may test it"
        );
        p.a2a = true;
        p.auth = true;
    }
    if p.level || p.categories.is_empty() && !(p.a2a || p.auth || p.poppy || p.commerce || p.dns) {
        p.poppy = true;
        (p.pages, p.a2a, p.auth) = (true, true, true);
    }
    p.categories.sort_unstable();
    p.categories.dedup();
    p.pages |= p.categories.is_empty() && !p.commerce && p.paths.len() > 1;
    Ok(p)
}

pub fn run(args: impl IntoIterator<Item = String>) -> Result<()> {
    let p = plan(args)?;
    let a = open(&p.target)?;
    let out = audit(&a, &p);
    if p.json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        print!("{}", words(&out));
    }
    if out["ok"] != true {
        std::process::exit(1);
    }
    Ok(())
}

fn audit(a: &Audit, p: &Plan) -> Value {
    let mut out = json!({
        "base": a.base.origin().ascii_serialization(),
        "checked": chrono::Utc::now().to_rfc3339(),
        "ok": false,
    });
    if !p.categories.is_empty() {
        a.search(&p.paths, &p.categories, &mut out);
    }
    if p.pages {
        out["pages"] = p
            .paths
            .iter()
            .map(|path| {
                let mut page = report(a.page(path));
                page["path"] = json!(path);
                page
            })
            .collect();
        out["discovery"] = a.discovery();
    }
    if p.a2a {
        out["a2a"] = report(a.a2a());
    }
    if p.auth {
        out["auth"] = report(a.auth());
    }
    if p.commerce {
        out["commerce"] = report(a.commerce(&p.paths));
    }
    if p.poppy {
        out["poppy"] = report(a.poppy());
    }
    if p.dns {
        out["dnsAid"] = report(a.dns());
    }
    if p.active {
        out["active"] = report(a.active());
    }
    if p.level {
        out["level"] = level(&out);
    }
    let wrong = rows(&out).iter().any(|r| r.0 == Mark::Wrong);
    out["ok"] = json!(!wrong && out["level"]["met"] != false);
    out
}

/// Our own reading of what Level 5 needs. Cloudflare's scanner decides its own level.
fn level(out: &Value) -> Value {
    let page = &out["pages"][0];
    let served = |path: &str| served(&out["discovery"][path]);
    let needs = [
        ("Pages as Markdown", page["markdown"] == true),
        (
            "robots.txt and a sitemap",
            served("/robots.txt") && sitemap(out).is_some(),
        ),
        (
            "Content use policy",
            page["policy"].is_string() || !robots_policy(out).is_empty(),
        ),
        (
            "Catalogs for agents",
            served("/.well-known/api-catalog") && served("/.well-known/ai-catalog.json"),
        ),
        (
            "MCP server card",
            served("/.well-known/mcp/server-card.json"),
        ),
        (
            "Published skills",
            served("/.well-known/agent-skills/index.json"),
        ),
        ("Agent sign-up with /auth.md", out["auth"]["ok"] == true),
        ("A2A agent card", out["a2a"]["ok"] == true),
    ];
    json!({
        "target": 5,
        "met": needs.iter().all(|n| n.1),
        "basis": "our own reading of the requirements, not a score from Cloudflare's scanner",
        "needs": needs.iter().map(|(name, ok)| json!({"name": name, "ok": ok})).collect::<Vec<_>>(),
    })
}

/// The sitemap that was read: /sitemap.xml, or one declared in robots.txt.
fn sitemap(out: &Value) -> Option<&Value> {
    let d = &out["discovery"]["/sitemap.xml"];
    if served(d) {
        return Some(d);
    }
    d["declared"].as_array()?.iter().find(|s| served(s))
}

/// The `Content-Signal` and `Content-Usage` rules in robots.txt.
fn robots_policy(out: &Value) -> &[Value] {
    out["discovery"]["/robots.txt"]["policy"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Mark {
    Fine,
    Missing,
    Wrong,
    Review,
}

fn rows(out: &Value) -> Vec<(Mark, String)> {
    let mut all = Vec::new();
    let mut add = |mark, text: String| all.push((mark, text));
    for name in ["seo", "aeo", "geo"] {
        for item in out[name].as_array().into_iter().flatten() {
            let label = format!(
                "{} {}",
                name.to_uppercase(),
                item["url"]
                    .as_str()
                    .or(item["path"].as_str())
                    .unwrap_or_default()
            );
            if let Some(err) = item["error"].as_str() {
                add(Mark::Wrong, format!("{label} {err}"));
                continue;
            }
            let details = match name {
                "seo" => format!(
                    "title {}, Googlebot allowed {}, sitemap listed {}",
                    item["title"], item["googlebotAllowed"], item["sitemapListed"]
                ),
                "aeo" => format!(
                    "{} paragraphs, JSON-LD {}",
                    item["paragraphs"], item["schemaTypes"]
                ),
                _ => format!(
                    "attribution and dates {}, {} external domains",
                    item["structuredFields"],
                    item["externalDomains"].as_array().map_or(0, Vec::len)
                ),
            };
            let review = item["review"].as_array().unwrap();
            if review.is_empty() {
                add(Mark::Fine, format!("{label} {details}"))
            } else {
                add(
                    Mark::Review,
                    format!(
                        "{label} {details} — {}",
                        review
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                )
            }
        }
    }
    for page in out["pages"].as_array().into_iter().flatten() {
        let path = page["path"].as_str().unwrap_or_default();
        match (&page["error"], page["markdown"] == true) {
            (Value::String(e), _) => add(Mark::Wrong, format!("{path}: {e}")),
            (_, true) if page["alternate"].is_null() => {
                add(Mark::Fine, format!("{path} is available as Markdown"));
                add(
                    Mark::Missing,
                    format!("{path} does not link to its Markdown"),
                )
            }
            (_, true) if page["alternateMatches"] != true => add(
                Mark::Wrong,
                format!("{path}: the linked Markdown differs from the negotiated one"),
            ),
            (_, true) => add(Mark::Fine, format!("{path} is available as Markdown")),
            _ => add(Mark::Missing, format!("{path} has no Markdown version")),
        }
    }
    for (path, d) in out["discovery"].as_object().into_iter().flatten() {
        if let Some(e) = d["error"].as_str() {
            add(Mark::Wrong, format!("{path}: {e}"));
        } else if d["firstDigestMatches"] == false {
            add(
                Mark::Wrong,
                format!("{path}: the first skill does not match its fingerprint"),
            );
        } else if d["status"] == 200 && d["warning"].is_null() {
            match d["redirects"].as_array().and_then(|r| r.last()) {
                Some(to) => add(
                    Mark::Fine,
                    format!("{path} redirects to {}", to.as_str().unwrap_or_default()),
                ),
                None => add(Mark::Fine, path.clone()),
            }
        } else if path == "/sitemap.xml"
            && let Some(found) = sitemap(out)
        {
            add(
                Mark::Fine,
                format!(
                    "Sitemap {}, declared in robots.txt",
                    found["url"].as_str().unwrap_or_default()
                ),
            );
        } else if let Some(to) = d["location"].as_str() {
            add(
                Mark::Missing,
                format!("{path} redirects to {to}, not followed"),
            );
        } else {
            add(Mark::Missing, path.clone());
        }
    }
    if out["discovery"].is_object() {
        let headers = out["pages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| Some((p["path"].as_str()?, p["policy"].as_str()?)))
            .collect::<Vec<_>>();
        for (path, policy) in &headers {
            add(
                Mark::Fine,
                format!("Content use policy in the Content-Signal header of {path}: {policy}"),
            );
        }
        let rules = robots_policy(out);
        if let Some(first) = rules.first() {
            let agents = first["userAgents"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>();
            let group = if agents.is_empty() {
                "outside a group".to_owned()
            } else {
                format!("for {}", agents.join(", "))
            };
            let more = match rules.len() {
                1 => String::new(),
                n => format!(", and {} more", n - 1),
            };
            add(
                Mark::Fine,
                format!(
                    "Content use policy in robots.txt {group}: {}: {}{more}",
                    first["rule"].as_str().unwrap_or_default(),
                    first["value"].as_str().unwrap_or_default()
                ),
            );
        }
        if headers.is_empty() && rules.is_empty() {
            add(
                Mark::Missing,
                "Content use policy, in a Content-Signal header or robots.txt".into(),
            );
        }
    }
    for (key, name) in [
        ("a2a", "A2A agent card"),
        ("auth", "Agent sign-up"),
        ("commerce", "Commerce discovery (optional)"),
        ("poppy", "Poppy discovery (optional)"),
        ("dnsAid", "DNS discovery"),
    ] {
        let part = &out[key];
        if part.is_null() {
            continue;
        }
        if let Some(e) = part["error"].as_str() {
            add(Mark::Wrong, format!("{name}: {e}"));
        } else if part["found"] != true {
            add(Mark::Missing, name.into());
        } else if part["ok"] == true {
            add(Mark::Fine, name.into());
        }
        for issue in part["issues"].as_array().into_iter().flatten() {
            add(
                Mark::Wrong,
                format!("{name}: {}", issue.as_str().unwrap_or_default()),
            );
        }
    }
    if out["a2a"]["found"] == true && out["a2a"]["inCatalog"] == false {
        add(
            Mark::Missing,
            "The agent card is not in /.well-known/ai-catalog.json".into(),
        );
    }
    for tool in out["a2a"]["mcpToolsWithoutSimilarSkill"]
        .as_array()
        .into_iter()
        .flatten()
    {
        add(
            Mark::Missing,
            format!(
                "No agent skill looks like the MCP tool {}",
                tool.as_str().unwrap_or_default()
            ),
        );
    }
    if let Some(e) = out["active"]["error"].as_str() {
        add(Mark::Wrong, format!("Real calls: {e}"));
    }
    let commerce = &out["commerce"];
    for page in commerce["pages"].as_array().into_iter().flatten() {
        let path = page["path"].as_str().unwrap_or_default();
        let offers = page["offers"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let polar = offers.iter().filter(|o| o["polar"] == true).count();
        add(
            if offers.is_empty() {
                Mark::Missing
            } else {
                Mark::Fine
            },
            format!(
                "{path} has {} structured offers, {polar} with Polar links",
                offers.len()
            ),
        );
    }
    if let Some(status) = commerce["acpStatus"].as_u64() {
        if status == 200 {
            add(
                Mark::Fine,
                format!("ACP advertised services {}", commerce["acp"]["services"]),
            );
        } else {
            add(Mark::Missing, "ACP discovery (optional)".into());
        }
    }
    if let Some(search) = commerce["catalogSearchRest"].as_bool() {
        add(
            if search { Mark::Fine } else { Mark::Missing },
            "UCP catalog search over REST (optional)".into(),
        );
    }
    for step in out["active"]["steps"].as_array().into_iter().flatten() {
        let (name, saw) = (
            step["step"].as_str().unwrap_or_default(),
            step["saw"].as_str().unwrap_or_default(),
        );
        if step["ok"] == true {
            add(Mark::Fine, format!("The agent {name}"));
        } else {
            add(
                Mark::Wrong,
                format!("Expected that the agent {name}. Saw: {saw}"),
            );
        }
    }
    all
}

fn words(out: &Value) -> String {
    let mut text = format!("{}\n\n", out["base"].as_str().unwrap_or_default());
    for (mark, row) in rows(out) {
        let mark = match mark {
            Mark::Review => "review ",
            Mark::Fine => "ok     ",
            Mark::Missing => "missing",
            Mark::Wrong => "wrong  ",
        };
        text += &format!("{mark}  {row}\n");
    }
    if let Some(needs) = out["level"]["needs"].as_array() {
        let left: Vec<_> = needs
            .iter()
            .filter(|n| n["ok"] != true)
            .filter_map(|n| n["name"].as_str())
            .collect();
        text += &if left.is_empty() {
            "\nLevel 5: nothing is missing in our reading. Confirm it with Cloudflare's scanner, every check on.\n".to_string()
        } else {
            format!("\nLevel 5 still needs: {}.\n", left.join(", "))
        };
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ask(line: &str) -> Result<Plan> {
        plan(line.split_whitespace().map(String::from))
    }
    #[test]
    fn plain_audit_reads_everything_but_dns() {
        let p = ask("https://example.com").unwrap();
        assert!(p.pages && p.a2a && p.auth && p.poppy && !p.dns && !p.active && !p.json);
    }
    #[test]
    fn search_only() {
        let p = ask("https://example.com/tr --seo --geo --aeo --seo").unwrap();
        assert_eq!(p.categories, ["aeo", "geo", "seo"]);
        assert!(!p.pages && !p.auth && !p.active && !p.a2a);
        assert_eq!(p.paths, ["/", "/tr"]);
    }
    #[test]
    fn one_part_at_a_time() {
        let p = ask("https://example.com --a2a --json").unwrap();
        assert!(p.a2a && p.json && !p.auth && !p.pages);
        let p = ask("https://example.com --level 5 --dns").unwrap();
        assert!(p.level && p.pages && p.a2a && p.auth && p.poppy && p.dns);
        let p = ask("https://example.com/pro --commerce").unwrap();
        assert!(p.commerce && !p.pages && !p.active);
        assert_eq!(p.paths, ["/", "/pro"]);
        let p = ask("https://example.com --poppy").unwrap();
        assert!(p.poppy && !p.pages && !p.auth && !p.a2a && !p.active);
    }
    #[test]
    fn real_calls_need_the_matching_host() {
        for line in [
            "https://example.com --active",
            "https://example.com --active --authorized example.org",
            "https://example.com --authorized",
            "https://example.com --level 4",
            "https://example.com --everything",
            "",
        ] {
            assert!(ask(line).is_err(), "{line}");
        }
        assert!(
            ask("https://example.com --active --authorized example.com")
                .unwrap()
                .active
        );
    }
    #[test]
    fn missing_is_not_wrong() {
        let out = json!({"a2a": {"found": false}, "auth": {"found": true, "ok": false, "issues": ["issuer"]}});
        let rows = rows(&out);
        assert_eq!(rows[0].0, Mark::Missing);
        assert_eq!(rows[1], (Mark::Wrong, "Agent sign-up: issuer".into()));
    }
    #[test]
    fn markdown_without_a_link_is_not_called_different() {
        let marks = |page: Value| -> Vec<Mark> {
            rows(&json!({"pages": [page]}))
                .iter()
                .map(|r| r.0)
                .collect()
        };
        let page = |extra: Value| {
            let mut p = json!({"path": "/", "markdown": true, "alternateMatches": false});
            p.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            p
        };
        assert_eq!(marks(page(json!({}))), [Mark::Fine, Mark::Missing]);
        assert_eq!(marks(page(json!({"alternate": "/a.md"}))), [Mark::Wrong]);
        assert_eq!(
            marks(page(
                json!({"alternate": "/a.md", "alternateMatches": true})
            )),
            [Mark::Fine]
        );
    }
    fn need(out: &Value, name: &str) -> bool {
        level(out)["needs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["name"] == name && n["ok"] == true)
    }
    #[test]
    fn sitemap_behind_a_redirect_or_in_robots_txt_is_found() {
        let robots = json!({"status": 200, "sitemaps": ["https://example.org/sitemap-index.xml"]});
        let redirected = json!({"pages": [{}], "discovery": {
            "/robots.txt": robots,
            "/sitemap.xml": {"status": 200, "redirects": ["https://example.org/sitemap-index.xml"]},
        }});
        assert!(need(&redirected, "robots.txt and a sitemap"));
        assert!(rows(&redirected).contains(&(
            Mark::Fine,
            "/sitemap.xml redirects to https://example.org/sitemap-index.xml".into()
        )));
        let declared = json!({"pages": [{}], "discovery": {
            "/robots.txt": robots,
            "/sitemap.xml": {"status": 404, "declared": [
                {"url": "https://cdn.example/sitemap.xml", "declaredIn": "robots.txt", "skipped": "on another host, not called"},
                {"url": "https://example.org/sitemap-index.xml", "declaredIn": "robots.txt", "status": 200},
            ]},
        }});
        assert!(need(&declared, "robots.txt and a sitemap"));
        assert!(rows(&declared).contains(&(
            Mark::Fine,
            "Sitemap https://example.org/sitemap-index.xml, declared in robots.txt".into()
        )));
        let elsewhere = json!({"pages": [{}], "discovery": {
            "/robots.txt": robots,
            "/sitemap.xml": {"status": 301, "location": "https://cdn.example/sitemap.xml", "notFollowed": "Expected same-origin HTTP(S) without credentials"},
        }});
        assert!(!need(&elsewhere, "robots.txt and a sitemap"));
        assert!(rows(&elsewhere).contains(&(
            Mark::Missing,
            "/sitemap.xml redirects to https://cdn.example/sitemap.xml, not followed".into()
        )));
    }
    #[test]
    fn content_policy_in_robots_txt_is_found() {
        let out = json!({"pages": [{"path": "/"}], "discovery": {"/robots.txt": {"status": 200, "policy": [
            {"rule": "Content-Signal", "userAgents": ["*"], "value": "search=yes, ai-train=no"},
        ]}}});
        assert!(need(&out, "Content use policy"));
        assert!(
            rows(&out).contains(&(
                Mark::Fine,
                "Content use policy in robots.txt for *: Content-Signal: search=yes, ai-train=no"
                    .into()
            ))
        );
        let header = json!({"pages": [{"path": "/", "policy": "ai-train=no"}], "discovery": {}});
        assert!(need(&header, "Content use policy"));
        assert!(rows(&header).contains(&(
            Mark::Fine,
            "Content use policy in the Content-Signal header of /: ai-train=no".into()
        )));
        let none = json!({"pages": [{"path": "/"}], "discovery": {}});
        assert!(!need(&none, "Content use policy"));
        assert!(
            rows(&none)
                .iter()
                .any(|r| r.0 == Mark::Missing && r.1.starts_with("Content use policy"))
        );
    }
    #[test]
    fn level_names_what_is_left() {
        let out =
            json!({"base": "x", "level": level(&json!({"pages": [{}], "a2a": {"ok": true}}))});
        let text = words(&out);
        assert!(
            text.contains("still needs")
                && text.contains("auth.md")
                && !text.contains("A2A agent card")
        );
    }
}
