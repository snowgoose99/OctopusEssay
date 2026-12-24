<!-- src/components/SnapshotModal.svelte -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { History, RotateCcw, X, Clock } from 'lucide-svelte';

  export interface SnapshotEntry {
    id: string;
    fileName: string;
    path: string;
    createdAt: number;
    charCount: number;
    preview: string;
  }

  interface Props {
    open: boolean;
    workspaceDir: string;
    activeFileName: string;
    currentContent: string;
    onClose: () => void;
    onRestore: (snapshotText: string) => void;
  }

  let {
    open,
    workspaceDir,
    activeFileName,
    currentContent,
    onClose,
    onRestore,
  }: Props = $props();

  let snapshots = $state<SnapshotEntry[]>([]);
  let selected = $state<SnapshotEntry | null>(null);
  let selectedContent = $state('');
  let loading = $state(false);

  $effect(() => {
    if (open && workspaceDir && activeFileName) {
      loadSnapshots();
    }
  });

  async function loadSnapshots() {
    loading = true;
    try {
      snapshots = await invoke<SnapshotEntry[]>('list_snapshots', {
        dirPath: workspaceDir,
        fileName: activeFileName,
      });
      if (snapshots.length > 0) {
        await selectSnapshot(snapshots[0]);
      } else {
        selected = null;
        selectedContent = '';
      }
    } finally {
      loading = false;
    }
  }

  async function selectSnapshot(snap: SnapshotEntry) {
    selected = snap;
    selectedContent = await invoke<string>('read_novel_file', {
      filePath: snap.path,
    });
  }

  function formatTime(unixSecs: number): string {
    if (!unixSecs) return '未知时间';
    const d = new Date(unixSecs * 1000);
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
  }

  async function handleRestore() {
    if (!selected || !selectedContent) return;
    await invoke('create_snapshot', {
      dirPath: workspaceDir,
      fileName: activeFileName,
      content: currentContent,
    });
    onRestore(selectedContent);
    onClose();
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="modal-backdrop" onclick={onClose}>
    <div class="snapshot-dialog" onclick={(e) => e.stopPropagation()}>
      <header class="dialog-header">
        <div class="title-wrap">
          <History size={17} strokeWidth={1.6} />
          <span>历史版本快照 · {activeFileName.replace(/\.md$/i, '')}</span>
        </div>
        <button class="icon-close" onclick={onClose}>
          <X size={17} strokeWidth={1.6} />
        </button>
      </header>

      <div class="dialog-body">
        <aside class="snap-list">
          {#if loading}
            <div class="empty-msg">加载快照中…</div>
          {:else if snapshots.length === 0}
            <div class="empty-msg">暂无历史快照<br />每次一键排版或手动保存时会自动创建</div>
          {:else}
            {#each snapshots as snap (snap.id)}
              <button
                class="snap-item"
                class:active={selected?.id === snap.id}
                onclick={() => selectSnapshot(snap)}
              >
                <div class="snap-time">
                  <Clock size={12} strokeWidth={1.6} />
                  <span>{formatTime(snap.createdAt)}</span>
                </div>
                <div class="snap-meta">{snap.charCount} 字</div>
                <div class="snap-excerpt">{snap.preview || '（空白内容）'}</div>
              </button>
            {/each}
          {/if}
        </aside>

        <section class="snap-preview">
          {#if selected}
            <div class="preview-toolbar">
              <span class="preview-label">快照内容预览（只读）</span>
              <button class="restore-btn" onclick={handleRestore}>
                <RotateCcw size={14} strokeWidth={1.7} />
                <span>恢复到此版本</span>
              </button>
            </div>
            <pre class="preview-text">{selectedContent}</pre>
          {:else}
            <div class="empty-msg">选择快照查看完整内容</div>
          {/if}
        </section>
      </div>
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
    z-index: 60;
  }

  .snapshot-dialog {
    width: min(860px, 94vw);
    height: min(600px, 84vh);
    background: var(--bg-canvas);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-popover);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .dialog-header {
    height: 48px;
    padding: 0 16px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--bg-elevated);
    border-bottom: 1px solid var(--border-hairline);
    flex-shrink: 0;
  }

  .title-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .icon-close {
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
    flex-shrink: 0;
  }

  .dialog-body {
    flex: 1;
    display: flex;
    min-height: 0;
  }

  .snap-list {
    width: 250px;
    background: var(--bg-sidebar);
    border-right: 1px solid var(--border-hairline);
    overflow-y: auto;
    padding: 10px 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex-shrink: 0;
  }

  .snap-item {
    border: none;
    border-radius: var(--radius-sm);
    padding: 10px 12px;
    background: transparent;
    text-align: left;
    cursor: pointer;
    transition: background var(--duration-fast) var(--ease-apple);
    flex-shrink: 0;
  }

  .snap-item:hover {
    background: var(--bg-hover);
  }

  .snap-item.active {
    background: var(--bg-active);
  }

  .snap-time {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .snap-meta {
    font-size: 11.5px;
    color: var(--accent-primary);
    margin: 3px 0;
  }

  .snap-excerpt {
    font-size: 12px;
    color: var(--text-tertiary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .snap-preview {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .preview-toolbar {
    height: 44px;
    padding: 0 16px;
    border-bottom: 1px solid var(--border-hairline);
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-shrink: 0;
  }

  .preview-label {
    font-size: 12.5px;
    color: var(--text-tertiary);
  }

  .restore-btn {
    height: 30px;
    padding: 0 14px;
    border: none;
    border-radius: var(--radius-pill);
    background: var(--accent-primary);
    color: var(--accent-text);
    font-size: 12.5px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
  }

  .preview-text {
    flex: 1;
    margin: 0;
    padding: 18px 20px;
    overflow-y: auto;
    white-space: pre-wrap;
    word-break: break-word;
    font-family: var(--font-novel-sans);
    font-size: 14.5px;
    line-height: 1.8;
    color: var(--text-primary);
  }

  .empty-msg {
    padding: 32px 16px;
    text-align: center;
    font-size: 13px;
    line-height: 1.6;
    color: var(--text-tertiary);
  }

  @media (max-width: 640px) {
    .dialog-body {
      flex-direction: column;
    }

    .snap-list {
      width: 100%;
      max-height: 34vh;
      border-right: none;
      border-bottom: 1px solid var(--border-hairline);
      box-sizing: border-box;
    }
  }
</style>
