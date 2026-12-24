// src-tauri/src/fs_commands.rs

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const FILE_ORDER_NAME: &str = "file-order.json";

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FileOrderData {
    pub updated_at: u64,
    pub order: Vec<String>,
}

pub fn parse_file_order_json(raw: &str) -> Option<FileOrderData> {
    if let Ok(data) = serde_json::from_str::<FileOrderData>(raw) {
        return Some(data);
    }
    if let Ok(order) = serde_json::from_str::<Vec<String>>(raw) {
        return Some(FileOrderData {
            updated_at: 0,
            order,
        });
    }
    None
}

fn read_file_order(root: &Path) -> Vec<String> {
    let path = root.join(".writer").join(FILE_ORDER_NAME);
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| parse_file_order_json(&raw))
        .map(|d| d.order)
        .unwrap_or_default()
}

fn write_file_order(root: &Path, order: &[String]) -> Result<(), String> {
    let writer_dir = root.join(".writer");
    fs::create_dir_all(&writer_dir).map_err(|e| format!("创建 .writer 目录失败: {}", e))?;
    let path = writer_dir.join(FILE_ORDER_NAME);
    let updated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let payload = FileOrderData {
        updated_at,
        order: order.to_vec(),
    };
    let json = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("序列化文件顺序失败: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("保存文件顺序失败: {}", e))
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub is_android: bool,
    pub external_root: String,
    pub default_workspace_dir: String,
    pub download_dir: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DirEntryInfo {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NovelFileEntry {
    pub name: String,
    pub path: String,
    pub updated_at: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotEntry {
    pub id: String,
    pub file_name: String,
    pub path: String,
    pub created_at: u64,
    pub char_count: usize,
    pub preview: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TrashFileEntry {
    pub id: String,
    pub original_name: String,
    pub path: String,
    pub deleted_at: u64,
    pub char_count: usize,
    pub preview: String,
}

fn get_modified_secs(metadata: &fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 获取运行平台与默认存储路径信息
#[tauri::command]
pub fn get_platform_info() -> Result<PlatformInfo, String> {
    #[cfg(target_os = "android")]
    {
        Ok(PlatformInfo {
            is_android: true,
            external_root: "/storage/emulated/0".into(),
            default_workspace_dir: "/storage/emulated/0/NovelWriter".into(),
            download_dir: "/storage/emulated/0/Download".into(),
        })
    }

    #[cfg(not(target_os = "android"))]
    {
        Ok(PlatformInfo {
            is_android: false,
            external_root: String::new(),
            default_workspace_dir: String::new(),
            download_dir: String::new(),
        })
    }
}

/// 确保目标文件夹存在（用于 Android 默认写作目录或新建子文件夹）
#[tauri::command]
pub fn ensure_directory(dir_path: String) -> Result<String, String> {
    let trimmed = dir_path.trim();
    if trimmed.is_empty() {
        return Err("目录路径为空".into());
    }
    let path = Path::new(trimmed);
    fs::create_dir_all(path).map_err(|e| format!("创建目录失败: {}", e))?;
    Ok(path.to_string_lossy().to_string())
}

/// 列出指定目录下的子文件夹（供移动端本地目录选择器浏览）
#[tauri::command]
pub fn list_directories(dir_path: String) -> Result<Vec<DirEntryInfo>, String> {
    let root = Path::new(&dir_path);
    if !root.exists() || !root.is_dir() {
        return Err("目录不存在或无访问权限".into());
    }

    let entries = fs::read_dir(root).map_err(|e| format!("读取目录失败: {}", e))?;
    let mut dirs = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if !name.is_empty() && !name.starts_with('.') {
                dirs.push(DirEntryInfo {
                    name,
                    path: path.to_string_lossy().to_string(),
                });
            }
        }
    }

    dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(dirs)
}

/// 初始化项目文件夹：自动生成 .stignore 与 .writer/snapshots，并返回所有 .md 文件列表
#[tauri::command]
pub fn init_workspace(dir_path: String) -> Result<Vec<NovelFileEntry>, String> {
    let root = Path::new(&dir_path);
    if !root.exists() || !root.is_dir() {
        return Err("所选目录不存在或无效".into());
    }

    let snapshots_dir = root.join(".writer").join("snapshots");
    fs::create_dir_all(&snapshots_dir)
        .map_err(|e| format!("创建 .writer 目录失败: {}", e))?;

    let stignore_path = root.join(".stignore");
    if !stignore_path.exists() {
        let ignore_rules = ".writer/snapshots\n.writer/ui-state.json\n";
        let _ = fs::write(&stignore_path, ignore_rules);
    }

    list_markdown_files(dir_path)
}

/// 读取目录下所有 .md 文件（按修改时间倒序排列）
#[tauri::command]
pub fn list_markdown_files(dir_path: String) -> Result<Vec<NovelFileEntry>, String> {
    let root = Path::new(&dir_path);
    let entries = fs::read_dir(root).map_err(|e| format!("读取目录失败: {}", e))?;

    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(ext) = path.extension() {
                if ext.eq_ignore_ascii_case("md") {
                    let name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    if name.starts_with('.') {
                        continue;
                    }
                    let updated_at = entry
                        .metadata()
                        .map(|m| get_modified_secs(&m))
                        .unwrap_or(0);

                    files.push(NovelFileEntry {
                        name,
                        path: path.to_string_lossy().to_string(),
                        updated_at,
                    });
                }
            }
        }
    }

    let order = read_file_order(root);
    if order.is_empty() {
        files.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    } else {
        let index_map: HashMap<&str, usize> = order
            .iter()
            .enumerate()
            .map(|(idx, name)| (name.as_str(), idx))
            .collect();
        files.sort_by(|a, b| {
            match (index_map.get(a.name.as_str()), index_map.get(b.name.as_str())) {
                (Some(ia), Some(ib)) => ia.cmp(ib),
                (None, Some(_)) => std::cmp::Ordering::Less,
                (Some(_), None) => std::cmp::Ordering::Greater,
                (None, None) => b.updated_at.cmp(&a.updated_at),
            }
        });
    }
    Ok(files)
}

/// 保存左侧文件栏自定义排序到 .writer/file-order.json
#[tauri::command]
pub fn save_file_order(dir_path: String, file_names: Vec<String>) -> Result<(), String> {
    let root = Path::new(&dir_path);
    if !root.exists() || !root.is_dir() {
        return Err("写作目录不存在".into());
    }
    write_file_order(root, &file_names)
}

/// 读取单个 Markdown 正文
#[tauri::command]
pub fn read_novel_file(file_path: String) -> Result<String, String> {
    fs::read_to_string(&file_path).map_err(|e| format!("读取文件失败: {}", e))
}

/// 防断电原子保存：先写入 .tmp 临时文件 -> 刷盘 -> 原子重命名替换目标文件（兼容 Android FUSE 回退）
#[tauri::command]
pub fn atomic_save_file(file_path: String, content: String) -> Result<(), String> {
    let target = Path::new(&file_path);
    let parent = target.parent().ok_or("无效的文件路径")?;
    if !parent.exists() {
        fs::create_dir_all(parent).map_err(|e| format!("创建父目录失败: {}", e))?;
    }

    let file_stem = target
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let tmp_path = parent.join(format!(".{}.tmp", file_stem));

    {
        let mut tmp_file = File::create(&tmp_path)
            .map_err(|e| format!("创建临时文件失败: {}", e))?;
        tmp_file
            .write_all(content.as_bytes())
            .map_err(|e| format!("写入临时文件失败: {}", e))?;
        let _ = tmp_file.sync_all();
    }

    if fs::rename(&tmp_path, target).is_err() {
        fs::copy(&tmp_path, target).map_err(|e| format!("替换目标文件失败: {}", e))?;
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(())
}

/// 创建本地版本快照（存放在 .writer/snapshots/ 下，自动保留最近 30 份）
#[tauri::command]
pub fn create_snapshot(
    dir_path: String,
    file_name: String,
    content: String,
) -> Result<String, String> {
    if content.trim().is_empty() {
        return Ok(String::new());
    }

    let snapshots_dir = Path::new(&dir_path).join(".writer").join("snapshots");
    fs::create_dir_all(&snapshots_dir)
        .map_err(|e| format!("创建快照目录失败: {}", e))?;

    let stem = Path::new(&file_name)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let snap_name = format!("{}_{}.md", stem, ts);
    let snap_path = snapshots_dir.join(&snap_name);

    fs::write(&snap_path, content).map_err(|e| format!("保存快照失败: {}", e))?;

    let prefix = format!("{}_", stem);
    if let Ok(entries) = fs::read_dir(&snapshots_dir) {
        let mut matching: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with(&prefix) && n.ends_with(".md"))
                    .unwrap_or(false)
            })
            .collect();

        matching.sort();
        if matching.len() > 30 {
            for old_path in matching.iter().take(matching.len() - 30) {
                let _ = fs::remove_file(old_path);
            }
        }
    }

    Ok(snap_path.to_string_lossy().to_string())
}

