use serde_json::Value;

/// Messages of A2A 1.0, from specification/a2a.proto in a2aproject/A2A.
/// `!` is required, `*` is a list, `|` is one choice of a group, and the kind comes after `:`.
const A2A: &str = "\
AgentCard name! description! supportedInterfaces!*:AgentInterface provider:AgentProvider version! documentationUrl capabilities!:AgentCapabilities securitySchemes:map=SecurityScheme securityRequirements*:any defaultInputModes!* defaultOutputModes!* skills!*:AgentSkill signatures*:any iconUrl
AgentInterface url! protocolBinding! tenant protocolVersion!
AgentProvider url! organization!
AgentCapabilities streaming:bool pushNotifications:bool extensions*:AgentExtension extendedAgentCard:bool
AgentExtension uri description required:bool params:any
AgentSkill id! name! description! tags!* examples* inputModes* outputModes* securityRequirements*:any
SecurityScheme apiKeySecurityScheme|:any httpAuthSecurityScheme|:HTTPAuthSecurityScheme oauth2SecurityScheme|:any openIdConnectSecurityScheme|:any mtlsSecurityScheme|:any
HTTPAuthSecurityScheme description scheme! bearerFormat
SendMessageResponse task|:Task message|:Message
Task id! contextId status!:TaskStatus artifacts*:Artifact history*:Message metadata:any
TaskStatus state!:TaskState message:Message timestamp
Artifact artifactId! name description parts!*:Part metadata:any extensions*
Message messageId! contextId taskId role!:Role parts!*:Part metadata:any extensions* referenceTaskIds*
Part text| raw| url| data|:any metadata:any filename mediaType
ListTasksResponse tasks!*:Task nextPageToken! pageSize!:int totalSize!:int";
const STATES: [&str; 8] = [
    "SUBMITTED",
    "WORKING",
    "COMPLETED",
    "FAILED",
    "CANCELED",
    "INPUT_REQUIRED",
    "REJECTED",
    "AUTH_REQUIRED",
];

/// Where `value` differs from the A2A message `kind`.
pub fn differences(value: &Value, kind: &str) -> Vec<String> {
    let mut out = Vec::new();
    check(value, kind, kind, &mut out);
    out.truncate(40);
    out
}

fn check(value: &Value, kind: &str, at: &str, out: &mut Vec<String>) {
    if let Some(inner) = kind.strip_prefix("map=") {
        match value.as_object() {
            Some(map) => map
                .iter()
                .for_each(|(k, v)| check(v, inner, &format!("{at}.{k}"), out)),
            None => out.push(format!("{at}: expected an object")),
        }
        return;
    }
    let plain = match kind {
        "any" => true,
        "text" => value.is_string(),
        "bool" => value.is_boolean(),
        "int" => value.is_i64() || value.is_u64(),
        "Role" => matches!(value.as_str(), Some("ROLE_USER" | "ROLE_AGENT")),
        "TaskState" => value
            .as_str()
            .and_then(|s| s.strip_prefix("TASK_STATE_"))
            .is_some_and(|s| STATES.contains(&s)),
        _ => return message(value, kind, at, out),
    };
    if !plain {
        out.push(format!("{at}: not a valid {kind}"));
    }
}

fn message(value: &Value, kind: &str, at: &str, out: &mut Vec<String>) {
    let Some(map) = value.as_object() else {
        return out.push(format!("{at}: expected an object"));
    };
    let shape = A2A
        .lines()
        .find_map(|l| l.strip_prefix(kind)?.strip_prefix(' '))
        .expect("every kind in the table is defined");
    let (mut known, mut choices, mut chosen) = (Vec::new(), 0, 0);
    for field in shape.split(' ') {
        let (name, kind) = field.split_once(':').unwrap_or((field, "text"));
        let (required, list, choice) = (name.contains('!'), name.contains('*'), name.contains('|'));
        let name = name.trim_end_matches(['!', '*', '|']);
        known.push(name);
        choices += usize::from(choice);
        let at = format!("{at}.{name}");
        match map.get(name) {
            None if required => out.push(format!("{at}: required")),
            None => {}
            Some(Value::Array(items)) if list => {
                for (i, item) in items.iter().enumerate() {
                    check(item, kind, &format!("{at}[{i}]"), out);
                }
                if required && items.is_empty() && name != "tasks" {
                    out.push(format!("{at}: must not be empty"));
                }
            }
            Some(_) if list => out.push(format!("{at}: expected a list")),
            Some(v) => {
                chosen += usize::from(choice);
                check(v, kind, &at, out);
            }
        }
    }
    if choices > 0 && chosen != 1 {
        out.push(format!(
            "{at}: expected exactly one kind of content, found {chosen}"
        ));
    }
    for name in map.keys().filter(|k| !known.contains(&k.as_str())) {
        out.push(format!("{at}.{name}: not part of A2A 1.0"));
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;
    pub fn card() -> Value {
        json!({
            "name": "Example", "description": "An example agent", "version": "1.0.0",
            "supportedInterfaces": [{"url": "https://example.com/a2a", "protocolBinding": "JSONRPC", "protocolVersion": "1.0"}],
            "capabilities": {"streaming": false},
            "defaultInputModes": ["text/plain"], "defaultOutputModes": ["text/plain"],
            "skills": [{"id": "search-docs", "name": "Search", "description": "Search the docs", "tags": ["docs"]}],
            "securitySchemes": {"saved": {"httpAuthSecurityScheme": {"scheme": "Bearer"}}},
        })
    }
    #[test]
    fn a_correct_card_has_no_differences() {
        assert_eq!(differences(&card(), "AgentCard"), Vec::<String>::new());
    }
    #[test]
    fn wrong_cards_are_explained() {
        let with = |path: &str, value: Value| {
            let mut c = card();
            *c.pointer_mut(path).unwrap() = value;
            differences(&c, "AgentCard").join("\n")
        };
        assert!(with("/name", json!(5)).contains("AgentCard.name: not a valid text"));
        assert!(with("/skills", json!([])).contains("must not be empty"));
        assert!(with("/skills/0", json!({"id": "x"})).contains("skills[0].tags: required"));
        assert!(with("/capabilities", json!({"streaming": "no"})).contains("not a valid bool"));
        let old = json!({"url": "https://example.com", "name": "Old card"});
        let found = differences(&old, "AgentCard").join("\n");
        assert!(found.contains("supportedInterfaces: required"));
        assert!(found.contains("AgentCard.url: not part of A2A 1.0"));
    }
    #[test]
    fn answers_are_checked() {
        let message =
            json!({"message": {"messageId": "1", "role": "ROLE_AGENT", "parts": [{"text": "hi"}]}});
        assert!(differences(&message, "SendMessageResponse").is_empty());
        let both = json!({"message": {"messageId": "1", "role": "agent", "parts": [{"text": "a", "url": "b"}]}});
        let found = differences(&both, "SendMessageResponse").join("\n");
        assert!(found.contains("not a valid Role") && found.contains("found 2"));
        let none = json!({"tasks": [], "nextPageToken": "", "pageSize": 1, "totalSize": 0});
        assert!(differences(&none, "ListTasksResponse").is_empty());
    }
}
