use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub id: String,
    pub agent_id: String,
    pub original_path: String,
    pub backup_path: String,
    pub created_at: i64,
    pub existed_before: bool,
}

pub fn backup_root(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("backups").join("agents")
}

pub fn create_backup(
    app_data_dir: &Path,
    agent_id: &str,
    path: &Path,
    previous: Option<&[u8]>,
) -> Result<BackupEntry, String> {
    let root = backup_root(app_data_dir);
    fs::create_dir_all(&root).map_err(|error| format!("创建备份目录失败: {error}"))?;
    let id = Uuid::new_v4().to_string();
    let filename = format!("{agent_id}-{}.bak", sanitize_filename(path));
    let backup_path = root.join(format!("{id}-{filename}"));
    if let Some(bytes) = previous {
        atomic_write(&backup_path, bytes)?;
    } else {
        let mut file = fs::File::create(&backup_path)
            .map_err(|error| format!("创建空备份失败: {error}"))?;
        file.write_all(b"")
            .map_err(|error| format!("写入空备份失败: {error}"))?;
    }
    let entry = BackupEntry {
        id: id.clone(),
        agent_id: agent_id.to_string(),
        original_path: path.to_string_lossy().to_string(),
        backup_path: backup_path.to_string_lossy().to_string(),
        created_at: now(),
        existed_before: previous.is_some(),
    };
    let manifest_path = root.join(format!("{id}.json"));
    let manifest = serde_json::to_vec_pretty(&entry).map_err(|error| error.to_string())?;
    atomic_write(&manifest_path, &manifest)?;
    Ok(entry)
}

pub fn list_backups(app_data_dir: &Path) -> Result<Vec<BackupEntry>, String> {
    let root = backup_root(app_data_dir);
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for item in fs::read_dir(&root).map_err(|error| format!("读取备份目录失败: {error}"))? {
        let item = item.map_err(|error| format!("读取备份条目失败: {error}"))?;
        if item.path().extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let bytes = fs::read(item.path()).map_err(|error| format!("读取备份清单失败: {error}"))?;
        let entry: BackupEntry = serde_json::from_slice(&bytes)
            .map_err(|error| format!("备份清单格式无效: {error}"))?;
        entries.push(entry);
    }
    entries.sort_by(|left, right| right.created_at.cmp(&left.created_at));
    Ok(entries)
}

pub fn restore_backup(app_data_dir: &Path, id: &str) -> Result<BackupEntry, String> {
    if id.is_empty() || id.chars().any(|character| matches!(character, '/' | '\\' | '.')) {
        return Err("无效的备份 ID".to_string());
    }
    let manifest_path = backup_root(app_data_dir).join(format!("{id}.json"));
    let bytes = fs::read(&manifest_path).map_err(|error| format!("读取备份清单失败: {error}"))?;
    let entry: BackupEntry = serde_json::from_slice(&bytes)
        .map_err(|error| format!("备份清单格式无效: {error}"))?;
    let backup_path = PathBuf::from(&entry.backup_path);
    let canonical_root = fs::canonicalize(backup_root(app_data_dir))
        .map_err(|error| format!("解析备份目录失败: {error}"))?;
    let canonical_backup = fs::canonicalize(&backup_path)
        .map_err(|error| format!("解析备份文件失败: {error}"))?;
    if !canonical_backup.starts_with(&canonical_root) {
        return Err("备份文件路径不在受控目录内".to_string());
    }
    let contents = fs::read(&canonical_backup).map_err(|error| format!("读取备份文件失败: {error}"))?;
    let original_path = PathBuf::from(&entry.original_path);
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or_else(|| "无法确定用户 Home 目录".to_string())?;
    if !original_path.starts_with(home) {
        return Err("恢复目标不在用户配置目录内".to_string());
    }
    let current = match fs::read(&original_path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("读取当前配置失败: {error}")),
    };
    let _safety_backup = create_backup(
        app_data_dir,
        &format!("restore-{}", entry.agent_id),
        &original_path,
        current.as_deref(),
    )?;
    if entry.existed_before {
        atomic_write(&original_path, &contents)?;
    } else if original_path.exists() {
        fs::remove_file(&original_path).map_err(|error| format!("删除恢复目标失败: {error}"))?;
    }
    Ok(entry)
}

pub fn atomic_write(path: &Path, contents: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("路径没有父目录: {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|error| format!("创建配置目录失败: {error}"))?;
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config");
    let temporary = parent.join(format!(".{filename}.{}.tmp", Uuid::new_v4()));
    {
        let mut file = fs::File::create(&temporary)
            .map_err(|error| format!("创建临时配置文件失败: {error}"))?;
        file.write_all(contents)
            .map_err(|error| format!("写入临时配置文件失败: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("同步临时配置文件失败: {error}"))?;
    }
    replace_file(&temporary, path)?;
    Ok(())
}

fn replace_file(temporary: &Path, target: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH};
        let source: Vec<u16> = temporary.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let destination: Vec<u16> = target.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let result = unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) };
        if result == 0 {
            let _ = fs::remove_file(temporary);
            return Err(format!("原子替换配置文件失败: {}", target.display()));
        }
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        fs::rename(temporary, target).map_err(|error| format!("原子替换配置文件失败: {error}"))
    }
}

fn sanitize_filename(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config")
        .chars()
        .map(|character| if character.is_ascii_alphanumeric() || character == '.' { character } else { '_' })
        .collect()
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