/// 新建短篇文件
#[tauri::command]
pub fn create_novel_file(dir_path: String, file_name: String) -> Result<NovelFileEntry, String> {
    let clean_raw = file_name
        .trim()
        .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    if clean_raw.is_empty() {
        return Err("文件名不能为空".into());
    }

    let clean_name = if clean_raw.to_lowercase().ends_with(".md") {
        clean_raw
    } else {
        format!("{}.md", clean_raw)
    };

    let target = Path::new(&dir_path).join(&clean_name);
    if target.exists() {
        return Err("同名文件已存在".into());
    }

    let title = Path::new(&clean_name)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let initial_content = format!("# {}\n\n", title);

    fs::write(&target, initial_content).map_err(|e| format!("新建文件失败: {}", e))?;

    let updated_at = fs::metadata(&target)
        .map(|m| get_modified_secs(&m))
        .unwrap_or(0);

    Ok(NovelFileEntry {
        name: clean_name,
        path: target.to_string_lossy().to_string(),
        updated_at,
    })
}

/// 重命名短篇文件
#[tauri::command]
pub fn rename_novel_file(old_path: String, new_name: String) -> Result<NovelFileEntry, String> {
    let old = Path::new(&old_path);
    let parent = old.parent().ok_or("无效文件路径")?;

    let clean_raw = new_name
        .trim()
        .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    if clean_raw.is_empty() {
        return Err("新文件名不能为空".into());
    }

    let clean_name = if clean_raw.to_lowercase().ends_with(".md") {
        clean_raw
    } else {
        format!("{}.md", clean_raw)
    };

    let target = parent.join(&clean_name);
    if target == old {
        let updated_at = fs::metadata(old).map(|m| get_modified_secs(&m)).unwrap_or(0);
        return Ok(NovelFileEntry {
            name: clean_name,
            path: old.to_string_lossy().to_string(),
            updated_at,
        });
    }
    if target.exists() {
        return Err("目标文件名已存在".into());
    }

    let old_name = old
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    fs::rename(old, &target).map_err(|e| format!("重命名失败: {}", e))?;

    // 同步更新自定义排序表中的文件名，避免重命名后位置跳动
    let mut order = read_file_order(parent);
    if !order.is_empty() {
        let mut changed = false;
        for item in &mut order {
            if item == &old_name {
                *item = clean_name.clone();
                changed = true;
            }
        }
        if changed {
            let _ = write_file_order(parent, &order);
        }
    }

    let updated_at = fs::metadata(&target)
        .map(|m| get_modified_secs(&m))
        .unwrap_or(0);

    Ok(NovelFileEntry {
        name: clean_name,
        path: target.to_string_lossy().to_string(),
        updated_at,
    })
}

