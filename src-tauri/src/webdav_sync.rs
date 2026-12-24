// src-tauri/src/webdav_sync.rs

use reqwest::{Client, Method, StatusCode};
use roxmltree::Document;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

use crate::fs_commands::{create_snapshot, parse_file_order_json, FILE_ORDER_NAME};

const REMOTE_ORDER_FILE: &str = ".novel-writer-order.json";
const ORDER_LEDGER_KEY: &str = "__file_order__";

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WebDavConfig {
    pub enabled: bool,
    pub server_url: String,  // 默认 https://dav.jianguoyun.com/dav/
    pub username: String,    // 坚果云注册邮箱
    pub password: String,    // 坚果云第三方应用专用密码
    pub remote_dir: String,  // 例如 /我的短篇
}

impl Default for WebDavConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            server_url: "https://dav.jianguoyun.com/dav/".into(),
            username: String::new(),
            password: String::new(),
            remote_dir: "/我的短篇".into(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SyncRecord {
    local_hash: String,
    remote_etag: String,
    last_synced_at: u64,
}

#[derive(Debug, Clone)]
struct RemoteMeta {
    etag: String,
}

#[derive(Debug, Clone)]
struct RemoteListing {
    md_files: HashMap<String, RemoteMeta>,
    order_meta: Option<RemoteMeta>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub uploaded: usize,
    pub downloaded: usize,
    pub deleted_local: usize,
    pub deleted_remote: usize,
    pub skipped: usize,
    pub conflict_files: Vec<String>,
    pub synced_at: u64,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn format_conflict_suffix() -> String {
    let secs = now_secs() + 8 * 3600;
    let days = secs / 86400;
    let rem = secs % 86400;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    format!("{}_{:02}{:02}{:02}", days, hh, mm, ss)
}

fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = target.parent().ok_or("无效的目标路径")?;
    if !parent.exists() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目标目录失败: {}", e))?;
    }
    let stem = target.file_name().unwrap_or_default().to_string_lossy();
    let tmp_path = parent.join(format!(".{}.tmp", stem));

    {
        let mut f = File::create(&tmp_path).map_err(|e| format!("创建临时文件失败: {}", e))?;
        f.write_all(bytes).map_err(|e| format!("写入数据失败: {}", e))?;
        let _ = f.sync_all();
    }

    if fs::rename(&tmp_path, target).is_err() {
        fs::copy(&tmp_path, target).map_err(|e| format!("原子替换失败: {}", e))?;
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(())
}

fn build_remote_url(server_url: &str, remote_dir: &str, file_name: Option<&str>) -> String {
    let base = server_url.trim_end_matches('/');
    let segments: Vec<String> = remote_dir
        .split('/')
        .filter(|s| !s.trim().is_empty())
        .map(|s| urlencoding::encode(s.trim()).into_owned())
        .collect();

    let mut url = if segments.is_empty() {
        base.to_string()
    } else {
        format!("{}/{}", base, segments.join("/"))
    };

    if let Some(name) = file_name {
        url.push('/');
        url.push_str(&urlencoding::encode(name));
    } else {
        url.push('/');
    }
    url
}

async fn ensure_remote_dir(client: &Client, cfg: &WebDavConfig) -> Result<(), String> {
    let base = cfg.server_url.trim_end_matches('/');
    let segments: Vec<&str> = cfg
        .remote_dir
        .split('/')
        .filter(|s| !s.trim().is_empty())
        .collect();

    let mut current = base.to_string();
    for seg in segments {
        current.push('/');
        current.push_str(&urlencoding::encode(seg.trim()));

        let mkcol = Method::from_bytes(b"MKCOL").map_err(|e| e.to_string())?;
        let resp = client
            .request(mkcol, &current)
            .basic_auth(&cfg.username, Some(&cfg.password))
            .send()
            .await
            .map_err(|e| format!("创建云端目录请求失败: {}", e))?;

        let status = resp.status();
        // 兼容标准 WebDAV (405) 与坚果云已存在目录响应 (409 Conflict)
        if !status.is_success()
            && status != StatusCode::METHOD_NOT_ALLOWED
            && status != StatusCode::CONFLICT
            && !status.is_redirection()
        {
            return Err(format!(
                "云端目录不可用 (HTTP {}): 请检查坚果云邮箱与应用专用密码",
                status
            ));
        }
    }
    Ok(())
}

async fn propfind_remote_files(
    client: &Client,
    cfg: &WebDavConfig,
) -> Result<RemoteListing, String> {
    let url = build_remote_url(&cfg.server_url, &cfg.remote_dir, None);
    let propfind = Method::from_bytes(b"PROPFIND").map_err(|e| e.to_string())?;

    let body = r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:">
  <D:prop>
    <D:getetag/>
    <D:getlastmodified/>
    <D:resourcetype/>
  </D:prop>
</D:propfind>"#;

    let resp = client
        .request(propfind, &url)
        .basic_auth(&cfg.username, Some(&cfg.password))
        .header("Depth", "1")
        .header("Content-Type", "application/xml; charset=utf-8")
        .body(body)
        .send()
        .await
        .map_err(|e| format!("连接 WebDAV 失败: {}", e))?;

    if resp.status() == StatusCode::TOO_MANY_REQUESTS
        || resp.status() == StatusCode::SERVICE_UNAVAILABLE
    {
        return Err("坚果云同步请求过于频繁（免费版每30分钟限600次），请稍等几分钟后再试".into());
    }

    if !resp.status().is_success() {
        return Err(format!("WebDAV 认证或列表读取失败 (HTTP {})", resp.status()));
    }

    let xml_text = resp.text().await.map_err(|e| format!("读取响应失败: {}", e))?;
    let doc = Document::parse(&xml_text).map_err(|e| format!("解析 WebDAV XML 失败: {}", e))?;

    let mut md_files = HashMap::new();
    let mut order_meta = None;

    for node in doc.descendants() {
        if !node.tag_name().name().eq_ignore_ascii_case("response") {
            continue;
        }

        let is_dir = node
            .descendants()
            .any(|n| n.tag_name().name().eq_ignore_ascii_case("collection"));
        if is_dir {
            continue;
        }

        let href = node
            .descendants()
            .find(|n| n.tag_name().name().eq_ignore_ascii_case("href"))
            .and_then(|n| n.text())
            .unwrap_or("");

        let raw_name = href.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        let decoded_name = urlencoding::decode(raw_name)
            .map(|c| c.into_owned())
            .unwrap_or_else(|_| raw_name.to_string());

        let is_order_file = decoded_name == REMOTE_ORDER_FILE;
        let is_md_file = !decoded_name.is_empty()
            && !decoded_name.starts_with('.')
            && decoded_name.to_lowercase().ends_with(".md");

        if !is_order_file && !is_md_file {
            continue;
        }

        let etag = node
            .descendants()
            .find(|n| n.tag_name().name().eq_ignore_ascii_case("getetag"))
            .and_then(|n| n.text())
            .unwrap_or("")
            .trim()
            .to_string();

        let last_mod = node
            .descendants()
            .find(|n| n.tag_name().name().eq_ignore_ascii_case("getlastmodified"))
            .and_then(|n| n.text())
            .unwrap_or("")
            .trim()
            .to_string();

        let fingerprint = format!("{}|{}", etag, last_mod);
        if is_order_file {
            order_meta = Some(RemoteMeta { etag: fingerprint });
        } else {
            md_files.insert(decoded_name, RemoteMeta { etag: fingerprint });
        }
    }

    Ok(RemoteListing {
        md_files,
        order_meta,
    })
}

fn config_file_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("获取应用配置目录失败: {}", e))?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败: {}", e))?;
    Ok(dir.join("webdav.json"))
}

