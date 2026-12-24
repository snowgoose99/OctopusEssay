<!-- src/components/TrashModal.svelte -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { Trash2, RotateCcw, X, Clock } from 'lucide-svelte';

  export interface TrashFileEntry {
    id: string;
    originalName: string;
    path: string;
    deletedAt: number;
    charCount: number;
    preview: string;
  }

  interface RestoredNovelEntry {
    name: string;
    path: string;
    updatedAt: number;
  }

  interface Props {
    open: boolean;
    workspaceDir: string;
    onClose: () => void;
    onRestored: (file: RestoredNovelEntry) => void;
    onChanged: (remainingCount: number, message?: string) => void;
  }

  let { open, workspaceDir, onClose, onRestored, onChanged }: Props = $props();

  let items = $state<TrashFileEntry[]>([]);
  let loading = $state(false);
  let confirmingEmpty = $state(false);
  let confirmingDeleteId = $state<string | null>(null);

  $effect(() => {
    if (open && workspaceDir) {
      confirmingEmpty = false;
      confirmingDeleteId = null;
      loadTrash();
    }
  });

  async function loadTrash() {
    loading = true;
    try {
      items = await invoke<TrashFileEntry[]>('list_trash_files', {
        dirPath: workspaceDir,
      });
      onChanged(items.length);
    } finally {
      loading = false;
    }
  }

  function formatTime(unixSecs: number): string {
    if (!unixSecs) return '未知时间';
    const d = new Date(unixSecs * 1000);
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${d.getMonth() + 1}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  async function handleRestore(item: TrashFileEntry) {
    try {
      const restored = await invoke<RestoredNovelEntry>('restore_trash_file', {
        dirPath: workspaceDir,
        trashPath: item.path,
      });
      items = items.filter((t) => t.id !== item.id);
      onRestored(restored);
      onChanged(items.length, `已恢复《${restored.name.replace(/\.md$/i, '')}》`);
    } catch (err) {
      onChanged(items.length, `恢复失败：${err}`);
    }
  }

  async function handlePermanentDelete(item: TrashFileEntry) {
    if (confirmingDeleteId !== item.id) {
      confirmingDeleteId = item.id;
      return;
    }
    confirmingDeleteId = null;
    try {
      await invoke('permanently_delete_trash_file', { trashPath: item.path });
      items = items.filter((t) => t.id !== item.id);
      onChanged(items.length, `已彻底删除《${item.originalName.replace(/\.md$/i, '')}》`);
    } catch (err) {
      onChanged(items.length, `删除失败：${err}`);
    }
  }

  async function handleEmptyTrash() {
    if (items.length === 0) return;
    if (!confirmingEmpty) {
      confirmingEmpty = true;
      return;
    }
    confirmingEmpty = false;
    try {
      const removed = await invoke<number>('empty_trash', { dirPath: workspaceDir });
      items = [];
      onChanged(0, `已清空废纸篓（共清除 ${removed} 篇）`);
    } catch (err) {
      onChanged(items.length, `清空失败：${err}`);
    }
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="modal-backdrop" onclick={onClose}>
    <div class="trash-sheet" onclick={(e) => e.stopPropagation()}>
      <header class="sheet-header">
        <div class="title-row">
          <Trash2 size={17} strokeWidth={1.6} />
          <span>废纸篓（{items.length}）</span>
        </div>
        <button class="close-btn" onclick={onClose}>
          <X size={17} strokeWidth={1.6} />
        </button>
      </header>

      <div class="sheet-body">
        {#if loading}
          <div class="empty-msg">加载废纸篓中…</div>
        {:else if items.length === 0}
          <div class="empty-msg">废纸篓是空的<br />删除的短篇会先移到这里，方便随时找回</div>
        {:else}
          <div class="trash-list">
            {#each items as item (item.id)}
              <div class="trash-card">
                <div class="card-top">
                  <span class="card-title">{item.originalName.replace(/\.md$/i, '')}</span>
                  <span class="card-time">
                    <Clock size={11} strokeWidth={1.6} />
                    {formatTime(item.deletedAt)} · {item.charCount} 字
                  </span>
                </div>

                {#if item.preview}
                  <div class="card-excerpt">{item.preview}</div>
                {/if}

                <div class="card-actions">
                  <button class="act-btn restore" onclick={() => handleRestore(item)}>
                    <RotateCcw size={13} strokeWidth={1.8} />
                    <span>恢复</span>
                  </button>

                  <button
                    class="act-btn danger"
                    class:confirming={confirmingDeleteId === item.id}
                    onclick={() => handlePermanentDelete(item)}
                  >
                    <Trash2 size={13} strokeWidth={1.7} />
                    <span>{confirmingDeleteId === item.id ? '确认彻底删除' : '彻底删除'}</span>
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>

      {#if items.length > 0}
        <footer class="sheet-footer">
          <button
            class="empty-btn"
            class:confirming={confirmingEmpty}
            onclick={handleEmptyTrash}
          >
            <Trash2 size={15} strokeWidth={1.7} />
            <span>{confirmingEmpty ? '再次点击确认清空废纸篓' : '清空废纸篓'}</span>
          </button>
        </footer>
      {/if}
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.3);
    backdrop-filter: blur(4px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 64;
  }

  .trash-sheet {
    width: min(460px, 94vw);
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
    flex: 1;
    overflow-y: auto;
    padding: 14px 16px;
  }

  .empty-msg {
    padding: 44px 16px;
    text-align: center;
    font-size: 13px;
    line-height: 1.65;
    color: var(--text-tertiary);
  }

  .trash-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .trash-card {
    padding: 12px 14px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-hairline);
    background: var(--bg-sidebar);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .card-top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }

  .card-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .card-time {
    font-size: 11.5px;
    color: var(--text-tertiary);
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .card-excerpt {
    font-size: 12.5px;
    color: var(--text-secondary);
    line-height: 1.45;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .card-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
  }

  .act-btn {
    height: 28px;
    padding: 0 11px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-canvas);
    font-size: 12px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
  }

  .act-btn.restore {
    color: var(--accent-primary);
    border-color: var(--accent-primary);
    background: var(--bg-active);
  }

  .act-btn.danger {
    color: var(--text-secondary);
  }

  .act-btn.danger.confirming {
    color: #ffffff;
    background: #ff3b30;
    border-color: #ff3b30;
  }

  .sheet-footer {
    padding: 10px 16px 16px;
    border-top: 1px solid var(--border-hairline);
    flex-shrink: 0;
  }

  .empty-btn {
    width: 100%;
    height: 36px;
    border-radius: var(--radius-pill);
    border: 1px solid rgba(255, 59, 48, 0.35);
    background: rgba(255, 59, 48, 0.08);
    color: #ff3b30;
    font-size: 13.5px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    cursor: pointer;
  }

  .empty-btn.confirming {
    background: #ff3b30;
    color: #ffffff;
    border-color: #ff3b30;
  }
</style>
