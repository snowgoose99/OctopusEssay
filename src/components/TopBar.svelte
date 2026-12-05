<!-- src/components/TopBar.svelte -->
<script lang="ts">
  import {
    PanelLeft,
    Search,
    Sparkles,
    SlidersHorizontal,
    Copy,
    History,
    Share,
    Eye,
    PenLine,
    Sun,
    Moon,
    Check,
    Ellipsis,
    Cloud,
    Wand2,
  } from 'lucide-svelte';

  interface Props {
    sidebarOpen: boolean;
    hasWorkspace: boolean;
    fileName: string;
    saveStatus: 'saved' | 'saving' | 'unsaved';
    isPreview: boolean;
    theme: 'light' | 'dark';
    fontFamily: 'sans' | 'serif';
    fontSize?: number;
    fontWeight?: 300 | 400 | 600;
    copiedPublish: boolean;
    pureWordCount?: number;
    readingMinutes?: number;
    syncing?: boolean;
    onToggleSidebar: () => void;
    onOpenSearch: () => void;
    onFormat: () => void;
    onOpenFormatSettings: () => void;
    onCopyPublish: () => void;
    onOpenSnapshots: () => void;
    onOpenExport: () => void;
    onOpenSync: () => void;
    onOpenAi: () => void;
    onTogglePreview: () => void;
    onToggleTheme: () => void;
    onToggleFont: () => void;
    onChangeFontSize?: (size: number) => void;
    onChangeFontWeight?: (weight: 300 | 400 | 600) => void;
  }

  let {
    sidebarOpen,
    hasWorkspace,
    fileName,
    saveStatus,
    isPreview,
    theme,
    fontFamily,
    fontSize = 17,
    fontWeight = 400,
    copiedPublish,
    pureWordCount = 0,
    readingMinutes = 1,
    syncing = false,
    onToggleSidebar,
    onOpenSearch,
    onFormat,
    onOpenFormatSettings,
    onCopyPublish,
    onOpenSnapshots,
    onOpenExport,
    onOpenSync,
    onOpenAi,
    onTogglePreview,
    onToggleTheme,
    onToggleFont,
    onChangeFontSize,
    onChangeFontWeight,
  }: Props = $props();

  let menuOpen = $state(false);
  let displayTitle = $derived(fileName ? fileName.replace(/\.md$/i, '') : '随便写点');

  export function closeMenuIfOpen(): boolean {
    if (menuOpen) {
      menuOpen = false;
      return true;
    }
    return false;
  }

  function runMenuAction(fn: () => void) {
    menuOpen = false;
    fn();
  }
</script>

