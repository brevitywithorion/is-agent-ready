use super::*;

fn snapshots() -> (Snapshot, Snapshot) {
    (
        serde_json::from_str(include_str!("../../examples/citations/before.json")).unwrap(),
        serde_json::from_str(include_str!("../../examples/citations/after.json")).unwrap(),
    )
}

#[test]
fn compare_only_paired_successes() {
    let (before, after) = snapshots();
    let report = report(&after, Some(&before)).unwrap();
    let groups = report["summary"].as_array().unwrap();
    let overall = |kind: &str| {
        groups
            .iter()
            .find(|v| v["kind"] == kind && v["scope"].is_null())
            .unwrap()
    };
    let brand = overall("branded");
    assert_eq!(brand["paired"]["citationChangePercentagePoints"], -100.0);
    assert_eq!(brand["current"]["mentionedWithoutLink"], 1);
    let generic = overall("unbranded");
    assert_eq!(generic["paired"]["citationChangePercentagePoints"], 100.0);
    assert_eq!(generic["paired"]["before"]["available"], 1);
    assert_eq!(generic["current"]["available"], 1);
    assert_eq!(generic["current"]["unavailable"], 1);
    let rows = &report["results"];
    assert_eq!(rows[0]["change"], "lost");
    assert_eq!(rows[1]["change"], "gained");
    assert_eq!(rows[1]["before"]["otherDomains"], json!(["github.com"]));
    assert_eq!(
        rows[1]["current"]["directUrls"],
        json!(["https://docs.acorn.example/parity"])
    );
    assert_eq!(rows[2]["change"], "unpaired");
    assert!(groups.last().unwrap()["current"]["citationRate"].is_null());
}

#[test]
fn changed_models_and_prompts_are_unpaired() {
    let (before, mut after) = snapshots();
    after.results[0].engine.model = "v3".into();
    after.results[1].question.prompt.push('?');
    let result = report(&after, Some(&before)).unwrap();
    assert!(
        result["results"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["change"] == "unpaired")
    );
    assert!(result["summary"][0]["paired"]["citationChangePercentagePoints"].is_null());
}

#[test]
fn require_consistent_comparison_and_unique_rows() {
    let (mut before, mut after) = snapshots();
    assert!(report(&before, Some(&after)).is_err());
    after.target.domain = "other.example".into();
    assert!(report(&after, Some(&before)).is_err());
    before.results.push(after.results.remove(0));
    assert!(index(&before).is_err());
}

#[test]
fn mentions_and_citations_are_independent() {
    let (before, _) = snapshots();
    let matcher = before.target.matcher().unwrap();
    let observe = |answer: &str, url: &str| {
        Observation::observe("acorn.example", &matcher, answer, &[url.into()])
    };
    for url in [
        "https://acorn.example.other.org",
        "https://fakeacorn.example",
        "https://example.org/acorn.example",
    ] {
        let o = observe("ACORN TOOLS!", url).unwrap();
        assert!(o.mentioned && !o.cited());
    }
    let o = observe("Acorn Toolset", "https://ACORN.example/").unwrap();
    assert!(o.cited() && !o.mentioned);
    assert!(observe("text", "file:///local").is_err());
}

#[test]
fn plans_and_runs_round_trip() {
    let plan: Plan =
        serde_json::from_str(include_str!("../../examples/citations/rust-anything.json")).unwrap();
    assert_eq!(plan.prompts.len(), 5);
    let (before, _) = snapshots();
    let copy: Snapshot = serde_json::from_value(json!(before)).unwrap();
    assert_eq!(index(&copy).unwrap().len(), 3);
}