/// 复制短篇文件（自动生成“xxx 副本.md”并避免同名冲突）
#[tauri::command]
pub fn duplicate_novel_file(file_path: String) -> Result<NovelFileEntry, String> {
    let src = Path::new(&file_path);
    if !src.exists() || !src.is_file() {
        return Err("源文件不存在".into());
    }
    let parent = src.parent().ok_or("无效文件路径")?;
    let stem = src
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let mut candidate_name = format!("{} 副本.md", stem);
    let mut target = parent.join(&candidate_name);
    let mut idx = 2usize;
    while target.exists() {
        candidate_name = format!("{} 副本 {}.md", stem, idx);
        target = parent.join(&candidate_name);
        idx += 1;
    }

    fs::copy(src, &target).map_err(|e| format!("复制文件失败: {}", e))?;

    let updated_at = fs::metadata(&target)
        .map(|m| get_modified_secs(&m))
        .unwrap_or(0);

    Ok(NovelFileEntry {
        name: candidate_name,
        path: target.to_string_lossy().to_string(),
        updated_at,
    })
}

fn move_file_safe(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent).map_err(|e| format!("创建目标目录失败: {}", e))?;
        }
    }
    if fs::rename(from, to).is_err() {
        fs::copy(from, to).map_err(|e| format!("移动文件失败: {}", e))?;
        fs::remove_file(from).map_err(|e| format!("清理源文件失败: {}", e))?;
    }
    Ok(())
}

