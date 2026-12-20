use super::*;

impl Audit {
    pub(super) fn follow_get(&self, path: &str, accept: &str) -> Result<(Url, Reply, usize)> {
        let mut url = resolve(&self.base, path)?;
        url.set_fragment(None);
        for n in 0..=5 {
            let r = self.read(url.as_str(), accept, None)?;
            if !matches!(r.status, 301 | 302 | 303 | 307 | 308) {
                return Ok((url, r, n));
            }
            let location = r.header("location");
            ensure!(!location.is_empty(), "Redirect without location");
            url = resolve(&url, location)?;
            url.set_fragment(None);
        }
        anyhow::bail!("Too many redirects")
    }
    fn discover(&self, path: &str, requested: &str) -> Result<Value> {
        let (url, r, hops) = self.follow_get(requested, "*/*")?;
        let mut info = json!({"status":r.status,"type":r.mime()});
        if hops > 0 || requested != path {
            info["resolvedPath"] = json!(url.path());
            info["redirects"] = json!(hops);
        }
        if r.status == 200 {
            if r.html() {
                info["warning"] = json!("HTML fallback")
            } else if path == "/robots.txt" {
                robots(&self.base, &r.text(), &mut info);
            } else if path == "/sitemap.xml" {
                if !valid_map(&r.text()) {
                    info["warning"] = json!("Expected sitemap XML");
                }
            } else if path.ends_with(".json") || path.ends_with("api-catalog") {
                let v: Value = serde_json::from_slice(&r.body)?;
                info["fields"] = json!(
                    v.as_object()
                        .context("Expected JSON object")?
                        .keys()
                        .take(12)
                        .collect::<Vec<_>>()
                );
                let skill = &v["skills"][0];
                if path.ends_with("agent-skills/index.json")
                    && let (Some(url), Some(digest)) =
                        (skill["url"].as_str(), skill["digest"].as_str())
                    && resolve(&self.base, url)?
                        .path()
                        .starts_with("/.well-known/agent-skills/")
                {
                    let file = self.read(url, "*/*", None)?;
                    info["firstDigestMatches"] =
                        json!(file.status == 200 && digest == fingerprint(&file.body));
                }
            }
        }
        Ok(info)
    }
}

// Use the same discovery evidence in the short audit and the full JSON output.
impl Audit {
    pub(super) fn discovery(&self) -> Value {
        let mut items = json!({});
        for path in DISCOVERY {
            items[path] = report(self.discover(path, path));
        }
        if !served_map(&items["/sitemap.xml"]) {
            for url in items["/robots.txt"]["sitemaps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if let Ok(mut alt) = self.discover("/sitemap.xml", url)
                    && served_map(&alt)
                {
                    alt["source"] = json!("robots.txt");
                    alt["originalStatus"] = items["/sitemap.xml"]["status"].clone();
                    items["/sitemap.xml"] = alt;
                    break;
                }
            }
        }
        items
    }
}

fn served_map(item: &Value) -> bool {
    item["status"] == 200 && item["warning"].is_null()
}

fn valid_map(xml: &str) -> bool {
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return false;
    };
    let root = doc.root_element();
    let entry = match root.tag_name().name() {
        "urlset" => "url",
        "sitemapindex" => "sitemap",
        _ => return false,
    };
    root.children().any(|node| {
        node.tag_name().name() == entry
            && node.children().any(|child| {
                child.tag_name().name() == "loc"
                    && child.text().is_some_and(|s| !s.trim().is_empty())
            })
    })
}

