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
    Plus,
    Trash2,
    RefreshCw,
    SlidersHorizontal,
  } from 'lucide-svelte';
  import { formatNovelText, type FormatOptions } from '../lib/formatter/formatNovelText';

  export type AiProtocol = 'openai' | 'anthropic' | 'gemini';

  export interface AiProvider {
    id: string;
    name: string;
    protocol: AiProtocol;
    baseUrl: string;
    apiKey: string;
    model: string;
    proxyUrl: string;
  }

  export interface AiConfig {
    activeProviderId: string;
    providers: AiProvider[];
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

  const DEFAULT_SYSTEM_PROMPT =
    '你是一位克制、敏锐的中文短篇小说编辑与创作搭档。请保持自然、有画面感的现代汉语叙事质感，避免华丽辞藻堆砌和说教感。重要格式要求：仅输出纯净正文或大纲，严禁在段落开头添加任何全角或半角空格缩进。';

  const PROTOCOL_OPTIONS: { value: AiProtocol; label: string; basePlaceholder: string; modelPlaceholder: string }[] = [
    {
      value: 'openai',
      label: 'OpenAI 兼容',
      basePlaceholder: '例如 https://api.deepseek.com 或 https://your-api.com/v1',
      modelPlaceholder: '输入模型 ID，如 deepseek-chat',
    },
    {
      value: 'anthropic',
      label: 'Anthropic',
      basePlaceholder: '例如 https://api.anthropic.com',
      modelPlaceholder: '输入模型 ID，如 claude-sonnet-4-5',
    },
    {
      value: 'gemini',
      label: 'Gemini 原生',
      basePlaceholder: '例如 https://generativelanguage.googleapis.com',
      modelPlaceholder: '输入模型 ID',
    },
  ];

  let activeTab = $state<'studio' | 'settings'>('studio');
  let promptInput = $state('');
  let outputText = $state('');
  let isGenerating = $state(false);
  let currentRequestId = $state('');
  let copied = $state(false);
  let autoFormatBeforeApply = $state(true);

  let config = $state<AiConfig>({
    activeProviderId: '',
    providers: [],
    systemPrompt: DEFAULT_SYSTEM_PROMPT,
  });

  let fetchedModels = $state<string[]>([]);
  let fetchingModels = $state(false);
  let testingConn = $state(false);
  let settingsFeedback = $state('');
  let settingsIsError = $state(false);

  let unlisten: UnlistenFn | null = null;

  let activeProvider = $derived.by(() => {
    if (!config.providers.length) return null;
    return (
      config.providers.find((p) => p.id === config.activeProviderId) ??
      config.providers[0]
    );
  });

  let activeProtocolMeta = $derived.by(() => {
    const protocol = activeProvider?.protocol ?? 'openai';
    return PROTOCOL_OPTIONS.find((item) => item.value === protocol) ?? PROTOCOL_OPTIONS[0];
  });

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

  function createProviderId(prefix = 'provider'): string {
    return `${prefix}_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`;
  }

  function addPresetProvider(kind: 'deepseek' | 'custom') {
    settingsFeedback = '';
    settingsIsError = false;
    fetchedModels = [];

    const provider: AiProvider =
      kind === 'deepseek'
        ? {
            id: createProviderId('deepseek'),
            name: 'DeepSeek',
            protocol: 'openai',
            baseUrl: 'https://api.deepseek.com',
            apiKey: '',
            model: '',
            proxyUrl: '',
          }
        : {
            id: createProviderId('custom'),
            name: `自定义厂商 ${config.providers.length + 1}`,
            protocol: 'openai',
            baseUrl: '',
            apiKey: '',
            model: '',
            proxyUrl: '',
          };

    config.providers = [...config.providers, provider];
    config.activeProviderId = provider.id;
  }

  function selectProvider(id: string) {
    config.activeProviderId = id;
    fetchedModels = [];
    settingsFeedback = '';
    settingsIsError = false;
  }

  async function handleQuickSwitchProvider(id: string) {
    selectProvider(id);
    try {
      await invoke('save_ai_config', { config });
    } catch {
      // ignore quick switch persist error
    }
  }

  function removeActiveProvider() {
    if (!activeProvider) return;
    const removeId = activeProvider.id;
    const nextList = config.providers.filter((p) => p.id !== removeId);
    config.providers = nextList;
    config.activeProviderId = nextList[0]?.id ?? '';
    fetchedModels = [];
    settingsFeedback = '已移除该厂商，点击「保存配置」以生效';
    settingsIsError = false;
  }

  function isLocalAddress(url: string): boolean {
    const lower = url.trim().toLowerCase();
    return (
      lower.includes('://localhost') ||
      lower.includes('://127.0.0.1') ||
      lower.includes('://0.0.0.0') ||
      lower.includes('://[::1]') ||
      lower.includes('://192.168.') ||
      lower.includes('://10.')
    );
  }

  function validateProviderReady(p: AiProvider | null): string | null {
    if (!p) {
      return '请先添加并配置一个自定义 API 厂商';
    }
    if (!p.baseUrl.trim()) {
      return '请先填写 API 接口地址（Base URL）';
    }
    const allowEmptyKey = p.protocol === 'openai' && isLocalAddress(p.baseUrl);
    if (!p.apiKey.trim() && !allowEmptyKey) {
      return '请先填写 API Key';
    }
    if (!p.model.trim()) {
      return '请先填写或拉取模型 ID';
    }
    return null;
  }

  onMount(async () => {
    try {
      const loaded = await invoke<AiConfig>('get_ai_config');
      config = {
        activeProviderId: loaded.activeProviderId ?? '',
        providers: Array.isArray(loaded.providers) ? loaded.providers : [],
        systemPrompt: loaded.systemPrompt || DEFAULT_SYSTEM_PROMPT,
      };
    } catch {
      // 忽略首次读取空配置
    }

    try {
      unlisten = await listen<StreamChunkPayload>('ai-stream', (event) => {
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

    const validationError = validateProviderReady(activeProvider);
    if (validationError) {
      activeTab = 'settings';
      settingsIsError = true;
      settingsFeedback = validationError;
      return;
    }

    const reqId = `req_${Date.now()}`;
    currentRequestId = reqId;
    outputText = '';
    isGenerating = true;

    try {
      await invoke('stream_ai_generate', {
        requestId: reqId,
        userPrompt: finalPrompt,
        fullDocument: fullContent,
        selectedText,
        providerId: activeProvider?.id ?? null,
      });
    } catch (err) {
      outputText = `调用失败：${err}`;
      isGenerating = false;
    }
  }

  async function handleStop() {
    if (!currentRequestId) return;
    await invoke('cancel_ai_generate', { requestId: currentRequestId }).catch(() => {});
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

  async function handleFetchModels() {
    if (!activeProvider) return;
    fetchingModels = true;
    settingsFeedback = '';
    settingsIsError = false;
    try {
      const models = await invoke<string[]>('fetch_ai_models', { provider: activeProvider });
      fetchedModels = models;
      settingsFeedback = `已拉取 ${models.length} 个可用模型，点击下方标签快速填入`;
    } catch (err) {
      settingsIsError = true;
      settingsFeedback = `${err}`;
    } finally {
      fetchingModels = false;
    }
  }

  async function handleSaveSettings() {
    settingsFeedback = '';
    settingsIsError = false;
    try {
      await invoke('save_ai_config', { config });
      settingsFeedback = '配置已安全保存至本机';
    } catch (err) {
      settingsIsError = true;
      settingsFeedback = `${err}`;
    }
  }

  async function handleTestConnection() {
    if (!activeProvider) {
      settingsIsError = true;
      settingsFeedback = '请先添加并配置一个 API 厂商';
      return;
    }
    testingConn = true;
    settingsFeedback = '';
    settingsIsError = false;
    try {
      await invoke('save_ai_config', { config });
      const msg = await invoke<string>('test_ai_connection', { provider: activeProvider });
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
  <aside class="ai-drawer" aria-label="AI 写作助手面板">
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
        <div class="provider-bar">
          {#if config.providers.length > 0 && activeProvider}
            <select
              class="provider-select"
              aria-label="切换 API 厂商"
              value={activeProvider.id}
              disabled={isGenerating}
              onchange={(e) => handleQuickSwitchProvider((e.currentTarget as HTMLSelectElement).value)}
            >
              {#each config.providers as p (p.id)}
                <option value={p.id}>
                  {p.name || '未命名厂商'}{p.model ? ` · ${p.model}` : ' · 未填模型'}
                </option>
              {/each}
            </select>
            <button
              class="provider-config-btn"
              title="配置 API 厂商"
              onclick={() => (activeTab = 'settings')}
            >
              <SlidersHorizontal size={13} strokeWidth={1.7} />
            </button>
          {:else}
            <button
              class="provider-empty-btn"
              onclick={() => (activeTab = 'settings')}
            >
              <span>尚未配置 API 厂商 · 点击前往添加</span>
              <SlidersHorizontal size={13} strokeWidth={1.7} />
            </button>
          {/if}
        </div>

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
          <div class="field-header-row">
            <span class="label">API 厂商列表</span>
            <div class="add-provider-actions">
              <button
                type="button"
                class="mini-add-btn"
                onclick={() => addPresetProvider('deepseek')}
              >
                <Plus size={12} strokeWidth={2} />
                <span>DeepSeek</span>
              </button>
              <button
                type="button"
                class="mini-add-btn"
                onclick={() => addPresetProvider('custom')}
              >
                <Plus size={12} strokeWidth={2} />
                <span>自定义</span>
              </button>
            </div>
          </div>

          {#if config.providers.length > 0}
            <div class="provider-chips">
              {#each config.providers as p (p.id)}
                <button
                  type="button"
                  class="model-chip"
                  class:active={activeProvider?.id === p.id}
                  onclick={() => selectProvider(p.id)}
                >
                  {p.name || '未命名厂商'}
                </button>
              {/each}
            </div>
          {:else}
            <div class="empty-provider-card">
              <p class="empty-provider-title">尚未添加 API 厂商</p>
              <p class="empty-provider-desc">
                支持 DeepSeek、OpenAI 兼容接口、Anthropic 及自定义中转或本地模型服务。
              </p>
              <div class="empty-provider-btns">
                <button
                  type="button"
                  class="btn-secondary"
                  onclick={() => addPresetProvider('deepseek')}
                >
                  + 预置 DeepSeek
                </button>
                <button
                  type="button"
                  class="btn-primary"
                  onclick={() => addPresetProvider('custom')}
                >
                  + 自定义厂商
                </button>
              </div>
            </div>
          {/if}
        </div>

        {#if activeProvider}
          <div class="provider-editor">
            <div class="provider-editor-top">
              <span class="editor-section-title">当前厂商配置</span>
              <button
                type="button"
                class="danger-link-btn"
                onclick={removeActiveProvider}
                title="删除当前厂商"
              >
                <Trash2 size={12} strokeWidth={1.7} />
                <span>删除</span>
              </button>
            </div>

            <div class="field">
              <span class="label">厂商名称</span>
              <input
                type="text"
                class="input"
                bind:value={activeProvider.name}
                placeholder="例如 DeepSeek、我的中转站、本地 Ollama"
              />
            </div>

            <div class="field">
              <span class="label">接口协议</span>
              <div class="protocol-seg">
                {#each PROTOCOL_OPTIONS as opt (opt.value)}
                  <button
                    type="button"
                    class="protocol-btn"
                    class:active={activeProvider.protocol === opt.value}
                    onclick={() => {
                      if (!activeProvider) return;
                      activeProvider.protocol = opt.value;
                      fetchedModels = [];
                    }}
                  >
                    {opt.label}
                  </button>
                {/each}
              </div>
            </div>

            <div class="field">
              <span class="label">API 接口地址（Base URL）</span>
              <input
                type="text"
                class="input"
                bind:value={activeProvider.baseUrl}
                placeholder={activeProtocolMeta.basePlaceholder}
              />
            </div>

            <div class="field">
              <span class="label">API Key（仅存本机，本地服务可留空）</span>
              <input
                type="password"
                class="input"
                bind:value={activeProvider.apiKey}
                placeholder="sk-..."
              />
            </div>

            <div class="field">
              <div class="field-header-row">
                <span class="label">模型 ID</span>
                <button
                  type="button"
                  class="mini-add-btn"
                  disabled={fetchingModels}
                  onclick={handleFetchModels}
                >
                  <RefreshCw size={11} strokeWidth={1.9} class={fetchingModels ? 'spin' : ''} />
                  <span>{fetchingModels ? '拉取中…' : '拉取模型'}</span>
                </button>
              </div>
              <input
                type="text"
                class="input"
                bind:value={activeProvider.model}
                placeholder={activeProtocolMeta.modelPlaceholder}
              />
              {#if fetchedModels.length > 0}
                <div class="model-chips fetched-list">
                  {#each fetchedModels as m (m)}
                    <button
                      type="button"
                      class="model-chip"
                      class:active={activeProvider.model.trim() === m}
                      onclick={() => {
                        if (activeProvider) activeProvider.model = m;
                      }}
                    >
                      {m}
                    </button>
                  {/each}
                </div>
              {/if}
            </div>

            <div class="field">
              <span class="label">本地代理地址（可选）</span>
              <input
                type="text"
                class="input"
                bind:value={activeProvider.proxyUrl}
                placeholder="例如 http://127.0.0.1:7890（留空则直连）"
              />
            </div>
          </div>
        {/if}

        <div class="field">
          <span class="label">专属文风指令（全局 System Prompt）</span>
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
            disabled={testingConn || !activeProvider}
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

  .provider-bar {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .provider-select {
    flex: 1;
    min-width: 0;
    height: 32px;
    padding: 0 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
    color: var(--text-primary);
    font-size: 12px;
    outline: none;
    cursor: pointer;
  }

  .provider-select:focus {
    border-color: var(--accent-primary);
  }

  .provider-config-btn {
    width: 32px;
    height: 32px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
  }

  .provider-config-btn:hover {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .provider-empty-btn {
    width: 100%;
    height: 32px;
    padding: 0 11px;
    border-radius: var(--radius-sm);
    border: 1px dashed var(--border-subtle);
    background: var(--bg-canvas);
    color: var(--text-secondary);
    font-size: 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: pointer;
  }

  .provider-empty-btn:hover {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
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

  .field-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .label {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .add-provider-actions {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .mini-add-btn {
    height: 24px;
    padding: 0 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
    color: var(--text-secondary);
    font-size: 11.5px;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    cursor: pointer;
  }

  .mini-add-btn:hover:not(:disabled) {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .mini-add-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .provider-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 2px;
  }

  .empty-provider-card {
    padding: 14px;
    border-radius: var(--radius-md);
    border: 1px dashed var(--border-subtle);
    background: var(--bg-canvas);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .empty-provider-title {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .empty-provider-desc {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-secondary);
  }

  .empty-provider-btns {
    display: flex;
    gap: 8px;
    margin-top: 2px;
  }

  .provider-editor {
    padding: 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-hairline);
    background: var(--bg-sidebar);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .provider-editor-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .editor-section-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .danger-link-btn {
    height: 24px;
    padding: 0 7px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--diff-del-text);
    font-size: 11.5px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
  }

  .danger-link-btn:hover {
    background: var(--diff-del-bg);
  }

  .protocol-seg {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 4px;
    padding: 3px;
    border-radius: var(--radius-sm);
    background: var(--bg-canvas);
    border: 1px solid var(--border-subtle);
  }

  .protocol-btn {
    height: 26px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
  }

  .protocol-btn.active {
    background: var(--accent-primary);
    color: var(--accent-text);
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

  .model-chips.fetched-list {
    max-height: 124px;
    overflow-y: auto;
    padding: 2px 0;
  }

  .model-chip {
    height: 26px;
    padding: 0 9px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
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

  .btn-secondary:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .btn-primary {
    flex: 1;
    background: var(--accent-primary);
    color: var(--accent-text);
  }

  :global(.spin) {
    animation: ai-spin 1s linear infinite;
  }

  @keyframes ai-spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
</style>
