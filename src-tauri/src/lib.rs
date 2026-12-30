use keyring::Entry;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

const KEYRING_SERVICE: &str = "BettRouter";

mod adapters;
mod backups;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "snake_case")]
pub struct Agent {
    pub id: String,
    pub display_name: String,
    pub executable_path: Option<String>,
    pub config_root: Option<String>,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "snake_case")]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub base_url: String,
    pub model: String,
    pub enabled: bool,
    #[serde(skip_serializing)]
    pub secret_ref: Option<String>,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProviderInput {
    pub id: Option<String>,
    pub name: String,
    pub protocol: String,
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "snake_case")]
pub struct GatewayStatus {
    pub state: String,
    pub listen_url: Option<String>,
    pub pid: Option<u32>,
    pub last_error: Option<String>,
}

struct DatabaseState(Mutex<Connection>);
struct GatewayState(Mutex<GatewayProcess>);

struct GatewayProcess {
    child: Option<Child>,
    token: Option<String>,
    status: GatewayStatus,
}

impl Default for GatewayProcess {
    fn default() -> Self {
        Self {
            child: None,
            token: None,
            status: GatewayStatus {
                state: "stopped".to_string(),
                listen_url: None,
                pid: None,
                last_error: None,
            },
        }
    }
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("bettrouter.db");
            let connection = Connection::open(db_path)?;
            initialize_database(&connection)?;
            app.manage(DatabaseState(Mutex::new(connection)));
            app.manage(GatewayState(Mutex::new(GatewayProcess::default())));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_agents,
            list_providers,
            save_provider,
            delete_provider,
            switch_provider,
            export_data,
            list_backups,
            restore_backup,
            gateway_status,
            start_gateway,
            stop_gateway
        ])
        .run(tauri::generate_context!())
        .expect("error while running BettRouter");
}

