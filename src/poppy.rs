//! Read-only Poppy discovery. Never follow a supplied endpoint or redirect.
use crate::Audit;
use anyhow::{Context, Result, anyhow, ensure};
use reqwest::Url;
use serde_json::{Value, json};

fn text(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}
fn https(v: &Value) -> bool {
    v.as_str()
        .and_then(|s| Url::parse(s).ok())
        .is_some_and(|u| {
            u.scheme() == "https"
                && u.username().is_empty()
                && u.password().is_none()
                && u.fragment().is_none()
        })
}
fn contains(v: &Value, s: &str) -> bool {
    v.as_array().is_some_and(|a| a.iter().any(|x| x == s))
}
/// Checks the manifest and the issuer binding. Returns a note when the issuer is on
/// another host, which a same-origin audit cannot check.
fn validate(
    origin: &str,
    m: &Value,
    r: Option<&Value>,
    server: Option<&Value>,
) -> Result<Option<String>> {
    let url = Url::parse(origin)?;
    ensure!(
        url.scheme() == "https"
            && m["organization"]["domain"].as_str() == url.host_str()
            && text(&m["organization"]["name"]),
        "organization must name this HTTPS host"
    );
    ensure!(
        matches!(m["protocol_version"].as_str(), Some("1.0" | "0.1")),
        "unsupported protocol_version"
    );
    let mut offered = false;
    if let Some(web) = m.get("web") {
        ensure!(
            web.is_object() && web.get("browser_session_endpoint").is_none_or(https),
            "invalid web settings"
        );
        offered = true;
    }
    if let Some(auth) = m.get("auth") {
        ensure!(
            auth.is_object() && auth.get("disabled").is_none_or(Value::is_boolean),
            "invalid auth settings"
        );
    }
    let mut signed = false;
    for (kind, key) in [("apis", "url"), ("agent", "endpoint")] {
        if let Some(section) = m.get(kind) {
            let entries = if kind == "agent" {
                &section["protocols"]
            } else {
                section
            };
            let list = entries
                .as_array()
                .context("expected apis or agent.protocols array")?;
            ensure!(!list.is_empty(), "empty {kind} list");
            for entry in list {
                ensure!(
                    text(&entry["type"]) && text(&entry["description"]) && https(&entry[key]),
                    "invalid {kind} entry: provide type, description and HTTPS {key}"
                );
                signed |= kind == "agent" && entry["access"] == "signed_in";
            }
            offered = true;
        }
    }
    ensure!(offered, "missing web, apis or agent");
    let issuer = &m["auth"]["issuer"];
    let Some(resource) = r else {
        ensure!(
            !signed && m["auth"].get("issuer").is_none(),
            "issuer or signed-in access requires resource metadata"
        );
        return Ok(None);
    };
    ensure!(
        !signed || m["auth"]["disabled"] != true,
        "signed-in access conflicts with disabled sign-in"
    );
    ensure!(
        resource["resource"] == origin,
        "protected resource must equal the exact origin"
    );
    let servers = &resource["authorization_servers"];
    ensure!(
        servers.as_array().is_some_and(|a| !a.is_empty()),
        "missing authorization_servers in resource metadata"
    );
    let entries = servers.as_array().unwrap();
    ensure!(
        entries
            .iter()
            .all(|u| https(u) && !u.as_str().unwrap().contains('?')),
        "invalid authorization server URL"
    );
    let selected = match m["auth"].get("issuer") {
        Some(_) => issuer,
        None if entries.len() == 1 => &entries[0],
        None => anyhow::bail!("select the matching issuer"),
    };
    ensure!(entries.contains(selected), "select the matching issuer");
    if selected != origin {
        return Ok(Some(
            "external issuer cannot be verified in a same-origin audit".into(),
        ));
    }
    let s = server.context("missing issuer metadata")?;
    ensure!(
        s["issuer"] == origin && contains(&s["protected_resources"], origin),
        "issuer must list this origin in protected_resources"
    );
    ensure!(
        https(&s["token_endpoint"]) && https(&s["revocation_endpoint"]),
        "expected HTTPS token and revocation endpoints"
    );
    let grants = &s["grant_types_supported"];
    ensure!(
        contains(grants, "refresh_token"),
        "missing refresh_token grant"
    );
    for (grant, endpoint) in [
        ("authorization_code", "authorization_endpoint"),
        (
            "urn:ietf:params:oauth:grant-type:device_code",
            "device_authorization_endpoint",
        ),
    ] {
        ensure!(
            !contains(grants, grant) || https(&s[endpoint]),
            "missing HTTPS {endpoint}"
        );
    }
    Ok(None)
}

