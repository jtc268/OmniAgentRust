use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSpec {
    #[serde(default = "default_spec_version")]
    pub spec_version: u32,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, alias = "instructions")]
    pub prompt: String,
    #[serde(default)]
    pub executor: ExecutorSpec,
    #[serde(default)]
    pub tools: ToolsSpec,
    #[serde(default)]
    pub spawn: bool,
    #[serde(default, rename = "async")]
    pub async_agent: bool,
    #[serde(default)]
    pub cancellable: bool,
    #[serde(default)]
    pub os_env: Option<Value>,
    #[serde(default)]
    pub guardrails: Option<Value>,
    #[serde(default)]
    pub metadata: BTreeMap<String, Value>,
    #[serde(skip)]
    pub source_path: Option<PathBuf>,
    #[serde(default)]
    pub sub_agents: Vec<AgentSpec>,
}

fn default_spec_version() -> u32 {
    1
}

impl AgentSpec {
    pub fn harness(&self) -> String {
        self.executor
            .config
            .get("harness")
            .and_then(Value::as_str)
            .map(canonical_harness)
            .unwrap_or_else(|| "local".to_string())
    }

    pub fn built_in(name: &str, harness: &str, prompt: &str) -> Self {
        Self {
            spec_version: 1,
            name: name.to_string(),
            description: Some(format!("{name} built-in Rust harness wrapper")),
            prompt: prompt.to_string(),
            executor: ExecutorSpec {
                executor_type: "omnigent".to_string(),
                context_window: None,
                config: BTreeMap::from([(
                    "harness".to_string(),
                    Value::String(harness.to_string()),
                )]),
            },
            tools: ToolsSpec::default(),
            spawn: false,
            async_agent: true,
            cancellable: true,
            os_env: None,
            guardrails: None,
            metadata: BTreeMap::new(),
            source_path: None,
            sub_agents: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutorSpec {
    #[serde(default = "default_executor_type", rename = "type")]
    pub executor_type: String,
    #[serde(default)]
    pub context_window: Option<u64>,
    #[serde(default)]
    pub config: BTreeMap<String, Value>,
}

impl Default for ExecutorSpec {
    fn default() -> Self {
        Self {
            executor_type: default_executor_type(),
            context_window: None,
            config: BTreeMap::new(),
        }
    }
}

fn default_executor_type() -> String {
    "omnigent".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolsSpec {
    #[serde(default)]
    pub agents: Vec<String>,
    #[serde(default)]
    pub builtins: Vec<Value>,
    #[serde(default)]
    pub timeout: Option<u64>,
    #[serde(default)]
    pub retry: Option<u32>,
    #[serde(default)]
    pub sandbox: Option<Value>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

pub fn canonical_harness(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "claude" | "claude-code" | "claude-native" | "claude-sdk" => "claude-sdk".to_string(),
        "codex" | "codex-native" => "codex".to_string(),
        "pi" | "native-pi" => "pi".to_string(),
        "openai" | "openai-agents" | "openai-agents-sdk" => "openai-agents".to_string(),
        "cursor" | "cursor-agent" => "cursor".to_string(),
        "antigravity" | "google-antigravity" => "antigravity".to_string(),
        "local" | "shell" | "echo" => "local".to_string(),
        other => other.to_string(),
    }
}

pub fn load_agent(path: impl AsRef<Path>) -> Result<AgentSpec> {
    let path = path.as_ref();
    let config_path = if path.is_dir() {
        path.join("config.yaml")
    } else {
        path.to_path_buf()
    };

    let root = config_path
        .parent()
        .ok_or_else(|| {
            anyhow!(
                "agent config has no parent directory: {}",
                config_path.display()
            )
        })?
        .to_path_buf();
    let raw = fs::read_to_string(&config_path)
        .with_context(|| format!("failed to read {}", config_path.display()))?;
    let mut spec: AgentSpec = serde_yaml::from_str(&raw)
        .with_context(|| format!("invalid agent YAML: {}", config_path.display()))?;
    if spec.spec_version == 0 {
        return Err(anyhow!("spec_version must be greater than 0"));
    }
    if spec.name.trim().is_empty() {
        return Err(anyhow!("agent name cannot be empty"));
    }
    spec.source_path = Some(config_path);
    spec.sub_agents = discover_sub_agents(root.join("agents"))?;
    Ok(spec)
}

pub fn discover_sub_agents(agents_dir: impl AsRef<Path>) -> Result<Vec<AgentSpec>> {
    let agents_dir = agents_dir.as_ref();
    if !agents_dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut specs = Vec::new();
    for entry in fs::read_dir(agents_dir)
        .with_context(|| format!("failed to read agents dir {}", agents_dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() && path.join("config.yaml").exists() {
            specs.push(load_agent(path)?);
        }
    }
    specs.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(specs)
}

pub fn built_in_agents() -> Vec<AgentSpec> {
    vec![
        AgentSpec::built_in(
            "local",
            "local",
            "Run local shell-backed tasks with policy checks and session logging.",
        ),
        AgentSpec::built_in(
            "claude",
            "claude-sdk",
            "Bridge to the Claude CLI or SDK when it is installed locally.",
        ),
        AgentSpec::built_in("codex", "codex", "Bridge to the Codex CLI when available."),
        AgentSpec::built_in("pi", "pi", "Bridge to the Pi CLI when available."),
        AgentSpec::built_in(
            "openai",
            "openai-agents",
            "Bridge to an OpenAI-compatible agent runtime.",
        ),
    ]
}

pub fn resolve_agent(target: Option<&str>) -> Result<AgentSpec> {
    match target {
        Some(value) if Path::new(value).exists() => load_agent(value),
        Some(value) => built_in_agents()
            .into_iter()
            .find(|agent| agent.name == value || agent.harness() == canonical_harness(value))
            .ok_or_else(|| anyhow!("unknown agent or path: {value}")),
        None => Ok(AgentSpec::built_in(
            "local",
            "local",
            "Default local Rust harness.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_native_aliases() {
        assert_eq!(canonical_harness("claude-native"), "claude-sdk");
        assert_eq!(canonical_harness("codex-native"), "codex");
    }

    #[test]
    fn parses_agent_yaml() {
        let yaml = r#"
spec_version: 1
name: demo
executor:
  type: omnigent
  config:
    harness: codex-native
prompt: hello
tools:
  agents: [reviewer]
"#;
        let spec: AgentSpec = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(spec.name, "demo");
        assert_eq!(spec.harness(), "codex");
        assert_eq!(spec.tools.agents, vec!["reviewer"]);
    }
}
