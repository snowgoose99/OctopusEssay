// src-tauri/src/ai_assistant.rs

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
pub struct AiCancelState(pub Mutex<HashSet<String>>);

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AiProtocol {
    Openai,
    Anthropic,
    Gemini,
}

impl Default for AiProtocol {
    fn default() -> Self {
        Self::Openai
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AiProvider {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub protocol: AiProtocol,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    #[serde(default)]
    pub proxy_url: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AiConfig {
    #[serde(default)]
    pub active_provider_id: String,
    #[serde(default)]
    pub providers: Vec<AiProvider>,
    #[serde(default = "default_system_prompt")]
    pub system_prompt: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyGeminiConfig {
    #[serde(default)]
    api_key: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    proxy_url: String,
    #[serde(default)]
    system_prompt: String,
}

fn default_system_prompt() -> String {
    "你是一位克制、敏锐的中文短篇小说编辑与创作搭档。请保持自然、有画面感的现代汉语叙事质感，避免华丽辞藻堆砌和说教感。重要格式要求：仅输出纯净正文或大纲，严禁在段落开头添加任何全角或半角空格缩进。".into()
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            active_provider_id: String::new(),
            providers: Vec::new(),
            system_prompt: default_system_prompt(),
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
    Ok(dir.join("ai_config.json"))
}

fn legacy_gemini_config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("获取应用配置目录失败: {}", e))?;
    Ok(dir.join("gemini.json"))
}

fn is_local_base_url(base_url: &str) -> bool {
    let lower = base_url.trim().to_ascii_lowercase();
    lower.contains("://localhost")
        || lower.contains("://127.0.0.1")
        || lower.contains("://0.0.0.0")
        || lower.contains("://[::1]")
        || lower.contains("://192.168.")
        || lower.contains("://10.")
}

fn has_version_segment(url: &str) -> bool {
    let trimmed = url.trim_end_matches('/');
    if let Some(last) = trimmed.rsplit('/').next() {
        let lower = last.to_ascii_lowercase();
        if lower.starts_with('v')
            && lower.len() >= 2
            && lower.as_bytes()[1].is_ascii_digit()
        {
            return true;
        }
    }
    false
}

fn openai_chat_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if base.ends_with("/chat/completions") {
        base.to_string()
    } else if has_version_segment(base) {
        format!("{}/chat/completions", base)
    } else {
        format!("{}/v1/chat/completions", base)
    }
}

fn openai_models_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if let Some(prefix) = base.strip_suffix("/chat/completions") {
        format!("{}/models", prefix.trim_end_matches('/'))
    } else if has_version_segment(base) {
        format!("{}/models", base)
    } else {
        format!("{}/v1/models", base)
    }
}

fn anthropic_messages_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if base.ends_with("/messages") {
        base.to_string()
    } else if has_version_segment(base) {
        format!("{}/messages", base)
    } else {
        format!("{}/v1/messages", base)
    }
}

fn anthropic_models_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if let Some(prefix) = base.strip_suffix("/messages") {
        format!("{}/models", prefix.trim_end_matches('/'))
    } else if has_version_segment(base) {
        format!("{}/models", base)
    } else {
        format!("{}/v1/models", base)
    }
}

