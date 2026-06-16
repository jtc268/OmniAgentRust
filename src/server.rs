use crate::agent::{AgentSpec, built_in_agents};
use crate::fs_api;
use crate::harness;
use crate::models::{
    AddCommentRequest, Comment, CommentRole, CreatePolicyRequest, CreateSessionRequest,
    CreateTerminalRequest, EditFileRequest, EvaluatePolicyRequest, Host, LaunchRunnerRequest,
    ListResponse, Policy, PolicyDecision, PolicyEffect, Runner, SendToAgentRequest, Session,
    SessionEvent, ShellRequest, ShellResponse, Terminal, UpdatePolicyRequest, UpdateSessionRequest,
    WriteFileRequest, version_payload,
};
use crate::policy;
use crate::store::Store;
use crate::web;
use anyhow::{Context, Result, anyhow};
use axum::extract::{Form, Multipart, Path, Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, Sse};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use futures_util::Stream;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

#[derive(Clone)]
pub struct AppState {
    pub store: Arc<RwLock<Store>>,
}

impl AppState {
    pub fn new(store: Store) -> Self {
        Self {
            store: Arc::new(RwLock::new(store)),
        }
    }
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/", get(ui_index))
        .route("/sessions/{session_id}", get(ui_session))
        .route("/ui/sessions", post(ui_create_session))
        .route("/ui/sessions/{session_id}/send", post(ui_send_message))
        .route("/health", get(health))
        .route("/api/version", get(version))
        .route("/v1/info", get(info))
        .route("/v1/me", get(me))
        .route("/v1/agents", get(list_builtin_agents))
        .route("/v1/hosts", get(list_hosts))
        .route("/v1/hosts/{host_id}", get(get_host))
        .route("/v1/hosts/{host_id}/filesystem", get(list_host_filesystem_root))
        .route(
            "/v1/hosts/{host_id}/filesystem/{*path}",
            get(list_host_filesystem),
        )
        .route("/v1/hosts/{host_id}/runners", post(launch_runner))
        .route("/v1/runners", get(list_runners))
        .route("/v1/runners/{runner_id}/status", get(runner_status))
        .route("/v1/sessions", get(list_sessions).post(create_session))
        .route(
            "/v1/sessions/{session_id}",
            get(get_session).patch(update_session).delete(delete_session),
        )
        .route("/v1/sessions/{session_id}/agent", get(get_session_agent).put(update_session_agent))
        .route(
            "/v1/sessions/{session_id}/agent/contents",
            get(get_session_agent_contents),
        )
        .route(
            "/v1/sessions/{session_id}/child_sessions",
            get(list_child_sessions),
        )
        .route(
            "/v1/sessions/{session_id}/comments",
            get(list_comments).post(add_comment),
        )
        .route("/v1/sessions/{session_id}/comments/send", post(send_to_agent))
        .route(
            "/v1/sessions/{session_id}/comments/{comment_id}",
            patch(update_comment).delete(delete_comment),
        )
        .route(
            "/v1/sessions/{session_id}/elicitations/{elicitation_id}",
            get(get_elicitation),
        )
        .route(
            "/v1/sessions/{session_id}/elicitations/{elicitation_id}/resolve",
            post(resolve_elicitation),
        )
        .route("/v1/sessions/{session_id}/events", post(post_event))
        .route(
            "/v1/sessions/{session_id}/hooks/codex-elicitation-request",
            post(codex_elicitation_request_hook),
        )
        .route(
            "/v1/sessions/{session_id}/hooks/permission-request",
            post(permission_request_hook),
        )
        .route("/v1/sessions/{session_id}/items", get(list_session_items))
        .route("/v1/sessions/{session_id}/labels", get(get_session_labels))
        .route("/v1/sessions/{session_id}/mcp", post(mcp_proxy))
        .route("/v1/sessions/{session_id}/owner", get(get_session_owner))
        .route(
            "/v1/sessions/{session_id}/permissions",
            get(list_permissions).put(grant_permission),
        )
        .route(
            "/v1/sessions/{session_id}/permissions/{target_user_id}",
            delete(revoke_permission),
        )
        .route(
            "/v1/sessions/{session_id}/policies",
            get(list_session_policies).post(create_session_policy),
        )
        .route(
            "/v1/sessions/{session_id}/policies/evaluate",
            post(evaluate_session_policy),
        )
        .route(
            "/v1/sessions/{session_id}/policies/{policy_id}",
            get(get_session_policy)
                .patch(update_session_policy)
                .delete(delete_session_policy),
        )
        .route("/v1/policies", get(list_policies).post(create_policy))
        .route(
            "/v1/policies/{policy_id}",
            get(get_policy).patch(update_policy).delete(delete_policy),
        )
        .route("/v1/policy-registry", get(list_registry))
        .route("/v1/sessions/{session_id}/resources", get(list_session_resources))
        .route(
            "/v1/sessions/{session_id}/resources/environments",
            get(list_session_environments),
        )
        .route(
            "/v1/sessions/{session_id}/resources/environments/{environment_id}",
            get(get_session_environment),
        )
        .route(
            "/v1/sessions/{session_id}/resources/environments/{environment_id}/changes",
            get(list_environment_filesystem_changes),
        )
        .route(
            "/v1/sessions/{session_id}/resources/environments/{environment_id}/diff/{*relative_path}",
            get(read_environment_file_diff),
        )
        .route(
            "/v1/sessions/{session_id}/resources/environments/{environment_id}/filesystem",
            get(list_environment_root),
        )
        .route(
            "/v1/sessions/{session_id}/resources/environments/{environment_id}/filesystem/{*relative_path}",
            get(read_or_list_environment_path)
                .put(write_environment_file)
                .patch(edit_environment_file)
                .delete(delete_environment_path),
        )
        .route(
            "/v1/sessions/{session_id}/resources/environments/{environment_id}/search",
            get(search_environment_files),
        )
        .route(
            "/v1/sessions/{session_id}/resources/environments/{environment_id}/shell",
            post(run_environment_shell),
        )
        .route(
            "/v1/sessions/{session_id}/resources/files",
            get(list_session_files).post(upload_session_file),
        )
        .route(
            "/v1/sessions/{session_id}/resources/files/{file_id}",
            get(get_session_file).delete(delete_session_file),
        )
        .route(
            "/v1/sessions/{session_id}/resources/files/{file_id}/content",
            get(get_session_file_content),
        )
        .route(
            "/v1/sessions/{session_id}/resources/terminals",
            get(list_session_terminals).post(create_session_terminal),
        )
        .route(
            "/v1/sessions/{session_id}/resources/terminals/{terminal_id}",
            get(get_session_terminal).delete(delete_session_terminal),
        )
        .route(
            "/v1/sessions/{session_id}/resources/terminals/{terminal_id}/transfer",
            post(transfer_session_terminal),
        )
        .route(
            "/v1/sessions/{session_id}/resources/{resource_id}",
            get(get_session_resource),
        )
        .route("/v1/sessions/{session_id}/stream", get(stream_session))
        .route("/v1/sessions/{session_id}/switch-agent", post(switch_session_agent))
        .route("/v1/sessions/{source_id}/fork", post(fork_session))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

pub async fn serve(host: String, port: u16, store_path: Option<PathBuf>) -> Result<()> {
    let store = match store_path {
        Some(path) => Store::open(path)?,
        None => Store::open_default()?,
    };
    let state = AppState::new(store);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .with_context(|| format!("invalid bind address {host}:{port}"))?;
    tracing::info!(%addr, "starting omnigent-rs server");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app(state)).await?;
    Ok(())
}

