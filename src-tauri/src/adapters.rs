use crate::backups::{self, BackupEntry};
use crate::Provider;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use toml_edit::{value as toml_value, DocumentMut};

const MANAGED_PROVIDER_ID: &str = "bettrouter";
const MANAGED_API_KEY: &str = "bettrouter";

struct PlannedFile {
    path: PathBuf,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
}

pub fn apply_binding(
    app_data_dir: &Path,
    agent_id: &str,
    provider: &Provider,
    gateway_url: &str,
) -> Result<Vec<BackupEntry>, String> {
    let files = plan_files(agent_id, provider, gateway_url)?;
    if files.is_empty() {
        return Err(format!("没有为 Agent {agent_id} 找到配置适配器"));
    }

    for file in &files {
        if read_optional(&file.path)? != file.before {
            return Err(format!(
                "检测到配置文件在备份前被修改，请重新加载后再试: {}",
                file.path.display()
            ));
        }
    }

    let mut backups = Vec::with_capacity(files.len());
    for file in &files {
        backups.push(backups::create_backup(
            app_data_dir,
            agent_id,
            &file.path,
            file.before.as_deref(),
        )?);
    }

    let mut written = Vec::new();
    for file in &files {
        let current = read_optional(&file.path)?;
        if current != file.before {
            rollback_files(&written)?;
            return Err(format!(
                "检测到配置文件在操作期间被修改，请重新加载后再试: {}",
                file.path.display()
            ));
        }
        if let Err(error) = backups::atomic_write(&file.path, &file.after) {
            rollback_files(&written)?;
            return Err(error);
        }
        written.push((file.path.clone(), file.before.clone()));
    }
    Ok(backups)
}

fn plan_files(
    agent_id: &str,
    provider: &Provider,
    gateway_url: &str,
) -> Result<Vec<PlannedFile>, String> {
    let home = home_dir()?;
    let gateway = gateway_url.trim_end_matches('/');
    match agent_id {
        "claude-code" => {
            let path = home.join(".claude").join("settings.json");
            let mut config = read_json5_object(&path, "Claude Code")?;
            let env = ensure_object(&mut config, "env")?;
            env.insert(
                "ANTHROPIC_BASE_URL".to_string(),
                Value::String(gateway.to_string()),
            );
            env.insert(
                "ANTHROPIC_API_KEY".to_string(),
                Value::String(MANAGED_API_KEY.to_string()),
            );
            env.insert(
                "ANTHROPIC_MODEL".to_string(),
                Value::String(provider.model.clone()),
            );
            one_json_file(path, Value::Object(config))
        }
        "codex" => {
            let path = home.join(".codex").join("config.toml");
            let mut document = read_toml_document(&path)?;
            document["model_provider"] = toml_value(MANAGED_PROVIDER_ID);
            document["model"] = toml_value(provider.model.as_str());
            document["model_providers"][MANAGED_PROVIDER_ID]["name"] =
                toml_value("BettRouter");
            document["model_providers"][MANAGED_PROVIDER_ID]["base_url"] =
                toml_value(format!("{gateway}/v1"));
            document["model_providers"][MANAGED_PROVIDER_ID]["wire_api"] = toml_value("chat");
            document["model_providers"][MANAGED_PROVIDER_ID]["requires_openai_auth"] =
                toml_value(false);
            one_text_file(path, document.to_string())
        }
        "opencode" => {
            let directory = home.join(".config").join("opencode");
            let path = existing_or_default(&directory, &["opencode.jsonc", "opencode.json"]);
            let mut config = read_json5_object(&path, "OpenCode")?;
            let providers = ensure_object(&mut config, "provider")?;
            let mut models = Map::new();
            models.insert(provider.model.clone(), json!({}));
            providers.insert(
                MANAGED_PROVIDER_ID.to_string(),
                json!({
                    "npm": "@ai-sdk/openai-compatible",
                    "options": {
                        "baseURL": format!("{gateway}/v1"),
                        "apiKey": MANAGED_API_KEY
                    },
                    "models": models
                }),
            );
            config.insert(
                "model".to_string(),
                Value::String(format!("{MANAGED_PROVIDER_ID}/{}", provider.model)),
            );
            one_json_file(path, Value::Object(config))
        }
        "pi" => {
            let models_path = home.join(".pi").join("agent").join("models.json");
            let settings_path = home.join(".pi").join("agent").join("settings.json");
            let mut models = read_json5_object(&models_path, "Pi models")?;
            let providers = ensure_object(&mut models, "providers")?;
            providers.insert(
                MANAGED_PROVIDER_ID.to_string(),
                json!({
                    "name": "BettRouter",
                    "baseUrl": format!("{gateway}/v1"),
                    "api": "openai-completions",
                    "apiKey": MANAGED_API_KEY,
                    "models": [{"id": provider.model}]
                }),
            );
            let mut settings = read_json5_object(&settings_path, "Pi settings")?;
            settings.insert(
                "defaultProvider".to_string(),
                Value::String(MANAGED_PROVIDER_ID.to_string()),
            );
            settings.insert(
                "defaultModel".to_string(),
                Value::String(provider.model.clone()),
            );
            two_json_files(
                (models_path, Value::Object(models)),
                (settings_path, Value::Object(settings)),
            )
        }
        "omp" => {
            let directory = home.join(".omp").join("agent");
            let models_path = existing_or_default(&directory, &["models.yml", "models.yaml"]);
            let config_path = existing_or_default(&directory, &["config.yml", "config.yaml"]);
            let mut models = read_yaml_mapping(&models_path, "Oh My Pi models")?;
            let providers = ensure_yaml_mapping(&mut models, "providers")?;
            providers.insert(
                serde_yaml::Value::String(MANAGED_PROVIDER_ID.to_string()),
                serde_yaml::to_value(json!({
                    "baseUrl": format!("{gateway}/v1"),
                    "apiKey": MANAGED_API_KEY,
                    "api": "openai-completions",
                    "models": [{"id": provider.model}]
                }))
                .map_err(|error| format!("序列化 Oh My Pi Provider 失败: {error}"))?,
            );
            let mut config = read_yaml_mapping(&config_path, "Oh My Pi config")?;
            let roles = ensure_yaml_mapping(&mut config, "modelRoles")?;
            roles.insert(
                serde_yaml::Value::String("default".to_string()),
                serde_yaml::Value::String(format!("{MANAGED_PROVIDER_ID}/{}", provider.model)),
            );
            two_yaml_files(
                (models_path, serde_yaml::Value::Mapping(models)),
                (config_path, serde_yaml::Value::Mapping(config)),
            )
        }
        _ => Err(format!("未知 Agent: {agent_id}")),
    }
}

