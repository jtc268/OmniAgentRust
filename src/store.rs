use crate::config;
use crate::models::{
    AddCommentRequest, Comment, CommentRole, CreatePolicyRequest, CreateSessionRequest, Host,
    Policy, Runner, Session, SessionEvent, SessionFile, SessionStatus, Terminal,
    UpdatePolicyRequest, UpdateSessionRequest, now,
};
use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreData {
    pub sessions: BTreeMap<String, Session>,
    pub comments: BTreeMap<String, Vec<Comment>>,
    pub events: BTreeMap<String, Vec<SessionEvent>>,
    pub hosts: BTreeMap<String, Host>,
    pub runners: BTreeMap<String, Runner>,
    pub policies: BTreeMap<String, Policy>,
    pub terminals: BTreeMap<String, Terminal>,
    pub files: BTreeMap<String, SessionFile>,
}

impl Default for StoreData {
    fn default() -> Self {
        Self {
            sessions: BTreeMap::new(),
            comments: BTreeMap::new(),
            events: BTreeMap::new(),
            hosts: BTreeMap::new(),
            runners: BTreeMap::new(),
            policies: BTreeMap::from([(
                "pol_blast_radius".to_string(),
                Policy::built_in_blast_radius(),
            )]),
            terminals: BTreeMap::new(),
            files: BTreeMap::new(),
        }
    }
}