#[derive(Debug)]
pub struct ApiError(anyhow::Error);

impl<E> From<E> for ApiError
where
    E: Into<anyhow::Error>,
{
    fn from(error: E) -> Self {
        Self(error.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let message = self.0.to_string();
        let status = if message.contains("not found") {
            StatusCode::NOT_FOUND
        } else if message.contains("not allowed") || message.contains("denied") {
            StatusCode::FORBIDDEN
        } else {
            StatusCode::BAD_REQUEST
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

type ApiResult<T> = std::result::Result<Json<T>, ApiError>;

async fn ui_index(State(state): State<AppState>) -> Html<String> {
    let store = state.store.read().await;
    let mut sessions: Vec<_> = store.data().sessions.values().cloned().collect();
    sessions.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
    web::index(&sessions)
}

async fn ui_session(State(state): State<AppState>, Path(session_id): Path<String>) -> Html<String> {
    let store = state.store.read().await;
    let Some(session) = store.data().sessions.get(&session_id) else {
        return web::not_found();
    };
    let comments = store
        .data()
        .comments
        .get(&session_id)
        .cloned()
        .unwrap_or_default();
    web::session(session, &comments)
}

#[derive(Debug, Deserialize)]
struct CreateSessionForm {
    title: String,
    prompt: Option<String>,
}

async fn ui_create_session(
    State(state): State<AppState>,
    Form(form): Form<CreateSessionForm>,
) -> std::result::Result<Redirect, ApiError> {
    let mut store = state.store.write().await;
    let session = store.create_session(CreateSessionRequest {
        title: Some(form.title),
        agent_id: Some("local".to_string()),
        agent_name: Some("local".to_string()),
        harness: Some("local".to_string()),
        cwd: std::env::current_dir().ok(),
        prompt: form.prompt.filter(|value| !value.trim().is_empty()),
        parent_id: None,
        metadata: BTreeMap::new(),
    })?;
    Ok(Redirect::to(&format!("/sessions/{}", session.id)))
}

#[derive(Debug, Deserialize)]
struct SendForm {
    message: String,
}

async fn ui_send_message(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Form(form): Form<SendForm>,
) -> std::result::Result<Redirect, ApiError> {
    send_message_to_agent(&state, &session_id, form.message).await?;
    Ok(Redirect::to(&format!("/sessions/{session_id}")))
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn version() -> Json<Value> {
    Json(version_payload())
}

async fn info() -> Json<Value> {
    Json(json!({
        "service": version_payload(),
        "capabilities": ["sessions", "comments", "events", "policies", "filesystem", "terminals", "shell"],
    }))
}

async fn me() -> Json<Value> {
    Json(json!({ "id": "local", "name": "local", "auth": "disabled" }))
}

async fn list_builtin_agents() -> Json<ListResponse<AgentSpec>> {
    Json(ListResponse::new(built_in_agents()))
}

async fn list_hosts(State(state): State<AppState>) -> ApiResult<ListResponse<Host>> {
    let store = state.store.read().await;
    Ok(Json(ListResponse::new(
        store.data().hosts.values().cloned().collect(),
    )))
}

async fn get_host(State(state): State<AppState>, Path(host_id): Path<String>) -> ApiResult<Host> {
    let store = state.store.read().await;
    let host = store
        .data()
        .hosts
        .get(&host_id)
        .cloned()
        .ok_or_else(|| anyhow!("host not found: {host_id}"))?;
    Ok(Json(host))
}

async fn list_host_filesystem_root(
    State(state): State<AppState>,
    Path(host_id): Path<String>,
) -> ApiResult<Value> {
    host_filesystem_value(&state, &host_id, None).await
}

async fn list_host_filesystem(
    State(state): State<AppState>,
    Path((host_id, path)): Path<(String, String)>,
) -> ApiResult<Value> {
    host_filesystem_value(&state, &host_id, Some(&path)).await
}

async fn host_filesystem_value(
    state: &AppState,
    host_id: &str,
    relative: Option<&str>,
) -> ApiResult<Value> {
    let root = {
        let store = state.store.read().await;
        store
            .data()
            .hosts
            .get(host_id)
            .map(|host| host.cwd.clone())
            .ok_or_else(|| anyhow!("host not found: {host_id}"))?
    };
    let path = fs_api::resolve_path(root, relative)?;
    Ok(Json(fs_api::read_or_list(path)?))
}

async fn launch_runner(
    State(state): State<AppState>,
    Path(host_id): Path<String>,
    Json(request): Json<LaunchRunnerRequest>,
) -> ApiResult<Runner> {
    let mut runner = Runner::new(
        &host_id,
        request.harness.unwrap_or_else(|| "local".to_string()),
    );
    runner.session_id = request.session_id;
    runner.metadata = request.metadata;
    let mut store = state.store.write().await;
    Ok(Json(store.create_runner(&host_id, runner)?))
}

async fn list_runners(State(state): State<AppState>) -> ApiResult<ListResponse<Runner>> {
    let store = state.store.read().await;
    Ok(Json(ListResponse::new(
        store.data().runners.values().cloned().collect(),
    )))
}

async fn runner_status(
    State(state): State<AppState>,
    Path(runner_id): Path<String>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    let runner = store
        .data()
        .runners
        .get(&runner_id)
        .ok_or_else(|| anyhow!("runner not found: {runner_id}"))?;
    Ok(Json(json!({
        "id": runner.id,
        "status": runner.status,
        "harness": runner.harness,
        "available": harness::detect_harness(&runner.harness).available,
    })))
}

async fn list_sessions(State(state): State<AppState>) -> ApiResult<ListResponse<Session>> {
    let store = state.store.read().await;
    let mut sessions: Vec<_> = store.data().sessions.values().cloned().collect();
    sessions.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
    Ok(Json(ListResponse::new(sessions)))
}

async fn create_session(
    State(state): State<AppState>,
    Json(request): Json<CreateSessionRequest>,
) -> ApiResult<Session> {
    let mut store = state.store.write().await;
    Ok(Json(store.create_session(request)?))
}

async fn get_session(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<Session> {
    let store = state.store.read().await;
    Ok(Json(
        store
            .data()
            .sessions
            .get(&session_id)
            .cloned()
            .ok_or_else(|| anyhow!("session not found: {session_id}"))?,
    ))
}

async fn update_session(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Json(request): Json<UpdateSessionRequest>,
) -> ApiResult<Session> {
    let mut store = state.store.write().await;
    Ok(Json(store.update_session(&session_id, request)?))
}

async fn delete_session(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<Session> {
    let mut store = state.store.write().await;
    Ok(Json(store.delete_session(&session_id)?))
}

async fn get_session_agent(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    let session = store
        .data()
        .sessions
        .get(&session_id)
        .ok_or_else(|| anyhow!("session not found: {session_id}"))?;
    Ok(Json(json!({
        "id": session.agent_id,
        "name": session.agent_name,
        "harness": session.harness,
    })))
}

async fn update_session_agent(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Json(mut request): Json<CreateSessionRequest>,
) -> ApiResult<Session> {
    let mut store = state.store.write().await;
    let session = store
        .data()
        .sessions
        .get(&session_id)
        .cloned()
        .ok_or_else(|| anyhow!("session not found: {session_id}"))?;
    let mut metadata = session.metadata;
    metadata.insert(
        "previous_agent".to_string(),
        json!({ "agent_id": session.agent_id, "harness": session.harness }),
    );
    request.metadata.extend(metadata);
    Ok(Json(store.update_session(
        &session_id,
        UpdateSessionRequest {
            title: None,
            status: None,
            labels: None,
            metadata: Some(request.metadata),
        },
    )?))
}

async fn get_session_agent_contents(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    let session = store
        .data()
        .sessions
        .get(&session_id)
        .ok_or_else(|| anyhow!("session not found: {session_id}"))?;
    Ok(Json(json!({
        "prompt": session.metadata.get("prompt"),
        "agent": session.agent_name,
    })))
}

async fn list_child_sessions(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<ListResponse<Session>> {
    let store = state.store.read().await;
    let sessions = store
        .data()
        .sessions
        .values()
        .filter(|session| session.parent_id.as_deref() == Some(&session_id))
        .cloned()
        .collect();
    Ok(Json(ListResponse::new(sessions)))
}

async fn list_comments(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<ListResponse<Comment>> {
    let store = state.store.read().await;
    ensure_session(&store, &session_id)?;
    Ok(Json(ListResponse::new(
        store
            .data()
            .comments
            .get(&session_id)
            .cloned()
            .unwrap_or_default(),
    )))
}

async fn add_comment(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Json(request): Json<AddCommentRequest>,
) -> ApiResult<Comment> {
    let mut store = state.store.write().await;
    Ok(Json(store.add_comment(&session_id, request)?))
}

async fn send_to_agent(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Json(request): Json<SendToAgentRequest>,
) -> ApiResult<Value> {
    let text = request.text();
    let (user, assistant) = send_message_to_agent(&state, &session_id, text).await?;
    Ok(Json(json!({ "user": user, "assistant": assistant })))
}

async fn send_message_to_agent(
    state: &AppState,
    session_id: &str,
    text: String,
) -> Result<(Comment, Comment)> {
    let harness_name = {
        let store = state.store.read().await;
        store
            .data()
            .sessions
            .get(session_id)
            .map(|session| session.harness.clone())
            .ok_or_else(|| anyhow!("session not found: {session_id}"))?
    };

    let mut store = state.store.write().await;
    let user = store.add_comment(
        session_id,
        AddCommentRequest {
            role: Some(CommentRole::User),
            body: text.clone(),
            metadata: BTreeMap::new(),
        },
    )?;
    let assistant = store.add_comment(
        session_id,
        AddCommentRequest {
            role: Some(CommentRole::Assistant),
            body: harness::fallback_reply(&harness_name, &text),
            metadata: BTreeMap::new(),
        },
    )?;
    Ok((user, assistant))
}

async fn update_comment(
    State(state): State<AppState>,
    Path((session_id, comment_id)): Path<(String, String)>,
    Json(request): Json<AddCommentRequest>,
) -> ApiResult<Comment> {
    let mut store = state.store.write().await;
    let comments = store
        .data()
        .comments
        .get(&session_id)
        .cloned()
        .ok_or_else(|| anyhow!("session has no comments: {session_id}"))?;
    let mut target = comments
        .into_iter()
        .find(|comment| comment.id == comment_id)
        .ok_or_else(|| anyhow!("comment not found: {comment_id}"))?;
    store.delete_comment(&session_id, &comment_id)?;
    target.body = request.body;
    target.role = request.role.unwrap_or(target.role);
    target.metadata.extend(request.metadata);
    let saved = store.add_comment(
        &session_id,
        AddCommentRequest {
            role: Some(target.role.clone()),
            body: target.body.clone(),
            metadata: target.metadata.clone(),
        },
    )?;
    Ok(Json(saved))
}

async fn delete_comment(
    State(state): State<AppState>,
    Path((session_id, comment_id)): Path<(String, String)>,
) -> ApiResult<Comment> {
    let mut store = state.store.write().await;
    Ok(Json(store.delete_comment(&session_id, &comment_id)?))
}

async fn get_elicitation(
    Path((_session_id, elicitation_id)): Path<(String, String)>,
) -> Json<Value> {
    Json(json!({ "id": elicitation_id, "status": "not_found" }))
}

async fn resolve_elicitation(
    Path((session_id, elicitation_id)): Path<(String, String)>,
    Json(payload): Json<Value>,
) -> Json<Value> {
    Json(
        json!({ "session_id": session_id, "id": elicitation_id, "resolved": true, "payload": payload }),
    )
}

async fn post_event(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Json(payload): Json<Value>,
) -> ApiResult<SessionEvent> {
    let event = SessionEvent::new(&session_id, "client.event", payload);
    let mut store = state.store.write().await;
    Ok(Json(store.add_event(event)?))
}

async fn codex_elicitation_request_hook(
    Path(session_id): Path<String>,
    Json(payload): Json<Value>,
) -> Json<Value> {
    Json(json!({ "session_id": session_id, "accepted": true, "payload": payload }))
}

async fn permission_request_hook(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Json(payload): Json<Value>,
) -> ApiResult<PolicyDecision> {
    let store = state.store.read().await;
    ensure_session(&store, &session_id)?;
    let decision = policy::evaluate(
        store.data().policies.values().cloned(),
        "permission_request",
        &payload,
    );
    Ok(Json(decision))
}

async fn list_session_items(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    ensure_session(&store, &session_id)?;
    Ok(Json(json!({
        "comments": store.data().comments.get(&session_id).cloned().unwrap_or_default(),
        "events": store.data().events.get(&session_id).cloned().unwrap_or_default(),
    })))
}

async fn get_session_labels(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    let session = store
        .data()
        .sessions
        .get(&session_id)
        .ok_or_else(|| anyhow!("session not found: {session_id}"))?;
    Ok(Json(json!({ "labels": session.labels })))
}

async fn mcp_proxy(Path(session_id): Path<String>, Json(payload): Json<Value>) -> Json<Value> {
    Json(json!({ "session_id": session_id, "proxied": false, "payload": payload }))
}

async fn get_session_owner(Path(session_id): Path<String>) -> Json<Value> {
    Json(json!({ "session_id": session_id, "owner_id": "local" }))
}

async fn list_permissions(Path(session_id): Path<String>) -> Json<Value> {
    Json(json!({ "session_id": session_id, "items": [{"user_id": "local", "role": "owner"}] }))
}

async fn grant_permission(
    Path(session_id): Path<String>,
    Json(payload): Json<Value>,
) -> Json<Value> {
    Json(json!({ "session_id": session_id, "granted": true, "payload": payload }))
}

async fn revoke_permission(
    Path((session_id, target_user_id)): Path<(String, String)>,
) -> Json<Value> {
    Json(json!({ "session_id": session_id, "target_user_id": target_user_id, "revoked": true }))
}

async fn list_policies(State(state): State<AppState>) -> ApiResult<ListResponse<Policy>> {
    let store = state.store.read().await;
    Ok(Json(ListResponse::new(
        store.data().policies.values().cloned().collect(),
    )))
}

async fn list_session_policies(
    State(state): State<AppState>,
    Path(_session_id): Path<String>,
) -> ApiResult<ListResponse<Policy>> {
    list_policies(State(state)).await
}

async fn create_policy(
    State(state): State<AppState>,
    Json(request): Json<CreatePolicyRequest>,
) -> ApiResult<Policy> {
    let mut store = state.store.write().await;
    Ok(Json(store.create_policy(request)?))
}

async fn create_session_policy(
    State(state): State<AppState>,
    Path(_session_id): Path<String>,
    Json(request): Json<CreatePolicyRequest>,
) -> ApiResult<Policy> {
    create_policy(State(state), Json(request)).await
}

async fn get_policy(
    State(state): State<AppState>,
    Path(policy_id): Path<String>,
) -> ApiResult<Policy> {
    let store = state.store.read().await;
    Ok(Json(
        store
            .data()
            .policies
            .get(&policy_id)
            .cloned()
            .ok_or_else(|| anyhow!("policy not found: {policy_id}"))?,
    ))
}

async fn get_session_policy(
    State(state): State<AppState>,
    Path((_session_id, policy_id)): Path<(String, String)>,
) -> ApiResult<Policy> {
    get_policy(State(state), Path(policy_id)).await
}

async fn update_policy(
    State(state): State<AppState>,
    Path(policy_id): Path<String>,
    Json(request): Json<UpdatePolicyRequest>,
) -> ApiResult<Policy> {
    let mut store = state.store.write().await;
    Ok(Json(store.update_policy(&policy_id, request)?))
}

async fn update_session_policy(
    State(state): State<AppState>,
    Path((_session_id, policy_id)): Path<(String, String)>,
    Json(request): Json<UpdatePolicyRequest>,
) -> ApiResult<Policy> {
    update_policy(State(state), Path(policy_id), Json(request)).await
}

async fn delete_policy(
    State(state): State<AppState>,
    Path(policy_id): Path<String>,
) -> ApiResult<Policy> {
    let mut store = state.store.write().await;
    Ok(Json(store.delete_policy(&policy_id)?))
}

async fn delete_session_policy(
    State(state): State<AppState>,
    Path((_session_id, policy_id)): Path<(String, String)>,
) -> ApiResult<Policy> {
    delete_policy(State(state), Path(policy_id)).await
}

async fn evaluate_session_policy(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Json(request): Json<EvaluatePolicyRequest>,
) -> ApiResult<PolicyDecision> {
    let store = state.store.read().await;
    ensure_session(&store, &session_id)?;
    let mut input = request.input;
    if let Value::Object(ref mut object) = input {
        object.insert("session_id".to_string(), Value::String(session_id));
    }
    Ok(Json(policy::evaluate(
        store.data().policies.values().cloned(),
        &request.action,
        &input,
    )))
}

async fn list_registry() -> Json<Value> {
    Json(json!({
        "items": [
            {
                "id": "blast_radius",
                "description": "Deny destructive shell commands",
                "effect": "deny"
            }
        ]
    }))
}

async fn list_session_resources(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    ensure_session(&store, &session_id)?;
    Ok(Json(json!({
        "environments": [{"id": "workspace", "kind": "filesystem"}],
        "terminals": store.data().terminals.values().filter(|terminal| terminal.session_id == session_id).collect::<Vec<_>>(),
        "files": store.data().files.values().filter(|file| file.session_id == session_id).collect::<Vec<_>>(),
    })))
}

async fn list_session_environments(Path(session_id): Path<String>) -> Json<Value> {
    Json(json!({ "items": [{"id": "workspace", "session_id": session_id, "kind": "local"}] }))
}

async fn get_session_environment(
    Path((session_id, environment_id)): Path<(String, String)>,
) -> Json<Value> {
    Json(json!({ "id": environment_id, "session_id": session_id, "kind": "local" }))
}

async fn list_environment_filesystem_changes(
    Path((session_id, environment_id)): Path<(String, String)>,
) -> Json<Value> {
    Json(json!({ "session_id": session_id, "environment_id": environment_id, "items": [] }))
}

async fn read_environment_file_diff(
    State(state): State<AppState>,
    Path((session_id, _environment_id, relative_path)): Path<(String, String, String)>,
) -> ApiResult<Value> {
    let path = session_path(&state, &session_id, Some(&relative_path)).await?;
    let content = std::fs::read_to_string(&path).unwrap_or_default();
    Ok(Json(json!({ "path": path, "diff": content })))
}

async fn list_environment_root(
    State(state): State<AppState>,
    Path((session_id, _environment_id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let path = session_path(&state, &session_id, None).await?;
    Ok(Json(fs_api::read_or_list(path)?))
}

async fn read_or_list_environment_path(
    State(state): State<AppState>,
    Path((session_id, _environment_id, relative_path)): Path<(String, String, String)>,
) -> ApiResult<Value> {
    let path = session_path(&state, &session_id, Some(&relative_path)).await?;
    Ok(Json(fs_api::read_or_list(path)?))
}

async fn write_environment_file(
    State(state): State<AppState>,
    Path((session_id, _environment_id, relative_path)): Path<(String, String, String)>,
    Json(request): Json<WriteFileRequest>,
) -> ApiResult<Value> {
    let path = session_path(&state, &session_id, Some(&relative_path)).await?;
    Ok(Json(json!(fs_api::write_file(path, &request.content)?)))
}

async fn edit_environment_file(
    State(state): State<AppState>,
    Path((session_id, _environment_id, relative_path)): Path<(String, String, String)>,
    Json(request): Json<EditFileRequest>,
) -> ApiResult<Value> {
    let path = session_path(&state, &session_id, Some(&relative_path)).await?;
    Ok(Json(json!(fs_api::edit_file(
        path,
        &request.find,
        &request.replace
    )?)))
}

async fn delete_environment_path(
    State(state): State<AppState>,
    Path((session_id, _environment_id, relative_path)): Path<(String, String, String)>,
) -> ApiResult<Value> {
    let path = session_path(&state, &session_id, Some(&relative_path)).await?;
    fs_api::delete_path(&path)?;
    Ok(Json(json!({ "deleted": true, "path": path })))
}

async fn search_environment_files(
    State(state): State<AppState>,
    Path((session_id, _environment_id)): Path<(String, String)>,
    Query(query): Query<BTreeMap<String, String>>,
) -> ApiResult<Value> {
    let root = session_path(&state, &session_id, None).await?;
    let q = query
        .get("q")
        .or_else(|| query.get("query"))
        .cloned()
        .unwrap_or_default();
    Ok(Json(json!({ "items": fs_api::search(root, &q)? })))
}

async fn run_environment_shell(
    State(state): State<AppState>,
    Path((session_id, _environment_id)): Path<(String, String)>,
    Json(request): Json<ShellRequest>,
) -> ApiResult<ShellResponse> {
    let root = session_path(&state, &session_id, None).await?;
    let cwd = request.cwd.unwrap_or(root);
    let input = json!({ "command": request.command, "cwd": cwd });
    let decision = {
        let store = state.store.read().await;
        policy::evaluate(store.data().policies.values().cloned(), "shell", &input)
    };
    if decision.effect == PolicyEffect::Deny {
        return Ok(Json(ShellResponse {
            command: input["command"].as_str().unwrap_or_default().to_string(),
            cwd,
            stdout: String::new(),
            stderr: decision.reason.clone(),
            exit_code: Some(126),
            allowed: false,
            policy: Some(decision),
        }));
    }
    let mut response = harness::run_shell(
        input["command"].as_str().unwrap_or_default(),
        &cwd,
        request.timeout_ms,
    )
    .await?;
    response.policy = Some(decision);
    Ok(Json(response))
}

async fn list_session_files(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    ensure_session(&store, &session_id)?;
    let files: Vec<_> = store
        .data()
        .files
        .values()
        .filter(|file| file.session_id == session_id)
        .cloned()
        .collect();
    Ok(Json(json!({ "items": files, "count": files.len() })))
}

async fn upload_session_file(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    mut multipart: Multipart,
) -> ApiResult<Value> {
    let mut saved = Vec::new();
    while let Some(field) = multipart.next_field().await.map_err(anyhow::Error::from)? {
        let name = field.file_name().unwrap_or("upload.bin").to_string();
        let content_type = field
            .content_type()
            .unwrap_or("application/octet-stream")
            .to_string();
        let bytes = field.bytes().await.map_err(anyhow::Error::from)?.to_vec();
        let file = crate::models::SessionFile {
            id: crate::models::new_id("file"),
            session_id: session_id.clone(),
            name,
            content_type,
            bytes,
            created_at: crate::models::now(),
        };
        let mut store = state.store.write().await;
        saved.push(store.add_file(file)?);
    }
    Ok(Json(json!({ "items": saved })))
}

async fn get_session_file(
    State(state): State<AppState>,
    Path((_session_id, file_id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    Ok(Json(json!(
        store
            .data()
            .files
            .get(&file_id)
            .ok_or_else(|| anyhow!("file not found: {file_id}"))?
    )))
}

async fn get_session_file_content(
    State(state): State<AppState>,
    Path((_session_id, file_id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    let file = store
        .data()
        .files
        .get(&file_id)
        .ok_or_else(|| anyhow!("file not found: {file_id}"))?;
    Ok(Json(json!({
        "id": file.id,
        "name": file.name,
        "content_type": file.content_type,
        "content": String::from_utf8_lossy(&file.bytes),
    })))
}

async fn delete_session_file(
    State(state): State<AppState>,
    Path((_session_id, file_id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let mut store = state.store.write().await;
    let removed = store.delete_file(&file_id)?;
    Ok(Json(json!({ "deleted": true, "file": removed })))
}

async fn list_session_terminals(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    ensure_session(&store, &session_id)?;
    let terminals: Vec<_> = store
        .data()
        .terminals
        .values()
        .filter(|terminal| terminal.session_id == session_id)
        .cloned()
        .collect();
    Ok(Json(
        json!({ "items": terminals, "count": terminals.len() }),
    ))
}

async fn create_session_terminal(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Json(request): Json<CreateTerminalRequest>,
) -> ApiResult<Terminal> {
    let cwd = match request.cwd {
        Some(path) => path,
        None => session_path(&state, &session_id, None).await?,
    };
    let command = request.command.unwrap_or_else(|| "pwd".to_string());
    let title = request.title.unwrap_or_else(|| command.clone());
    let terminal = Terminal::new(&session_id, title, cwd, command);
    let terminal = harness::fill_terminal_output(terminal).await;
    let mut store = state.store.write().await;
    Ok(Json(store.upsert_terminal(terminal)?))
}

async fn get_session_terminal(
    State(state): State<AppState>,
    Path((_session_id, terminal_id)): Path<(String, String)>,
) -> ApiResult<Terminal> {
    let store = state.store.read().await;
    Ok(Json(
        store
            .data()
            .terminals
            .get(&terminal_id)
            .cloned()
            .ok_or_else(|| anyhow!("terminal not found: {terminal_id}"))?,
    ))
}

async fn delete_session_terminal(
    State(state): State<AppState>,
    Path((_session_id, terminal_id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let mut store = state.store.write().await;
    let removed = store.delete_terminal(&terminal_id)?;
    Ok(Json(json!({ "deleted": true, "terminal": removed })))
}

async fn transfer_session_terminal(
    Path((session_id, terminal_id)): Path<(String, String)>,
    Json(payload): Json<Value>,
) -> Json<Value> {
    Json(
        json!({ "session_id": session_id, "terminal_id": terminal_id, "transferred": true, "payload": payload }),
    )
}

async fn get_session_resource(
    State(state): State<AppState>,
    Path((session_id, resource_id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let store = state.store.read().await;
    ensure_session(&store, &session_id)?;
    if let Some(terminal) = store.data().terminals.get(&resource_id) {
        return Ok(Json(json!(terminal)));
    }
    if let Some(file) = store.data().files.get(&resource_id) {
        return Ok(Json(json!(file)));
    }
    Err(anyhow!("resource not found: {resource_id}").into())
}

async fn stream_session(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> std::result::Result<Sse<impl Stream<Item = std::result::Result<Event, Infallible>>>, ApiError>
{
    let (comments, events) = {
        let store = state.store.read().await;
        ensure_session(&store, &session_id)?;
        (
            store
                .data()
                .comments
                .get(&session_id)
                .cloned()
                .unwrap_or_default(),
            store
                .data()
                .events
                .get(&session_id)
                .cloned()
                .unwrap_or_default(),
        )
    };
    let stream = async_stream::stream! {
        for comment in comments {
            let data = serde_json::to_string(&comment).unwrap_or_else(|_| "{}".to_string());
            yield Ok(Event::default().event("comment").data(data));
        }
        for event in events {
            let data = serde_json::to_string(&event).unwrap_or_else(|_| "{}".to_string());
            yield Ok(Event::default().event(event.kind).data(data));
        }
        yield Ok(Event::default().event("ready").data("{}"));
    };
    Ok(Sse::new(stream))
}

async fn switch_session_agent(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Json(payload): Json<Value>,
) -> ApiResult<Session> {
    let agent_name = payload
        .get("agent_name")
        .or_else(|| payload.get("agent"))
        .and_then(Value::as_str)
        .unwrap_or("local")
        .to_string();
    let harness = payload
        .get("harness")
        .and_then(Value::as_str)
        .unwrap_or(&agent_name)
        .to_string();
    let mut store = state.store.write().await;
    let mut metadata = BTreeMap::new();
    metadata.insert("agent_name".to_string(), Value::String(agent_name));
    metadata.insert("harness".to_string(), Value::String(harness));
    Ok(Json(store.update_session(
        &session_id,
        UpdateSessionRequest {
            title: None,
            status: None,
            labels: None,
            metadata: Some(metadata),
        },
    )?))
}

async fn fork_session(
    State(state): State<AppState>,
    Path(source_id): Path<String>,
) -> ApiResult<Session> {
    let source = {
        let store = state.store.read().await;
        store
            .data()
            .sessions
            .get(&source_id)
            .cloned()
            .ok_or_else(|| anyhow!("session not found: {source_id}"))?
    };
    let mut store = state.store.write().await;
    let fork = store.create_session(CreateSessionRequest {
        title: Some(format!("Fork of {}", source.title)),
        agent_id: Some(source.agent_id),
        agent_name: Some(source.agent_name),
        harness: Some(source.harness),
        cwd: Some(source.cwd),
        prompt: None,
        parent_id: Some(source_id),
        metadata: source.metadata,
    })?;
    Ok(Json(fork))
}

fn ensure_session(store: &Store, session_id: &str) -> Result<()> {
    if store.data().sessions.contains_key(session_id) {
        Ok(())
    } else {
        Err(anyhow!("session not found: {session_id}"))
    }
}

async fn session_path(
    state: &AppState,
    session_id: &str,
    relative: Option<&str>,
) -> Result<PathBuf> {
    let root = {
        let store = state.store.read().await;
        store
            .data()
            .sessions
            .get(session_id)
            .map(|session| session.cwd.clone())
            .ok_or_else(|| anyhow!("session not found: {session_id}"))?
    };
    fs_api::resolve_path(root, relative)
}