/// 删除短篇文件：优先移入 .writer/trash 废纸篓（不直接永久销毁）
#[tauri::command]
pub fn delete_novel_file(file_path: String) -> Result<(), String> {
    let src = Path::new(&file_path);
    if !src.exists() {
        return Err("文件不存在".into());
    }
    let parent = src.parent().ok_or("无效文件路径")?;
    let trash_dir = parent.join(".writer").join("trash");
    fs::create_dir_all(&trash_dir).map_err(|e| format!("创建废纸篓目录失败: {}", e))?;

    let stem = src
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut trash_name = format!("{}__{}.md", stem, ts);
    let mut target = trash_dir.join(&trash_name);
    let mut suffix = 2usize;
    while target.exists() {
        trash_name = format!("{}__{}_{}.md", stem, ts, suffix);
        target = trash_dir.join(&trash_name);
        suffix += 1;
    }

    move_file_safe(src, &target)
}

fn parse_trash_meta(file_name: &str, fallback_ts: u64) -> (String, u64) {
    let stem = Path::new(file_name)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    if let Some((orig_stem, ts_part)) = stem.rsplit_once("__") {
        let ts_head = ts_part.split('_').next().unwrap_or(ts_part);
        if let Ok(parsed_ts) = ts_head.parse::<u64>() {
            if !orig_stem.is_empty() {
                return (format!("{}.md", orig_stem), parsed_ts);
            }
        }
    }
    (file_name.to_string(), fallback_ts)
}

/// 列出废纸篓中的全部文稿（按删除时间倒序）
#[tauri::command]
pub fn list_trash_files(dir_path: String) -> Result<Vec<TrashFileEntry>, String> {
    let trash_dir = Path::new(&dir_path).join(".writer").join("trash");
    if !trash_dir.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(&trash_dir).map_err(|e| format!("读取废纸篓失败: {}", e))?;
    let mut list = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if name.starts_with('.') || !name.to_lowercase().ends_with(".md") {
            continue;
        }

        let mod_ts = entry
            .metadata()
            .map(|m| get_modified_secs(&m))
            .unwrap_or(0);
        let (original_name, deleted_at) = parse_trash_meta(&name, mod_ts);
        let content = fs::read_to_string(&path).unwrap_or_default();
        let char_count = content.chars().filter(|c| !c.is_whitespace()).count();
        let preview: String = content
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(60)
            .collect();

        list.push(TrashFileEntry {
            id: name,
            original_name,
            path: path.to_string_lossy().to_string(),
            deleted_at,
            char_count,
            preview,
        });
    }

    list.sort_by(|a, b| b.deleted_at.cmp(&a.deleted_at));
    Ok(list)
}

/// 从废纸篓恢复单个短篇（若原目录已有同名文件，自动重命名为“xxx (已恢复).md”）
#[tauri::command]
pub fn restore_trash_file(dir_path: String, trash_path: String) -> Result<NovelFileEntry, String> {
    let src = Path::new(&trash_path);
    if !src.exists() || !src.is_file() {
        return Err("废纸篓中的文件不存在".into());
    }
    let root = Path::new(&dir_path);
    if !root.exists() || !root.is_dir() {
        return Err("项目文件夹无效".into());
    }

    let trash_name = src
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let (original_name, _) = parse_trash_meta(&trash_name, 0);
    let orig_stem = Path::new(&original_name)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let mut target_name = original_name;
    let mut target = root.join(&target_name);
    let mut idx = 1usize;
    while target.exists() {
        target_name = if idx == 1 {
            format!("{} (已恢复).md", orig_stem)
        } else {
            format!("{} (已恢复 {}).md", orig_stem, idx)
        };
        target = root.join(&target_name);
        idx += 1;
    }

    move_file_safe(src, &target)?;

    let updated_at = fs::metadata(&target)
        .map(|m| get_modified_secs(&m))
        .unwrap_or(0);

    Ok(NovelFileEntry {
        name: target_name,
        path: target.to_string_lossy().to_string(),
        updated_at,
    })
}

/// 彻底删除废纸篓中的单个文件
#[tauri::command]
pub fn permanently_delete_trash_file(trash_path: String) -> Result<(), String> {
    fs::remove_file(&trash_path).map_err(|e| format!("彻底删除失败: {}", e))
}

