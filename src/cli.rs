use crate::agent::{AgentSpec, resolve_agent};
use crate::config::{self, AppConfig, DaemonRecord, ProviderConfig};
use crate::harness;
use crate::models::{CreateSessionRequest, Host, Session};
use crate::server;
use crate::store::Store;
use anyhow::{Context, Result, anyhow};
use clap::{Args, Parser, Subcommand};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Debug, Parser)]
#[command(name = "omnigent")]
#[command(about = "Rust-first agent orchestration CLI and server")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Server(ServerArgs),
    Run(RunArgs),
    Claude(NativeArgs),
    Codex(NativeArgs),
    Pi(NativeArgs),
    Polly(RunTailArgs),
    Debby(RunTailArgs),
    Resume(ResumeArgs),
    Attach(AttachArgs),
    Host(HostArgs),
    Stop(StopArgs),
    Setup(SetupArgs),
    Config(ConfigArgs),
    Version,
    Sandbox(SandboxArgs),
}

#[derive(Debug, Args)]
struct ServerArgs {
    #[command(subcommand)]
    command: Option<ServerCommand>,
}

#[derive(Debug, Subcommand)]
enum ServerCommand {
    Start(ServerStartArgs),
    #[command(hide = true)]
    Serve(ServerStartArgs),
    Stop(StopArgs),
    Status(StatusArgs),
}

#[derive(Debug, Args, Clone)]
struct ServerStartArgs {
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    #[arg(long, default_value_t = 6767)]
    port: u16,
    #[arg(long)]
    foreground: bool,
    #[arg(long)]
    store: Option<PathBuf>,
}

#[derive(Debug, Args, Clone, Default)]
struct StatusArgs {
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Args, Clone, Default)]
struct StopArgs {
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args, Clone, Default)]
struct RunArgs {
    target: Option<String>,
    #[arg(short = 'p', long)]
    prompt: Option<String>,
    #[arg(long)]
    harness: Option<String>,
    #[arg(long)]
    cwd: Option<PathBuf>,
    #[arg(long)]
    server: Option<String>,
    #[arg(long)]
    no_session: bool,
    #[arg(long)]
    json: bool,
    #[arg(last = true)]
    args: Vec<String>,
}

#[derive(Debug, Args, Clone, Default)]
struct NativeArgs {
    #[arg(short = 'p', long)]
    prompt: Option<String>,
    #[arg(long)]
    cwd: Option<PathBuf>,
    #[arg(long)]
    no_session: bool,
    #[arg(last = true)]
    args: Vec<String>,
}

#[derive(Debug, Args, Clone, Default)]
struct RunTailArgs {
    #[arg(short = 'p', long)]
    prompt: Option<String>,
    #[arg(long)]
    cwd: Option<PathBuf>,
    #[arg(last = true)]
    args: Vec<String>,
}

#[derive(Debug, Args, Clone)]
struct ResumeArgs {
    conversation: Option<String>,
    #[arg(long)]
    server: Option<String>,
}

#[derive(Debug, Args, Clone)]
struct AttachArgs {
    conversation: Option<String>,
    #[arg(long)]
    server: Option<String>,
}

#[derive(Debug, Args)]
struct HostArgs {
    #[command(subcommand)]
    command: Option<HostCommand>,
    #[arg(long)]
    server: Option<String>,
}

#[derive(Debug, Subcommand)]
enum HostCommand {
    Status(StatusArgs),
    Stop(StopArgs),
    #[command(name = "stop-session")]
    StopSession {
        session_ids: Vec<String>,
    },
}

#[derive(Debug, Args, Clone, Default)]
struct SetupArgs {
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Args)]
struct ConfigArgs {
    #[command(subcommand)]
    command: ConfigCommand,
}

#[derive(Debug, Subcommand)]
enum ConfigCommand {
    List,
    Set {
        #[arg(required = true)]
        settings: Vec<String>,
    },
    Unset {
        #[arg(required = true)]
        keys: Vec<String>,
    },
}

#[derive(Debug, Args)]
struct SandboxArgs {
    #[command(subcommand)]
    command: Option<SandboxCommand>,
}

#[derive(Debug, Subcommand)]
enum SandboxCommand {
    Create {
        #[arg(long, default_value = "local")]
        provider: String,
    },
    Auth {
        #[arg(long, default_value = "local")]
        provider: String,
    },
    Connect {
        sandbox_id: String,
    },
}

