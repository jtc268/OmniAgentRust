use crate::models::{Policy, PolicyDecision, PolicyEffect, PolicyMatcher, PolicyScope};
use serde_json::Value;

pub fn evaluate(
    policies: impl IntoIterator<Item = Policy>,
    action: &str,
    input: &Value,
) -> PolicyDecision {
    let mut fallback_ask: Option<PolicyDecision> = None;

    for policy in policies {
        if !policy.enabled
            || !scope_applies(&policy.scope)
            || !matches_policy(&policy, action, input)
        {
            continue;
        }
        let decision = PolicyDecision::from_policy(&policy);
        match policy.effect {
            PolicyEffect::Deny => return decision,
            PolicyEffect::Ask => fallback_ask = Some(decision),
            PolicyEffect::Allow => return decision,
        }
    }

    fallback_ask.unwrap_or_else(PolicyDecision::allow)
}

fn scope_applies(scope: &PolicyScope) -> bool {
    match scope {
        PolicyScope::Global | PolicyScope::Agent(_) | PolicyScope::Session(_) => true,
    }
}

fn matches_policy(policy: &Policy, action: &str, input: &Value) -> bool {
    match &policy.matcher {
        PolicyMatcher::Always => true,
        PolicyMatcher::ContainsAny { field, values } => field_text(field, action, input)
            .map(|text| {
                let text = text.to_ascii_lowercase();
                values
                    .iter()
                    .any(|needle| text.contains(&needle.to_ascii_lowercase()))
            })
            .unwrap_or(false),
        PolicyMatcher::Equals { field, value } => {
            if field == "action" {
                value == action
            } else {
                field_value(field, input)
                    .map(|candidate| candidate == value)
                    .unwrap_or(false)
            }
        }
    }
}

fn field_text(field: &str, action: &str, input: &Value) -> Option<String> {
    if field == "action" {
        return Some(action.to_string());
    }
    field_value(field, input).and_then(|value| match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(value) => Some(value.to_string()),
        _ => None,
    })
}

fn field_value<'a>(field: &str, input: &'a Value) -> Option<&'a Value> {
    input.get(field)
}

pub fn action_input(action: &str, mut input: Value) -> Value {
    if let Value::Object(ref mut object) = input {
        object.insert("action".to_string(), Value::String(action.to_string()));
    }
    input
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Policy;
    use serde_json::json;

    #[test]
    fn denies_destructive_command() {
        let decision = evaluate(
            [Policy::built_in_blast_radius()],
            "shell",
            &json!({"command": "git reset --hard origin/main"}),
        );
        assert_eq!(decision.effect, PolicyEffect::Deny);
    }
}