/// 清空废纸篓中的所有文稿
#[tauri::command]
pub fn empty_trash(dir_path: String) -> Result<usize, String> {
    let trash_dir = Path::new(&dir_path).join(".writer").join("trash");
    if !trash_dir.exists() {
        return Ok(0);
    }

    let entries = fs::read_dir(&trash_dir).map_err(|e| format!("读取废纸篓失败: {}", e))?;
    let mut count = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && fs::remove_file(&path).is_ok() {
            count += 1;
        }
    }
    Ok(count)
}

/// 列出指定短篇的所有本地历史快照（按时间倒序）
#[tauri::command]
pub fn list_snapshots(dir_path: String, file_name: String) -> Result<Vec<SnapshotEntry>, String> {
    let snapshots_dir = Path::new(&dir_path).join(".writer").join("snapshots");
    if !snapshots_dir.exists() {
        return Ok(Vec::new());
    }

    let stem = Path::new(&file_name)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let prefix = format!("{}_", stem);

    let entries = fs::read_dir(&snapshots_dir).map_err(|e| format!("读取快照目录失败: {}", e))?;
    let mut list = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let snap_name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        if snap_name.starts_with(&prefix) && snap_name.ends_with(".md") {
            let ts_str = snap_name
                .trim_start_matches(&prefix)
                .trim_end_matches(".md");
            let created_at = ts_str.parse::<u64>().unwrap_or_else(|_| {
                entry
                    .metadata()
                    .map(|m| get_modified_secs(&m))
                    .unwrap_or(0)
            });

            let content = fs::read_to_string(&path).unwrap_or_default();
            let char_count = content.chars().filter(|c| !c.is_whitespace()).count();
            let preview: String = content
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(60)
                .collect();

            list.push(SnapshotEntry {
                id: snap_name.clone(),
                file_name: snap_name,
                path: path.to_string_lossy().to_string(),
                created_at,
                char_count,
                preview,
            });
        }
    }

    list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(list)
}

/// 原子写入二进制文件（用于导出 PDF / PNG 长图，Windows 与 Android 通用）
#[tauri::command]
pub fn save_binary_file(file_path: String, bytes: Vec<u8>) -> Result<(), String> {
    let target = Path::new(&file_path);
    let parent = target.parent().ok_or("无效的导出路径")?;
    if !parent.exists() {
        fs::create_dir_all(parent).map_err(|e| format!("创建导出目录失败: {}", e))?;
    }
    let file_stem = target
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let tmp_path = parent.join(format!(".{}.tmp", file_stem));

    {
        let mut tmp_file = File::create(&tmp_path)
            .map_err(|e| format!("创建导出临时文件失败: {}", e))?;
        tmp_file
            .write_all(&bytes)
            .map_err(|e| format!("写入导出数据失败: {}", e))?;
        let _ = tmp_file.sync_all();
    }

    if fs::rename(&tmp_path, target).is_err() {
        fs::copy(&tmp_path, target).map_err(|e| format!("保存导出文件失败: {}", e))?;
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(())
}

fn decode_base64_str(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;

    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return Err("无效的 Base64 数据".into()),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

/// 通过 Base64 高效接收二进制并原子落盘（避免 Android WebView 大数字数组 JSON IPC 瓶颈）
#[tauri::command]
pub fn save_binary_file_base64(file_path: String, base64_data: String) -> Result<(), String> {
    let bytes = decode_base64_str(&base64_data)?;
    save_binary_file(file_path, bytes)
}

/// 检查是否拥有所有文件访问权限（Windows 端恒返回 true）
#[tauri::command]
pub fn check_storage_permission() -> Result<bool, String> {
    #[cfg(target_os = "android")]
    {
        return android_check_manage_storage();
    }

    #[cfg(not(target_os = "android"))]
    {
        Ok(true)
    }
}

/// 同步 Android 系统状态栏与底部手势栏配色及图标反色（桌面端为空操作）
#[tauri::command]
pub fn set_system_bars_theme(is_dark: bool) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        return android_set_system_bars_theme(is_dark);
    }

    #[cfg(not(target_os = "android"))]
    {
        let _ = is_dark;
        Ok(())
    }
}

/// 跳转到 Android 系统设置中的“所有文件访问权限”授权页
#[tauri::command]
pub fn request_storage_permission() -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        return android_open_manage_storage_settings();
    }

    #[cfg(not(target_os = "android"))]
    {
        Ok(())
    }
}