pub async fn run_cli() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "omnigent_rs=info,tower_http=warn".into()),
        )
        .with_target(false)
        .compact()
        .init();

    let cli = Cli::parse();
    match cli.command {
        Some(Commands::Server(args)) => handle_server(args).await,
        Some(Commands::Run(args)) => handle_run(args).await,
        Some(Commands::Claude(args)) => handle_native("claude-sdk", args).await,
        Some(Commands::Codex(args)) => handle_native("codex", args).await,
        Some(Commands::Pi(args)) => handle_native("pi", args).await,
        Some(Commands::Polly(args)) => handle_bundled("polly", args).await,
        Some(Commands::Debby(args)) => handle_bundled("debby", args).await,
        Some(Commands::Resume(args)) => handle_resume(args).await,
        Some(Commands::Attach(args)) => handle_attach(args).await,
        Some(Commands::Host(args)) => handle_host(args).await,
        Some(Commands::Stop(args)) => stop_server(args).await,
        Some(Commands::Setup(args)) => handle_setup(args).await,
        Some(Commands::Config(args)) => handle_config(args).await,
        Some(Commands::Version) => {
            println!("omnigent-rs {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some(Commands::Sandbox(args)) => handle_sandbox(args).await,
        None => handle_run(RunArgs::default()).await,
    }
}

async fn handle_server(args: ServerArgs) -> Result<()> {
    match args
        .command
        .unwrap_or(ServerCommand::Status(StatusArgs::default()))
    {
        ServerCommand::Start(start) => start_server(start).await,
        ServerCommand::Serve(start) => server::serve(start.host, start.port, start.store).await,
        ServerCommand::Stop(stop) => stop_server(stop).await,
        ServerCommand::Status(status) => server_status(status).await,
    }
}

async fn start_server(args: ServerStartArgs) -> Result<()> {
    if args.foreground {
        return server::serve(args.host, args.port, args.store).await;
    }

    config::ensure_home()?;
    let exe = std::env::current_exe().context("failed to resolve current executable")?;
    let mut command = Command::new(exe);
    command
        .arg("server")
        .arg("serve")
        .arg("--host")
        .arg(&args.host)
        .arg("--port")
        .arg(args.port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(store) = &args.store {
        command.arg("--store").arg(store);
    }
    let child = command
        .spawn()
        .context("failed to spawn background server")?;
    let url = format!("http://{}:{}", args.host, args.port);
    let record = DaemonRecord {
        pid: child.id().unwrap_or_default(),
        url: url.clone(),
        data_dir: config::home_dir(),
    };
    config::save_daemon(&record)?;
    tokio::time::sleep(Duration::from_millis(600)).await;
    println!("started omnigent-rs server at {url} (pid {})", record.pid);
    Ok(())
}

async fn server_status(args: StatusArgs) -> Result<()> {
    let record = config::load_daemon()?;
    let payload = if let Some(record) = record {
        let health = reqwest::get(format!("{}/health", record.url))
            .await
            .ok()
            .map(|response| response.status().is_success())
            .unwrap_or(false);
        json!({
            "running": health,
            "pid": record.pid,
            "url": record.url,
            "data_dir": record.data_dir,
        })
    } else {
        json!({ "running": false })
    };
    if args.json {
        println!("{}", serde_json::to_string_pretty(&payload)?);
    } else if payload["running"].as_bool().unwrap_or(false) {
        println!(
            "server running at {}",
            payload["url"].as_str().unwrap_or_default()
        );
    } else {
        println!("server not running");
    }
    Ok(())
}

async fn stop_server(_args: StopArgs) -> Result<()> {
    let Some(record) = config::load_daemon()? else {
        println!("server not running");
        return Ok(());
    };
    let status = Command::new("kill")
        .arg(record.pid.to_string())
        .status()
        .await
        .context("failed to invoke kill")?;
    if status.success() {
        config::clear_daemon()?;
        println!("stopped server pid {}", record.pid);
    } else {
        return Err(anyhow!("failed to stop server pid {}", record.pid));
    }
    Ok(())
}

async fn handle_run(args: RunArgs) -> Result<()> {
    let agent = resolve_agent(args.target.as_deref())?;
    let harness = args.harness.clone().unwrap_or_else(|| agent.harness());
    let cwd = args
        .cwd
        .clone()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

    if args.no_session {
        let response = harness::run_harness_command(&harness, &args.args, &cwd).await?;
        print_shell_response(&response);
        return Ok(());
    }

    let request = session_request_from_agent(&agent, harness, cwd, args.prompt);
    let session = if let Some(server) = args.server {
        create_remote_session(&server, &request).await?
    } else {
        let mut store = Store::open_default()?;
        store.create_session(request)?
    };
    if args.json {
        println!("{}", serde_json::to_string_pretty(&session)?);
    } else {
        print_session_created(&session);
    }
    Ok(())
}

async fn handle_native(harness_name: &str, args: NativeArgs) -> Result<()> {
    let cwd = args
        .cwd
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    if args.no_session || !args.args.is_empty() {
        let response = harness::run_harness_command(harness_name, &args.args, cwd).await?;
        print_shell_response(&response);
        return Ok(());
    }

    let agent = AgentSpec::built_in(harness_name, harness_name, "Native harness wrapper");
    let request = session_request_from_agent(&agent, harness_name.to_string(), cwd, args.prompt);
    let mut store = Store::open_default()?;
    let session = store.create_session(request)?;
    print_session_created(&session);
    Ok(())
}

async fn handle_bundled(name: &str, args: RunTailArgs) -> Result<()> {
    let target = bundled_example_path(name);
    let mut run = RunArgs {
        target: Some(target.to_string_lossy().into_owned()),
        prompt: args.prompt,
        cwd: args.cwd,
        args: args.args,
        ..RunArgs::default()
    };
    if !target.exists() {
        run.target = Some(name.to_string());
    }
    handle_run(run).await
}

async fn handle_resume(args: ResumeArgs) -> Result<()> {
    let store = Store::open_default()?;
    let session = if let Some(id) = args.conversation {
        store
            .data()
            .sessions
            .get(&id)
            .cloned()
            .ok_or_else(|| anyhow!("session not found: {id}"))?
    } else {
        store
            .data()
            .sessions
            .values()
            .max_by_key(|session| session.updated_at)
            .cloned()
            .ok_or_else(|| anyhow!("no sessions exist yet"))?
    };
    println!("resume {}", session.id);
    println!("{}", session_url(args.server.as_deref(), &session.id));
    Ok(())
}

async fn handle_attach(args: AttachArgs) -> Result<()> {
    let id = args.conversation.unwrap_or_else(|| "latest".to_string());
    if id == "latest" {
        return handle_resume(ResumeArgs {
            conversation: None,
            server: args.server,
        })
        .await;
    }
    println!("{}", session_url(args.server.as_deref(), &id));
    Ok(())
}

async fn handle_host(args: HostArgs) -> Result<()> {
    match args.command {
        Some(HostCommand::Status(status)) => {
            if status.json {
                let mut store = Store::open_default()?;
                let host = store.ensure_host(Host::local(std::env::current_dir()?))?;
                println!("{}", serde_json::to_string_pretty(&host)?);
            } else {
                println!(
                    "local host registered in {}",
                    config::display_path(&config::store_path())
                );
            }
            Ok(())
        }
        Some(HostCommand::Stop(_)) => {
            println!("host daemon support is folded into `omnigent server` in this Rust rewrite");
            Ok(())
        }
        Some(HostCommand::StopSession { session_ids }) => {
            let mut store = Store::open_default()?;
            for id in session_ids {
                let _ = store.update_session(
                    &id,
                    crate::models::UpdateSessionRequest {
                        title: None,
                        status: Some(crate::models::SessionStatus::Stopped),
                        labels: None,
                        metadata: None,
                    },
                )?;
                println!("stopped session {id}");
            }
            Ok(())
        }
        None => {
            let mut store = Store::open_default()?;
            let host = store.ensure_host(Host::local(std::env::current_dir()?))?;
            println!("host {} online at {}", host.id, host.cwd.display());
            Ok(())
        }
    }
}

async fn handle_setup(args: SetupArgs) -> Result<()> {
    let mut config = config::load_config()?;
    let detections = [
        ("anthropic", "ANTHROPIC_API_KEY", "claude-sdk"),
        ("openai", "OPENAI_API_KEY", "openai-agents"),
        ("openrouter", "OPENROUTER_API_KEY", "openai-agents"),
        ("cursor", "CURSOR_API_KEY", "cursor"),
        ("databricks", "DATABRICKS_HOST", "openai-agents"),
    ];
    let mut adopted = Vec::new();
    for (name, env_name, family) in detections {
        if std::env::var_os(env_name).is_some() {
            config
                .providers
                .entry(name.to_string())
                .or_insert(ProviderConfig {
                    family: family.to_string(),
                    source: format!("env:{env_name}"),
                    model: None,
                    base_url: None,
                });
            adopted.push(
                json!({ "name": name, "source": format!("env:{env_name}"), "family": family }),
            );
        }
    }
    config::save_config(&config)?;
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "providers": adopted }))?
        );
    } else if adopted.is_empty() {
        println!(
            "no ambient providers detected; wrote {}",
            config::display_path(&config::config_path())
        );
    } else {
        println!("configured {} provider reference(s)", adopted.len());
    }
    Ok(())
}