fn normalize_gemini_base_url(raw: &str) -> String {
    let mut base = raw.trim().trim_end_matches('/').to_string();
    if let Some(stripped) = base.strip_suffix("/v1beta") {
        base = stripped.trim_end_matches('/').to_string();
    } else if let Some(stripped) = base.strip_suffix("/v1") {
        base = stripped.trim_end_matches('/').to_string();
    }
    base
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

fn validate_provider_for_request(provider: &AiProvider, require_model: bool) -> Result<(), String> {
    if provider.base_url.trim().is_empty() {
        return Err("请先填写 API 接口地址（Base URL）".into());
    }
    let key_empty = provider.api_key.trim().is_empty();
    let allow_empty_key =
        provider.protocol == AiProtocol::Openai && is_local_base_url(&provider.base_url);
    if key_empty && !allow_empty_key {
        return Err("请先填写 API Key".into());
    }
    if require_model && provider.model.trim().is_empty() {
        return Err("请先填写或选择模型 ID".into());
    }
    Ok(())
}

fn sanitize_config(config: &mut AiConfig) {
    for p in &mut config.providers {
        p.id = p.id.trim().to_string();
        p.name = p.name.trim().to_string();
        if p.name.is_empty() {
            p.name = "自定义厂商".into();
        }
        p.base_url = p.base_url.trim().trim_end_matches('/').to_string();
        p.api_key = p.api_key.trim().to_string();
        p.model = p.model.trim().to_string();
        p.proxy_url = p.proxy_url.trim().to_string();
    }

    if config.providers.is_empty() {
        config.active_provider_id.clear();
    } else if !config
        .providers
        .iter()
        .any(|p| p.id == config.active_provider_id)
    {
        config.active_provider_id = config.providers[0].id.clone();
    }
}

fn compose_user_prompt(full_document: &str, selected_text: &str, user_prompt: &str) -> String {
    let mut composed_prompt = String::new();
    if !full_document.trim().is_empty() {
        composed_prompt.push_str("【当前短篇小说全文参考】\n");
        composed_prompt.push_str(full_document);
        composed_prompt.push_str("\n\n");
    }

    if !selected_text.trim().is_empty() {
        composed_prompt.push_str("【用户当前选中的目标段落】\n");
        composed_prompt.push_str(selected_text);
        composed_prompt.push_str("\n\n【具体修改/润色要求】\n");
        composed_prompt.push_str(user_prompt);
        composed_prompt.push_str("\n\n（请直接输出修改后的段落文本，不要输出多余寒暄解释。）");
    } else {
        composed_prompt.push_str("【创作/构思要求】\n");
        composed_prompt.push_str(user_prompt);
    }

    composed_prompt
}

fn extract_stream_delta(protocol: &AiProtocol, json_part: &str) -> Option<String> {
    let parsed: Value = serde_json::from_str(json_part).ok()?;
    match protocol {
        AiProtocol::Openai => {
            let content = parsed["choices"][0]["delta"]["content"].as_str()?;
            if content.is_empty() {
                None
            } else {
                Some(content.to_string())
            }
        }
        AiProtocol::Anthropic => {
            if parsed["type"].as_str() == Some("content_block_delta") {
                let text = parsed["delta"]["text"].as_str()?;
                if text.is_empty() {
                    None
                } else {
                    Some(text.to_string())
                }
            } else {
                None
            }
        }
        AiProtocol::Gemini => {
            let text = parsed["candidates"][0]["content"]["parts"][0]["text"].as_str()?;
            if text.is_empty() {
                None
            } else {
                Some(text.to_string())
            }
        }
    }
}

#[tauri::command]
pub fn get_ai_config(app: AppHandle) -> Result<AiConfig, String> {
    let path = config_file_path(&app)?;
    if path.exists() {
        let raw = fs::read_to_string(&path).map_err(|e| format!("读取 AI 配置失败: {}", e))?;
        let mut cfg: AiConfig =
            serde_json::from_str(&raw).map_err(|e| format!("解析 AI 配置失败: {}", e))?;
        sanitize_config(&mut cfg);
        return Ok(cfg);
    }

    // 若存在旧版配置文件且用户曾填写过 API Key，则平滑迁移为一条自定义厂商记录
    if let Ok(legacy_path) = legacy_gemini_config_path(&app) {
        if legacy_path.exists() {
            if let Ok(raw) = fs::read_to_string(&legacy_path) {
                if let Ok(legacy) = serde_json::from_str::<LegacyGeminiConfig>(&raw) {
                    if !legacy.api_key.trim().is_empty() {
                        let provider_id = "migrated_gemini".to_string();
                        let mut cfg = AiConfig {
                            active_provider_id: provider_id.clone(),
                            providers: vec![AiProvider {
                                id: provider_id,
                                name: "Gemini（已迁移）".into(),
                                protocol: AiProtocol::Gemini,
                                base_url: if legacy.base_url.trim().is_empty() {
                                    "https://generativelanguage.googleapis.com".into()
                                } else {
                                    legacy.base_url
                                },
                                api_key: legacy.api_key,
                                model: legacy.model,
                                proxy_url: legacy.proxy_url,
                            }],
                            system_prompt: if legacy.system_prompt.trim().is_empty() {
                                default_system_prompt()
                            } else {
                                legacy.system_prompt
                            },
                        };
                        sanitize_config(&mut cfg);
                        return Ok(cfg);
                    }
                }
            }
        }
    }

    Ok(AiConfig::default())
}

#[tauri::command]
pub fn save_ai_config(app: AppHandle, mut config: AiConfig) -> Result<(), String> {
    sanitize_config(&mut config);

    let path = config_file_path(&app)?;
    let parent = path.parent().ok_or("无效的配置路径")?;
    let tmp_path = parent.join(".ai_config.json.tmp");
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
pub async fn fetch_ai_models(provider: AiProvider) -> Result<Vec<String>, String> {
    validate_provider_for_request(&provider, false)?;
    let client = build_http_client(&provider.proxy_url)?;
    let key = provider.api_key.trim();

    let resp = match provider.protocol {
        AiProtocol::Openai => {
            let url = openai_models_url(&provider.base_url);
            let mut req = client.get(&url);
            if !key.is_empty() {
                req = req.bearer_auth(key);
            }
            req.send().await
        }
        AiProtocol::Anthropic => {
            let url = anthropic_models_url(&provider.base_url);
            client
                .get(&url)
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
                .send()
                .await
        }
        AiProtocol::Gemini => {
            let base = normalize_gemini_base_url(&provider.base_url);
            let url = format!("{}/v1beta/models?key={}", base, urlencoding::encode(key));
            client.get(&url).send().await
        }
    }
    .map_err(|e| format!("拉取模型列表失败（请检查地址、密钥或代理）：{}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_body = resp.text().await.unwrap_or_default();
        return Err(format!("拉取模型失败 (HTTP {}): {}", status, err_body));
    }

    let payload: Value = resp
        .json()
        .await
        .map_err(|e| format!("解析模型列表 JSON 失败: {}", e))?;

    let mut models: Vec<String> = match provider.protocol {
        AiProtocol::Openai | AiProtocol::Anthropic => payload["data"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| item["id"].as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        AiProtocol::Gemini => payload["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        item["name"]
                            .as_str()
                            .map(|s| s.strip_prefix("models/").unwrap_or(s).to_string())
                    })
                    .collect()
            })
            .unwrap_or_default(),
    };

    models.sort();
    models.dedup();

    if models.is_empty() {
        return Err("接口未返回可用模型列表，请直接手动输入模型 ID".into());
    }

    Ok(models)
}

#[tauri::command]
pub async fn test_ai_connection(provider: AiProvider) -> Result<String, String> {
    validate_provider_for_request(&provider, true)?;

    let client = build_http_client(&provider.proxy_url)?;
    let key = provider.api_key.trim();
    let model = provider.model.trim();

    let resp = match provider.protocol {
        AiProtocol::Openai => {
            let url = openai_chat_url(&provider.base_url);
            let body = json!({
                "model": model,
                "messages": [
                    { "role": "user", "content": "请仅回复“连接正常”四个字。" }
                ],
                "max_tokens": 16,
                "stream": false
            });
            let mut req = client.post(&url).json(&body);
            if !key.is_empty() {
                req = req.bearer_auth(key);
            }
            req.send().await
        }
        AiProtocol::Anthropic => {
            let url = anthropic_messages_url(&provider.base_url);
            let body = json!({
                "model": model,
                "max_tokens": 16,
                "messages": [
                    { "role": "user", "content": "请仅回复“连接正常”四个字。" }
                ]
            });
            client
                .post(&url)
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
                .json(&body)
                .send()
                .await
        }
        AiProtocol::Gemini => {
            let base = normalize_gemini_base_url(&provider.base_url);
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
            client.post(&url).json(&body).send().await
        }
    }
    .map_err(|e| format!("无法连接到 API 服务器（请检查地址或代理）：{}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_body = resp.text().await.unwrap_or_default();
        return Err(format!("接口返回错误 (HTTP {}): {}", status, err_body));
    }

    let display_name = if provider.name.trim().is_empty() {
        "当前厂商"
    } else {
        provider.name.trim()
    };
    Ok(format!("连接成功，「{}」模型 {} 已就绪", display_name, model))
}

#[tauri::command]
pub fn cancel_ai_generate(
    request_id: String,
    cancel_state: State<'_, AiCancelState>,
) -> Result<(), String> {
    if let Ok(mut set) = cancel_state.0.lock() {
        set.insert(request_id);
    }
    Ok(())
}

#[tauri::command]
pub async fn stream_ai_generate(
    app: AppHandle,
    cancel_state: State<'_, AiCancelState>,
    request_id: String,
    user_prompt: String,
    full_document: String,
    selected_text: String,
    provider_id: Option<String>,
) -> Result<(), String> {
    let cfg = get_ai_config(app.clone())?;
    let target_id = provider_id
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&cfg.active_provider_id);

    let provider = cfg
        .providers
        .iter()
        .find(|p| p.id == target_id)
        .or_else(|| cfg.providers.first())
        .ok_or_else(|| "请先在「配置」中添加并保存自定义 API 厂商".to_string())?
        .clone();

    validate_provider_for_request(&provider, true)?;

    let client = build_http_client(&provider.proxy_url)?;
    let key = provider.api_key.trim();
    let model = provider.model.trim();
    let composed_prompt = compose_user_prompt(&full_document, &selected_text, &user_prompt);

    let mut resp = match provider.protocol {
        AiProtocol::Openai => {
            let url = openai_chat_url(&provider.base_url);
            let mut messages = Vec::new();
            if !cfg.system_prompt.trim().is_empty() {
                messages.push(json!({ "role": "system", "content": cfg.system_prompt }));
            }
            messages.push(json!({ "role": "user", "content": composed_prompt }));
            let body = json!({
                "model": model,
                "messages": messages,
                "temperature": 0.85,
                "stream": true
            });
            let mut req = client.post(&url).json(&body);
            if !key.is_empty() {
                req = req.bearer_auth(key);
            }
            req.send().await
        }
        AiProtocol::Anthropic => {
            let url = anthropic_messages_url(&provider.base_url);
            let mut body = json!({
                "model": model,
                "max_tokens": 4096,
                "temperature": 0.85,
                "stream": true,
                "messages": [
                    { "role": "user", "content": composed_prompt }
                ]
            });
            if !cfg.system_prompt.trim().is_empty() {
                body["system"] = json!(cfg.system_prompt);
            }
            client
                .post(&url)
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
                .json(&body)
                .send()
                .await
        }
        AiProtocol::Gemini => {
            let base = normalize_gemini_base_url(&provider.base_url);
            let url = format!(
                "{}/v1beta/models/{}:streamGenerateContent?alt=sse&key={}",
                base,
                urlencoding::encode(model),
                urlencoding::encode(key)
            );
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
            client.post(&url).json(&body).send().await
        }
    }
    .map_err(|e| format!("请求 API 失败：{}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_text = resp.text().await.unwrap_or_default();
        return Err(format!("API 接口错误 (HTTP {}): {}", status, err_text));
    }

    let mut byte_buffer: Vec<u8> = Vec::new();

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("读取流式数据中断: {}", e))?
    {
        // 检查是否已被用户手动停止
        if let Ok(mut set) = cancel_state.0.lock() {
            if set.remove(&request_id) {
                let _ = app.emit(
                    "ai-stream",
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

        byte_buffer.extend_from_slice(&chunk);

        while let Some(newline_idx) = byte_buffer.iter().position(|&b| b == b'\n') {
            let line_bytes: Vec<u8> = byte_buffer.drain(..=newline_idx).collect();
            let line = String::from_utf8_lossy(&line_bytes).trim().to_string();

            if let Some(raw_data) = line.strip_prefix("data:") {
                let json_part = raw_data.trim();
                if json_part.is_empty() || json_part == "[DONE]" {
                    continue;
                }
                if let Some(delta) = extract_stream_delta(&provider.protocol, json_part) {
                    let _ = app.emit(
                        "ai-stream",
                        StreamChunkPayload {
                            request_id: request_id.clone(),
                            delta,
                            done: false,
                            error: None,
                        },
                    );
                }
            }
        }
    }

    // 处理末尾可能未以换行符结束的残余行
    if !byte_buffer.is_empty() {
        let line = String::from_utf8_lossy(&byte_buffer).trim().to_string();
        if let Some(raw_data) = line.strip_prefix("data:") {
            let json_part = raw_data.trim();
            if !json_part.is_empty() && json_part != "[DONE]" {
                if let Some(delta) = extract_stream_delta(&provider.protocol, json_part) {
                    let _ = app.emit(
                        "ai-stream",
                        StreamChunkPayload {
                            request_id: request_id.clone(),
                            delta,
                            done: false,
                            error: None,
                        },
                    );
                }
            }
        }
    }

    let _ = app.emit(
        "ai-stream",
        StreamChunkPayload {
            request_id,
            delta: String::new(),
            done: true,
            error: None,
        },
    );

    Ok(())
}