#[cfg(target_os = "android")]
fn clear_jni_exception(env: &mut jni::JNIEnv) {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
}

#[cfg(target_os = "android")]
fn android_set_system_bars_theme(is_dark: bool) -> Result<(), String> {
    use jni::objects::{JObject, JValue};
    use jni::JavaVM;

    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }
        .map_err(|e| format!("获取 JavaVM 失败: {}", e))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("附加 JNI 线程失败: {}", e))?;

    let context_obj = unsafe { JObject::from_raw(ctx.context().cast()) };
    let res = env.call_method(
        &context_obj,
        "applySystemBarTheme",
        "(Z)V",
        &[JValue::Bool(if is_dark { 1 } else { 0 })],
    );
    if let Err(e) = res {
        clear_jni_exception(&mut env);
        return Err(format!("设置状态栏主题失败: {}", e));
    }
    Ok(())
}

#[cfg(target_os = "android")]
fn android_check_manage_storage() -> Result<bool, String> {
    use jni::JavaVM;

    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }
        .map_err(|e| format!("获取 JavaVM 失败: {}", e))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("附加 JNI 线程失败: {}", e))?;

    let sdk_int = match env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
        .and_then(|v| v.i())
    {
        Ok(v) => v,
        Err(_) => {
            clear_jni_exception(&mut env);
            30
        }
    };

    if sdk_int < 30 {
        return Ok(true);
    }

    match env
        .call_static_method(
            "android/os/Environment",
            "isExternalStorageManager",
            "()Z",
            &[],
        )
        .and_then(|v| v.z())
    {
        Ok(granted) => Ok(granted),
        Err(e) => {
            clear_jni_exception(&mut env);
            Err(format!("检查存储权限失败: {}", e))
        }
    }
}

