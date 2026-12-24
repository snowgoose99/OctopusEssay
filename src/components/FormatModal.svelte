<!-- src/components/FormatModal.svelte -->
<script lang="ts">
  import { SlidersHorizontal, X, Sparkles } from 'lucide-svelte';
  import {
    formatNovelText,
    type FormatOptions,
  } from '../lib/formatter/formatNovelText';

  interface Props {
    open: boolean;
    content: string;
    options: FormatOptions;
    previewIndent: boolean;
    onUpdateOptions: (next: FormatOptions) => void;
    onUpdatePreviewIndent: (val: boolean) => void;
    onApplyFormat: () => void;
    onClose: () => void;
  }

  let {
    open,
    content,
    options,
    previewIndent,
    onUpdateOptions,
    onUpdatePreviewIndent,
    onApplyFormat,
    onClose,
  }: Props = $props();

  let previewResult = $derived.by(() => {
    if (!open || !content) {
      return { changes: [], stats: { removedSpaces: 0, mergedBlankLines: 0, convertedPunctuation: 0 } };
    }
    return formatNovelText(content, options);
  });

  function toggleOption(key: keyof FormatOptions) {
    onUpdateOptions({
      ...options,
      [key]: !options[key],
    });
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="modal-backdrop" onclick={onClose}>
    <div class="format-sheet" onclick={(e) => e.stopPropagation()}>
      <header class="sheet-header">
        <div class="title-row">
          <SlidersHorizontal size={17} strokeWidth={1.6} />
          <span>排版规则设置与变更预览</span>
        </div>
        <button class="close-btn" onclick={onClose}>
          <X size={17} strokeWidth={1.6} />
        </button>
      </header>

      <div class="sheet-body">
        <div class="rules-card">
          <label class="rule-row">
            <div class="rule-info">
              <span class="rule-title">编辑与预览首行缩进 2 字符（2em）</span>
              <span class="rule-desc">写作区与阅读视图自动段首缩进两字，不污染 Markdown 源文件</span>
            </div>
            <input
              type="checkbox"
              checked={previewIndent}
              onchange={(e) => onUpdatePreviewIndent(e.currentTarget.checked)}
            />
          </label>

          <label class="rule-row">
            <div class="rule-info">
              <span class="rule-title">半角标点智能转全角</span>
              <span class="rule-desc">直引号成对转“”‘’、省略号转……、破折号转——</span>
            </div>
            <input
              type="checkbox"
              checked={options.convertPunctuation}
              onchange={() => toggleOption('convertPunctuation')}
            />
          </label>

          <label class="rule-row">
            <div class="rule-info">
              <span class="rule-title">中英文与数字间自动留白</span>
              <span class="rule-desc">汉字与英文字母、阿拉伯数字之间自动补 1 个半角空格</span>
            </div>
            <input
              type="checkbox"
              checked={options.addCjkLatinSpacing}
              onchange={() => toggleOption('addCjkLatinSpacing')}
            />
          </label>

          <label class="rule-row">
            <div class="rule-info">
              <span class="rule-title">清理汉字间误触空格与段首尾空格</span>
              <span class="rule-desc">删除段首手打空格、行尾残留空格与汉字间多余空格</span>
            </div>
            <input
              type="checkbox"
              checked={options.removeCjkInnerSpaces}
              onchange={() => {
                const nextVal = !options.removeCjkInnerSpaces;
                onUpdateOptions({
                  ...options,
                  removeCjkInnerSpaces: nextVal,
                  removeLeadingIndent: nextVal,
                  trimTrailingSpaces: nextVal,
                });
              }}
            />
          </label>

          <label class="rule-row">
            <div class="rule-info">
              <span class="rule-title">清除正文段间多余空行（紧排模式）</span>
              <span class="rule-desc">单回车分段时，自动检测并清除正文段落间误敲出的空行（保留标题与分割线空行）</span>
            </div>
            <input
              type="checkbox"
              checked={Boolean(options.removeParagraphBlankLines)}
              onchange={() => toggleOption('removeParagraphBlankLines')}
            />
          </label>

          <label class="rule-row">
            <div class="rule-info">
              <span class="rule-title">规范连续空行与标题间距</span>
              <span class="rule-desc">连续多空行合并为 1 行，标题上下自动保留空行</span>
            </div>
            <input
              type="checkbox"
              checked={options.collapseBlankLines}
              onchange={() => {
                const nextVal = !options.collapseBlankLines;
                onUpdateOptions({
                  ...options,
                  collapseBlankLines: nextVal,
                  ensureHeadingBlankLine: nextVal,
                });
              }}
            />
          </label>

          <label class="rule-row">
            <div class="rule-info">
              <span class="rule-title">简体转繁体字</span>
              <span class="rule-desc">将常见简体字转换为繁体中文排印</span>
            </div>
            <input
              type="checkbox"
              checked={Boolean(options.convertToTraditional)}
              onchange={() => toggleOption('convertToTraditional')}
            />
          </label>

          <label class="rule-row">
            <div class="rule-info">
              <span class="rule-title">源文件写入全角空格硬缩进（慎开）</span>
              <span class="rule-desc">默认关闭；建议仅用“发布格式”复制，保持源文件纯净</span>
            </div>
            <input
              type="checkbox"
              checked={Boolean(options.hardIndentInSource)}
              onchange={() => toggleOption('hardIndentInSource')}
            />
          </label>
        </div>

        <div class="diff-section">
          <div class="diff-header">
            <span>当前文稿变更预览</span>
            <span class="diff-stats">
              共 {previewResult.changes.length} 处调整（标点 {previewResult.stats.convertedPunctuation} · 空格 {previewResult.stats.removedSpaces} · 空行 {previewResult.stats.mergedBlankLines}）
            </span>
          </div>

          <div class="diff-list">
            {#if !content.trim()}
              <div class="diff-empty">当前文稿为空</div>
            {:else if previewResult.changes.length === 0}
              <div class="diff-empty">当前文稿已完全符合所选排版规范</div>
            {:else}
              {#each previewResult.changes.slice(0, 25) as ch, idx (`${ch.line}-${idx}`)}
                <div class="diff-item">
                  <span class="diff-line">第 {ch.line} 行</span>
                  {#if ch.before}
                    <div class="diff-del">- {ch.before}</div>
                  {/if}
                  <div class="diff-add">+ {ch.after}</div>
                </div>
              {/each}
            {/if}
          </div>
        </div>
      </div>

      <footer class="sheet-footer">
        <button
          class="apply-btn"
          disabled={previewResult.changes.length === 0}
          onclick={() => {
            onApplyFormat();
            onClose();
          }}
        >
          <Sparkles size={15} strokeWidth={1.7} />
          <span>
            {previewResult.changes.length > 0
              ? `立即整理当前文稿（${previewResult.changes.length} 处）`
              : '排版已规范'}
          </span>
        </button>
      </footer>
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
    z-index: 62;
  }

  .format-sheet {
    width: min(540px, 94vw);
    max-height: 86vh;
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
    padding: 14px 18px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    flex: 1;
  }

  .rules-card {
    border: 1px solid var(--border-hairline);
    border-radius: var(--radius-md);
    background: var(--bg-sidebar);
    padding: 4px 12px;
    display: flex;
    flex-direction: column;
  }

  .rule-row {
    padding: 10px 0;
    border-bottom: 1px solid var(--border-hairline);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: pointer;
  }

  .rule-row:last-child {
    border-bottom: none;
  }

  .rule-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rule-title {
    font-size: 13.5px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .rule-desc {
    font-size: 11.5px;
    color: var(--text-tertiary);
  }

  .diff-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .diff-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-secondary);
    flex-wrap: wrap;
  }

  .diff-stats {
    font-size: 11.5px;
    font-weight: 400;
    color: var(--text-tertiary);
  }

  .diff-list {
    max-height: 160px;
    overflow-y: auto;
    border: 1px solid var(--border-hairline);
    border-radius: var(--radius-md);
    background: var(--bg-sidebar);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .diff-empty {
    padding: 20px 10px;
    text-align: center;
    font-size: 12.5px;
    color: var(--text-tertiary);
  }

  .diff-item {
    font-size: 12px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .diff-line {
    font-size: 11px;
    color: var(--text-tertiary);
  }

  .diff-del {
    padding: 3px 6px;
    border-radius: 4px;
    background: var(--diff-del-bg);
    color: var(--diff-del-text);
    word-break: break-all;
  }

  .diff-add {
    padding: 3px 6px;
    border-radius: 4px;
    background: var(--diff-add-bg);
    color: var(--diff-add-text);
    word-break: break-all;
  }

  .sheet-footer {
    padding: 10px 18px 16px;
    flex-shrink: 0;
  }

  .apply-btn {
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

  .apply-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
</style>
