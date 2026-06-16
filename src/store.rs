use crate::config;
use crate::models::{
    AddCommentRequest, Comment, CommentRole, CreatePolicyRequest, CreateSessionRequest, Host,
    Policy, Runner, Session, SessionEvent, SessionFile, SessionStatus, Terminal,
    UpdatePolicyRequest, UpdateSessionRequest, now,
};
use anyhow::{Context, Result, anyhow};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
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

#[derive(Debug, Clone)]
enum StorageMode {
    SnapshotFile(PathBuf),
    PartitionedDir(PathBuf),
}

impl StorageMode {
    fn from_path(path: PathBuf) -> Self {
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            Self::SnapshotFile(path)
        } else {
            Self::PartitionedDir(path)
        }
    }
}

#[derive(Debug)]
pub struct Store {
    mode: StorageMode,
    data: StoreData,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let mode = StorageMode::from_path(path);
        let mut data = match &mode {
            StorageMode::SnapshotFile(path) => load_snapshot(path)?,
            StorageMode::PartitionedDir(path) => load_partitioned(path)?,
        };
        data.policies
            .entry("pol_blast_radius".to_string())
            .or_insert_with(Policy::built_in_blast_radius);
        let mut store = Self { mode, data };
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        store.ensure_host(Host::local(cwd))?;
        Ok(store)
    }

    pub fn open_default() -> Result<Self> {
        config::ensure_home()?;
        Self::open(config::store_dir())
    }

    pub fn data(&self) -> &StoreData {
        &self.data
    }

    pub fn save_all(&self) -> Result<()> {
        self.persist_all()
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
        self.persist_hosts()?;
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
        self.persist_sessions()?;
        self.persist_comments(&session.id)?;
        self.persist_events(&session.id)?;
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
        self.persist_sessions()?;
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
        self.persist_sessions()?;
        self.remove_partition_file("comments", session_id)?;
        self.remove_partition_file("events", session_id)?;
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
        self.persist_sessions()?;
        self.append_partition("comments", session_id, &comment)?;
        if let Some(event) = self
            .data
            .events
            .get(session_id)
            .and_then(|events| events.last())
        {
            self.append_partition("events", session_id, event)?;
        }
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
        self.persist_sessions()?;
        self.persist_comments(session_id)?;
        Ok(comment)
    }

    pub fn add_event(&mut self, event: SessionEvent) -> Result<SessionEvent> {
        let session_id = event.session_id.clone();
        self.data
            .events
            .entry(session_id.clone())
            .or_default()
            .push(event.clone());
        self.touch_session(&session_id)?;
        self.persist_sessions()?;
        self.append_partition("events", &session_id, &event)?;
        Ok(event)
    }

    pub fn create_runner(&mut self, host_id: &str, mut runner: Runner) -> Result<Runner> {
        if !self.data.hosts.contains_key(host_id) {
            return Err(anyhow!("host not found: {host_id}"));
        }
        runner.host_id = host_id.to_string();
        self.data.runners.insert(runner.id.clone(), runner.clone());
        self.persist_runners()?;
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
        self.persist_policies()?;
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
        self.persist_policies()?;
        Ok(result)
    }

    pub fn delete_policy(&mut self, policy_id: &str) -> Result<Policy> {
        let policy = self
            .data
            .policies
            .remove(policy_id)
            .ok_or_else(|| anyhow!("policy not found: {policy_id}"))?;
        self.persist_policies()?;
        Ok(policy)
    }

    pub fn upsert_terminal(&mut self, terminal: Terminal) -> Result<Terminal> {
        self.data
            .terminals
            .insert(terminal.id.clone(), terminal.clone());
        self.persist_terminals()?;
        Ok(terminal)
    }

    pub fn add_file(&mut self, file: SessionFile) -> Result<SessionFile> {
        self.data.files.insert(file.id.clone(), file.clone());
        self.persist_files()?;
        Ok(file)
    }

    pub fn delete_file(&mut self, file_id: &str) -> Result<SessionFile> {
        let file = self
            .data
            .files
            .remove(file_id)
            .ok_or_else(|| anyhow!("file not found: {file_id}"))?;
        self.persist_files()?;
        Ok(file)
    }

    pub fn delete_terminal(&mut self, terminal_id: &str) -> Result<Terminal> {
        let terminal = self
            .data
            .terminals
            .remove(terminal_id)
            .ok_or_else(|| anyhow!("terminal not found: {terminal_id}"))?;
        self.persist_terminals()?;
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

    fn persist_all(&self) -> Result<()> {
        match &self.mode {
            StorageMode::SnapshotFile(path) => write_json_atomic(path, &self.data),
            StorageMode::PartitionedDir(dir) => {
                fs::create_dir_all(dir)
                    .with_context(|| format!("failed to create {}", dir.display()))?;
                self.persist_sessions()?;
                self.persist_hosts()?;
                self.persist_runners()?;
                self.persist_policies()?;
                self.persist_terminals()?;
                self.persist_files()?;
                for session_id in self.data.comments.keys() {
                    self.persist_comments(session_id)?;
                }
                for session_id in self.data.events.keys() {
                    self.persist_events(session_id)?;
                }
                Ok(())
            }
        }
    }

    fn persist_sessions(&self) -> Result<()> {
        self.persist_collection("sessions.json", &self.data.sessions)
    }

    fn persist_hosts(&self) -> Result<()> {
        self.persist_collection("hosts.json", &self.data.hosts)
    }

    fn persist_runners(&self) -> Result<()> {
        self.persist_collection("runners.json", &self.data.runners)
    }

    fn persist_policies(&self) -> Result<()> {
        self.persist_collection("policies.json", &self.data.policies)
    }

    fn persist_terminals(&self) -> Result<()> {
        self.persist_collection("terminals.json", &self.data.terminals)
    }

    fn persist_files(&self) -> Result<()> {
        self.persist_collection("files.json", &self.data.files)
    }

    fn persist_comments(&self, session_id: &str) -> Result<()> {
        self.persist_partition("comments", session_id, self.data.comments.get(session_id))
    }

    fn persist_events(&self, session_id: &str) -> Result<()> {
        self.persist_partition("events", session_id, self.data.events.get(session_id))
    }

    fn persist_collection<T: Serialize>(&self, file_name: &str, value: &T) -> Result<()> {
        match &self.mode {
            StorageMode::SnapshotFile(_) => self.persist_all_snapshot(),
            StorageMode::PartitionedDir(dir) => write_json_atomic(&dir.join(file_name), value),
        }
    }

    fn persist_partition<T: Serialize>(
        &self,
        kind: &str,
        session_id: &str,
        value: Option<&Vec<T>>,
    ) -> Result<()> {
        match &self.mode {
            StorageMode::SnapshotFile(_) => self.persist_all_snapshot(),
            StorageMode::PartitionedDir(dir) => {
                let path = dir.join(kind).join(format!("{session_id}.json"));
                let jsonl_path = dir.join(kind).join(format!("{session_id}.jsonl"));
                match value {
                    Some(items) if !items.is_empty() => write_jsonl_atomic(&jsonl_path, items),
                    _ => {
                        if path.exists() {
                            fs::remove_file(&path)
                                .with_context(|| format!("failed to remove {}", path.display()))?;
                        }
                        if jsonl_path.exists() {
                            fs::remove_file(&jsonl_path).with_context(|| {
                                format!("failed to remove {}", jsonl_path.display())
                            })?;
                        }
                        Ok(())
                    }
                }
            }
        }
    }

    fn append_partition<T: Serialize>(
        &self,
        kind: &str,
        session_id: &str,
        value: &T,
    ) -> Result<()> {
        match &self.mode {
            StorageMode::SnapshotFile(_) => self.persist_all_snapshot(),
            StorageMode::PartitionedDir(dir) => {
                let partition_dir = dir.join(kind);
                fs::create_dir_all(&partition_dir)
                    .with_context(|| format!("failed to create {}", partition_dir.display()))?;
                let path = partition_dir.join(format!("{session_id}.jsonl"));
                let mut file = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .with_context(|| format!("failed to open {}", path.display()))?;
                serde_json::to_writer(&mut file, value)?;
                file.write_all(b"\n")?;
                file.flush()?;
                Ok(())
            }
        }
    }

    fn remove_partition_file(&self, kind: &str, session_id: &str) -> Result<()> {
        match &self.mode {
            StorageMode::SnapshotFile(_) => self.persist_all_snapshot(),
            StorageMode::PartitionedDir(dir) => {
                let path = dir.join(kind).join(format!("{session_id}.json"));
                let jsonl_path = dir.join(kind).join(format!("{session_id}.jsonl"));
                if path.exists() {
                    fs::remove_file(&path)
                        .with_context(|| format!("failed to remove {}", path.display()))?;
                }
                if jsonl_path.exists() {
                    fs::remove_file(&jsonl_path)
                        .with_context(|| format!("failed to remove {}", jsonl_path.display()))?;
                }
                Ok(())
            }
        }
    }

    fn persist_all_snapshot(&self) -> Result<()> {
        match &self.mode {
            StorageMode::SnapshotFile(path) => write_json_atomic(path, &self.data),
            StorageMode::PartitionedDir(_) => unreachable!("not a snapshot store"),
        }
    }
}

