<!-- src/components/AiDrawer.svelte -->
<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import {
    Wand2,
    X,
    Send,
    Square,
    Replace,
    CornerDownLeft,
    ArrowDownToLine,
    Copy,
    Check,
    CheckCircle2,
    AlertCircle,
  } from 'lucide-svelte';
  import { formatNovelText, type FormatOptions } from '../lib/formatter/formatNovelText';

  export interface GeminiConfig {
    apiKey: string;
    model: string;
    baseUrl: string;
    proxyUrl: string;
    systemPrompt: string;
  }

  interface StreamChunkPayload {
    requestId: string;
    delta: string;
    done: boolean;
    error?: string | null;
  }

  interface Props {
    open: boolean;
    fullContent: string;
    selectedText: string;
    externalPrompt?: string;
    formatOptions?: Partial<FormatOptions>;
    onClose: () => void;
    onReplaceSelection: (text: string) => void;
    onInsertAtCursor: (text: string) => void;
    onAppendToEnd: (text: string) => void;
  }

  let {
    open,
    fullContent,
    selectedText,
    externalPrompt = '',
    formatOptions = {},
    onClose,
    onReplaceSelection,
    onInsertAtCursor,
    onAppendToEnd,
  }: Props = $props();

  let activeTab = $state<'studio' | 'settings'>('studio');
  let promptInput = $state('');
  let outputText = $state('');
  let isGenerating = $state(false);
  let currentRequestId = $state('');
  let copied = $state(false);
  let autoFormatBeforeApply = $state(true);

  let config = $state<GeminiConfig>({
    apiKey: '',
    model: 'gemini-3.8-flash',
    baseUrl: 'https://generativelanguage.googleapis.com',
    proxyUrl: '',
    systemPrompt: '',
  });
  let testingConn = $state(false);
  let settingsFeedback = $state('');
  let settingsIsError = $state(false);

  let unlisten: UnlistenFn | null = null;

  const MODEL_PRESETS = [
    'gemini-3.8-flash',
    'gemini-3.8-flash-cyber',
    'gemini-3.5-flash',
    'gemini-3.5-pro',
  ];

  const SELECTION_PRESETS = [
    { label: '克制白描润色', prompt: '请用克制、自然的白描手法润色这段文字，保留原意与情绪张力，去除生硬的翻译腔或冗余修饰。' },
    { label: '精简冗余字句', prompt: '请精简这段文字中的多余副词、重复描写和解释性语句，让句子更干净利落。' },
    { label: '增强感官细节', prompt: '在不改变人物性格和剧情走向的前提下，为这段描写补充一两处精准的环境或动作细节。' },
    { label: '优化对话潜台词', prompt: '优化这段人物对话，让语气更贴合真实口语与人物关系，减少直白的心理独白。' },
  ];

  const DOCUMENT_PRESETS = [
    { label: '梳理三幕大纲', prompt: '根据我目前写的内容（或设定），为这篇短篇小说梳理 3 个不同结尾走向的完整故事大纲，要求冲突集中、收尾有余韵。' },
    { label: '卡文顺接下文', prompt: '承接当前文稿的末尾语境与人物情绪，自然地往下续写 400 字左右的正文，保持文风一致。' },
    { label: '诊断节奏与漏洞', prompt: '以资深短篇小说编辑的视角，客观指出目前稿件在叙事节奏、人物动机或伏笔衔接上的 3 个可改进点。' },
    { label: '拟定 5 个篇名', prompt: '根据这篇短篇的气质与核心意象，拟定 5 个克制、有文学感的短篇小说标题，并简述理由。' },
  ];

  onMount(async () => {
    try {
      const loaded = await invoke<GeminiConfig>('get_gemini_config');
      if (!loaded.model || loaded.model === 'gemini-2.5-flash') {
        loaded.model = 'gemini-3.8-flash';
      }
      config = loaded;
    } catch {
      // 忽略首次读取空配置
    }

    try {
      unlisten = await listen<StreamChunkPayload>('gemini-stream', (event) => {
        const payload = event.payload;
        if (payload.requestId !== currentRequestId) return;

        if (payload.error) {
          outputText += `\n\n[错误] ${payload.error}`;
          isGenerating = false;
          return;
        }

        if (payload.delta) {
          outputText += payload.delta;
        }

        if (payload.done) {
          isGenerating = false;
        }
      });
    } catch {
      // ignore in non-Tauri preview
    }
  });

  onDestroy(() => {
    unlisten?.();
  });

  $effect(() => {
    if (open && externalPrompt) {
      activeTab = 'studio';
      promptInput = externalPrompt;
      runGenerate(externalPrompt);
    }
  });

  async function runGenerate(customPrompt?: string) {
    const finalPrompt = (customPrompt ?? promptInput).trim();
    if (!finalPrompt || isGenerating) return;

    if (!config.apiKey.trim()) {
      activeTab = 'settings';
      settingsIsError = true;
      settingsFeedback = '请先填写 Gemini API Key 后再使用';
      return;
    }

    const reqId = `req_${Date.now()}`;
    currentRequestId = reqId;
    outputText = '';
    isGenerating = true;

    try {
      await invoke('stream_gemini_generate', {
        requestId: reqId,
        userPrompt: finalPrompt,
        fullDocument: fullContent,
        selectedText,
      });
    } catch (err) {
      outputText = `调用失败：${err}`;
      isGenerating = false;
    }
  }

  async function handleStop() {
    if (!currentRequestId) return;
    await invoke('cancel_gemini_generate', { requestId: currentRequestId }).catch(() => {});
    isGenerating = false;
  }

  function prepareAppliedText(): string {
    const raw = outputText.trim();
    if (!raw) return '';
    return autoFormatBeforeApply ? formatNovelText(raw, formatOptions).output : raw;
  }

  async function handleCopyOutput() {
    const text = prepareAppliedText();
    if (!text) return;
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(text);
      } else {
        throw new Error('no clipboard');
      }
    } catch {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.style.position = 'fixed';
      ta.style.left = '-9999px';
      document.body.appendChild(ta);
      ta.select();
      document.execCommand('copy');
      document.body.removeChild(ta);
    }
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }

  async function handleSaveSettings() {
    settingsFeedback = '';
    settingsIsError = false;
    try {
      await invoke('save_gemini_config', { config });
      settingsFeedback = '配置已安全保存至本机';
    } catch (err) {
      settingsIsError = true;
      settingsFeedback = `${err}`;
    }
  }

  async function handleTestConnection() {
    testingConn = true;
    settingsFeedback = '';
    settingsIsError = false;
    try {
      await invoke('save_gemini_config', { config });
      const msg = await invoke<string>('test_gemini_connection', { config });
      settingsFeedback = msg;
    } catch (err) {
      settingsIsError = true;
      settingsFeedback = `${err}`;
    } finally {
      testingConn = false;
    }
  }
