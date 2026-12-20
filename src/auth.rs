use crate::{Audit, a2a::secret};
use anyhow::Result;
use serde_json::{Value, json};

const SERVER: &str = "/.well-known/oauth-authorization-server";
const RESOURCE: &str = "/.well-known/oauth-protected-resource";
pub const JWT_BEARER: &str = "urn:ietf:params:oauth:grant-type:jwt-bearer";

impl Audit {
    /// /auth.md and the OAuth metadata next to it, held against each other. Only reads.
    pub fn auth(&self) -> Result<Value> {
        let read = |path| -> Result<Option<Value>> {
            let doc = self.read(path, "*/*", None)?.document()?;
            anyhow::ensure!(
                doc.as_ref().is_none_or(Value::is_object),
                "{path}: expected a JSON object"
            );
            Ok(doc)
        };
        let (server, resource) = (read(SERVER)?, read(RESOURCE)?);
        let guide = self.read("/auth.md", "*/*", None)?;
        let guide = (guide.status == 200 && !guide.html()).then(|| guide.text().into_owned());
        let origin = match (&server, self.local()) {
            (Some(s), true) => s["issuer"].as_str().unwrap_or_default().to_owned(),
            _ => self.base.origin().ascii_serialization(),
        };
        Ok(summary(
            &origin,
            guide.as_deref(),
            server.as_ref(),
            resource.as_ref(),
        ))
    }
}

/// Agent sign-up is there when /auth.md or `agent_auth` is. Plain OAuth metadata without
/// either is only reported as seen. Once sign-up is there, every document must match it.
fn summary(
    origin: &str,
    guide: Option<&str>,
    server: Option<&Value>,
    resource: Option<&Value>,
) -> Value {
    let documents = json!({
        "authMd": guide.is_some(), "authorizationServer": server.is_some(), "protectedResource": resource.is_some(),
    });
    if guide.is_none() && server.is_none_or(|s| s.get("agent_auth").is_none()) {
        if server.is_none() && resource.is_none() {
            return json!({"found": false});
        }
        return json!({
            "found": false,
            "documents": documents,
            "seen": "OAuth metadata seen, no agent_auth or /auth.md",
        });
    }
    let issues = issues(origin, guide, server, resource);
    let server = server.cloned().unwrap_or_default();
    json!({
        "found": true,
        "ok": issues.is_empty(),
        "documents": documents,
        "identityTypes": server["agent_auth"]["identity_types_supported"],
        "scopes": server["scopes_supported"],
        "issues": issues,
    })
}