fn initialize_database(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS providers (
             id TEXT PRIMARY KEY,
             name TEXT NOT NULL,
             protocol TEXT NOT NULL,
             base_url TEXT NOT NULL,
             model TEXT NOT NULL,
             enabled INTEGER NOT NULL DEFAULT 1,
             secret_ref TEXT,
             sort_order INTEGER NOT NULL DEFAULT 0,
             created_at INTEGER NOT NULL,
             updated_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS agent_bindings (
             agent_id TEXT PRIMARY KEY,
             provider_id TEXT NOT NULL,
             updated_at INTEGER NOT NULL,
             FOREIGN KEY(provider_id) REFERENCES providers(id) ON DELETE RESTRICT
         );
         CREATE TABLE IF NOT EXISTS settings (
             key TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS schema_migrations (
             version INTEGER PRIMARY KEY,
             applied_at INTEGER NOT NULL
         );",
    )
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn known_agents() -> Vec<Agent> {
    vec![
        agent("claude-code", "Claude Code"),
        agent("codex", "Codex"),
        agent("opencode", "OpenCode"),
        agent("pi", "Pi"),
        agent("omp", "Oh My Pi"),
    ]
}

fn agent(id: &str, display_name: &str) -> Agent {
    Agent {
        id: id.to_string(),
        display_name: display_name.to_string(),
        executable_path: None,
        config_root: None,
        status: "unknown".to_string(),
    }
}

#[tauri::command]
fn list_agents() -> Vec<Agent> {
    known_agents()
}

#[tauri::command]
fn list_providers(state: State<'_, DatabaseState>) -> Result<Vec<Provider>, String> {
    let connection = state.0.lock().map_err(|_| "数据库锁定失败".to_string())?;
    let mut statement = connection
        .prepare(
            "SELECT id, name, protocol, base_url, model, enabled, secret_ref,
                    sort_order, created_at, updated_at
             FROM providers ORDER BY sort_order, created_at",
        )
        .map_err(database_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok(Provider {
                id: row.get(0)?,
                name: row.get(1)?,
                protocol: row.get(2)?,
                base_url: row.get(3)?,
                model: row.get(4)?,
                enabled: row.get::<_, i64>(5)? != 0,
                secret_ref: row.get(6)?,
                sort_order: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
            })
        })
        .map_err(database_error)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(database_error)
}

#[tauri::command]
fn save_provider(
    app: AppHandle,
    database: State<'_, DatabaseState>,
    gateway: State<'_, GatewayState>,
    provider: ProviderInput,
) -> Result<Provider, String> {
    validate_provider(&provider)?;
    let connection = database
        .0
        .lock()
        .map_err(|_| "数据库锁定失败".to_string())?;
    let id = provider
        .id
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let previous_secret: Option<String> = connection
        .query_row(
            "SELECT secret_ref FROM providers WHERE id = ?1",
            [&id],
            |row| row.get(0),
        )
        .optional()
        .map_err(database_error)?
        .flatten();
    let secret_ref = if provider.api_key.as_deref().is_some_and(|key| !key.is_empty()) {
        let entry = Entry::new(KEYRING_SERVICE, &id).map_err(|error| error.to_string())?;
        entry
            .set_password(provider.api_key.as_deref().unwrap_or_default())
            .map_err(|error| error.to_string())?;
        Some(format!("keyring://{KEYRING_SERVICE}/{id}"))
    } else {
        previous_secret
    };
    let timestamp = now();
    let sort_order: i64 = connection
        .query_row(
            "SELECT COALESCE(sort_order, 0) FROM providers WHERE id = ?1",
            [&id],
            |row| row.get(0),
        )
        .optional()
        .map_err(database_error)?
        .unwrap_or(0);
    connection
        .execute(
            "INSERT INTO providers
                (id, name, protocol, base_url, model, enabled, secret_ref, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, COALESCE((SELECT created_at FROM providers WHERE id = ?1), ?9), ?9)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                protocol = excluded.protocol,
                base_url = excluded.base_url,
                model = excluded.model,
                enabled = excluded.enabled,
                secret_ref = excluded.secret_ref,
                sort_order = excluded.sort_order,
                updated_at = excluded.updated_at",
            params![
                id,
                provider.name,
                provider.protocol,
                provider.base_url,
                provider.model,
                i64::from(provider.enabled),
                secret_ref,
                sort_order,
                timestamp
            ],
        )
        .map_err(database_error)?;
    let saved = read_provider(&connection, &id)?;
    drop(connection);
    configure_if_running(&app, &gateway, &saved)?;
    Ok(saved)
}

#[tauri::command]
fn delete_provider(
    database: State<'_, DatabaseState>,
    provider_id: String,
) -> Result<(), String> {
    let connection = database
        .0
        .lock()
        .map_err(|_| "数据库锁定失败".to_string())?;
    connection
        .execute("DELETE FROM providers WHERE id = ?1", [&provider_id])
        .map_err(database_error)?;
    let _ = Entry::new(KEYRING_SERVICE, &provider_id)
        .and_then(|entry| entry.delete_credential());
    Ok(())
}

#[tauri::command]
fn switch_provider(
    app: AppHandle,
    database: State<'_, DatabaseState>,
    agent_id: String,
    provider_id: String,
) -> Result<(), String> {
    if !known_agents().iter().any(|agent| agent.id == agent_id) {
        return Err("未知 Agent".to_string());
    }
    let provider = {
        let connection = database
            .0
            .lock()
            .map_err(|_| "数据库锁定失败".to_string())?;
        let exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM providers WHERE id = ?1 AND enabled = 1)",
                [&provider_id],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if !exists {
            return Err("Provider 不存在或已停用".to_string());
        }
        read_provider(&connection, &provider_id)?
    };
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("无法确定 BettRouter 数据目录: {error}"))?;
    adapters::apply_binding(
        &app_data_dir,
        &agent_id,
        &provider,
        "http://127.0.0.1:3425",
    )?;
    let connection = database
        .0
        .lock()
        .map_err(|_| "数据库锁定失败".to_string())?;
    connection
        .execute(
            "INSERT INTO agent_bindings(agent_id, provider_id, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(agent_id) DO UPDATE SET provider_id = excluded.provider_id, updated_at = excluded.updated_at",
            params![agent_id, provider_id, now()],
        )
        .map_err(database_error)?;
    Ok(())
}

#[tauri::command]
fn export_data(database: State<'_, DatabaseState>) -> Result<String, String> {
    let providers = list_providers(database)?;
    serde_json::to_string_pretty(&json!({
        "schemaVersion": 1,
        "providers": providers,
        "warning": "API keys are intentionally excluded from this export."
    }))
    .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_backups(app: AppHandle) -> Result<Vec<backups::BackupEntry>, String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("无法确定 BettRouter 数据目录: {error}"))?;
    backups::list_backups(&app_data_dir)
}

#[tauri::command]
fn restore_backup(app: AppHandle, id: String) -> Result<backups::BackupEntry, String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("无法确定 BettRouter 数据目录: {error}"))?;
    backups::restore_backup(&app_data_dir, &id)
}

#[tauri::command]
fn gateway_status(state: State<'_, GatewayState>) -> Result<GatewayStatus, String> {
    let mut process = state.0.lock().map_err(|_| "网关状态锁定失败".to_string())?;
    reap_gateway(&mut process);
    Ok(process.status.clone())
}

