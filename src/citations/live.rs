use super::*;
use reqwest::blocking::Client;
use std::{env, io::Write, time::Duration};

fn provider(name: &str) -> Result<(&'static str, &'static str)> {
    match name {
        "openai" => Ok(("https://api.openai.com/v1/responses", "OPENAI_API_KEY")),
        "perplexity" => Ok((
            "https://api.perplexity.ai/chat/completions",
            "PERPLEXITY_API_KEY",
        )),
        _ => bail!("Unsupported live engine {name}. Import its results instead."),
    }
}

fn payload(engine: &Engine, prompt: &str) -> Value {
    if engine.engine == "openai" {
        json!({"model":engine.model,"input":prompt,"tools":[{"type":"web_search"}],"tool_choice":"required","store":false})
    } else {
        json!({"model":engine.model,"messages":[{"role":"user","content":prompt}]})
    }
}

fn parse(engine: &str, v: &Value) -> Result<Outcome> {
    let mut urls = Vec::new();
    let mut texts = Vec::new();
    if engine == "openai" {
        ensure!(v["status"] == "completed", "Incomplete OpenAI response");
        let output = v["output"].as_array().context("Missing output")?;
        ensure!(
            output
                .iter()
                .any(|x| x["type"] == "web_search_call" && x["status"] == "completed"),
            "No completed web search"
        );
        for msg in output.iter().filter(|m| m["type"] == "message") {
            for part in msg["content"]
                .as_array()
                .context("Missing message content")?
            {
                if part["type"] != "output_text" {
                    continue;
                }
                texts.push(part["text"].as_str().context("Missing answer text")?);
                for item in part["annotations"]
                    .as_array()
                    .context("Missing annotations")?
                {
                    if item["type"] == "url_citation" {
                        urls.push(&item["url"]);
                    }
                }
            }
        }
    } else {
        let choice = &v["choices"][0];
        ensure!(
            choice["finish_reason"] == "stop",
            "Incomplete Perplexity response"
        );
        texts.push(
            choice["message"]["content"]
                .as_str()
                .context("Missing answer text")?,
        );
        urls.extend(
            v["citations"]
                .as_array()
                .context("Missing citation metadata")?,
        );
    }
    let answer = texts.join("\n");
    ensure!(!answer.trim().is_empty(), "Empty answer");
    let citations = urls
        .into_iter()
        .map(|v| {
            let raw = v.as_str().context("Missing citation URL")?;
            public_url(raw)?;
            Ok(raw.to_owned())
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Outcome::Ok { answer, citations })
}

fn query(client: &Client, e: &Engine, p: &Prompt) -> Result<Outcome> {
    let (url, key) = provider(&e.engine)?;
    let token = env::var(key)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .with_context(|| format!("Missing {key}"))?;
    let response = client
        .post(url)
        .bearer_auth(token)
        .json(&payload(e, &p.prompt))
        .send()
        .context("Request failed")?;
    ensure!(response.status().is_success(), "HTTP {}", response.status());
    parse(
        &e.engine,
        &serde_json::from_slice(&crate::bounded(response)?)?,
    )
}

fn check(plan: &Plan) -> Result<()> {
    let matcher = plan.target.matcher()?;
    validate(&plan.engines, &plan.prompts, &matcher)?;
    ensure!(
        plan.engines.len().saturating_mul(plan.prompts.len()) <= 100,
        "Maximum 100 requests per run"
    );
    let mut engines = BTreeSet::new();
    for e in &plan.engines {
        provider(&e.engine)?;
        ensure!(engines.insert(e), "Duplicate engine and model");
    }
    let mut prompts = BTreeSet::new();
    for p in &plan.prompts {
        ensure!(prompts.insert(&p.prompt), "Duplicate prompt");
    }
    Ok(())
}

pub(super) fn collect(plan: Plan, out: &str) -> Result<Value> {
    check(&plan)?;
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(90))
        .build()?;
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(out)
        .context("Use a new snapshot path in an existing directory")?;
    let mut snapshot = Snapshot {
        target: plan.target,
        captured: Utc::now(),
        results: vec![],
    };
    for engine in plan.engines {
        for question in &plan.prompts {
            let result =
                query(&client, &engine, question).unwrap_or_else(|e| Outcome::Unavailable {
                    reason: e.to_string(),
                });
            snapshot.results.push(Row {
                engine: engine.clone(),
                question: question.clone(),
                result,
            });
        }
    }
    serde_json::to_writer_pretty(&mut file, &snapshot)?;
    file.flush()?;
    let failed = snapshot
        .results
        .iter()
        .filter(|r| matches!(r.result, Outcome::Unavailable { .. }))
        .count();
    if failed > 0 {
        eprintln!("{failed} unavailable results saved in {out}");
    }
    ensure!(
        failed < snapshot.results.len(),
        "No answers available. See {out} for details."
    );
    report(&snapshot, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn engine_metadata_is_required() {
        let o = json!({"status":"completed","output":[{"type":"web_search_call","status":"completed"},{"type":"message","content":[{"type":"output_text","text":"Visit https://other.example","annotations":[{"type":"url_citation","url":"https://source.example"}]}]}]});
        let r = json!(parse("openai", &o).unwrap());
        assert_eq!(r["citations"], json!(["https://source.example"]));
        let mut p = json!({"choices":[{"finish_reason":"stop","message":{"content":"Answer"}}],"citations":[]});
        assert_eq!(
            json!(parse("perplexity", &p).unwrap())["citations"],
            json!([])
        );
        p["citations"] = json!(["https://source.example"]);
        assert_eq!(
            json!(parse("perplexity", &p).unwrap())["citations"],
            r["citations"]
        );
        p["citations"] = Value::Null;
        assert!(parse("perplexity", &p).is_err());
        assert!(parse("openai", &json!({"status":"completed","output":[]})).is_err());
    }

    #[test]
    fn only_send_the_chosen_prompt() {
        let mut plan: Plan =
            serde_json::from_str(include_str!("../../examples/citations/rust-anything.json"))
                .unwrap();
        check(&plan).unwrap();
        for e in &plan.engines {
            let request = payload(e, "What is useful?");
            assert!(!request.to_string().contains("rustanything"));
        }
        plan.prompts[0].kind = Kind::Unbranded;
        assert!(check(&plan).is_err());
        plan.prompts[0].kind = Kind::Branded;
        plan.prompts.push(plan.prompts[0].clone());
        assert!(check(&plan).is_err());
    }
}