<header class="topbar">
  <div class="topbar-left">
    <button
      class="icon-btn"
      onclick={onToggleSidebar}
      title={sidebarOpen ? '收起侧边栏（专注模式）' : '展开侧边栏'}
    >
      <PanelLeft size={19} strokeWidth={1.6} />
    </button>
  </div>

  <div class="topbar-center">
    <span class="doc-title" class:muted={!fileName}>{displayTitle}</span>
    {#if fileName}
      <span
        class="status-dot"
        class:saving={saveStatus === 'saving'}
        class:unsaved={saveStatus === 'unsaved'}
        title={saveStatus === 'saving' ? '保存中…' : saveStatus === 'unsaved' ? '未保存' : '已自动保存'}
      ></span>
    {/if}
  </div>

  <div class="topbar-right">
    {#if fileName}
      <button
        class="icon-btn"
        class:active={isPreview}
        onclick={onTogglePreview}
        title={isPreview ? '返回编辑模式' : '阅读预览'}
      >
        {#if isPreview}
          <PenLine size={18} strokeWidth={1.6} />
        {:else}
          <Eye size={18} strokeWidth={1.6} />
        {/if}
      </button>

      <button class="icon-btn" onclick={onOpenExport} title="导出与分享">
        <Share size={18} strokeWidth={1.6} />
      </button>
    {/if}

    <button
      class="icon-btn more-btn"
      class:active={menuOpen}
      onclick={() => (menuOpen = !menuOpen)}
      title="更多选项与外观设置"
      aria-expanded={menuOpen}
    >
      <Ellipsis size={19} strokeWidth={1.8} />
      {#if syncing}
        <span class="sync-indicator"></span>
      {/if}
    </button>
  </div>
</header>

{#if menuOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="menu-backdrop" onclick={() => (menuOpen = false)}></div>

  <div class="more-popover" role="menu">
    {#if fileName}
      <div class="menu-meta-bar">
        <span>{pureWordCount} 字 · 约 {readingMinutes} 分钟读完</span>
        <span class="meta-save">
          {#if saveStatus === 'saving'}
            保存中…
          {:else if saveStatus === 'unsaved'}
            未保存
          {:else}
            已保存
          {/if}
        </span>
      </div>
    {/if}

    <div class="appearance-section">
      <div class="seg-group">
        <button
          class="seg-opt"
          class:active={theme === 'light'}
          onclick={() => theme !== 'light' && onToggleTheme()}
        >
          <Sun size={14} strokeWidth={1.7} />
          <span>浅色纸感</span>
        </button>
        <button
          class="seg-opt"
          class:active={theme === 'dark'}
          onclick={() => theme !== 'dark' && onToggleTheme()}
        >
          <Moon size={14} strokeWidth={1.7} />
          <span>深色护眼</span>
        </button>
      </div>

      <div class="seg-group">
        <button
          class="seg-opt"
          class:active={fontFamily === 'sans'}
          onclick={() => fontFamily !== 'sans' && onToggleFont()}
        >
          <span>黑体</span>
        </button>
        <button
          class="seg-opt"
          class:active={fontFamily === 'serif'}
          onclick={() => fontFamily !== 'serif' && onToggleFont()}
        >
          <span>霞鹜文楷</span>
        </button>
      </div>

      <div class="typo-row">
        <span class="typo-label">字号</span>
        <div class="stepper">
          <button
            class="step-btn"
            disabled={fontSize <= 13}
            onclick={() => onChangeFontSize?.(Math.max(13, fontSize - 1))}
            title="减小字号"
          >
            A-
          </button>
          <span class="step-val">{fontSize}px</span>
          <button
            class="step-btn"
            disabled={fontSize >= 26}
            onclick={() => onChangeFontSize?.(Math.min(26, fontSize + 1))}
            title="增大字号"
          >
            A+
          </button>
        </div>
      </div>

      <div class="typo-row">
        <span class="typo-label">粗细</span>
        <div class="seg-group compact">
          <button
            class="seg-opt"
            class:active={fontWeight === 300}
            onclick={() => onChangeFontWeight?.(300)}
          >
            细
          </button>
          <button
            class="seg-opt"
            class:active={fontWeight === 400}
            onclick={() => onChangeFontWeight?.(400)}
          >
            标准
          </button>
          <button
            class="seg-opt"
            class:active={fontWeight === 600}
            onclick={() => onChangeFontWeight?.(600)}
          >
            粗
          </button>
        </div>
      </div>
    </div>

    <div class="menu-divider"></div>
    <div class="menu-list">
      <button class="menu-item accent" onclick={() => runMenuAction(onOpenAi)}>
        <Wand2 size={16} strokeWidth={1.7} />
        <span>AI 灵感与润色</span>
      </button>

      <button class="menu-item" onclick={() => runMenuAction(onOpenSync)}>
        <Cloud size={16} strokeWidth={1.6} />
        <span>{syncing ? '坚果云同步中…' : '坚果云 WebDAV 同步'}</span>
      </button>
    </div>

    {#if hasWorkspace || fileName}
      <div class="menu-divider"></div>
      <div class="menu-list">
        {#if hasWorkspace}
          <button class="menu-item" onclick={() => runMenuAction(onOpenSearch)}>
            <Search size={16} strokeWidth={1.6} />
            <span>全文搜索</span>
          </button>
        {/if}

        {#if fileName}
          <button class="menu-item" onclick={() => runMenuAction(onFormat)}>
            <Sparkles size={16} strokeWidth={1.6} />
            <span>一键整理格式</span>
          </button>

          <button class="menu-item" onclick={() => runMenuAction(onOpenFormatSettings)}>
            <SlidersHorizontal size={16} strokeWidth={1.6} />
            <span>排版规则与预览</span>
          </button>

          <button class="menu-item" onclick={() => runMenuAction(onOpenSnapshots)}>
            <History size={16} strokeWidth={1.6} />
            <span>历史版本快照</span>
          </button>
        {/if}
      </div>
    {/if}

    {#if fileName}
      <div class="menu-divider"></div>
      <div class="menu-list">
        <button class="menu-item accent" onclick={() => runMenuAction(onCopyPublish)}>
          {#if copiedPublish}
            <Check size={16} strokeWidth={1.8} />
            <span>已复制发布格式</span>
          {:else}
            <Copy size={16} strokeWidth={1.6} />
            <span>一键复制发布格式</span>
          {/if}
        </button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .topbar {
    min-height: 50px;
    padding: env(safe-area-inset-top, 0px) 12px 0 12px;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    background: var(--bg-canvas);
    border-bottom: 1px solid var(--border-hairline);
    user-select: none;
    z-index: 25;
    flex-shrink: 0;
  }

  .topbar-left {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    height: 50px;
  }

  .topbar-center {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 0;
    max-width: 48vw;
    padding: 0 6px;
  }

  .topbar-right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    height: 50px;
  }

  .doc-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    letter-spacing: -0.01em;
  }

  .doc-title.muted {
    color: var(--text-tertiary);
    font-weight: 500;
  }

  .status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #34c759;
    opacity: 0.65;
    flex-shrink: 0;
    transition: background 0.2s ease, opacity 0.2s ease;
  }

  .status-dot.unsaved {
    background: #ff9500;
    opacity: 0.9;
  }

  .status-dot.saving {
    background: var(--accent-primary);
    opacity: 1;
  }

  .icon-btn {
    width: 34px;
    height: 34px;
    border: none;
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background var(--duration-fast) var(--ease-apple),
      color var(--duration-fast) var(--ease-apple);
    -webkit-tap-highlight-color: transparent;
  }

  .icon-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .icon-btn.active {
    background: var(--bg-active);
    color: var(--accent-primary);
  }

  .more-btn {
    color: var(--text-primary);
    position: relative;
  }

  .sync-indicator {
    position: absolute;
    top: 6px;
    right: 6px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent-primary);
    animation: pulse-dot 1.2s ease-in-out infinite;
  }

  @keyframes pulse-dot {
    0%, 100% { opacity: 0.35; transform: scale(0.85); }
    50% { opacity: 1; transform: scale(1.15); }
  }

  .menu-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.12);
    z-index: 56;
  }

  .more-popover {
    position: fixed;
    top: calc(env(safe-area-inset-top, 0px) + 56px);
    right: 12px;
    width: 248px;
    background: var(--bg-elevated);
    backdrop-filter: var(--blur-glass);
    -webkit-backdrop-filter: var(--blur-glass);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-popover);
    padding: 8px;
    z-index: 58;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .menu-meta-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 8px 2px;
    font-size: 11.5px;
    color: var(--text-tertiary);
  }

  .meta-save {
    font-weight: 500;
  }

  .appearance-section {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 2px 2px 4px;
  }

  .seg-group {
    display: flex;
    padding: 3px;
    border-radius: 10px;
    background: var(--bg-sidebar);
    border: 1px solid var(--border-hairline);
    gap: 2px;
  }

  .seg-opt {
    flex: 1;
    height: 28px;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    cursor: pointer;
    transition: all var(--duration-fast) var(--ease-apple);
  }

  .seg-opt.active {
    background: var(--bg-canvas);
    color: var(--text-primary);
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.08);
  }

  .typo-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 0 2px;
  }

  .typo-label {
    font-size: 12px;
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .stepper {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 2px;
    border-radius: 10px;
    background: var(--bg-sidebar);
    border: 1px solid var(--border-hairline);
  }

  .step-btn {
    width: 44px;
    height: 26px;
    border: none;
    border-radius: 7px;
    background: var(--bg-canvas);
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.06);
  }

  .step-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .step-val {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }

  .seg-group.compact {
    flex: 1;
  }

  .seg-group.compact .seg-opt {
    height: 26px;
    font-size: 12px;
  }

  .menu-divider {
    height: 1px;
    background: var(--border-hairline);
    margin: 2px 4px;
  }

  .menu-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .menu-item {
    width: 100%;
    height: 38px;
    padding: 0 10px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-primary);
    font-size: 13.5px;
    font-weight: 500;
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
    text-align: left;
    transition: background var(--duration-fast) var(--ease-apple);
  }

  .menu-item:hover,
  .menu-item:active {
    background: var(--bg-hover);
  }

  .menu-item.accent {
    color: var(--accent-primary);
  }
</style>