fn normalize_jianguoyun_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.contains("aliyundrive.com") {
        "https://dav.jianguoyun.com/dav/".into()
    } else if trimmed == "https://dav.jianguoyun.com" {
        "https://dav.jianguoyun.com/dav/".into()
    } else {
        format!("{}/", trimmed)
    }
}

#[tauri::command]
pub fn get_webdav_config(app: AppHandle) -> Result<WebDavConfig, String> {
    let path = config_file_path(&app)?;
    if !path.exists() {
        return Ok(WebDavConfig::default());
    }
    let raw = fs::read_to_string(&path).map_err(|e| format!("读取配置失败: {}", e))?;
    let mut cfg: WebDavConfig =
        serde_json::from_str(&raw).map_err(|e| format!("解析配置失败: {}", e))?;
    if cfg.server_url.contains("aliyundrive.com") || cfg.server_url.trim().is_empty() {
        cfg.server_url = "https://dav.jianguoyun.com/dav/".into();
    }
    Ok(cfg)
}

#[tauri::command]
pub fn save_webdav_config(app: AppHandle, mut config: WebDavConfig) -> Result<(), String> {
    config.server_url = normalize_jianguoyun_url(&config.server_url);
    let path = config_file_path(&app)?;
    let json = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    atomic_write_bytes(&path, json.as_bytes())
}