fn robots(base: &Url, text: &str, info: &mut Value) {
    let mut maps = Vec::new();
    let mut group = false;
    let mut ai = false;
    let mut wildcard = false;
    let mut named_rules = false;
    let mut wildcard_rules = false;
    let mut rules = false;
    let mut saw_rule = false;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let Some((key, value)) = line.split('#').next().unwrap_or("").split_once(':') else {
            continue;
        };
        let value = value.trim();
        if key.trim().eq_ignore_ascii_case("user-agent") {
            if saw_rule {
                ai = false;
                wildcard = false;
                saw_rule = false;
            }
            group = !value.is_empty();
            // RFC 9309 section 2.2.1: a crawler without a matching group
            // uses the wildcard group. Keep both sources visible in mixed files.
            wildcard |= value == "*";
            ai |= matches!(
                value.to_ascii_lowercase().as_str(),
                "gptbot"
                    | "chatgpt-user"
                    | "oai-searchbot"
                    | "claudebot"
                    | "claude-user"
                    | "claude-searchbot"
                    | "google-extended"
                    | "perplexitybot"
                    | "ccbot"
                    | "applebot-extended"
                    | "bytespider"
            );
        } else if group
            && matches!(
                key.trim().to_ascii_lowercase().as_str(),
                "allow" | "disallow"
            )
        {
            saw_rule = true;
            rules = true;
            if value.starts_with('/') {
                named_rules |= ai;
                wildcard_rules |= wildcard;
            }
        }
        if value.is_empty() {
            continue;
        }
        match key.trim().to_ascii_lowercase().as_str() {
            "sitemap" if maps.len() < 3 => {
                if let Ok(mut url) = resolve(base, value) {
                    url.set_fragment(None);
                    if url.path() != "/sitemap.xml" && !maps.contains(&url.to_string()) {
                        maps.push(url.to_string());
                    }
                }
            }
            key @ ("content-signal" | "content-usage") if info["policy"].is_null() => {
                info["policy"] = json!(value);
                info["policySource"] = json!(key);
            }
            _ => {}
        }
    }
    info["rules"] = json!(rules);
    info["aiBotRules"] = json!(named_rules || wildcard_rules);
    info["aiBotRuleSource"] = json!(match (named_rules, wildcard_rules) {
        (true, true) => Some("mixed"),
        (true, false) => Some("explicit"),
        (false, true) => Some("wildcard"),
        _ => None,
    });
    if !maps.is_empty() {
        info["sitemaps"] = json!(maps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ai_rules_include_wildcard_fallback() {
        let base = Url::parse("https://example.org/").unwrap();
        for (text, source) in [
            (
                "User-agent: *\nAllow: /\nContent-Signal: search=yes, ai-input=yes, ai-train=no",
                Some("wildcard"),
            ),
            (
                "USER-AGENT: * # default\r\nDisallow: /private/",
                Some("wildcard"),
            ),
            ("User-agent: GPTBot\nAllow: /", Some("explicit")),
            (
                "User-agent: *\nAllow: /\nUser-agent: GPTBot\nDisallow: /",
                Some("mixed"),
            ),
            (
                "User-agent: *\nUser-agent: Other\nAllow: /",
                Some("wildcard"),
            ),
            ("User-agent: *\n# Allow: /\nSitemap: /map.xml", None),
            (
                "User-agent: *\nDisallow:\nUser-agent: Other\nAllow: /",
                None,
            ),
            ("User-agent: *\nAllow: invalid", None),
            ("User-agent: Other\nAllow: /", None),
        ] {
            let mut info = json!({});
            robots(&base, text, &mut info);
            assert_eq!(info["aiBotRules"], source.is_some(), "{text}");
            assert_eq!(info["aiBotRuleSource"], json!(source), "{text}");
        }
    }

    #[test]
    fn robots_directives_are_bounded_and_same_origin() {
        let mut info = json!({});
        let base = Url::parse("https://example.org/").unwrap();
        robots(
            &base,
            "# Content-Signal: ignored\nContent-Signal: # empty\ncOnTeNt-Usage: ai=n # note\nSitemap: //evil.test/map\nSitemap: https://user@example.org/test\nSitemap: /index.xml\nSitemap: /index.xml\nSitemap: /two\nSitemap: /three\nSitemap: /four",
            &mut info,
        );
        assert_eq!(info["policy"], "ai=n");
        assert_eq!(info["policySource"], "content-usage");
        assert_eq!(
            info["sitemaps"],
            json!([
                "https://example.org/index.xml",
                "https://example.org/two",
                "https://example.org/three"
            ])
        );
    }
    #[test]
    fn sitemap_structures() {
        assert!(valid_map(
            "<sitemapindex><sitemap><loc>https://site.test/x.xml</loc></sitemap></sitemapindex>"
        ));
        assert!(valid_map(
            "<urlset><url><loc>https://site.test/</loc></url></urlset>"
        ));
        for invalid in [
            "",
            "<html/>",
            "<urlset/>",
            "<urlset><url><loc/></url></urlset>",
        ] {
            assert!(!valid_map(invalid));
        }
    }
}
