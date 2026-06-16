use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use uuid::Uuid;

pub fn now() -> DateTime<Utc> {
    Utc::now()
}

pub fn new_id(prefix: &str) -> String {
    format!("{prefix}_{}", Uuid::new_v4().simple())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    #[default]
    Created,
    Running,
    Idle,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub agent_id: String,
    pub agent_name: String,
    pub harness: String,
    pub status: SessionStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub cwd: PathBuf,
    pub owner_id: String,
    pub parent_id: Option<String>,
    pub runner_id: Option<String>,
    pub labels: BTreeSet<String>,
    pub metadata: BTreeMap<String, Value>,
}

impl Session {
    pub fn new(
        title: impl Into<String>,
        agent_id: impl Into<String>,
        agent_name: impl Into<String>,
        harness: impl Into<String>,
        cwd: PathBuf,
    ) -> Self {
        let timestamp = now();
        Self {
            id: new_id("ses"),
            title: title.into(),
            agent_id: agent_id.into(),
            agent_name: agent_name.into(),
            harness: harness.into(),
            status: SessionStatus::Idle,
            created_at: timestamp,
            updated_at: timestamp,
            cwd,
            owner_id: "local".to_string(),
            parent_id: None,
            runner_id: None,
            labels: BTreeSet::new(),
            metadata: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CommentRole {
    #[default]
    User,
    Assistant,
    System,
    Tool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    pub session_id: String,
    pub role: CommentRole,
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub metadata: BTreeMap<String, Value>,
}

impl Comment {
    pub fn new(session_id: impl Into<String>, role: CommentRole, body: impl Into<String>) -> Self {
        Self {
            id: new_id("cmt"),
            session_id: session_id.into(),
            role,
            body: body.into(),
            created_at: now(),
            metadata: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionEvent {
    pub id: String,
    pub session_id: String,
    pub kind: String,
    pub created_at: DateTime<Utc>,
    pub payload: Value,
}

impl SessionEvent {
    pub fn new(session_id: impl Into<String>, kind: impl Into<String>, payload: Value) -> Self {
        Self {
            id: new_id("evt"),
            session_id: session_id.into(),
            kind: kind.into(),
            created_at: now(),
            payload,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Host {
    pub id: String,
    pub name: String,
    pub cwd: PathBuf,
    pub online: bool,
    pub registered_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub metadata: BTreeMap<String, Value>,
}

impl Host {
    pub fn local(cwd: PathBuf) -> Self {
        let hostname = std::env::var("HOSTNAME")
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "local".to_string());
        let timestamp = now();
        Self {
            id: "local".to_string(),
            name: hostname,
            cwd,
            online: true,
            registered_at: timestamp,
            last_seen_at: timestamp,
            metadata: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Runner {
    pub id: String,
    pub host_id: String,
    pub session_id: Option<String>,
    pub harness: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub metadata: BTreeMap<String, Value>,
}

impl Runner {
    pub fn new(host_id: impl Into<String>, harness: impl Into<String>) -> Self {
        let timestamp = now();
        Self {
            id: new_id("run"),
            host_id: host_id.into(),
            session_id: None,
            harness: harness.into(),
            status: "idle".to_string(),
            created_at: timestamp,
            updated_at: timestamp,
            metadata: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Policy {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub enabled: bool,
    pub scope: PolicyScope,
    pub effect: PolicyEffect,
    pub matcher: PolicyMatcher,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Policy {
    pub fn built_in_blast_radius() -> Self {
        let timestamp = now();
        Self {
            id: "pol_blast_radius".to_string(),
            name: "blast_radius".to_string(),
            description: Some("Deny obviously destructive shell commands.".to_string()),
            enabled: true,
            scope: PolicyScope::Global,
            effect: PolicyEffect::Deny,
            matcher: PolicyMatcher::ContainsAny {
                field: "command".to_string(),
                values: vec![
                    "rm -rf /".to_string(),
                    "git reset --hard".to_string(),
                    "git push --force".to_string(),
                    "mkfs".to_string(),
                ],
            },
            created_at: timestamp,
            updated_at: timestamp,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyScope {
    Global,
    Session(String),
    Agent(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PolicyEffect {
    Allow,
    Ask,
    Deny,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PolicyMatcher {
    #[default]
    Always,
    ContainsAny {
        field: String,
        values: Vec<String>,
    },
    Equals {
        field: String,
        value: Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyDecision {
    pub effect: PolicyEffect,
    pub policy_id: Option<String>,
    pub reason: String,
}

impl PolicyDecision {
    pub fn allow() -> Self {
        Self {
            effect: PolicyEffect::Allow,
            policy_id: None,
            reason: "no matching policy denied the action".to_string(),
        }
    }

    pub fn from_policy(policy: &Policy) -> Self {
        Self {
            effect: policy.effect.clone(),
            policy_id: Some(policy.id.clone()),
            reason: format!("matched policy {}", policy.name),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Terminal {
    pub id: String,
    pub session_id: String,
    pub title: String,
    pub cwd: PathBuf,
    pub command: String,
    pub output: String,
    pub exit_code: Option<i32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Terminal {
    pub fn new(
        session_id: impl Into<String>,
        title: impl Into<String>,
        cwd: PathBuf,
        command: impl Into<String>,
    ) -> Self {
        let timestamp = now();
        Self {
            id: new_id("term"),
            session_id: session_id.into(),
            title: title.into(),
            cwd,
            command: command.into(),
            output: String::new(),
            exit_code: None,
            created_at: timestamp,
            updated_at: timestamp,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionFile {
    pub id: String,
    pub session_id: String,
    pub name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSessionRequest {
    pub title: Option<String>,
    pub agent_id: Option<String>,
    pub agent_name: Option<String>,
    pub harness: Option<String>,
    pub cwd: Option<PathBuf>,
    pub prompt: Option<String>,
    pub parent_id: Option<String>,
    #[serde(default)]
    pub metadata: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateSessionRequest {
    pub title: Option<String>,
    pub status: Option<SessionStatus>,
    pub labels: Option<BTreeSet<String>>,
    pub metadata: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddCommentRequest {
    pub role: Option<CommentRole>,
    pub body: String,
    #[serde(default)]
    pub metadata: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendToAgentRequest {
    pub message: Option<String>,
    pub body: Option<String>,
    #[serde(default)]
    pub metadata: BTreeMap<String, Value>,
}

impl SendToAgentRequest {
    pub fn text(&self) -> String {
        self.message
            .clone()
            .or_else(|| self.body.clone())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePolicyRequest {
    pub name: String,
    pub description: Option<String>,
    pub enabled: Option<bool>,
    pub scope: Option<PolicyScope>,
    pub effect: PolicyEffect,
    #[serde(default)]
    pub matcher: PolicyMatcher,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePolicyRequest {
    pub name: Option<String>,
    pub description: Option<Option<String>>,
    pub enabled: Option<bool>,
    pub effect: Option<PolicyEffect>,
    pub matcher: Option<PolicyMatcher>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatePolicyRequest {
    pub action: String,
    #[serde(default)]
    pub input: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellRequest {
    pub command: String,
    pub cwd: Option<PathBuf>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct ShellResponse {
    pub command: String,
    pub cwd: PathBuf,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub allowed: bool,
    pub policy: Option<PolicyDecision>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTerminalRequest {
    pub title: Option<String>,
    pub command: Option<String>,
    pub cwd: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchRunnerRequest {
    pub harness: Option<String>,
    pub session_id: Option<String>,
    #[serde(default)]
    pub metadata: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriteFileRequest {
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditFileRequest {
    pub find: String,
    pub replace: String,
}

#[derive(Debug, Serialize)]
pub struct ListResponse<T> {
    pub items: Vec<T>,
    pub count: usize,
}

impl<T> ListResponse<T> {
    pub fn new(items: Vec<T>) -> Self {
        let count = items.len();
        Self { items, count }
    }
}

pub fn version_payload() -> Value {
    json!({
        "name": "omnigent-rs",
        "version": env!("CARGO_PKG_VERSION"),
        "language": "rust",
    })
}
