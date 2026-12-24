<!-- src/components/SearchModal.svelte -->
<script lang="ts">
  import { Search, FileText, X } from 'lucide-svelte';
  import {
    searchWorkspaceInMemory,
    type FileSearchGroup,
    type SearchableFile,
  } from '../lib/search/fullTextSearch';

  interface Props {
    open: boolean;
    files: SearchableFile[];
    activeFilePath: string;
    activeContent: string;
    onClose: () => void;
    onSelectResult: (filePath: string, line?: number) => void;
  }

  let {
    open,
    files,
    activeFilePath,
    activeContent,
    onClose,
    onSelectResult,
  }: Props = $props();

  let query = $state('');
  let results = $state<FileSearchGroup[]>([]);
  let searching = $state(false);
  let debounceTimer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    if (!open) {
      query = '';
      results = [];
      return;
    }
  });

  function handleInput(val: string) {
    query = val;
    if (debounceTimer) clearTimeout(debounceTimer);
    if (!val.trim()) {
      results = [];
      return;
    }

    searching = true;
    debounceTimer = setTimeout(async () => {
      results = await searchWorkspaceInMemory(
        files,
        val,
        activeFilePath ? { path: activeFilePath, content: activeContent } : undefined
      );
      searching = false;
    }, 120);
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="modal-backdrop" onclick={onClose}>
    <div class="spotlight-card" onclick={(e) => e.stopPropagation()}>
      <div class="search-bar">
        <Search size={18} strokeWidth={1.6} class="search-icon" />
        <input
          type="text"
          class="spotlight-input"
          placeholder="搜索全部短篇标题或正文关键词…"
          value={query}
          oninput={(e) => handleInput(e.currentTarget.value)}
          onkeydown={(e) => e.key === 'Escape' && onClose()}
          autofocus
        />
        {#if query}
          <button class="clear-btn" onclick={() => handleInput('')}>
            <X size={15} strokeWidth={1.6} />
          </button>
        {/if}
      </div>

      <div class="results-body">
        {#if !query.trim()}
          <div class="hint-text">输入关键词即时检索当前项目下的所有 Markdown 文稿</div>
        {:else if searching}
          <div class="hint-text">正在检索…</div>
        {:else if results.length === 0}
          <div class="hint-text">未找到包含 “{query}” 的内容</div>
        {:else}
          {#each results as group (group.filePath)}
            <div class="result-group">
              <button
                class="group-header"
                onclick={() => {
                  onSelectResult(group.filePath);
                  onClose();
                }}
              >
                <FileText size={14} strokeWidth={1.6} />
                <span class="group-title">{group.fileName.replace(/\.md$/i, '')}</span>
                <span class="match-badge">{group.matches.length} 处匹配</span>
              </button>

              {#each group.matches as item, idx (`${group.filePath}-${item.line}-${idx}`)}
                <button
                  class="match-row"
                  onclick={() => {
                    onSelectResult(group.filePath, item.line);
                    onClose();
                  }}
                >
                  <span class="line-num">第 {item.line} 行</span>
                  <span class="snippet">
                    {item.before}<mark>{item.matched}</mark>{item.after}
                  </span>
                </button>
              {/each}
            </div>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.25);
    backdrop-filter: blur(4px);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 11vh;
    z-index: 60;
  }

  .spotlight-card {
    width: min(620px, 92vw);
    max-height: 70vh;
    background: var(--bg-elevated);
    backdrop-filter: var(--blur-glass);
    -webkit-backdrop-filter: var(--blur-glass);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-popover);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .search-bar {
    height: 52px;
    padding: 0 16px;
    display: flex;
    align-items: center;
    gap: 10px;
    border-bottom: 1px solid var(--border-hairline);
    color: var(--text-tertiary);
  }

  .spotlight-input {
    flex: 1;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 15.5px;
    outline: none;
  }

  .clear-btn {
    width: 24px;
    height: 24px;
    border: none;
    border-radius: var(--radius-pill);
    background: var(--bg-hover);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .results-body {
    flex: 1;
    overflow-y: auto;
    padding: 10px;
  }

  .hint-text {
    padding: 36px 16px;
    text-align: center;
    font-size: 13.5px;
    color: var(--text-tertiary);
  }

  .result-group {
    margin-bottom: 12px;
  }

  .group-header {
    width: 100%;
    padding: 6px 10px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-primary);
    font-size: 13.5px;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    text-align: left;
  }

  .group-header:hover {
    background: var(--bg-hover);
  }

  .group-title {
    flex: 1;
  }

  .match-badge {
    font-size: 11.5px;
    font-weight: 400;
    color: var(--text-tertiary);
  }

  .match-row {
    width: 100%;
    padding: 7px 12px 7px 28px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-secondary);
    font-size: 13px;
    display: flex;
    align-items: baseline;
    gap: 10px;
    cursor: pointer;
    text-align: left;
  }

  .match-row:hover {
    background: var(--bg-active);
    color: var(--text-primary);
  }

  .line-num {
    font-size: 11.5px;
    color: var(--text-tertiary);
    flex-shrink: 0;
  }

  .snippet {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  mark {
    background: var(--bg-active);
    color: var(--accent-primary);
    font-weight: 600;
    padding: 0 2px;
    border-radius: 3px;
  }
</style>
