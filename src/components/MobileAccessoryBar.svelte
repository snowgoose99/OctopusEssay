<!-- src/components/MobileAccessoryBar.svelte -->
<script lang="ts">
  import { Sparkles, Undo2, Redo2 } from 'lucide-svelte';

  interface Props {
    visible: boolean;
    onInsertQuotes: () => void;
    onInsertParens: () => void;
    onInsertDash: () => void;
    onInsertEllipsis: () => void;
    onInsertExclamation: () => void;
    onInsertQuestion: () => void;
    onFormat: () => void;
    onUndo: () => void;
    onRedo: () => void;
  }

  let {
    visible,
    onInsertQuotes,
    onInsertParens,
    onInsertDash,
    onInsertEllipsis,
    onInsertExclamation,
    onInsertQuestion,
    onFormat,
    onUndo,
    onRedo,
  }: Props = $props();

  function handleTap(e: PointerEvent, action: () => void) {
    // 阻止按钮抢夺焦点，保持软键盘不收起
    e.preventDefault();
    e.stopPropagation();
    action();
  }
</script>

{#if visible}
  <div class="keyboard-toolbar" role="toolbar" aria-label="写作快捷工具栏">
    <div class="toolbar-scroll">
      <button
        type="button"
        class="tool-btn icon"
        onpointerdown={(e) => handleTap(e, onUndo)}
        title="撤销"
        aria-label="撤销"
      >
        <Undo2 size={17} strokeWidth={1.7} />
      </button>

      <button
        type="button"
        class="tool-btn icon"
        onpointerdown={(e) => handleTap(e, onRedo)}
        title="重做"
        aria-label="重做"
      >
        <Redo2 size={17} strokeWidth={1.7} />
      </button>

      <button
        type="button"
        class="tool-btn symbol"
        onpointerdown={(e) => handleTap(e, onInsertQuotes)}
        title="插入中文引号"
      >
        “”
      </button>

      <button
        type="button"
        class="tool-btn symbol"
        onpointerdown={(e) => handleTap(e, onInsertParens)}
        title="插入中文括号"
      >
        （）
      </button>

      <button
        type="button"
        class="tool-btn symbol"
        onpointerdown={(e) => handleTap(e, onInsertDash)}
        title="插入破折号"
      >
        ——
      </button>

      <button
        type="button"
        class="tool-btn symbol"
        onpointerdown={(e) => handleTap(e, onInsertEllipsis)}
        title="插入省略号"
      >
        ……
      </button>

      <button
        type="button"
        class="tool-btn symbol"
        onpointerdown={(e) => handleTap(e, onInsertExclamation)}
        title="插入中文感叹号"
      >
        ！
      </button>

      <button
        type="button"
        class="tool-btn symbol"
        onpointerdown={(e) => handleTap(e, onInsertQuestion)}
        title="插入中文问号"
      >
        ？
      </button>

      <button
        type="button"
        class="tool-btn format-icon"
        onpointerdown={(e) => handleTap(e, onFormat)}
        title="一键排版"
        aria-label="一键排版"
      >
        <Sparkles size={16} strokeWidth={1.8} />
      </button>
    </div>
  </div>
{/if}

<style>
  .keyboard-toolbar {
    flex-shrink: 0;
    width: 100%;
    background: var(--bg-canvas);
    border-top: 1px solid var(--border-hairline);
    padding-bottom: env(safe-area-inset-bottom, 0px);
    user-select: none;
    -webkit-tap-highlight-color: transparent;
    z-index: 30;
  }

  .toolbar-scroll {
    height: 44px;
    padding: 0 4px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0;
    overflow-x: hidden;
  }

  .tool-btn {
    flex: 1 1 0;
    min-width: 0;
    height: 34px;
    padding: 0;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--text-primary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background 0.12s ease, transform 0.1s ease;
  }

  .tool-btn:active {
    background: var(--bg-active);
    color: var(--accent-primary);
    transform: scale(0.94);
  }

  .tool-btn.icon {
    color: var(--text-secondary);
  }

  .tool-btn.symbol {
    font-size: 14.5px;
    font-weight: 600;
    font-family: var(--font-novel-sans);
    letter-spacing: -0.02em;
    color: var(--text-primary);
  }

  .tool-btn.format-icon {
    flex: 0 0 36px;
    height: 32px;
    margin-left: 2px;
    border-radius: 10px;
    background: var(--bg-active);
    color: var(--accent-primary);
  }

  .tool-btn.format-icon:active {
    background: var(--accent-primary);
    color: var(--accent-text);
  }

  @media (min-width: 769px) and (pointer: fine) {
    .keyboard-toolbar {
      display: none;
    }
  }
</style>
