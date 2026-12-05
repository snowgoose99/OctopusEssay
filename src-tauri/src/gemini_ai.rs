// src-tauri/src/gemini_ai.rs

use reqwest::{Client, Proxy};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Default)]
pub struct GeminiCancelState(pub Mutex<HashSet<String>>);

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GeminiConfig {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub proxy_url: String,
    pub system_prompt: String,
}

impl Default for GeminiConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            model: "gemini-3.8-flash".into(),
            base_url: "https://generativelanguage.googleapis.com".into(),
            proxy_url: String::new(),
            system_prompt: "你是一位克制、敏锐的中文短篇小说编辑与创作搭档。请保持自然、有画面感的现代汉语叙事质感，避免华丽辞藻堆砌和说教感。重要格式要求：仅输出纯净正文或大纲，严禁在段落开头添加任何全角或半角空格缩进。".into(),
        }
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct StreamChunkPayload {
    request_id: String,
    delta: String,
    done: bool,
    error: Option<String>,
}

fn config_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("获取应用配置目录失败: {}", e))?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败: {}", e))?;
    Ok(dir.join("gemini.json"))
}

fn normalize_base_url(raw: &str) -> String {
    let mut base = raw.trim().trim_end_matches('/').to_string();
    if let Some(stripped) = base.strip_suffix("/v1beta") {
        base = stripped.trim_end_matches('/').to_string();
    } else if let Some(stripped) = base.strip_suffix("/v1") {
        base = stripped.trim_end_matches('/').to_string();
    }
    if base.is_empty() {
        "https://generativelanguage.googleapis.com".to_string()
    } else {
        base
    }
}

fn build_http_client(proxy_url: &str) -> Result<Client, String> {
    let mut builder = Client::builder().connect_timeout(Duration::from_secs(20));

    let trimmed_proxy = proxy_url.trim();
    if !trimmed_proxy.is_empty() {
        let proxy = Proxy::all(trimmed_proxy)
            .map_err(|e| format!("代理地址格式无效 ({}): {}", trimmed_proxy, e))?;
        builder = builder.proxy(proxy);
    }

    builder
        .build()
        .map_err(|e| format!("初始化 HTTP 客户端失败: {}", e))
}

#[tauri::command]
pub fn get_gemini_config(app: AppHandle) -> Result<GeminiConfig, String> {
    let path = config_file_path(&app)?;
    if !path.exists() {
        return Ok(GeminiConfig::default());
    }
    let raw = fs::read_to_string(&path).map_err(|e| format!("读取 Gemini 配置失败: {}", e))?;
    let mut cfg: GeminiConfig =
        serde_json::from_str(&raw).map_err(|e| format!("解析 Gemini 配置失败: {}", e))?;
    if cfg.model.trim().is_empty() || cfg.model.trim() == "gemini-2.5-flash" {
        cfg.model = "gemini-3.8-flash".into();
    }
    Ok(cfg)
}