#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    data: StoreData,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let data = if path.exists() {
            let text = fs::read_to_string(&path)
                .with_context(|| format!("failed to read {}", path.display()))?;
            serde_json::from_str(&text).with_context(|| format!("invalid {}", path.display()))?
        } else {
            StoreData::default()
        };
        let mut store = Self { path, data };
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        store.ensure_host(Host::local(cwd))?;
        Ok(store)
    }

    pub fn open_default() -> Result<Self> {
        config::ensure_home()?;
        Self::open(config::store_path())
    }

    pub fn data(&self) -> &StoreData {
        &self.data
    }

    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&self.data)?)
            .with_context(|| format!("failed to write {}", tmp.display()))?;
        fs::rename(&tmp, &self.path)
            .with_context(|| format!("failed to replace {}", self.path.display()))?;
        Ok(())
    }

    pub fn ensure_host(&mut self, mut host: Host) -> Result<Host> {
        let existing = self.data.hosts.get_mut(&host.id);
        let result = if let Some(existing) = existing {
            existing.online = true;
            existing.last_seen_at = now();
            existing.cwd = host.cwd.clone();
            existing.clone()
        } else {
            host.last_seen_at = now();
            self.data.hosts.insert(host.id.clone(), host.clone());
            host
        };
        self.save()?;
        Ok(result)
    }

    pub fn create_session(&mut self, request: CreateSessionRequest) -> Result<Session> {
        let cwd = request
            .cwd
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        let title = request.title.unwrap_or_else(|| "New session".to_string());
        let agent_id = request.agent_id.unwrap_or_else(|| "local".to_string());
        let agent_name = request.agent_name.unwrap_or_else(|| agent_id.clone());
        let harness = request.harness.unwrap_or_else(|| "local".to_string());
        let mut session = Session::new(title, agent_id, agent_name, harness, cwd);
        session.parent_id = request.parent_id;
        session.metadata = request.metadata;
        if request.prompt.is_some() {
            session.status = SessionStatus::Running;
        }
        self.data
            .sessions
            .insert(session.id.clone(), session.clone());
        if let Some(prompt) = request.prompt {
            let comment = Comment::new(&session.id, CommentRole::User, prompt);
            self.data
                .comments
                .entry(session.id.clone())
                .or_default()
                .push(comment);
        }
        self.data
            .events
            .entry(session.id.clone())
            .or_default()
            .push(SessionEvent::new(
                &session.id,
                "session.created",
                serde_json::json!({}),
            ));
        self.save()?;
        Ok(session)
    }

    pub fn update_session(
        &mut self,
        session_id: &str,
        request: UpdateSessionRequest,
    ) -> Result<Session> {
        let session = self
            .data
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| anyhow!("session not found: {session_id}"))?;
        if let Some(title) = request.title {
            session.title = title;
        }
        if let Some(status) = request.status {
            session.status = status;
        }
        if let Some(labels) = request.labels {
            session.labels = labels;
        }
        if let Some(metadata) = request.metadata {
            session.metadata.extend(metadata);
        }
        session.updated_at = now();
        let result = session.clone();
        self.save()?;
        Ok(result)
    }

    pub fn delete_session(&mut self, session_id: &str) -> Result<Session> {
        let session = self
            .data
            .sessions
            .remove(session_id)
            .ok_or_else(|| anyhow!("session not found: {session_id}"))?;
        self.data.comments.remove(session_id);
        self.data.events.remove(session_id);
        self.save()?;
        Ok(session)
    }

    pub fn add_comment(&mut self, session_id: &str, request: AddCommentRequest) -> Result<Comment> {
        if !self.data.sessions.contains_key(session_id) {
            return Err(anyhow!("session not found: {session_id}"));
        }
        let mut comment = Comment::new(
            session_id,
            request.role.unwrap_or(CommentRole::User),
            request.body,
        );
        comment.metadata = request.metadata;
        self.data
            .comments
            .entry(session_id.to_string())
            .or_default()
            .push(comment.clone());
        self.touch_session(session_id)?;
        self.data
            .events
            .entry(session_id.to_string())
            .or_default()
            .push(SessionEvent::new(
                session_id,
                "comment.created",
                serde_json::json!({ "comment_id": comment.id }),
            ));
        self.save()?;
        Ok(comment)
    }

    pub fn delete_comment(&mut self, session_id: &str, comment_id: &str) -> Result<Comment> {
        let comments = self
            .data
            .comments
            .get_mut(session_id)
            .ok_or_else(|| anyhow!("session has no comments: {session_id}"))?;
        let index = comments
            .iter()
            .position(|comment| comment.id == comment_id)
            .ok_or_else(|| anyhow!("comment not found: {comment_id}"))?;
        let comment = comments.remove(index);
        self.touch_session(session_id)?;
        self.save()?;
        Ok(comment)
    }

    pub fn add_event(&mut self, event: SessionEvent) -> Result<SessionEvent> {
        self.data
            .events
            .entry(event.session_id.clone())
            .or_default()
            .push(event.clone());
        self.touch_session(&event.session_id)?;
        self.save()?;
        Ok(event)
    }

    pub fn create_runner(&mut self, host_id: &str, mut runner: Runner) -> Result<Runner> {
        if !self.data.hosts.contains_key(host_id) {
            return Err(anyhow!("host not found: {host_id}"));
        }
        runner.host_id = host_id.to_string();
        self.data.runners.insert(runner.id.clone(), runner.clone());
        self.save()?;
        Ok(runner)
    }

    pub fn create_policy(&mut self, request: CreatePolicyRequest) -> Result<Policy> {
        let timestamp = now();
        let policy = Policy {
            id: crate::models::new_id("pol"),
            name: request.name,
            description: request.description,
            enabled: request.enabled.unwrap_or(true),
            scope: request.scope.unwrap_or(crate::models::PolicyScope::Global),
            effect: request.effect,
            matcher: request.matcher,
            created_at: timestamp,
            updated_at: timestamp,
        };
        self.data.policies.insert(policy.id.clone(), policy.clone());
        self.save()?;
        Ok(policy)
    }

    pub fn update_policy(
        &mut self,
        policy_id: &str,
        request: UpdatePolicyRequest,
    ) -> Result<Policy> {
        let policy = self
            .data
            .policies
            .get_mut(policy_id)
            .ok_or_else(|| anyhow!("policy not found: {policy_id}"))?;
        if let Some(name) = request.name {
            policy.name = name;
        }
        if let Some(description) = request.description {
            policy.description = description;
        }
        if let Some(enabled) = request.enabled {
            policy.enabled = enabled;
        }
        if let Some(effect) = request.effect {
            policy.effect = effect;
        }
        if let Some(matcher) = request.matcher {
            policy.matcher = matcher;
        }
        policy.updated_at = now();
        let result = policy.clone();
        self.save()?;
        Ok(result)
    }

    pub fn delete_policy(&mut self, policy_id: &str) -> Result<Policy> {
        let policy = self
            .data
            .policies
            .remove(policy_id)
            .ok_or_else(|| anyhow!("policy not found: {policy_id}"))?;
        self.save()?;
        Ok(policy)
    }

    pub fn upsert_terminal(&mut self, terminal: Terminal) -> Result<Terminal> {
        self.data
            .terminals
            .insert(terminal.id.clone(), terminal.clone());
        self.save()?;
        Ok(terminal)
    }

    pub fn add_file(&mut self, file: SessionFile) -> Result<SessionFile> {
        self.data.files.insert(file.id.clone(), file.clone());
        self.save()?;
        Ok(file)
    }

    pub fn delete_file(&mut self, file_id: &str) -> Result<SessionFile> {
        let file = self
            .data
            .files
            .remove(file_id)
            .ok_or_else(|| anyhow!("file not found: {file_id}"))?;
        self.save()?;
        Ok(file)
    }

    pub fn delete_terminal(&mut self, terminal_id: &str) -> Result<Terminal> {
        let terminal = self
            .data
            .terminals
            .remove(terminal_id)
            .ok_or_else(|| anyhow!("terminal not found: {terminal_id}"))?;
        self.save()?;
        Ok(terminal)
    }

    fn touch_session(&mut self, session_id: &str) -> Result<()> {
        let session = self
            .data
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| anyhow!("session not found: {session_id}"))?;
        session.updated_at = now();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn persists_created_session() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("state.json");
        let mut store = Store::open(&path).unwrap();
        let session = store
            .create_session(CreateSessionRequest {
                title: Some("test".to_string()),
                agent_id: Some("local".to_string()),
                agent_name: None,
                harness: None,
                cwd: Some(dir.path().to_path_buf()),
                prompt: Some("hello".to_string()),
                parent_id: None,
                metadata: BTreeMap::new(),
            })
            .unwrap();
        drop(store);

        let reopened = Store::open(&path).unwrap();
        assert!(reopened.data().sessions.contains_key(&session.id));
        assert_eq!(reopened.data().comments[&session.id].len(), 1);
    }
}
