//! Local memory for the skill. The caller verifies facts before submitting them.
use anyhow::{Context, Result, ensure};
use reqwest::Url;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::PathBuf,
};

fn merge(old: &Value, input: &Value, now: &str) -> Result<Value> {
    let incoming = input.as_object().context("expected a fact map")?;
    ensure!(!incoming.is_empty(), "empty refresh");
    let mut facts = old["facts"].as_object().context("invalid history")?.clone();
    let mut changed = vec![];
    let mut pending = vec![];
    for (name, item) in incoming {
        ensure!(!name.trim().is_empty(), "missing fact name");
        if item.is_null() || item["fallback"] == true || !item["error"].is_null() {
            continue;
        }
        let url = Url::parse(item["source"].as_str().context("source required")?)?;
        ensure!(
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && !item["value"].is_null(),
            "expected public HTTPS source and value for {name}"
        );
        let previous = facts.get(name);
        if previous.is_none_or(|p| p["value"] != item["value"] || p["source"] != item["source"]) {
            changed.push(json!({"name":name,"before":previous,"after":item["value"]}));
        }
        facts.insert(
            name.clone(),
            json!({"source":item["source"],"value":item["value"],"verifiedAt":now}),
        );
    }
    for name in facts
        .keys()
        .chain(incoming.keys().filter(|k| !facts.contains_key(*k)))
    {
        let item = &input[name];
        if item.is_null() || item["fallback"] == true || !item["error"].is_null() {
            pending.push(name.as_str());
        }
    }
    // Retry previously unavailable facts even if they have never had a value.
    if let Some(keys) = old["pending"].as_array() {
        for key in keys {
            let name = key.as_str().context("invalid pending key")?;
            if !facts.contains_key(name) && !incoming.contains_key(name) {
                pending.push(name);
            }
        }
    }
    Ok(
        json!({"origin":old["origin"],"lastAttempt":now,"previousComplete":old["lastComplete"],
        "lastComplete":if pending.is_empty(){json!(now)}else{old["lastComplete"].clone()},
        "pending":pending,"changed":changed,"facts":facts}),
    )
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let url = Url::parse(&args.next().context("expected site URL")?)?;
    ensure!(
        url.scheme() == "https" && url.username().is_empty() && url.password().is_none(),
        "expected HTTPS site"
    );
    let origin = url.origin().ascii_serialization();
    let action = args.next().unwrap_or_else(|| "show".into());
    ensure!(
        matches!(action.as_str(), "show" | "record") && args.next().is_none(),
        "use show or record"
    );
    let root = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .context("set XDG_STATE_HOME")?;
    ensure!(root.is_absolute(), "expected absolute state directory");
    let dir = root.join("is-agent-ready");
    fs::create_dir_all(&dir)?;
    let key: String = Sha256::digest(origin.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let path = dir.join(format!("{key}.json"));
    let mut input = Vec::new();
    if action == "record" {
        io::stdin().take(1_000_001).read_to_end(&mut input)?;
        ensure!(input.len() <= 1_000_000, "input too large");
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path.with_extension("lock"))?;
    lock.lock()?;
    let old: Value = match fs::read(&path) {
        Ok(data) => serde_json::from_slice(&data)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => json!({"origin":origin,"facts":{}}),
        Err(e) => return Err(e.into()),
    };
    ensure!(old["origin"] == origin, "wrong history");
    if action == "show" {
        println!("{old:#}");
        return Ok(());
    }
    let next = merge(
        &old,
        &serde_json::from_slice(&input)?,
        &chrono::Utc::now().to_rfc3339(),
    )?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&tmp)?;
    file.write_all(&serde_json::to_vec_pretty(&next)?)?;
    file.sync_all()?;
    drop(file);
    fs::rename(tmp, path)?;
    println!("{next:#}");
    ensure!(
        next["pending"].as_array().unwrap().is_empty(),
        "partial refresh, retry pending facts"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retain_and_retry() {
        let start = json!({"facts":{}});
        let data = json!({"tag":{"source":"https://example.com","value":"1"}});
        let first = merge(&start, &data, "a").unwrap();
        let partial = merge(&first, &json!({"tag":{"fallback":true},"stars":null}), "b").unwrap();
        assert_eq!(partial["lastComplete"], "a");
        assert_eq!(partial["facts"], first["facts"]);
        let retry = merge(&partial, &data, "c").unwrap();
        assert_eq!(retry["pending"], json!(["stars"]));
        assert_eq!(retry["changed"], json!([]));
        let done=merge(&retry,&json!({"tag":{"source":"https://example.com","value":"2"},"stars":{"source":"https://example.com","value":0}}),"d").unwrap();
        assert_eq!(done["lastComplete"], "d");
        assert_eq!(done["changed"][0]["before"]["value"], "1");
        assert_eq!(
            merge(&done, &data, "e").unwrap()["pending"],
            json!(["stars"])
        );
    }
    #[test]
    fn reject_incomplete_input() {
        let start = json!({"facts":{}});
        assert!(merge(&start, &json!({}), "a").is_err());
        assert!(
            merge(
                &start,
                &json!({"x":{"source":"https://example.com?token=x","value":1}}),
                "a"
            )
            .is_err()
        );
    }
}
