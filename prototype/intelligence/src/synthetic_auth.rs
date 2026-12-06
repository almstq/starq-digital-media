//! Explicit synthetic-only authentication, never a Starq Account adapter.
//! Configured tokens stay server-side; request project/actor claims grant nothing.
use axum::http::{header::AUTHORIZATION, HeaderMap};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Principal {
    pub actor_id: String,
    pub project_id: String,
    pub role: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    synthetic: bool,
    identities: Vec<Identity>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    token: String,
    actor_id: String,
    project_id: String,
    role: String,
}

pub struct SyntheticAuth {
    identities: Vec<Identity>,
}

impl SyntheticAuth {
    pub fn from_json(raw: &str) -> Result<Self, &'static str> {
        if raw.len() > 16384 {
            return Err("Invalid synthetic identity configuration");
        }
        let config: Config =
            serde_json::from_str(raw).map_err(|_| "Invalid synthetic identity configuration")?;
        if !config.synthetic || config.identities.is_empty() || config.identities.len() > 16 {
            return Err("Explicit bounded synthetic identities required");
        }
        let mut tokens = BTreeSet::new();
        let mut actors = BTreeSet::new();
        for identity in &config.identities {
            let uuid = uuid::Uuid::parse_str(&identity.project_id)
                .map_err(|_| "Invalid synthetic project binding")?;
            if uuid.hyphenated().to_string() != identity.project_id
                || identity.actor_id.trim().is_empty()
                || identity.actor_id.len() > 256
                || !matches!(identity.role.as_str(), "researcher" | "analyst" | "admin")
                || !(32..=256).contains(&identity.token.len())
                || !identity
                    .token
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                || !tokens.insert(identity.token.clone())
                || !actors.insert((identity.project_id.clone(), identity.actor_id.clone()))
            {
                return Err("Invalid or duplicate synthetic identity binding");
            }
        }
        Ok(Self {
            identities: config.identities,
        })
    }

    pub fn authenticate(&self, headers: &HeaderMap) -> Option<Principal> {
        if headers.get_all(AUTHORIZATION).iter().count() != 1 {
            return None;
        }
        let header = headers.get(AUTHORIZATION)?.to_str().ok()?;
        let token = header.strip_prefix("Bearer ")?;
        if !(32..=256).contains(&token.len()) {
            return None;
        }
        self.identities
            .iter()
            .find(|identity| token_equal(identity.token.as_bytes(), token.as_bytes()))
            .map(|identity| Principal {
                actor_id: identity.actor_id.clone(),
                project_id: identity.project_id.clone(),
                role: identity.role.clone(),
            })
    }
}

fn token_equal(expected: &[u8], actual: &[u8]) -> bool {
    // Length is not secret; compare every byte rather than leaking a matching prefix.
    if expected.len() != actual.len() {
        return false;
    }
    expected
        .iter()
        .zip(actual)
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    const PROJECT: &str = "00000000-0000-0000-0000-000000000011";
    const TOKEN: &str = "synthetic-test-only-not-a-real-token-0001";
    fn config() -> serde_json::Value {
        serde_json::json!({"synthetic":true,"identities":[{"token":TOKEN,"actor_id":"synthetic-a","project_id":PROJECT,"role":"researcher"}]})
    }
    #[test]
    fn only_configured_bearer_identity_is_authority() {
        let auth = SyntheticAuth::from_json(&config().to_string()).unwrap();
        let mut headers = HeaderMap::new();
        assert!(auth.authenticate(&headers).is_none());
        headers.insert(AUTHORIZATION, format!("Bearer {TOKEN}").parse().unwrap());
        headers.insert("x-project-id", "foreign-project".parse().unwrap());
        let principal = auth.authenticate(&headers).unwrap();
        assert_eq!(principal.project_id, PROJECT);
        assert_eq!(principal.actor_id, "synthetic-a");
        headers.insert(
            AUTHORIZATION,
            "Bearer synthetic-test-only-not-a-real-token-0002"
                .parse()
                .unwrap(),
        );
        assert!(auth.authenticate(&headers).is_none());
        headers.insert(AUTHORIZATION, format!("Bearer {TOKEN}").parse().unwrap());
        headers.append(AUTHORIZATION, format!("Bearer {TOKEN}").parse().unwrap());
        assert!(auth.authenticate(&headers).is_none());
    }
    #[test]
    fn configuration_is_explicit_bounded_and_fail_closed() {
        assert!(SyntheticAuth::from_json("{}").is_err());
        let mut value = config();
        value["synthetic"] = false.into();
        assert!(SyntheticAuth::from_json(&value.to_string()).is_err());
        value = config();
        value["identities"][0]["project_id"] = "foreign".into();
        assert!(SyntheticAuth::from_json(&value.to_string()).is_err());
        value = config();
        value["identities"][0]["token"] = "short".into();
        assert!(SyntheticAuth::from_json(&value.to_string()).is_err());
        value = config();
        value["identities"][0]["role"] = "founder".into();
        assert!(SyntheticAuth::from_json(&value.to_string()).is_err());
        value = config();
        let identity = value["identities"][0].clone();
        value["identities"].as_array_mut().unwrap().push(identity);
        assert!(SyntheticAuth::from_json(&value.to_string()).is_err());
        value = config();
        value["unexpected"] = true.into();
        assert!(SyntheticAuth::from_json(&value.to_string()).is_err());
    }
    #[test]
    fn token_comparison_requires_all_bytes() {
        assert!(token_equal(b"abc", b"abc"));
        assert!(!token_equal(b"abc", b"abd"));
        assert!(!token_equal(b"abc", b"ab"));
    }
}