#[tauri::command]
pub async fn test_webdav_connection(mut config: WebDavConfig) -> Result<String, String> {
    config.server_url = normalize_jianguoyun_url(&config.server_url);
    let client = Client::new();
    ensure_remote_dir(&client, &config).await?;
    let listing = propfind_remote_files(&client, &config).await?;
    Ok(format!("坚果云连接成功，云端目录共有 {} 篇短篇", listing.md_files.len()))
}

#[tauri::command]
pub async fn sync_workspace_webdav(
    app: AppHandle,
    dir_path: String,
) -> Result<SyncReport, String> {
    let cfg = get_webdav_config(app)?;
    if !cfg.enabled || cfg.username.trim().is_empty() || cfg.password.trim().is_empty() {
        return Err("尚未开启或配置坚果云 WebDAV".into());
    }

    let root = Path::new(&dir_path);
    let writer_dir = root.join(".writer");
    let trash_dir = writer_dir.join("trash");
    fs::create_dir_all(&trash_dir).map_err(|e| format!("创建同步工作目录失败: {}", e))?;

    let stignore_path = root.join(".stignore");
    if !stignore_path.exists() {
        let _ = fs::write(
            &stignore_path,
            ".writer/snapshots\n.writer/sync-state.json\n.writer/trash\n",
        );
    }

    let ledger_path = writer_dir.join("sync-state.json");
    let mut ledger: HashMap<String, SyncRecord> = if ledger_path.exists() {
        fs::read_to_string(&ledger_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        HashMap::new()
    };

    // 1. 扫描本地所有 .md 文件
    let mut local_files: HashMap<String, (std::path::PathBuf, Vec<u8>, String)> = HashMap::new();
    for entry in fs::read_dir(root)
        .map_err(|e| format!("读取本地目录失败: {}", e))?
        .flatten()
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if name.starts_with('.') || !name.to_lowercase().ends_with(".md") {
            continue;
        }
        let bytes = fs::read(&path).map_err(|e| format!("读取本地文件 {} 失败: {}", name, e))?;
        let hash = sha256_hex(&bytes);
        local_files.insert(name, (path, bytes, hash));
    }

    // 2. 连接云端并拉取目录元数据
    let client = Client::new();
    ensure_remote_dir(&client, &cfg).await?;
    let remote_listing = propfind_remote_files(&client, &cfg).await?;
    let remote_files = remote_listing.md_files;
    let remote_order_meta = remote_listing.order_meta;

    // 3. 汇总所有 .md 文件名，执行四象限比对
    let mut all_names = BTreeSet::new();
    all_names.extend(local_files.keys().cloned());
    all_names.extend(remote_files.keys().cloned());
    all_names.extend(
        ledger
            .keys()
            .filter(|k| k.as_str() != ORDER_LEDGER_KEY)
            .cloned(),
    );

    let mut report = SyncReport {
        uploaded: 0,
        downloaded: 0,
        deleted_local: 0,
        deleted_remote: 0,
        skipped: 0,
        conflict_files: Vec::new(),
        synced_at: now_secs(),
    };
    let mut need_refresh_etags = Vec::new();

    for name in all_names {
        let local_opt = local_files.get(&name);
        let remote_opt = remote_files.get(&name);
        let record_opt = ledger.get(&name).cloned();

        match (local_opt, remote_opt) {
            (Some((local_path, local_bytes, local_hash)), Some(remote_meta)) => {
                let local_changed = record_opt
                    .as_ref()
                    .map(|r| &r.local_hash != local_hash)
                    .unwrap_or(true);
                let remote_changed = record_opt
                    .as_ref()
                    .map(|r| r.remote_etag != remote_meta.etag)
                    .unwrap_or(true);

                if !local_changed && !remote_changed {
                    report.skipped += 1;
                } else if local_changed && !remote_changed {
                    let url = build_remote_url(&cfg.server_url, &cfg.remote_dir, Some(&name));
                    let resp = client
                        .put(&url)
                        .basic_auth(&cfg.username, Some(&cfg.password))
                        .body(local_bytes.clone())
                        .send()
                        .await
                        .map_err(|e| format!("上传 {} 失败: {}", name, e))?;

                    if !resp.status().is_success() {
                        return Err(format!("上传 {} 被拒绝 (HTTP {})", name, resp.status()));
                    }
                    need_refresh_etags.push((name.clone(), local_hash.clone()));
                    report.uploaded += 1;
                } else if !local_changed && remote_changed {
                    if let Ok(old_text) = String::from_utf8(local_bytes.clone()) {
                        let _ = create_snapshot(dir_path.clone(), name.clone(), old_text);
                    }
                    let url = build_remote_url(&cfg.server_url, &cfg.remote_dir, Some(&name));
                    let resp = client
                        .get(&url)
                        .basic_auth(&cfg.username, Some(&cfg.password))
                        .send()
                        .await
                        .map_err(|e| format!("下载 {} 失败: {}", name, e))?;

                    if !resp.status().is_success() {
                        return Err(format!("下载 {} 失败 (HTTP {})", name, resp.status()));
                    }
                    let remote_bytes = resp.bytes().await.map_err(|e| e.to_string())?;
                    atomic_write_bytes(local_path, &remote_bytes)?;

                    let new_hash = sha256_hex(&remote_bytes);
                    ledger.insert(
                        name,
                        SyncRecord {
                            local_hash: new_hash,
                            remote_etag: remote_meta.etag.clone(),
                            last_synced_at: report.synced_at,
                        },
                    );
                    report.downloaded += 1;
                } else {
                    let url = build_remote_url(&cfg.server_url, &cfg.remote_dir, Some(&name));
                    let resp = client
                        .get(&url)
                        .basic_auth(&cfg.username, Some(&cfg.password))
                        .send()
                        .await
                        .map_err(|e| format!("拉取冲突对比 {} 失败: {}", name, e))?;

                    if !resp.status().is_success() {
                        return Err(format!("拉取 {} 失败 (HTTP {})", name, resp.status()));
                    }
                    let remote_bytes = resp.bytes().await.map_err(|e| e.to_string())?;
                    let remote_hash = sha256_hex(&remote_bytes);

                    if &remote_hash == local_hash {
                        ledger.insert(
                            name,
                            SyncRecord {
                                local_hash: local_hash.clone(),
                                remote_etag: remote_meta.etag.clone(),
                                last_synced_at: report.synced_at,
                            },
                        );
                        report.skipped += 1;
                    } else {
                        let stem = Path::new(&name)
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy();
                        let conflict_name =
                            format!("{} (冲突副本 {}).md", stem, format_conflict_suffix());
                        let conflict_path = root.join(&conflict_name);
                        atomic_write_bytes(&conflict_path, &remote_bytes)?;
                        report.conflict_files.push(conflict_name);
                    }
                }
            }

            (Some((local_path, local_bytes, local_hash)), None) => {
                if let Some(rec) = record_opt {
                    if &rec.local_hash == local_hash {
                        let trash_target = trash_dir.join(&name);
                        let _ = fs::rename(local_path, trash_target);
                        ledger.remove(&name);
                        report.deleted_local += 1;
                        continue;
                    }
                }
                let url = build_remote_url(&cfg.server_url, &cfg.remote_dir, Some(&name));
                let resp = client
                    .put(&url)
                    .basic_auth(&cfg.username, Some(&cfg.password))
                    .body(local_bytes.clone())
                    .send()
                    .await
                    .map_err(|e| format!("上传新文件 {} 失败: {}", name, e))?;

                if !resp.status().is_success() {
                    return Err(format!("上传 {} 失败 (HTTP {})", name, resp.status()));
                }
                need_refresh_etags.push((name.clone(), local_hash.clone()));
                report.uploaded += 1;
            }

            (None, Some(remote_meta)) => {
                if record_opt.is_some() {
                    let url = build_remote_url(&cfg.server_url, &cfg.remote_dir, Some(&name));
                    let resp = client
                        .delete(&url)
                        .basic_auth(&cfg.username, Some(&cfg.password))
                        .send()
                        .await
                        .map_err(|e| format!("删除云端文件 {} 失败: {}", name, e))?;

                    if resp.status().is_success() || resp.status() == StatusCode::NOT_FOUND {
                        ledger.remove(&name);
                        report.deleted_remote += 1;
                    }
                } else {
                    let url = build_remote_url(&cfg.server_url, &cfg.remote_dir, Some(&name));
                    let resp = client
                        .get(&url)
                        .basic_auth(&cfg.username, Some(&cfg.password))
                        .send()
                        .await
                        .map_err(|e| format!("下载新文件 {} 失败: {}", name, e))?;

                    if !resp.status().is_success() {
                        return Err(format!("下载 {} 失败 (HTTP {})", name, resp.status()));
                    }
                    let remote_bytes = resp.bytes().await.map_err(|e| e.to_string())?;
                    let target_path = root.join(&name);
                    atomic_write_bytes(&target_path, &remote_bytes)?;

                    let new_hash = sha256_hex(&remote_bytes);
                    ledger.insert(
                        name,
                        SyncRecord {
                            local_hash: new_hash,
                            remote_etag: remote_meta.etag.clone(),
                            last_synced_at: report.synced_at,
                        },
                    );
                    report.downloaded += 1;
                }
            }

            (None, None) => {
                ledger.remove(&name);
            }
        }
    }

    // 4. 双向同步左侧文件栏自定义排序 (.writer/file-order.json <-> .novel-writer-order.json)
    let local_order_path = writer_dir.join(FILE_ORDER_NAME);
    let local_order_opt = if local_order_path.exists() {
        fs::read(&local_order_path).ok().map(|bytes| {
            let hash = sha256_hex(&bytes);
            (bytes, hash)
        })
    } else {
        None
    };
    let order_record_opt = ledger.get(ORDER_LEDGER_KEY).cloned();
    let order_url = build_remote_url(&cfg.server_url, &cfg.remote_dir, Some(REMOTE_ORDER_FILE));
    let mut need_refresh_order_hash: Option<String> = None;

    match (local_order_opt, remote_order_meta) {
        (Some((local_bytes, local_hash)), Some(remote_meta)) => {
            let local_changed = order_record_opt
                .as_ref()
                .map(|r| r.local_hash != local_hash)
                .unwrap_or(true);
            let remote_changed = order_record_opt
                .as_ref()
                .map(|r| r.remote_etag != remote_meta.etag)
                .unwrap_or(true);

            if local_changed && !remote_changed {
                let resp = client
                    .put(&order_url)
                    .basic_auth(&cfg.username, Some(&cfg.password))
                    .body(local_bytes)
                    .send()
                    .await
                    .map_err(|e| format!("上传文件排序失败: {}", e))?;
                if resp.status().is_success() {
                    need_refresh_order_hash = Some(local_hash);
                }
            } else if !local_changed && remote_changed {
                if let Ok(resp) = client
                    .get(&order_url)
                    .basic_auth(&cfg.username, Some(&cfg.password))
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(remote_bytes) = resp.bytes().await {
                            let _ = atomic_write_bytes(&local_order_path, &remote_bytes);
                            let new_hash = sha256_hex(&remote_bytes);
                            ledger.insert(
                                ORDER_LEDGER_KEY.into(),
                                SyncRecord {
                                    local_hash: new_hash,
                                    remote_etag: remote_meta.etag,
                                    last_synced_at: report.synced_at,
                                },
                            );
                        }
                    }
                }
            } else if local_changed && remote_changed {
                // 双端都改过排序：按 updatedAt 最新时间自动胜出，不产生冲突副本
                if let Ok(resp) = client
                    .get(&order_url)
                    .basic_auth(&cfg.username, Some(&cfg.password))
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(remote_bytes) = resp.bytes().await {
                            let remote_hash = sha256_hex(&remote_bytes);
                            if remote_hash == local_hash {
                                ledger.insert(
                                    ORDER_LEDGER_KEY.into(),
                                    SyncRecord {
                                        local_hash,
                                        remote_etag: remote_meta.etag,
                                        last_synced_at: report.synced_at,
                                    },
                                );
                            } else {
                                let local_ts = std::str::from_utf8(&local_bytes)
                                    .ok()
                                    .and_then(parse_file_order_json)
                                    .map(|d| d.updated_at)
                                    .unwrap_or(0);
                                let remote_ts = std::str::from_utf8(&remote_bytes)
                                    .ok()
                                    .and_then(parse_file_order_json)
                                    .map(|d| d.updated_at)
                                    .unwrap_or(0);

                                if remote_ts >= local_ts {
                                    let _ = atomic_write_bytes(&local_order_path, &remote_bytes);
                                    ledger.insert(
                                        ORDER_LEDGER_KEY.into(),
                                        SyncRecord {
                                            local_hash: remote_hash,
                                            remote_etag: remote_meta.etag,
                                            last_synced_at: report.synced_at,
                                        },
                                    );
                                } else {
                                    let put_resp = client
                                        .put(&order_url)
                                        .basic_auth(&cfg.username, Some(&cfg.password))
                                        .body(local_bytes)
                                        .send()
                                        .await;
                                    if let Ok(r) = put_resp {
                                        if r.status().is_success() {
                                            need_refresh_order_hash = Some(local_hash);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        (Some((local_bytes, local_hash)), None) => {
            if let Ok(resp) = client
                .put(&order_url)
                .basic_auth(&cfg.username, Some(&cfg.password))
                .body(local_bytes)
                .send()
                .await
            {
                if resp.status().is_success() {
                    need_refresh_order_hash = Some(local_hash);
                }
            }
        }
        (None, Some(remote_meta)) => {
            if let Ok(resp) = client
                .get(&order_url)
                .basic_auth(&cfg.username, Some(&cfg.password))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(remote_bytes) = resp.bytes().await {
                        let _ = atomic_write_bytes(&local_order_path, &remote_bytes);
                        let new_hash = sha256_hex(&remote_bytes);
                        ledger.insert(
                            ORDER_LEDGER_KEY.into(),
                            SyncRecord {
                                local_hash: new_hash,
                                remote_etag: remote_meta.etag,
                                last_synced_at: report.synced_at,
                            },
                        );
                    }
                }
            }
        }
        (None, None) => {
            ledger.remove(ORDER_LEDGER_KEY);
        }
    }

    if !need_refresh_etags.is_empty() || need_refresh_order_hash.is_some() {
        if let Ok(latest_listing) = propfind_remote_files(&client, &cfg).await {
            for (name, local_hash) in need_refresh_etags {
                if let Some(meta) = latest_listing.md_files.get(&name) {
                    ledger.insert(
                        name,
                        SyncRecord {
                            local_hash,
                            remote_etag: meta.etag.clone(),
                            last_synced_at: report.synced_at,
                        },
                    );
                }
            }
            if let (Some(order_hash), Some(meta)) =
                (need_refresh_order_hash, latest_listing.order_meta)
            {
                ledger.insert(
                    ORDER_LEDGER_KEY.into(),
                    SyncRecord {
                        local_hash: order_hash,
                        remote_etag: meta.etag,
                        last_synced_at: report.synced_at,
                    },
                );
            }
        }
    }

    let ledger_json = serde_json::to_string_pretty(&ledger).map_err(|e| e.to_string())?;
    atomic_write_bytes(&ledger_path, ledger_json.as_bytes())?;

    Ok(report)
}
