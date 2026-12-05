<!-- src/components/SyncModal.svelte -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { Cloud, RefreshCw, CheckCircle2, AlertCircle, X } from 'lucide-svelte';

  export interface WebDavConfig {
    enabled: boolean;
    serverUrl: string;
    username: string;
    password: string;
    remoteDir: string;
  }

  export interface SyncReport {
    uploaded: number;
    downloaded: number;
    deletedLocal: number;
    deletedRemote: number;
    skipped: number;
    conflictFiles: string[];
    syncedAt: number;
  }

  interface Props {
    open: boolean;
    workspaceDir: string;
    onClose: () => void;
    onSynced: (report: SyncReport) => void;
  }

  let { open, workspaceDir, onClose, onSynced }: Props = $props();

  let config = $state<WebDavConfig>({
    enabled: false,
    serverUrl: 'https://dav.jianguoyun.com/dav/',
    username: '',
    password: '',
    remoteDir: '/我的短篇',
  });

  let testing = $state(false);
  let syncing = $state(false);
  let statusText = $state('');
  let isError = $state(false);

  $effect(() => {
    if (open) {
      statusText = '';
      isError = false;
      invoke<WebDavConfig>('get_webdav_config')
        .then((cfg) => (config = cfg))
        .catch(() => {});
    }
  });

  async function handleTest() {
    testing = true;
    statusText = '';
    isError = false;
    try {
      const msg = await invoke<string>('test_webdav_connection', { config });
      statusText = msg;
    } catch (err) {
      isError = true;
      statusText = `${err}`;
    } finally {
      testing = false;
    }
  }

  async function handleSaveAndSync() {
    syncing = true;
    statusText = '';
    isError = false;
    try {
      await invoke('save_webdav_config', { config });
      if (!config.enabled) {
        statusText = '已保存设置（云同步已关闭）';
        syncing = false;
        return;
      }
      if (!workspaceDir) {
        statusText = '配置已保存，请先打开本地项目文件夹';
        syncing = false;
        return;
      }

      const report = await invoke<SyncReport>('sync_workspace_webdav', {
        dirPath: workspaceDir,
      });
      onSynced(report);
      onClose();
    } catch (err) {
      isError = true;
      statusText = `${err}`;
    } finally {
      syncing = false;
    }
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="modal-backdrop" onclick={onClose}>
    <div class="sync-sheet" onclick={(e) => e.stopPropagation()}>
      <header class="sheet-header">
        <div class="title-row">
          <Cloud size={17} strokeWidth={1.6} />
          <span>坚果云 WebDAV 同步</span>
        </div>
        <button class="close-btn" onclick={onClose}>
          <X size={17} strokeWidth={1.6} />
        </button>
      </header>

      <div class="sheet-body">
        <label class="toggle-card">
          <div>
            <div class="toggle-title">启用多端云同步</div>
            <div class="toggle-desc">凭证仅保存在本机配置目录，不写入小说文件夹</div>
          </div>
          <input type="checkbox" bind:checked={config.enabled} />
        </label>

        <div class="form-group">
          <span class="field-label">WebDAV 服务器地址</span>
          <input
            type="text"
            class="apple-field"
            bind:value={config.serverUrl}
            placeholder="https://dav.jianguoyun.com/dav/"
          />
        </div>

        <div class="form-row">
          <div class="form-group half">
            <span class="field-label">坚果云注册邮箱</span>
            <input
              type="text"
              class="apple-field"
              bind:value={config.username}
              placeholder="name@example.com"
            />
          </div>

          <div class="form-group half">
            <span class="field-label">应用专用密码</span>
            <input
              type="password"
              class="apple-field"
              bind:value={config.password}
              placeholder="网页端「安全选项」生成"
            />
          </div>
        </div>

        <div class="form-group">
          <span class="field-label">云端同步目录路径</span>
          <input
            type="text"
            class="apple-field"
            bind:value={config.remoteDir}
            placeholder="/我的短篇"
          />
        </div>

        {#if statusText}
          <div class="status-pill" class:error={isError}>
            {#if isError}
              <AlertCircle size={15} strokeWidth={1.7} />
            {:else}
              <CheckCircle2 size={15} strokeWidth={1.7} />
            {/if}
            <span>{statusText}</span>
          </div>
        {/if}
      </div>

      <footer class="sheet-footer">
        <button class="secondary-btn" disabled={testing || syncing} onclick={handleTest}>
          {testing ? '测试连接中…' : '测试连接'}
        </button>

        <button class="primary-btn" disabled={testing || syncing} onclick={handleSaveAndSync}>
          <RefreshCw size={14} strokeWidth={1.8} class={syncing ? 'spin' : ''} />
          <span>{syncing ? '正在双向同步…' : '保存并立即同步'}</span>
        </button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.28);
    backdrop-filter: blur(4px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 62;
  }

  .sync-sheet {
    width: min(440px, 94vw);
    max-height: 88vh;
    background: var(--bg-canvas);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-popover);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .sheet-header {
    height: 48px;
    padding: 0 16px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--bg-elevated);
    border-bottom: 1px solid var(--border-hairline);
    flex-shrink: 0;
  }

  .title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14.5px;
    font-weight: 600;
    color: var(--text-primary);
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

  .sheet-body {
    padding: 16px 20px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    flex: 1;
  }

  .toggle-card {
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--bg-sidebar);
    border: 1px solid var(--border-hairline);
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: pointer;
  }

  .toggle-title {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .toggle-desc {
    font-size: 11.5px;
    color: var(--text-tertiary);
    margin-top: 2px;
  }

  .form-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .form-row {
    display: flex;
    gap: 12px;
  }

  .half {
    flex: 1;
    min-width: 0;
  }

  .field-label {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .apple-field {
    height: 34px;
    padding: 0 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-sidebar);
    color: var(--text-primary);
    font-size: 13px;
    outline: none;
    transition: border-color var(--duration-fast) var(--ease-apple);
  }

  .apple-field:focus {
    border-color: var(--accent-primary);
    background: var(--bg-canvas);
  }

  .status-pill {
    padding: 8px 12px;
    border-radius: var(--radius-sm);
    background: var(--diff-add-bg);
    color: var(--diff-add-text);
    font-size: 12.5px;
    display: flex;
    align-items: center;
    gap: 8px;
    word-break: break-all;
  }

  .status-pill.error {
    background: var(--diff-del-bg);
    color: var(--diff-del-text);
  }

  .sheet-footer {
    padding: 10px 20px 18px;
    display: flex;
    gap: 10px;
    flex-shrink: 0;
  }

  .secondary-btn,
  .primary-btn {
    height: 36px;
    border-radius: var(--radius-pill);
    border: none;
    font-size: 13.5px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    cursor: pointer;
  }

  .secondary-btn {
    padding: 0 16px;
    background: var(--bg-sidebar);
    color: var(--text-primary);
    border: 1px solid var(--border-subtle);
  }

  .primary-btn {
    flex: 1;
    background: var(--accent-primary);
    color: var(--accent-text);
    font-weight: 600;
  }

  .primary-btn:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .secondary-btn:disabled,
  .primary-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  :global(.spin) {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
</style>