async fn handle_config(args: ConfigArgs) -> Result<()> {
    match args.command {
        ConfigCommand::List => {
            println!("{}", serde_yaml::to_string(&config::load_config()?)?);
        }
        ConfigCommand::Set { settings } => {
            let mut config = config::load_config()?;
            for setting in settings {
                let (key, value) = setting
                    .split_once('=')
                    .ok_or_else(|| anyhow!("expected KEY=VALUE, got {setting}"))?;
                set_config_value(&mut config, key, value);
            }
            config::save_config(&config)?;
            println!("updated {}", config::display_path(&config::config_path()));
        }
        ConfigCommand::Unset { keys } => {
            let mut config = config::load_config()?;
            for key in keys {
                unset_config_value(&mut config, &key);
            }
            config::save_config(&config)?;
            println!("updated {}", config::display_path(&config::config_path()));
        }
    }
    Ok(())
}

async fn handle_sandbox(args: SandboxArgs) -> Result<()> {
    match args.command {
        Some(SandboxCommand::Create { provider }) => {
            println!("created local sandbox descriptor for provider {provider}");
        }
        Some(SandboxCommand::Auth { provider }) => {
            println!("sandbox provider {provider} uses external provider authentication");
        }
        Some(SandboxCommand::Connect { sandbox_id }) => {
            println!("connect requested for sandbox {sandbox_id}");
        }
        None => {
            println!("sandbox commands: create, auth, connect");
        }
    }
    Ok(())
}