#[tauri::command]
pub fn save_gemini_config(app: AppHandle, mut config: GeminiConfig) -> Result<(), String> {
    config.base_url = normalize_base_url(&config.base_url);
    if config.model.trim().is_empty() {
        config.model = "gemini-3.8-flash".into();
    } else {
        config.model = config.model.trim().to_string();
    }

    let path = config_file_path(&app)?;
    let parent = path.parent().ok_or("无效的配置路径")?;
    let tmp_path = parent.join(".gemini.json.tmp");
    let json_str = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;

    {
        let mut f = File::create(&tmp_path).map_err(|e| format!("创建临时配置文件失败: {}", e))?;
        f.write_all(json_str.as_bytes())
            .map_err(|e| format!("写入配置失败: {}", e))?;
        let _ = f.sync_all();
    }

    if fs::rename(&tmp_path, &path).is_err() {
        fs::copy(&tmp_path, &path).map_err(|e| format!("保存配置失败: {}", e))?;
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(())
}

#[tauri::command]
pub async fn test_gemini_connection(config: GeminiConfig) -> Result<String, String> {
    let key = config.api_key.trim();
    if key.is_empty() {
        return Err("请先填写 Gemini API Key".into());
    }

    let client = build_http_client(&config.proxy_url)?;
    let base = normalize_base_url(&config.base_url);
    let model = config.model.trim();
    let url = format!(
        "{}/v1beta/models/{}:generateContent?key={}",
        base,
        urlencoding::encode(model),
        urlencoding::encode(key)
    );

    let body = json!({
        "contents": [{
            "role": "user",
            "parts": [{ "text": "请仅回复“连接正常”四个字。" }]
        }],
        "generationConfig": {
            "maxOutputTokens": 16
        }
    });

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("无法连接到 Gemini 服务器（请检查代理或网络地区）：{}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_body = resp.text().await.unwrap_or_default();
        return Err(format!("接口返回错误 (HTTP {}): {}", status, err_body));
    }

    Ok(format!("连接成功，模型 {} 已就绪", model))
}

#[tauri::command]
pub fn cancel_gemini_generate(
    request_id: String,
    cancel_state: State<'_, GeminiCancelState>,
) -> Result<(), String> {
    if let Ok(mut set) = cancel_state.0.lock() {
        set.insert(request_id);
    }
    Ok(())
}

#[tauri::command]
pub async fn stream_gemini_generate(
    app: AppHandle,
    cancel_state: State<'_, GeminiCancelState>,
    request_id: String,
    user_prompt: String,
    full_document: String,
    selected_text: String,
) -> Result<(), String> {
    let cfg = get_gemini_config(app.clone())?;
    let key = cfg.api_key.trim();
    if key.is_empty() {
        return Err("请先在「配置」中填写 Gemini API Key".into());
    }

    let client = build_http_client(&cfg.proxy_url)?;
    let base = normalize_base_url(&cfg.base_url);
    let model = cfg.model.trim();
    let url = format!(
        "{}/v1beta/models/{}:streamGenerateContent?alt=sse&key={}",
        base,
        urlencoding::encode(model),
        urlencoding::encode(key)
    );

    // 组装携带短篇上下文的提示词
    let mut composed_prompt = String::new();
    if !full_document.trim().is_empty() {
        composed_prompt.push_str("【当前短篇小说全文参考】\n");
        composed_prompt.push_str(&full_document);
        composed_prompt.push_str("\n\n");
    }

    if !selected_text.trim().is_empty() {
        composed_prompt.push_str("【用户当前选中的目标段落】\n");
        composed_prompt.push_str(&selected_text);
        composed_prompt.push_str("\n\n【具体修改/润色要求】\n");
        composed_prompt.push_str(&user_prompt);
        composed_prompt.push_str("\n\n（请直接输出修改后的段落文本，不要输出多余寒暄解释。）");
    } else {
        composed_prompt.push_str("【创作/构思要求】\n");
        composed_prompt.push_str(&user_prompt);
    }

    let body = json!({
        "system_instruction": {
            "parts": [{ "text": cfg.system_prompt }]
        },
        "contents": [{
            "role": "user",
            "parts": [{ "text": composed_prompt }]
        }],
        "generationConfig": {
            "temperature": 0.85
        }
    });

    let mut resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("请求 Gemini 失败：{}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_text = resp.text().await.unwrap_or_default();
        return Err(format!("Gemini 接口错误 (HTTP {}): {}", status, err_text));
    }

    let mut sse_buffer = String::new();

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("读取流式数据中断: {}", e))?
    {
        // 检查是否已被用户手动停止
        if let Ok(mut set) = cancel_state.0.lock() {
            if set.remove(&request_id) {
                let _ = app.emit(
                    "gemini-stream",
                    StreamChunkPayload {
                        request_id: request_id.clone(),
                        delta: String::new(),
                        done: true,
                        error: None,
                    },
                );
                return Ok(());
            }
        }

        let piece = String::from_utf8_lossy(&chunk);
        sse_buffer.push_str(&piece);

        while let Some(newline_idx) = sse_buffer.find('\n') {
            let line = sse_buffer[..newline_idx].trim().to_string();
            sse_buffer.drain(..=newline_idx);

            if let Some(json_part) = line.strip_prefix("data: ") {
                if json_part == "[DONE]" {
                    continue;
                }
                if let Ok(parsed) = serde_json::from_str::<Value>(json_part) {
                    if let Some(text) = parsed["candidates"][0]["content"]["parts"][0]["text"].as_str() {
                        if !text.is_empty() {
                            let _ = app.emit(
                                "gemini-stream",
                                StreamChunkPayload {
                                    request_id: request_id.clone(),
                                    delta: text.to_string(),
                                    done: false,
                                    error: None,
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    let _ = app.emit(
        "gemini-stream",
        StreamChunkPayload {
            request_id,
            delta: String::new(),
            done: true,
            error: None,
        },
    );

    Ok(())
}
