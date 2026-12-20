//! Inspect public discovery only. Never visit links in page or profile data.
use crate::{Audit, Url};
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

fn offers(html: &str) -> Result<Vec<Value>> {
    let scripts = Regex::new(
        r#"(?is)<script\s[^>]*?\btype\s*=\s*["']application/ld\+json["'][^>]*>(.*?)</script\s*>"#,
    )?;
    let mut result = Vec::new();
    for block in scripts.captures_iter(html) {
        let doc: Value = serde_json::from_str(block[1].trim())?;
        collect(&doc, &mut result);
    }
    Ok(result)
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

impl Audit {
    pub(super) fn commerce(&self, paths: &[String]) -> Result<Value> {
        let mut pages = Vec::new();
        let mut found = false;
        for path in paths {
            let r = self.read(path, "text/html", None)?;
            ensure!(
                r.status == 200 && r.mime().starts_with("text/html"),
                "{path} expected HTML, received HTTP {}",
                r.status
            );
            let items = offers(&r.text())?;
            found |= !items.is_empty();
            pages.push(json!({"path":path,"offers":items}));
        }
        let r = self.read("/.well-known/ucp", "application/json", None)?;
        let search = match r.status {
            404 | 410 => false,
            200 => {
                ensure!(
                    r.mime().starts_with("application/json"),
                    "UCP discovery expected JSON"
                );
                found = true;
                catalog(&serde_json::from_slice(&r.body)?)?
            }
            status => anyhow::bail!("UCP discovery returned HTTP {status}"),
        };
        Ok(
            json!({"pages":pages,"ucpStatus":r.status,"catalogSearchRest":search,"found":found,"ok":true,"issues":[]}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_hosted_links() {
        let items=offers(r#"<SCRIPT type='application/ld+json'>{"@graph":[{"@type":"Offer","url":"https://buy.polar.sh/polar_cl_123"},{"@type":"Offer","url":"https://buy.polar.sh.example/polar_cl_123"}]}</SCRIPT>"#).unwrap();
        assert_eq!(items[0]["polar"], true);
        assert_eq!(items[1]["polar"], false);
        assert!(offers("<html></html>").unwrap().is_empty());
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