#[tauri::command]
fn start_gateway(
    app: AppHandle,
    database: State<'_, DatabaseState>,
    state: State<'_, GatewayState>,
) -> Result<GatewayStatus, String> {
    let mut process = state.0.lock().map_err(|_| "网关状态锁定失败".to_string())?;
    reap_gateway(&mut process);
    if process.child.is_some() {
        return Ok(process.status.clone());
    }
    process.status = GatewayStatus {
        state: "starting".to_string(),
        listen_url: None,
        pid: None,
        last_error: None,
    };
    let executable = gateway_executable(&app)?;
    let token = uuid::Uuid::new_v4().to_string();
    let mut child = Command::new(executable)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| gateway_failed(&mut process, format!("启动 Go 网关失败: {error}")))?;
    let pid = child.id();
    let bootstrap = json!({
        "protocolVersion": 1,
        "instanceId": uuid::Uuid::new_v4().to_string(),
        "listenHost": "127.0.0.1",
        "listenPort": 3425,
        "bootstrapToken": token
    });
    if let Some(mut stdin) = child.stdin.take() {
        writeln!(stdin, "{}", bootstrap).map_err(|error| {
            let _ = child.kill();
            gateway_failed(&mut process, format!("发送网关启动配置失败: {error}"))
        })?;
    }
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| gateway_failed(&mut process, "网关没有 stdout".to_string()))?;
    let mut reader = BufReader::new(stdout);
    let mut ready_line = String::new();
    reader.read_line(&mut ready_line).map_err(|error| {
        let _ = child.kill();
        gateway_failed(&mut process, format!("读取网关启动状态失败: {error}"))
    })?;
    let ready: GatewayReady = serde_json::from_str(&ready_line).map_err(|error| {
        let _ = child.kill();
        gateway_failed(&mut process, format!("网关启动响应无效: {error}"))
    })?;
    let stderr = child.stderr.take();
    thread::spawn(move || {
        for line in reader.lines().flatten() {
            eprintln!("[bettrouter-gateway] {line}");
        }
        if let Some(stderr) = stderr {
            for line in BufReader::new(stderr).lines().flatten() {
                eprintln!("[bettrouter-gateway:stderr] {line}");
            }
        }
    });
    process.child = Some(child);
    process.token = Some(token);
    process.status = GatewayStatus {
        state: "ready".to_string(),
        listen_url: Some(ready.listen_url),
        pid: Some(pid),
        last_error: None,
    };
    let providers = load_providers_with_secrets(&database)?;
    for provider in providers {
        configure_provider(&process, &provider)?;
    }
    Ok(process.status.clone())
}

#[tauri::command]
fn stop_gateway(state: State<'_, GatewayState>) -> Result<GatewayStatus, String> {
    let mut process = state.0.lock().map_err(|_| "网关状态锁定失败".to_string())?;
    process.status.state = "stopping".to_string();
    if let Some(mut child) = process.child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    process.token = None;
    process.status = GatewayStatus {
        state: "stopped".to_string(),
        listen_url: None,
        pid: None,
        last_error: None,
    };
    Ok(process.status.clone())
}

#[derive(Debug, Deserialize)]
struct GatewayReady {
    #[serde(rename = "listenUrl")]
    listen_url: String,
}

#[derive(Debug)]
struct ProviderWithSecret {
    provider: Provider,
    api_key: Option<String>,
}

fn validate_provider(provider: &ProviderInput) -> Result<(), String> {
    if provider.name.trim().is_empty() {
        return Err("Provider 名称不能为空".to_string());
    }
    if !provider.base_url.starts_with("http://") && !provider.base_url.starts_with("https://") {
        return Err("Base URL 必须使用 http 或 https".to_string());
    }
    if provider.model.trim().is_empty() {
        return Err("模型名称不能为空".to_string());
    }
    Ok(())
}

fn read_provider(connection: &Connection, id: &str) -> Result<Provider, String> {
    connection
        .query_row(
            "SELECT id, name, protocol, base_url, model, enabled, secret_ref,
                    sort_order, created_at, updated_at FROM providers WHERE id = ?1",
            [id],
            |row| {
                Ok(Provider {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    protocol: row.get(2)?,
                    base_url: row.get(3)?,
                    model: row.get(4)?,
                    enabled: row.get::<_, i64>(5)? != 0,
                    secret_ref: row.get(6)?,
                    sort_order: row.get(7)?,
                    created_at: row.get(8)?,
                    updated_at: row.get(9)?,
                })
            },
        )
        .map_err(database_error)
}