pub fn issues(
    origin: &str,
    guide: Option<&str>,
    server: Option<&Value>,
    resource: Option<&Value>,
) -> Vec<String> {
    let mut out = Vec::new();
    let own = |url: &Value| {
        url.as_str().is_some_and(|u| {
            u.strip_prefix(origin)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    };
    let lists = |v: &Value, item: &str| v.as_array().is_some_and(|a| a.iter().any(|x| x == item));
    let Some(server) = server else {
        out.push(format!("{SERVER} is missing"));
        return out;
    };
    if server["issuer"] != origin {
        out.push(format!("issuer must be exactly {origin}"));
    }
    if server["response_types_supported"].as_array().is_none() {
        out.push("response_types_supported is required, even when it is empty".into());
    }
    let agent = &server["agent_auth"];
    let mut endpoints = vec![("token_endpoint", &server["token_endpoint"])];
    if agent.is_object() {
        endpoints.push(("revocation_endpoint", &server["revocation_endpoint"]));
        endpoints.push(("agent_auth.identity_endpoint", &agent["identity_endpoint"]));
        endpoints.push(("agent_auth.skill", &agent["skill"]));
        let types = &agent["identity_types_supported"];
        if types.as_array().is_none_or(|t| t.is_empty()) {
            out.push("agent_auth.identity_types_supported is empty".into());
        }
        if !lists(&server["grant_types_supported"], JWT_BEARER) {
            out.push(
                "grant_types_supported lacks the JWT bearer grant that agent sign-up uses".into(),
            );
        }
        if lists(types, "identity_assertion")
            && agent["identity_assertion"]["assertion_types_supported"]
                .as_array()
                .is_none()
        {
            out.push("identity_assertion is offered without assertion_types_supported".into());
        }
    } else {
        out.push("agent_auth is missing, so agents cannot find the sign-up".into());
    }
    for (name, url) in &endpoints {
        if url.is_null() {
            out.push(format!("{name} is missing"));
        } else if !own(url) {
            out.push(format!("{name} is on another host"));
        }
    }
    match resource {
        None => out.push(format!("{RESOURCE} is missing")),
        Some(r) => {
            if !own(&r["resource"]) {
                out.push("resource in the protected resource metadata is not this site".into());
            }
            if !lists(
                &r["authorization_servers"],
                server["issuer"].as_str().unwrap_or_default(),
            ) {
                out.push("authorization_servers does not name the issuer".into());
            }
            if !lists(&r["bearer_methods_supported"], "header") {
                out.push("bearer_methods_supported does not list header".into());
            }
            for scope in r["scopes_supported"].as_array().into_iter().flatten() {
                if !server["scopes_supported"]
                    .as_array()
                    .is_some_and(|s| s.contains(scope))
                {
                    out.push(format!(
                        "scope {scope} is not offered by the authorization server"
                    ));
                }
            }
        }
    }
    match guide {
        None => out.push("/auth.md is missing".into()),
        Some(text) => {
            if !text
                .lines()
                .any(|l| l.starts_with("# ") && l.to_lowercase().contains("auth.md"))
            {
                out.push("/auth.md has no main heading that names auth.md".into());
            }
            for (name, url) in endpoints.iter().filter(|(n, _)| *n != "agent_auth.skill") {
                if url.as_str().is_some_and(|u| !text.contains(u)) {
                    out.push(format!("/auth.md does not give the address of {name}"));
                }
            }
            for kind in ["anonymous", "service_auth", "identity_assertion"] {
                if lists(&agent["identity_types_supported"], kind) && !text.contains(kind) {
                    out.push(format!("/auth.md does not explain {kind}"));
                }
            }
            if secret(text) {
                out.push("/auth.md seems to hold a key or token".into());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const O: &str = "https://example.com";
    const GUIDE: &str = "# auth.md\nanonymous\nhttps://example.com/agent/identity https://example.com/oauth2/token https://example.com/oauth2/revoke";
    fn server() -> Value {
        json!({
            "issuer": O, "token_endpoint": "https://example.com/oauth2/token",
            "revocation_endpoint": "https://example.com/oauth2/revoke", "response_types_supported": [],
            "grant_types_supported": [JWT_BEARER], "scopes_supported": ["tasks:read"],
            "agent_auth": {"skill": "https://example.com/auth.md", "identity_endpoint": "https://example.com/agent/identity", "identity_types_supported": ["anonymous"]},
        })
    }
    fn resource() -> Value {
        json!({"resource": O, "authorization_servers": [O], "scopes_supported": ["tasks:read"], "bearer_methods_supported": ["header"]})
    }
    fn found(path: &str, value: Value) -> String {
        let (mut s, mut r) = (server(), resource());
        let (place, path) = match path.strip_prefix("resource") {
            Some(path) => (&mut r, path),
            None => (&mut s, path),
        };
        *place.pointer_mut(path).unwrap() = value;
        issues(O, Some(GUIDE), Some(&s), Some(&r)).join("\n")
    }
    #[test]
    fn matching_documents_pass() {
        assert!(issues(O, Some(GUIDE), Some(&server()), Some(&resource())).is_empty());
    }
    #[test]
    fn differences_are_found() {
        assert!(found("/issuer", json!("https://example.com/")).contains("issuer must be exactly"));
        assert!(
            found("/token_endpoint", json!("https://example.com.evil.test/t"))
                .contains("another host")
        );
        assert!(found("/agent_auth", Value::Null).contains("agent_auth is missing"));
        assert!(
            found(
                "/agent_auth/identity_types_supported",
                json!(["service_auth"])
            )
            .contains("does not explain")
        );
        assert!(found("/grant_types_supported", json!([])).contains("JWT bearer"));
        assert!(found("/scopes_supported", json!([])).contains("not offered"));
        assert!(
            found(
                "resource/authorization_servers",
                json!(["https://other.test"])
            )
            .contains("does not name")
        );
        assert!(found("resource/bearer_methods_supported", json!(["query"])).contains("header"));
        let no_guide = issues(O, None, Some(&server()), Some(&resource()));
        assert_eq!(no_guide, ["/auth.md is missing"]);
    }
    #[test]
    fn plain_oauth_is_not_sign_up() {
        let malformed = summary(O, None, Some(&json!({"agent_auth":null})), None);
        assert_eq!(malformed["found"], true);
        assert_eq!(malformed["ok"], false);
        let mut plain = server();
        plain.as_object_mut().unwrap().remove("agent_auth");
        for (s, r) in [
            (Some(&plain), None),
            (None, Some(resource())),
            (Some(&plain), Some(resource())),
        ] {
            let out = summary(O, None, s, r.as_ref());
            assert_eq!(out["found"], false, "{out}");
            assert!(out["issues"].is_null() && out["seen"].is_string());
        }
        assert_eq!(summary(O, None, None, None), json!({"found": false}));
    }
    #[test]
    fn sign_up_still_needs_every_document() {
        let only_guide = summary(O, Some(GUIDE), None, None);
        assert_eq!(only_guide["found"], true);
        assert_eq!(
            only_guide["issues"],
            json!([format!("{SERVER} is missing")])
        );
        let only_server = summary(O, None, Some(&server()), None);
        assert_eq!(only_server["ok"], false);
        assert_eq!(
            only_server["issues"],
            json!([format!("{RESOURCE} is missing"), "/auth.md is missing"])
        );
        let mut plain = server();
        plain.as_object_mut().unwrap().remove("agent_auth");
        let issues = summary(O, Some(GUIDE), Some(&plain), Some(&resource()))["issues"].to_string();
        assert!(issues.contains("agent_auth is missing"), "{issues}");
    }
}