fn load_snapshot(path: &Path) -> Result<StoreData> {
    if !path.exists() {
        return Ok(StoreData::default());
    }
    let text =
        fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("invalid {}", path.display()))
}

fn load_partitioned(dir: &Path) -> Result<StoreData> {
    if !dir.exists() {
        return Ok(StoreData::default());
    }
    if dir.is_file() {
        return load_snapshot(dir);
    }
    Ok(StoreData {
        sessions: read_map(dir.join("sessions.json"))?,
        comments: read_partitioned_vecs(dir.join("comments"))?,
        events: read_partitioned_vecs(dir.join("events"))?,
        hosts: read_map(dir.join("hosts.json"))?,
        runners: read_map(dir.join("runners.json"))?,
        policies: read_map(dir.join("policies.json"))?,
        terminals: read_map(dir.join("terminals.json"))?,
        files: read_map(dir.join("files.json"))?,
    })
}

fn read_map<T: DeserializeOwned>(path: PathBuf) -> Result<BTreeMap<String, T>> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let text =
        fs::read_to_string(&path).with_context(|| format!("failed to read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("invalid {}", path.display()))
}

fn read_partitioned_vecs<T: DeserializeOwned>(dir: PathBuf) -> Result<BTreeMap<String, Vec<T>>> {
    if !dir.exists() {
        return Ok(BTreeMap::new());
    }
    let mut values = BTreeMap::new();
    for entry in fs::read_dir(&dir).with_context(|| format!("failed to read {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };
        let is_json = extension.eq_ignore_ascii_case("json");
        let is_jsonl = extension.eq_ignore_ascii_case("jsonl");
        if !is_json && !is_jsonl {
            continue;
        }
        let Some(session_id) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let parsed = if is_jsonl {
            parse_jsonl_vec(&text, &path)?
        } else {
            serde_json::from_str(&text).with_context(|| format!("invalid {}", path.display()))?
        };
        values
            .entry(session_id.to_string())
            .or_insert_with(Vec::new)
            .extend(parsed);
    }
    Ok(values)
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec(value)?)
        .with_context(|| format!("failed to write {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("failed to replace {}", path.display()))?;
    Ok(())
}

fn write_jsonl_atomic<T: Serialize>(path: &Path, values: &[T]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let tmp = path.with_extension("jsonl.tmp");
    {
        let mut file =
            fs::File::create(&tmp).with_context(|| format!("failed to write {}", tmp.display()))?;
        for value in values {
            serde_json::to_writer(&mut file, value)?;
            file.write_all(b"\n")?;
        }
        file.flush()?;
    }
    fs::rename(&tmp, path).with_context(|| format!("failed to replace {}", path.display()))?;
    Ok(())
}

fn parse_jsonl_vec<T: DeserializeOwned>(text: &str, path: &Path) -> Result<Vec<T>> {
    let mut values = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parsed = serde_json::from_str(line)
            .with_context(|| format!("invalid {} at line {}", path.display(), index + 1))?;
        values.push(parsed);
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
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

    #[test]
    fn partitioned_store_writes_hot_paths_separately() {
        let dir = tempdir().unwrap();
        let state_dir = dir.path().join("state");
        let mut store = Store::open(&state_dir).unwrap();
        let session = store
            .create_session(CreateSessionRequest {
                title: Some("partitioned".to_string()),
                agent_id: Some("local".to_string()),
                agent_name: None,
                harness: None,
                cwd: Some(dir.path().to_path_buf()),
                prompt: Some("hello".to_string()),
                parent_id: None,
                metadata: BTreeMap::new(),
            })
            .unwrap();
        store
            .add_comment(
                &session.id,
                AddCommentRequest {
                    role: Some(CommentRole::User),
                    body: "second".to_string(),
                    metadata: BTreeMap::new(),
                },
            )
            .unwrap();

        assert!(state_dir.join("sessions.json").exists());
        assert!(state_dir.join("hosts.json").exists());
        assert!(
            state_dir
                .join("comments")
                .join(format!("{}.jsonl", session.id))
                .exists()
        );
        assert!(
            state_dir
                .join("events")
                .join(format!("{}.jsonl", session.id))
                .exists()
        );
        assert!(!state_dir.join("state.json").exists());

        let reopened = Store::open(&state_dir).unwrap();
        assert_eq!(reopened.data().comments[&session.id].len(), 2);
    }

    #[test]
    #[ignore = "local performance probe; run with scripts/bench-store.sh"]
    fn partitioned_store_many_comments_perf() {
        let dir = tempdir().unwrap();
        let state_dir = dir.path().join("state");
        let mut store = Store::open(&state_dir).unwrap();
        let session = store
            .create_session(CreateSessionRequest {
                title: Some("bench".to_string()),
                agent_id: Some("local".to_string()),
                agent_name: None,
                harness: None,
                cwd: Some(dir.path().to_path_buf()),
                prompt: None,
                parent_id: None,
                metadata: BTreeMap::new(),
            })
            .unwrap();

        let started = Instant::now();
        for index in 0..1_000 {
            store
                .add_comment(
                    &session.id,
                    AddCommentRequest {
                        role: Some(CommentRole::User),
                        body: format!("message {index}"),
                        metadata: BTreeMap::new(),
                    },
                )
                .unwrap();
        }
        let elapsed = started.elapsed();
        println!("wrote 1000 comments in {elapsed:?}");
        assert_eq!(store.data().comments[&session.id].len(), 1_000);
    }
}