fn load_providers_with_secrets(database: &DatabaseState) -> Result<Vec<ProviderWithSecret>, String> {
    let connection = database.0.lock().map_err(|_| "数据库锁定失败".to_string())?;
    let providers = list_providers_from_connection(&connection)?;
    providers
        .into_iter()
        .map(|provider| {
            let api_key = Entry::new(KEYRING_SERVICE, &provider.id)
                .ok()
                .and_then(|entry| entry.get_password().ok());
            Ok(ProviderWithSecret { provider, api_key })
        })
        .collect()
}

fn list_providers_from_connection(connection: &Connection) -> Result<Vec<Provider>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, name, protocol, base_url, model, enabled, secret_ref,
                    sort_order, created_at, updated_at FROM providers ORDER BY sort_order, created_at",
        )
        .map_err(database_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok(Provider {
                id: row.get(0)?,
                name: row.get(1)?,
                protocol: row.get(2)?,
                base_url: row.get(3)?,
                model: row.get(4)?,
                enabled: row.get::<_, i64>(5)? != 0,
                secret_ref: row.get(6)?,
                sort_order: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
            })
        })
        .map_err(database_error)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(database_error)
}

fn configure_if_running(
    _app: &AppHandle,
    gateway: &State<'_, GatewayState>,
    provider: &Provider,
) -> Result<(), String> {
    let process = gateway.0.lock().map_err(|_| "网关状态锁定失败".to_string())?;
    if process.child.is_none() {
        return Ok(());
    }
    let api_key = Entry::new(KEYRING_SERVICE, &provider.id)
        .ok()
        .and_then(|entry| entry.get_password().ok());
    configure_provider(
        &process,
        &ProviderWithSecret {
            provider: provider.clone(),
            api_key,
        },
    )
}

fn configure_provider(process: &GatewayProcess, provider: &ProviderWithSecret) -> Result<(), String> {
    let base_url = process
        .status
        .listen_url
        .as_deref()
        .ok_or_else(|| "网关尚未就绪".to_string())?;
    let token = process
        .token
        .as_deref()
        .ok_or_else(|| "网关访问凭据缺失".to_string())?;
    let body = json!({
        "id": provider.provider.id,
        "name": provider.provider.name,
        "protocol": provider.provider.protocol,
        "baseUrl": provider.provider.base_url,
        "model": provider.provider.model,
        "enabled": provider.provider.enabled,
        "apiKey": provider.api_key
    });
    post_json(base_url, "/internal/providers", token, &body.to_string())
        .map(|_| ())
}

fn post_json(base_url: &str, path: &str, token: &str, body: &str) -> Result<String, String> {
    let address = base_url
        .strip_prefix("http://")
        .ok_or_else(|| "网关地址必须是 http".to_string())?;
    let mut stream = TcpStream::connect(address).map_err(|error| error.to_string())?;
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nX-BettRouter-Token: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.as_bytes().len()
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|error| error.to_string())?;
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|error| error.to_string())?;
    let status = response.lines().next().unwrap_or_default();
    if !status.contains(" 2") {
        return Err(format!("网关配置失败: {status}"));
    }
    Ok(response)
}

fn gateway_executable(app: &AppHandle) -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("BETTROUTER_GATEWAY_PATH") {
        return Ok(PathBuf::from(path));
    }
    let mut candidates = Vec::new();
    if let Ok(resource_dir) = app.path().resource_dir() {
        candidates.push(resource_dir.join("gateway").join("bettrouter-gateway.exe"));
        candidates.push(resource_dir.join("gateway").join("bettrouter-gateway"));
        candidates.push(resource_dir.join("bettrouter-gateway.exe"));
    }
    if let Ok(current) = std::env::current_dir() {
        candidates.push(current.join("gateway").join("bin").join("bettrouter-gateway.exe"));
        candidates.push(current.join("gateway").join("bin").join("bettrouter-gateway"));
    }
    candidates
        .into_iter()
        .find(|path| path.exists())
        .ok_or_else(|| "找不到 BettRouter Go 网关。请在 CI 构建发行包，或设置 BETTROUTER_GATEWAY_PATH。".to_string())
}

fn reap_gateway(process: &mut GatewayProcess) {
    let exited = process
        .child
        .as_mut()
        .and_then(|child| child.try_wait().ok())
        .flatten();
    if let Some(status) = exited {
        process.child = None;
        process.token = None;
        process.status.state = "failed".to_string();
        process.status.last_error = Some(format!("网关进程退出: {status}"));
        process.status.listen_url = None;
        process.status.pid = None;
    }
}

fn gateway_failed(process: &mut GatewayProcess, error: String) -> String {
    process.status = GatewayStatus {
        state: "failed".to_string(),
        listen_url: None,
        pid: None,
        last_error: Some(error.clone()),
    };
    error
}

fn database_error(error: rusqlite::Error) -> String {
    format!("数据库错误: {error}")
}