fn session_request_from_agent(
    agent: &AgentSpec,
    harness: String,
    cwd: PathBuf,
    prompt: Option<String>,
) -> CreateSessionRequest {
    let mut metadata = BTreeMap::new();
    metadata.insert("agent_prompt".to_string(), json!(agent.prompt));
    if let Some(path) = &agent.source_path {
        metadata.insert("agent_source".to_string(), json!(path));
    }
    CreateSessionRequest {
        title: Some(agent.name.clone()),
        agent_id: Some(agent.name.clone()),
        agent_name: Some(agent.name.clone()),
        harness: Some(harness),
        cwd: Some(cwd),
        prompt,
        parent_id: None,
        metadata,
    }
}

async fn create_remote_session(
    server_url: &str,
    request: &CreateSessionRequest,
) -> Result<Session> {
    let url = format!("{}/v1/sessions", server_url.trim_end_matches('/'));
    let response = reqwest::Client::new()
        .post(url)
        .json(request)
        .send()
        .await?
        .error_for_status()?;
    Ok(response.json::<Session>().await?)
}

fn print_session_created(session: &Session) {
    println!("created session {}", session.id);
    println!("{}", session_url(None, &session.id));
}

fn print_shell_response(response: &crate::models::ShellResponse) {
    if !response.stdout.is_empty() {
        print!("{}", response.stdout);
    }
    if !response.stderr.is_empty() {
        eprint!("{}", response.stderr);
    }
    if let Some(code) = response.exit_code
        && code != 0
    {
        eprintln!("exit code {code}");
    }
}

fn session_url(server: Option<&str>, session_id: &str) -> String {
    let base = server
        .map(|value| value.trim_end_matches('/').to_string())
        .or_else(|| {
            config::load_daemon()
                .ok()
                .flatten()
                .map(|record| record.url)
        })
        .unwrap_or_else(|| config::AppConfig::default().default_server);
    format!("{base}/sessions/{session_id}")
}

fn set_config_value(config: &mut AppConfig, key: &str, value: &str) {
    match key {
        "default_server" => config.default_server = value.to_string(),
        "default_host" => config.default_host = value.to_string(),
        "auto_open" => config.auto_open = matches!(value, "1" | "true" | "yes" | "on"),
        other => {
            config.settings.insert(
                other.to_string(),
                serde_json::Value::String(value.to_string()),
            );
        }
    }
}

fn unset_config_value(config: &mut AppConfig, key: &str) {
    match key {
        "default_server" => config.default_server = AppConfig::default().default_server,
        "default_host" => config.default_host = AppConfig::default().default_host,
        "auto_open" => config.auto_open = AppConfig::default().auto_open,
        other => {
            config.settings.remove(other);
            config.providers.remove(other);
        }
    }
}

fn bundled_example_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(name)
}