impl Audit {
    pub fn poppy(&self) -> Result<Value> {
        let read = |path: &str| -> Result<(u16, Option<Value>)> {
            let res = self.read(path, "application/json", None)?;
            let doc = res.document().map_err(|e| anyhow!("{path}: {e}"))?;
            Ok((res.status, doc))
        };
        let (status, m) = read("/.well-known/poppy.json")?;
        let Some(m) = m else {
            return Ok(json!({"found":false,"status":status}));
        };
        let r = read("/.well-known/oauth-protected-resource")?.1;
        let s = if r.is_some() {
            read("/.well-known/oauth-authorization-server")?.1
        } else {
            None
        };
        let origin = self.base.origin().ascii_serialization();
        let (issues, notes) = match validate(&origin, &m, r.as_ref(), s.as_ref()) {
            Ok(note) => (vec![], Vec::from_iter(note)),
            Err(e) => (vec![e.to_string()], vec![]),
        };
        Ok(
            json!({"found":true,"ok":issues.is_empty(),"issues":issues,"notes":notes,"protocolVersion":m["protocol_version"],"signedOutOnly":r.is_none() || m["auth"]["disabled"]==true}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_out_and_bound() {
        let o = "https://example.com";
        let mut m = json!({"protocol_version":"1.0","organization":{"name":"Example","domain":"example.com"},"web":{}});
        assert!(validate(o, &m, None, None).is_ok());
        m["auth"] = json!({"issuer":o,"disabled":true});
        assert!(validate(o, &m, None, None).is_err());
        let r = json!({"resource":o,"authorization_servers":[o]});
        let s = json!({"issuer":o,"protected_resources":[o],"token_endpoint":"https://example.com/t","revocation_endpoint":"https://example.com/r","grant_types_supported":["refresh_token"]});
        let check = |m: &Value, s: &Value| validate(o, m, Some(&r), Some(s));
        check(&m, &s).unwrap();
        for k in [
            "issuer",
            "protected_resources",
            "token_endpoint",
            "revocation_endpoint",
            "grant_types_supported",
        ] {
            let mut bad = s.clone();
            bad[k] = Value::Null;
            assert!(check(&m, &bad).is_err());
        }
        m["apis"] = json!([{"type":"mcp","url":"http://example.com/mcp","description":"Search"}]);
        assert!(check(&m, &s).is_err());
        m["apis"][0]["url"] = json!("https://example.com/mcp");
        check(&m, &s).unwrap();
        m["organization"]["domain"] = json!("elsewhere.test");
        assert!(check(&m, &s).is_err());
    }
    #[test]
    fn external_issuer_is_a_note() {
        let o = "https://example.com";
        let m = json!({"protocol_version":"1.0","organization":{"name":"Example","domain":"example.com"},"web":{}});
        let r = json!({"resource":o,"authorization_servers":["https://auth.example.net"]});
        let note = validate(o, &m, Some(&r), None).unwrap().unwrap();
        assert!(note.contains("external issuer"));
        let mut mismatch = m.clone();
        mismatch["auth"] = json!({"issuer":o});
        assert!(validate(o, &mismatch, Some(&r), None).is_err());
        for invalid in [json!(null), json!("bad"), json!("http://other.test")] {
            let r = json!({"resource":o,"authorization_servers":[invalid]});
            assert!(validate(o, &m, Some(&r), None).is_err());
        }
        let r = json!({"resource":o,"authorization_servers":[]});
        assert!(validate(o, &m, Some(&r), None).is_err());
    }
}