</script>

{#if open}
  <aside class="ai-drawer" aria-label="Gemini 灵感与润色面板">
    <header class="drawer-header">
      <div class="header-title">
        <Wand2 size={16} strokeWidth={1.7} />
        <span>AI 灵感与润色</span>
      </div>

      <div class="header-actions">
        <div class="seg-mini">
          <button
            class="seg-item"
            class:active={activeTab === 'studio'}
            onclick={() => (activeTab = 'studio')}
          >
            创作
          </button>
          <button
            class="seg-item"
            class:active={activeTab === 'settings'}
            onclick={() => (activeTab = 'settings')}
          >
            配置
          </button>
        </div>

        <button class="close-btn" onclick={onClose} title="收起面板">
          <X size={17} strokeWidth={1.6} />
        </button>
      </div>
    </header>

    {#if activeTab === 'studio'}
      <div class="drawer-body">
        <div class="context-pill">
          {#if selectedText.trim()}
            <span class="badge-dot active"></span>
            <span>局部润色模式 · 已选中 {selectedText.trim().length} 字</span>
          {:else}
            <span class="badge-dot"></span>
            <span>全文上下文模式 · 自动参考当前短篇</span>
          {/if}
        </div>

        <div class="preset-wrap">
          {#each selectedText.trim() ? SELECTION_PRESETS : DOCUMENT_PRESETS as item (item.label)}
            <button
              class="preset-chip"
              disabled={isGenerating}
              onclick={() => {
                promptInput = item.prompt;
                runGenerate(item.prompt);
              }}
            >
              {item.label}
            </button>
          {/each}
        </div>

        <div class="prompt-box">
          <textarea
            class="prompt-textarea"
            rows="3"
            placeholder={selectedText.trim()
              ? '输入对选中段落的修改要求…'
              : '输入你的故事想法、卡壳情节或修改需求…'}
            bind:value={promptInput}
            onkeydown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
                e.preventDefault();
                runGenerate();
              }
            }}
          ></textarea>

          <div class="prompt-footer">
            <span class="shortcut-hint">Ctrl + Enter 发送</span>
            {#if isGenerating}
              <button class="action-btn stop" onclick={handleStop}>
                <Square size={12} strokeWidth={2} />
                <span>停止</span>
              </button>
            {:else}
              <button
                class="action-btn send"
                disabled={!promptInput.trim()}
                onclick={() => runGenerate()}
              >
                <Send size={13} strokeWidth={1.8} />
                <span>生成</span>
              </button>
            {/if}
          </div>
        </div>

        {#if outputText || isGenerating}
          <div class="output-card">
            <div class="output-scroll">
              {outputText}{#if isGenerating}<span class="typing-cursor">▍</span>{/if}
            </div>

            {#if !isGenerating && outputText.trim()}
              <div class="output-toolbar">
                <label class="auto-fmt-check">
                  <input type="checkbox" bind:checked={autoFormatBeforeApply} />
                  <span>应用前自动规范中文标点与空行</span>
                </label>

                <div class="apply-buttons">
                  {#if selectedText.trim()}
                    <button
                      class="apply-btn primary"
                      onclick={() => onReplaceSelection(prepareAppliedText())}
                    >
                      <Replace size={13} strokeWidth={1.7} />
                      <span>替换选中段落</span>
                    </button>
                  {/if}

                  <button
                    class="apply-btn"
                    onclick={() => onInsertAtCursor(prepareAppliedText())}
                  >
                    <CornerDownLeft size={13} strokeWidth={1.7} />
                    <span>插入光标处</span>
                  </button>

                  <button
                    class="apply-btn"
                    onclick={() => onAppendToEnd(prepareAppliedText())}
                  >
                    <ArrowDownToLine size={13} strokeWidth={1.7} />
                    <span>追加到文末</span>
                  </button>

                  <button class="apply-btn icon-only" onclick={handleCopyOutput} title="复制结果">
                    {#if copied}
                      <Check size={14} strokeWidth={1.8} />
                    {:else}
                      <Copy size={14} strokeWidth={1.6} />
                    {/if}
                  </button>
                </div>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {:else}
      <div class="drawer-body settings-form">
        <div class="field">
          <span class="label">Gemini API Key（仅存本机）</span>
          <input
            type="password"
            class="input"
            bind:value={config.apiKey}
            placeholder="AIzaSy..."
          />
        </div>

        <div class="field">
          <span class="label">模型选择（点选下方胶囊或直接输入模型 ID）</span>
          <input
            type="text"
            class="input"
            bind:value={config.model}
            placeholder="输入或点选模型名称，如 gemini-3.8-flash"
          />
          <div class="model-chips">
            {#each MODEL_PRESETS as m (m)}
              <button
                type="button"
                class="model-chip"
                class:active={config.model.trim() === m}
                onclick={() => (config.model = m)}
              >
                {m}
              </button>
            {/each}
          </div>
        </div>

        <div class="field">
          <span class="label">API 接口地址（Base URL）</span>
          <input
            type="text"
            class="input"
            bind:value={config.baseUrl}
            placeholder="https://generativelanguage.googleapis.com"
          />
        </div>

        <div class="field">
          <span class="label">本地代理地址（可选，如桌面端代理端口）</span>
          <input
            type="text"
            class="input"
            bind:value={config.proxyUrl}
            placeholder="例如 http://127.0.0.1:7890（留空则直连）"
          />
        </div>

        <div class="field">
          <span class="label">专属文风指令（System Prompt）</span>
          <textarea
            class="textarea-settings"
            rows="4"
            bind:value={config.systemPrompt}
          ></textarea>
        </div>

        {#if settingsFeedback}
          <div class="feedback-bar" class:error={settingsIsError}>
            {#if settingsIsError}
              <AlertCircle size={14} strokeWidth={1.7} />
            {:else}
              <CheckCircle2 size={14} strokeWidth={1.7} />
            {/if}
            <span>{settingsFeedback}</span>
          </div>
        {/if}

        <div class="settings-actions">
          <button
            class="btn-secondary"
            disabled={testingConn}
            onclick={handleTestConnection}
          >
            {testingConn ? '测试中…' : '测试连接'}
          </button>
          <button class="btn-primary" onclick={handleSaveSettings}>保存配置</button>
        </div>
      </div>
    {/if}
  </aside>
{/if}

<style>
  .ai-drawer {
    width: 360px;
    max-width: 94vw;
    height: 100%;
    background: var(--bg-elevated);
    backdrop-filter: var(--blur-glass);
    -webkit-backdrop-filter: var(--blur-glass);
    border-left: 1px solid var(--border-hairline);
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
    z-index: 52;
  }

  @media (max-width: 900px) {
    .ai-drawer {
      position: fixed;
      top: calc(env(safe-area-inset-top, 0px) + 50px);
      right: 0;
      bottom: 0;
      height: auto;
      box-shadow: var(--shadow-popover);
    }
  }

  .drawer-header {
    height: 50px;
    padding: 0 14px;
    border-bottom: 1px solid var(--border-hairline);
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-shrink: 0;
  }

  .header-title {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .header-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .seg-mini {
    display: flex;
    padding: 2px;
    border-radius: 8px;
    background: var(--bg-sidebar);
    border: 1px solid var(--border-hairline);
  }

  .seg-item {
    height: 24px;
    padding: 0 10px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
  }

  .seg-item.active {
    background: var(--bg-canvas);
    color: var(--text-primary);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.08);
  }

  .close-btn {
    width: 28px;
    height: 28px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .close-btn:hover {
    background: var(--bg-hover);
  }

  .drawer-body {
    flex: 1;
    overflow-y: auto;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .context-pill {
    padding: 7px 11px;
    border-radius: var(--radius-sm);
    background: var(--bg-sidebar);
    font-size: 12px;
    color: var(--text-secondary);
    display: flex;
    align-items: center;
    gap: 7px;
  }

  .badge-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-tertiary);
  }

  .badge-dot.active {
    background: var(--accent-primary);
  }

  .preset-wrap {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .preset-chip {
    height: 28px;
    padding: 0 10px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
    color: var(--text-primary);
    font-size: 12px;
    cursor: pointer;
    transition: all var(--duration-fast) var(--ease-apple);
  }

  .preset-chip:hover:not(:disabled) {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
    background: var(--bg-active);
  }

  .preset-chip:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .prompt-box {
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .prompt-textarea {
    width: 100%;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-family: var(--font-ui);
    font-size: 13px;
    line-height: 1.5;
    resize: none;
    outline: none;
  }

  .prompt-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .shortcut-hint {
    font-size: 11px;
    color: var(--text-tertiary);
  }

  @media (max-width: 768px), (pointer: coarse) {
    .shortcut-hint {
      visibility: hidden;
    }
  }

  .action-btn {
    height: 28px;
    padding: 0 12px;
    border: none;
    border-radius: var(--radius-pill);
    font-size: 12.5px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
  }

  .action-btn.send {
    background: var(--accent-primary);
    color: var(--accent-text);
  }

  .action-btn.send:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .action-btn.stop {
    background: var(--diff-del-bg);
    color: var(--diff-del-text);
  }

  .output-card {
    flex: 1;
    min-height: 180px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .output-scroll {
    flex: 1;
    padding: 14px;
    overflow-y: auto;
    white-space: pre-wrap;
    word-break: break-word;
    font-family: var(--font-novel-sans);
    font-size: 14px;
    line-height: 1.75;
    color: var(--text-primary);
  }

  .typing-cursor {
    color: var(--accent-primary);
    animation: blink 0.8s step-end infinite;
  }

  @keyframes blink {
    50% { opacity: 0; }
  }

  .output-toolbar {
    padding: 10px 12px;
    border-top: 1px solid var(--border-hairline);
    background: var(--bg-sidebar);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .auto-fmt-check {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .apply-buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .apply-btn {
    height: 28px;
    padding: 0 10px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
  }

  .apply-btn:hover {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .apply-btn.primary {
    background: var(--accent-primary);
    border-color: var(--accent-primary);
    color: var(--accent-text);
  }

  .apply-btn.primary:hover {
    background: var(--accent-hover);
    color: var(--accent-text);
  }

  .apply-btn.icon-only {
    padding: 0 8px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .label {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .input {
    height: 34px;
    padding: 0 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
    color: var(--text-primary);
    font-size: 12.5px;
    outline: none;
  }

  .input:focus,
  .textarea-settings:focus {
    border-color: var(--accent-primary);
  }

  .model-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 4px;
  }

  .model-chip {
    height: 26px;
    padding: 0 9px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-sidebar);
    color: var(--text-secondary);
    font-size: 11.5px;
    cursor: pointer;
    transition: all var(--duration-fast) var(--ease-apple);
  }

  .model-chip.active {
    border-color: var(--accent-primary);
    background: var(--bg-active);
    color: var(--accent-primary);
    font-weight: 600;
  }

  .textarea-settings {
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
    color: var(--text-primary);
    font-family: var(--font-ui);
    font-size: 12.5px;
    line-height: 1.5;
    resize: vertical;
    outline: none;
  }

  .feedback-bar {
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--diff-add-bg);
    color: var(--diff-add-text);
    font-size: 12px;
    display: flex;
    align-items: center;
    gap: 6px;
    word-break: break-all;
  }

  .feedback-bar.error {
    background: var(--diff-del-bg);
    color: var(--diff-del-text);
  }

  .settings-actions {
    display: flex;
    gap: 8px;
    margin-top: 4px;
  }

  .btn-secondary,
  .btn-primary {
    height: 34px;
    border-radius: var(--radius-pill);
    border: none;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
  }

  .btn-secondary {
    padding: 0 14px;
    background: var(--bg-canvas);
    border: 1px solid var(--border-subtle);
    color: var(--text-primary);
  }

  .btn-primary {
    flex: 1;
    background: var(--accent-primary);
    color: var(--accent-text);
  }
</style>
