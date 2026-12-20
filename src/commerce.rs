//! Inspect public discovery only. Never visit links in page or profile data.
use crate::{Audit, Reply, Url};
use anyhow::{Result, ensure};
use regex::Regex;
use serde_json::{Value, json};

fn secure(v: &Value) -> Option<Url> {
    Url::parse(v.as_str()?).ok().filter(|u| {
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.fragment().is_none()
    })
}

fn collect(v: &Value, offers: &mut Vec<Value>) {
    match v {
        Value::Object(o) => {
            if v["@type"] == "Offer" || v["@type"] == "https://schema.org/Offer" {
                let polar = secure(&v["url"]).is_some_and(|u| {
                    u.host_str() == Some("buy.polar.sh")
                        && u.port().is_none()
                        && u.query().is_none()
                        && u.path().strip_prefix("/polar_cl_").is_some_and(|id| {
                            !id.is_empty()
                                && id
                                    .bytes()
                                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                        })
                });
                offers.push(json!({"price":v["price"],"currency":v["priceCurrency"],"duration":v["priceSpecification"]["billingDuration"],"polar":polar}));
            }
            for item in o.values() {
                collect(item, offers)
            }
        }
        Value::Array(a) => {
            for item in a {
                collect(item, offers)
            }
        }
        _ => {}
    }
}

/// Offers in the JSON-LD blocks of a page. A block that does not parse is named in
/// `issues`, and the other blocks are still read.
fn offers(html: &str, issues: &mut Vec<String>) -> Vec<Value> {
    let scripts = Regex::new(
        r#"(?is)<script\s[^>]*?\btype\s*=\s*["']application/ld\+json["'][^>]*>(.*?)</script\s*>"#,
    )
    .expect("a valid pattern");
    let mut result = Vec::new();
    for (i, block) in scripts.captures_iter(html).enumerate() {
        match serde_json::from_str::<Value>(block[1].trim()) {
            Ok(doc) => collect(&doc, &mut result),
            Err(e) => issues.push(format!("JSON-LD block {} is not valid JSON: {e}", i + 1)),
        }
    }
    result
}

fn catalog(doc: &Value) -> Result<bool> {
    let u = &doc["ucp"];
    let version = u["version"].as_str().unwrap_or_default();
    ensure!(
        chrono::NaiveDate::parse_from_str(version, "%Y-%m-%d").is_ok()
            && u["capabilities"].is_object(),
        "Invalid UCP version or capabilities"
    );
    let Some(search) = u["capabilities"].get("dev.ucp.shopping.catalog.search") else {
        return Ok(false);
    };
    let valid = |x: &Value| {
        x["version"] == version && secure(&x["schema"]).is_some() && secure(&x["spec"]).is_some()
    };
    ensure!(
        search.as_array().is_some_and(|list| list.iter().any(valid)),
        "Invalid UCP search descriptor"
    );
    if let Some(services) = u["services"]["dev.ucp.shopping"].as_array()
        && !services.is_empty()
        && services
            .iter()
            .all(|x| matches!(x["transport"].as_str(), Some("mcp" | "a2a" | "embedded")))
    {
        return Ok(false);
    }
    ensure!(
        u["services"]["dev.ucp.shopping"]
            .as_array()
            .is_some_and(|list| list
                .iter()
                .any(|x| valid(x) && x["transport"] == "rest" && secure(&x["endpoint"]).is_some())),
        "No matching HTTPS UCP shopping REST service"
    );
    Ok(true)
}

fn acp(doc: &Value) -> Result<Value> {
    let protocol = &doc["protocol"];
    ensure!(protocol["name"] == "acp", "Expected ACP protocol name");
    let versions = protocol["supported_versions"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("Missing ACP versions"))?;
    let mut last = "";
    for v in versions {
        let date = v.as_str().unwrap_or_default();
        ensure!(
            date.len() == 10
                && chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
                && date > last,
            "Invalid ACP version sequence"
        );
        last = date;
    }
    ensure!(
        !last.is_empty() && protocol["version"] == last,
        "Expected current ACP version last"
    );
    ensure!(
        secure(&doc["api_base_url"]).is_some_and(|u| u.query().is_none()),
        "Expected HTTPS ACP base without credentials, query or fragment"
    );
    for (field, allowed) in [
        (&doc["transports"], &["rest", "mcp"][..]),
        (
            &doc["capabilities"]["services"],
            &["carts", "checkout", "orders", "delegate_payment"][..],
        ),
    ] {
        let entries = field
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("Missing ACP transports or services"))?;
        ensure!(
            !entries.is_empty()
                && entries.len() <= allowed.len()
                && entries
                    .iter()
                    .enumerate()
                    .all(|(i, x)| x.as_str().is_some_and(|s| allowed.contains(&s))
                        && !entries[..i].contains(x)),
            "Invalid ACP transports or services"
        );
    }
    Ok(
        json!({"version":last,"services":doc["capabilities"]["services"],"transports":doc["transports"]}),
    )
}

/// The UCP or ACP discovery document, when the reply is one. Its problems go to `issues`.
fn profile(
    name: &str,
    reply: &Reply,
    issues: &mut Vec<String>,
    check: impl Fn(&Value) -> Result<Value>,
) -> Option<Value> {
    let doc = match reply.document() {
        Ok(doc) => doc?,
        Err(e) => {
            issues.push(format!("{name} discovery: {e}"));
            return None;
        }
    };
    if !reply.mime().contains("json") {
        issues.push(format!("{name} discovery is served as {}", reply.mime()));
    }
    match check(&doc) {
        Ok(v) => Some(v),
        Err(e) => {
            issues.push(format!("{name} discovery: {e}"));
            Some(Value::Null)
        }
    }
}