fn one_json_file(path: PathBuf, value: Value) -> Result<Vec<PlannedFile>, String> {
    Ok(vec![planned_json(path, value)?])
}

fn two_json_files(
    first: (PathBuf, Value),
    second: (PathBuf, Value),
) -> Result<Vec<PlannedFile>, String> {
    Ok(vec![planned_json(first.0, first.1)?, planned_json(second.0, second.1)?])
}

fn two_yaml_files(
    first: (PathBuf, serde_yaml::Value),
    second: (PathBuf, serde_yaml::Value),
) -> Result<Vec<PlannedFile>, String> {
    Ok(vec![planned_yaml(first.0, first.1)?, planned_yaml(second.0, second.1)?])
}

fn planned_json(path: PathBuf, value: Value) -> Result<PlannedFile, String> {
    let mut after = serde_json::to_vec_pretty(&value).map_err(|error| error.to_string())?;
    after.push(b'\n');
    Ok(PlannedFile {
        before: read_optional(&path)?,
        path,
        after,
    })
}

fn planned_yaml(path: PathBuf, value: serde_yaml::Value) -> Result<PlannedFile, String> {
    let after = serde_yaml::to_string(&value).map_err(|error| error.to_string())?;
    Ok(PlannedFile {
        before: read_optional(&path)?,
        path,
        after: after.into_bytes(),
    })
}

fn one_text_file(path: PathBuf, text: String) -> Result<Vec<PlannedFile>, String> {
    Ok(vec![PlannedFile {
        before: read_optional(&path)?,
        path,
        after: text.into_bytes(),
    }])
}

fn read_json5_object(path: &Path, label: &str) -> Result<Map<String, Value>, String> {
    let Some(bytes) = read_optional(path)? else {
        return Ok(Map::new());
    };
    let text = String::from_utf8(bytes).map_err(|error| format!("{label} 不是 UTF-8: {error}"))?;
    let value: Value = json5::from_str(&text).map_err(|error| format!("{label} 格式无效: {error}"))?;
    value
        .as_object()
        .cloned()
        .ok_or_else(|| format!("{label} 根节点必须是对象"))
}

fn read_toml_document(path: &Path) -> Result<DocumentMut, String> {
    let Some(bytes) = read_optional(path)? else {
        return Ok(DocumentMut::new());
    };
    let text = String::from_utf8(bytes).map_err(|error| format!("Codex 配置不是 UTF-8: {error}"))?;
    text.parse::<DocumentMut>()
        .map_err(|error| format!("Codex config.toml 格式无效: {error}"))
}

fn read_yaml_mapping(path: &Path, label: &str) -> Result<serde_yaml::Mapping, String> {
    let Some(bytes) = read_optional(path)? else {
        return Ok(serde_yaml::Mapping::new());
    };
    let text = String::from_utf8(bytes).map_err(|error| format!("{label} 不是 UTF-8: {error}"))?;
    let value: serde_yaml::Value = serde_yaml::from_str(&text).map_err(|error| format!("{label} 格式无效: {error}"))?;
    value
        .as_mapping()
        .cloned()
        .ok_or_else(|| format!("{label} 根节点必须是映射"))
}

fn ensure_object<'a>(object: &'a mut Map<String, Value>, key: &str) -> Result<&'a mut Map<String, Value>, String> {
    let value = object
        .entry(key.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    value
        .as_object_mut()
        .ok_or_else(|| format!("配置字段 {key} 必须是对象"))
}

fn ensure_yaml_mapping<'a>(
    mapping: &'a mut serde_yaml::Mapping,
    key: &str,
) -> Result<&'a mut serde_yaml::Mapping, String> {
    let key_value = serde_yaml::Value::String(key.to_string());
    let value = mapping
        .entry(key_value)
        .or_insert_with(|| serde_yaml::Value::Mapping(serde_yaml::Mapping::new()));
    value
        .as_mapping_mut()
        .ok_or_else(|| format!("YAML 字段 {key} 必须是映射"))
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("读取配置文件失败 {}: {error}", path.display())),
    }
}

fn rollback_files(files: &[(PathBuf, Option<Vec<u8>>)]) -> Result<(), String> {
    for (path, contents) in files.iter().rev() {
        match contents {
            Some(contents) => backups::atomic_write(path, contents)?,
            None if path.exists() => fs::remove_file(path)
                .map_err(|error| format!("回滚配置文件失败 {}: {error}", path.display()))?,
            None => {}
        }
    }
    Ok(())
}

fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or_else(|| "无法确定用户 Home 目录".to_string())
}

fn existing_or_default(directory: &Path, names: &[&str]) -> PathBuf {
    names
        .iter()
        .map(|name| directory.join(name))
        .find(|path| path.exists())
        .unwrap_or_else(|| directory.join(names[0]))
}