#[cfg(target_os = "android")]
fn android_open_manage_storage_settings() -> Result<(), String> {
    use jni::objects::{JObject, JValue};
    use jni::JavaVM;

    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }
        .map_err(|e| format!("获取 JavaVM 失败: {}", e))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("附加 JNI 线程失败: {}", e))?;

    let context_obj = unsafe { JObject::from_raw(ctx.context().cast()) };

    // 优先拉起针对当前包名的所有文件访问权限设置页
    let specific_result: Result<(), String> = (|| {
        let pkg_name_obj = env
            .call_method(&context_obj, "getPackageName", "()Ljava/lang/String;", &[])
            .and_then(|v| v.l())
            .map_err(|e| format!("获取包名失败: {}", e))?;

        let pkg_name: String = env
            .get_string((&pkg_name_obj).into())
            .map_err(|e| format!("转换包名失败: {}", e))?
            .into();

        let uri_str = env
            .new_string(format!("package:{}", pkg_name))
            .map_err(|e| format!("创建 URI 字符串失败: {}", e))?;

        let uri_obj = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&uri_str)],
            )
            .and_then(|v| v.l())
            .map_err(|e| format!("解析 Uri 失败: {}", e))?;

        let action_str = env
            .new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")
            .map_err(|e| format!("创建 Action 失败: {}", e))?;

        let intent_obj = env
            .new_object(
                "android/content/Intent",
                "(Ljava/lang/String;Landroid/net/Uri;)V",
                &[JValue::Object(&action_str), JValue::Object(&uri_obj)],
            )
            .map_err(|e| format!("创建 Intent 失败: {}", e))?;

        env.call_method(
            &intent_obj,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(0x10000000)],
        )
        .map_err(|e| format!("设置 Intent Flag 失败: {}", e))?;

        env.call_method(
            &context_obj,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&intent_obj)],
        )
        .map_err(|e| format!("拉起权限设置页失败: {}", e))?;

        Ok(())
    })();

    if specific_result.is_ok() {
        return Ok(());
    }

    clear_jni_exception(&mut env);

    // 兜底：拉起系统全局“所有文件访问权限”列表页
    let fallback_action = env
        .new_string("android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION")
        .map_err(|e| {
            clear_jni_exception(&mut env);
            format!("创建兜底 Action 失败: {}", e)
        })?;

    let fallback_intent = env
        .new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&fallback_action)],
        )
        .map_err(|e| {
            clear_jni_exception(&mut env);
            format!("创建兜底 Intent 失败: {}", e)
        })?;

    let _ = env.call_method(
        &fallback_intent,
        "addFlags",
        "(I)Landroid/content/Intent;",
        &[JValue::Int(0x10000000)],
    );
    clear_jni_exception(&mut env);

    env.call_method(
        &context_obj,
        "startActivity",
        "(Landroid/content/Intent;)V",
        &[JValue::Object(&fallback_intent)],
    )
    .map_err(|e| {
        clear_jni_exception(&mut env);
        format!("拉起权限设置页失败: {}", e)
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_base64_roundtrip() {
        assert_eq!(decode_base64_str("").unwrap(), b"");
        assert_eq!(decode_base64_str("TQ==").unwrap(), b"M");
        assert_eq!(decode_base64_str("TWE=").unwrap(), b"Ma");
        assert_eq!(decode_base64_str("TWFu").unwrap(), b"Man");
        // 含 PDF 魔数 %PDF-1.3 的二进制样本
        assert_eq!(decode_base64_str("JVBERi0xLjMK").unwrap(), b"%PDF-1.3\n");
        assert!(decode_base64_str("!!!invalid!!!").is_err());
    }

    #[test]
    fn test_workspace_atomic_save_snapshot_and_binary_export() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "novel_writer_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dir_str = ensure_directory(tmp_dir.to_string_lossy().to_string()).unwrap();

        let files = init_workspace(dir_str.clone()).unwrap();
        assert!(files.is_empty());
        assert!(tmp_dir.join(".stignore").exists());

        let created = create_novel_file(dir_str.clone(), "测试短篇".into()).unwrap();
        assert_eq!(created.name, "测试短篇.md");

        atomic_save_file(created.path.clone(), "# 测试短篇\n\n第一段正文。".into()).unwrap();
        let read_back = read_novel_file(created.path.clone()).unwrap();
        assert_eq!(read_back, "# 测试短篇\n\n第一段正文。");

        create_snapshot(dir_str.clone(), created.name.clone(), read_back).unwrap();
        let snaps = list_snapshots(dir_str.clone(), created.name.clone()).unwrap();
        assert_eq!(snaps.len(), 1);

        let pdf_path = tmp_dir.join("out.pdf").to_string_lossy().to_string();
        save_binary_file_base64(pdf_path.clone(), "JVBERi0xLjMK".into()).unwrap();
        assert_eq!(fs::read(&pdf_path).unwrap(), b"%PDF-1.3\n");

        let renamed = rename_novel_file(created.path.clone(), "改名短篇".into()).unwrap();
        assert_eq!(renamed.name, "改名短篇.md");

        let dup = duplicate_novel_file(renamed.path.clone()).unwrap();
        assert_eq!(dup.name, "改名短篇 副本.md");

        // 自定义顺序持久化与重命名保序校验
        save_file_order(
            dir_str.clone(),
            vec!["改名短篇 副本.md".into(), "改名短篇.md".into()],
        )
        .unwrap();
        let ordered = list_markdown_files(dir_str.clone()).unwrap();
        assert_eq!(ordered[0].name, "改名短篇 副本.md");
        assert_eq!(ordered[1].name, "改名短篇.md");

        let renamed_again = rename_novel_file(renamed.path.clone(), "终稿短篇".into()).unwrap();
        let ordered_after_rename = list_markdown_files(dir_str.clone()).unwrap();
        assert_eq!(ordered_after_rename[0].name, "改名短篇 副本.md");
        assert_eq!(ordered_after_rename[1].name, "终稿短篇.md");
        let renamed = renamed_again;

        // 删除后应移入废纸篓并支持恢复与清空
        delete_novel_file(dup.path).unwrap();
        let trashed = list_trash_files(dir_str.clone()).unwrap();
        assert_eq!(trashed.len(), 1);
        assert_eq!(trashed[0].original_name, "改名短篇 副本.md");

        let restored = restore_trash_file(dir_str.clone(), trashed[0].path.clone()).unwrap();
        assert_eq!(restored.name, "改名短篇 副本.md");
        assert!(list_trash_files(dir_str.clone()).unwrap().is_empty());

        delete_novel_file(restored.path).unwrap();
        delete_novel_file(renamed.path).unwrap();
        assert_eq!(list_trash_files(dir_str.clone()).unwrap().len(), 2);
        assert_eq!(empty_trash(dir_str.clone()).unwrap(), 2);
        assert!(list_trash_files(dir_str.clone()).unwrap().is_empty());

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