impl Audit {
    pub(super) fn commerce(&self, paths: &[String]) -> Result<Value> {
        let (mut pages, mut issues, mut notes) = (Vec::new(), Vec::new(), Vec::new());
        let mut found = false;
        for path in paths {
            let r = self.read(path, "text/html", None)?;
            if r.status != 200 || !r.mime().starts_with("text/html") {
                notes.push(format!(
                    "{path} was not read for offers: HTTP {}, {}",
                    r.status,
                    r.mime()
                ));
                continue;
            }
            let mut problems = Vec::new();
            let items = offers(&r.text(), &mut problems);
            issues.extend(problems.into_iter().map(|p| format!("{path}: {p}")));
            found |= !items.is_empty();
            pages.push(json!({"path":path,"offers":items}));
        }
        let r = self.read("/.well-known/ucp", "application/json", None)?;
        let ucp = profile("UCP", &r, &mut issues, |doc| Ok(json!(catalog(doc)?)));
        found |= ucp.is_some();
        let search = ucp.is_some_and(|v| v == true);
        let response = self.read("/.well-known/acp.json", "application/json", None)?;
        let services = profile("ACP", &response, &mut issues, acp);
        found |= services.is_some();
        Ok(
            json!({"acpStatus":response.status,"acp":services,"pages":pages,"ucpStatus":r.status,"catalogSearchRest":search,"found":found,"ok":issues.is_empty(),"issues":issues,"notes":notes}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acp_discovery() {
        let original = json!({"protocol":{"name":"acp","version":"2026-04-17","supported_versions":["2026-04-17"]},"api_base_url":"https://example.org/acp","transports":["rest"],"capabilities":{"services":["carts","checkout"]}});
        assert_eq!(acp(&original).unwrap()["services"][0], "carts");
        for (pointer, value) in [
            ("/protocol/version", json!("2025-01-01")),
            (
                "/protocol/supported_versions",
                json!(["2026-04-17", "2026-04-17"]),
            ),
            ("/transports", json!([])),
            ("/capabilities/services", json!(["bad"])),
            ("/api_base_url", json!("http://example.org")),
        ] {
            let mut doc = original.clone();
            *doc.pointer_mut(pointer).unwrap() = value;
            assert!(acp(&doc).is_err());
        }
    }
    #[test]
    fn only_hosted_links() {
        let mut issues = Vec::new();
        let items = offers(
            r#"<SCRIPT type='application/ld+json'>{"@graph":[{"@type":"Offer","url":"https://buy.polar.sh/polar_cl_123"},{"@type":"Offer","url":"https://buy.polar.sh.example/polar_cl_123"}]}</SCRIPT>"#,
            &mut issues,
        );
        assert_eq!(items[0]["polar"], true);
        assert_eq!(items[1]["polar"], false);
        assert!(offers("<html></html>", &mut issues).is_empty());
        assert!(issues.is_empty());
    }
    #[test]
    fn one_broken_block_keeps_the_others() {
        let mut issues = Vec::new();
        let items = offers(
            r#"<script type="application/ld+json">{"@type":</script><script type="application/ld+json">{"@type":"Offer","price":"9"}</script>"#,
            &mut issues,
        );
        assert_eq!(items.len(), 1);
        assert_eq!(issues.len(), 1);
        assert!(issues[0].starts_with("JSON-LD block 1"), "{issues:?}");
    }
    #[test]
    fn absent_discovery_is_not_wrong() {
        use crate::tests::reply;
        let ucp = |r: &Reply, issues: &mut Vec<String>| {
            profile("UCP", r, issues, |doc| Ok(json!(catalog(doc)?)))
        };
        for (status, mime, body) in [
            (200, "text/html", "<!doctype html><div id=root></div>"),
            (
                403,
                "application/xml",
                "<Error><Code>AccessDenied</Code></Error>",
            ),
            (308, "text/plain", "Redirecting..."),
            (301, "", ""),
            (200, "text/plain", ""),
            (404, "application/json", "{}"),
        ] {
            let mut issues = Vec::new();
            assert_eq!(ucp(&reply(status, mime, body), &mut issues), None);
            assert!(issues.is_empty(), "{status} {mime}: {issues:?}");
        }
        let mut issues = Vec::new();
        let bad = ucp(&reply(200, "application/json", "{\"ucp\":"), &mut issues);
        assert_eq!((bad, issues.len()), (None, 1));
        let mut issues = Vec::new();
        let doc = r#"{"ucp":{"version":"2026-08-25","capabilities":{}}}"#;
        let empty = ucp(&reply(200, "application/json", doc), &mut issues);
        assert_eq!((empty, issues.len()), (Some(json!(false)), 0));
        let invalid = ucp(&reply(200, "text/plain", r#"{"ucp":{}}"#), &mut issues);
        assert_eq!(invalid, Some(Value::Null));
        assert_eq!(issues.len(), 2, "{issues:?}");
    }
    #[test]
    fn rest_discovery() {
        let d = json!({"version":"2026-08-25","schema":"https://example.com/schema","spec":"https://example.com/spec"});
        let mut doc = json!({"ucp":{"version":d["version"],"capabilities":{"dev.ucp.shopping.catalog.search":[d]},"services":{"dev.ucp.shopping":[d]}}});
        assert!(catalog(&doc).is_err());
        let service = &mut doc["ucp"]["services"]["dev.ucp.shopping"][0];
        service["transport"] = json!("rest");
        service["endpoint"] = json!("https://example.com/ucp");
        assert!(catalog(&doc).unwrap());
        doc["ucp"]["capabilities"] = json!({});
        assert!(!catalog(&doc).unwrap());
    }
}
