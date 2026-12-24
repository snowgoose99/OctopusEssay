<!-- src/components/FolderPickerModal.svelte -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import {
    Folder,
    FolderPlus,
    ChevronUp,
    X,
    Check,
    Sparkles,
    HardDrive,
  } from 'lucide-svelte';

  interface DirEntryInfo {
    name: string;
    path: string;
  }

  interface Props {
    open: boolean;
    externalRoot: string;
    defaultWorkspaceDir: string;
    currentWorkspaceDir: string;
    onClose: () => void;
    onSelect: (dirPath: string) => void;
  }

  let {
    open,
    externalRoot,
    defaultWorkspaceDir,
    currentWorkspaceDir,
    onClose,
    onSelect,
  }: Props = $props();

  let currentPath = $state('');
  let customPathInput = $state('');
  let subdirs = $state<DirEntryInfo[]>([]);
  let loading = $state(false);
  let errorMsg = $state('');
  let creatingFolder = $state(false);
  let newFolderName = $state('');

  const rootBase = $derived(externalRoot || '/storage/emulated/0');
  const recommendedDir = $derived(defaultWorkspaceDir || `${rootBase}/NovelWriter`);

  $effect(() => {
    if (open) {
      const startPath = currentWorkspaceDir || rootBase;
      browseTo(startPath);
    }
  });

  async function browseTo(targetPath: string) {
    loading = true;
    errorMsg = '';
    creatingFolder = false;
    try {
      const normalized = targetPath.replace(/\/+$/, '') || '/';
      const list = await invoke<DirEntryInfo[]>('list_directories', {
        dirPath: normalized,
      });
      currentPath = normalized;
      customPathInput = normalized;
      subdirs = list;
    } catch (err) {
      // 若默认目录尚不存在，回退到存储根目录
      if (targetPath !== rootBase) {
        try {
          const fallbackList = await invoke<DirEntryInfo[]>('list_directories', {
            dirPath: rootBase,
          });
          currentPath = rootBase;
          customPathInput = rootBase;
          subdirs = fallbackList;
        } catch (innerErr) {
          errorMsg = `${innerErr}`;
        }
      } else {
        errorMsg = `${err}`;
      }
    } finally {
      loading = false;
    }
  }

  function goUp() {
    if (!currentPath || currentPath === '/' || currentPath === rootBase) return;
    const idx = currentPath.lastIndexOf('/');
    if (idx <= 0) {
      browseTo('/');
    } else {
      browseTo(currentPath.slice(0, idx));
    }
  }

  async function handleQuickRecommended() {
    try {
      const ensured = await invoke<string>('ensure_directory', {
        dirPath: recommendedDir,
      });
      onSelect(ensured);
      onClose();
    } catch (err) {
      errorMsg = `${err}`;
    }
  }

  async function handleCreateSubfolder() {
    const clean = newFolderName.trim().replace(/[/\\:*?"<>|]/g, '_');
    if (!clean) {
      creatingFolder = false;
      return;
    }
    try {
      const target = `${currentPath.replace(/\/+$/, '')}/${clean}`;
      const ensured = await invoke<string>('ensure_directory', { dirPath: target });
      newFolderName = '';
      creatingFolder = false;
      await browseTo(ensured);
    } catch (err) {
      errorMsg = `${err}`;
    }
  }

  async function handleConfirmPath() {
    const target = customPathInput.trim() || currentPath;
    if (!target) return;
    try {
      const ensured = await invoke<string>('ensure_directory', { dirPath: target });
      onSelect(ensured);
      onClose();
    } catch (err) {
      errorMsg = `${err}`;
    }
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="modal-backdrop" onclick={onClose}>
    <div class="picker-sheet" onclick={(e) => e.stopPropagation()}>
      <header class="sheet-header">
        <div class="title-row">
          <HardDrive size={17} strokeWidth={1.6} />
          <span>选择本地写作文件夹</span>
        </div>
        <button class="close-btn" onclick={onClose}>
          <X size={17} strokeWidth={1.6} />
        </button>
      </header>

      <div class="sheet-body">
        <button class="recommend-banner" onclick={handleQuickRecommended}>
          <div class="rec-left">
            <Sparkles size={16} strokeWidth={1.7} />
            <div class="rec-text">
              <span class="rec-title">一键使用默认写作空间（推荐）</span>
              <span class="rec-sub">{recommendedDir}</span>
            </div>
          </div>
          <span class="rec-tag">立即启用</span>
        </button>

        <div class="quick-chips">
          <button class="chip" onclick={() => browseTo(rootBase)}>内部存储</button>
          <button class="chip" onclick={() => browseTo(`${rootBase}/Documents`)}>Documents</button>
          <button class="chip" onclick={() => browseTo(`${rootBase}/Download`)}>Download</button>
        </div>

        <div class="path-input-row">
          <input
            type="text"
            class="path-input"
            bind:value={customPathInput}
            placeholder="/storage/emulated/0/NovelWriter"
            onkeydown={(e) => e.key === 'Enter' && browseTo(customPathInput)}
          />
          <button class="icon-action" onclick={goUp} title="返回上级目录">
            <ChevronUp size={16} strokeWidth={1.7} />
          </button>
          <button
            class="icon-action"
            onclick={() => {
              creatingFolder = !creatingFolder;
              newFolderName = '';
            }}
            title="新建子文件夹"
          >
            <FolderPlus size={16} strokeWidth={1.7} />
          </button>
        </div>

        {#if creatingFolder}
          <div class="new-folder-bar">
            <input
              type="text"
              class="path-input"
              placeholder="输入新文件夹名称（如：短篇集）…"
              bind:value={newFolderName}
              onkeydown={(e) => {
                if (e.key === 'Enter') handleCreateSubfolder();
                if (e.key === 'Escape') creatingFolder = false;
              }}
            />
            <button class="mini-confirm" onclick={handleCreateSubfolder}>新建</button>
          </div>
        {/if}

        {#if errorMsg}
          <div class="err-box">{errorMsg}</div>
        {/if}

        <div class="dir-list">
          {#if loading}
            <div class="empty-hint">正在读取目录…</div>
          {:else if subdirs.length === 0}
            <div class="empty-hint">当前目录下暂无子文件夹，可直接点击下方按钮使用此目录</div>
          {:else}
            {#each subdirs as dir (dir.path)}
              <button class="dir-item" onclick={() => browseTo(dir.path)}>
                <Folder size={16} strokeWidth={1.5} class="dir-icon" />
                <span class="dir-name">{dir.name}</span>
              </button>
            {/each}
          {/if}
        </div>
      </div>

      <footer class="sheet-footer">
        <button class="primary-select-btn" onclick={handleConfirmPath}>
          <Check size={16} strokeWidth={1.8} />
          <span>打开此文件夹</span>
        </button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.32);
    backdrop-filter: blur(4px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 65;
  }

  .picker-sheet {
    width: min(480px, 94vw);
    max-height: 84vh;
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
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    flex: 1;
  }

  .recommend-banner {
    width: 100%;
    padding: 11px 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--accent-primary);
    background: var(--bg-active);
    color: var(--accent-primary);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    cursor: pointer;
    text-align: left;
  }

  .rec-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .rec-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .rec-title {
    font-size: 13px;
    font-weight: 600;
  }

  .rec-sub {
    font-size: 11px;
    opacity: 0.85;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rec-tag {
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 9px;
    border-radius: var(--radius-pill);
    background: var(--accent-primary);
    color: var(--accent-text);
    flex-shrink: 0;
  }

  .quick-chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .chip {
    height: 26px;
    padding: 0 10px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-sidebar);
    color: var(--text-secondary);
    font-size: 12px;
    cursor: pointer;
  }

  .path-input-row,
  .new-folder-bar {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .path-input {
    flex: 1;
    height: 34px;
    padding: 0 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-sidebar);
    color: var(--text-primary);
    font-size: 12.5px;
    outline: none;
    min-width: 0;
  }

  .path-input:focus {
    border-color: var(--accent-primary);
    background: var(--bg-canvas);
  }

  .icon-action {
    width: 34px;
    height: 34px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-sidebar);
    color: var(--text-primary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
  }

  .mini-confirm {
    height: 34px;
    padding: 0 12px;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--accent-primary);
    color: var(--accent-text);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    flex-shrink: 0;
  }

  .err-box {
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--diff-del-bg);
    color: var(--diff-del-text);
    font-size: 12px;
  }

  .dir-list {
    flex: 1;
    min-height: 160px;
    max-height: 260px;
    overflow-y: auto;
    border: 1px solid var(--border-hairline);
    border-radius: var(--radius-md);
    background: var(--bg-sidebar);
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .dir-item {
    height: 36px;
    padding: 0 10px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-primary);
    font-size: 13.5px;
    display: flex;
    align-items: center;
    gap: 9px;
    cursor: pointer;
    text-align: left;
    flex-shrink: 0;
  }

  .dir-item:hover,
  .dir-item:active {
    background: var(--bg-active);
    color: var(--accent-primary);
  }

  .dir-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty-hint {
    padding: 32px 14px;
    text-align: center;
    font-size: 12.5px;
    color: var(--text-tertiary);
    line-height: 1.5;
  }

  .sheet-footer {
    padding: 10px 16px 16px;
    flex-shrink: 0;
  }

  .primary-select-btn {
    width: 100%;
    height: 38px;
    border: none;
    border-radius: var(--radius-pill);
    background: var(--accent-primary);
    color: var(--accent-text);
    font-size: 14px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    cursor: pointer;
  }
</style>
