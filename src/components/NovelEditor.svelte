<!-- src/components/NovelEditor.svelte -->
<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { Compartment, EditorState, RangeSetBuilder } from '@codemirror/state';
  import {
    Decoration,
    type DecorationSet,
    EditorView,
    ViewPlugin,
    type ViewUpdate,
    keymap,
    placeholder,
  } from '@codemirror/view';
  import { defaultKeymap, history, historyKeymap, undo, redo } from '@codemirror/commands';
  import { markdown } from '@codemirror/lang-markdown';

  interface Props {
    fileKey: string;
    content: string;
    fontFamily: 'sans' | 'serif';
    firstLineIndent?: boolean;
    onchange: (value: string) => void;
    onSelectionChange?: (selectedText: string) => void;
  }

  let {
    fileKey,
    content,
    fontFamily,
    firstLineIndent = true,
    onchange,
    onSelectionChange,
  }: Props = $props();

  let editorContainer: HTMLDivElement;
  let view: EditorView | null = null;
  let currentFileKey = '';
  const indentCompartment = new Compartment();

  interface EditorPositionState {
    scrollTop: number;
    anchor: number;
    head: number;
    updatedAt: number;
  }

  const POSITION_STORAGE_KEY = 'nw_editor_positions_v1';
  const positionCache = new Map<string, EditorPositionState>();
  let isRestoringPosition = false;
  let savePosTimer: ReturnType<typeof setTimeout> | null = null;
  let restoreTimers: ReturnType<typeof setTimeout>[] = [];
  let caretScrollRaf: number | null = null;
  let lastViewportHeight = typeof window !== 'undefined' ? (window.visualViewport?.height ?? window.innerHeight) : 0;

  function loadAllPositions(): Record<string, EditorPositionState> {
    try {
      const raw = localStorage.getItem(POSITION_STORAGE_KEY);
      if (!raw) return {};
      const parsed = JSON.parse(raw);
      return parsed && typeof parsed === 'object' ? parsed : {};
    } catch {
      return {};
    }
  }

  function getSavedPosition(key: string): EditorPositionState | null {
    if (!key) return null;
    const cached = positionCache.get(key);
    if (cached) return cached;
    const all = loadAllPositions();
    const hit = all[key];
    if (hit && typeof hit.scrollTop === 'number') {
      positionCache.set(key, hit);
      return hit;
    }
    return null;
  }

  function persistPositionToStorage(key: string, pos: EditorPositionState) {
    if (!key) return;
    positionCache.set(key, pos);
    try {
      const all = loadAllPositions();
      all[key] = pos;
      // 最多保留最近 40 篇文章的位置记录，避免膨胀
      const entries = Object.entries(all);
      if (entries.length > 40) {
        entries.sort((a, b) => (b[1]?.updatedAt ?? 0) - (a[1]?.updatedAt ?? 0));
        const trimmed = Object.fromEntries(entries.slice(0, 40));
        localStorage.setItem(POSITION_STORAGE_KEY, JSON.stringify(trimmed));
      } else {
        localStorage.setItem(POSITION_STORAGE_KEY, JSON.stringify(all));
      }
    } catch {
      // ignore localStorage quota errors
    }
  }

  function capturePosition(immediate = false, fromBackgroundEvent = false) {
    if (!view || !currentFileKey || isRestoringPosition) return;
    const scrollTop = Math.max(0, Math.round(view.scrollDOM.scrollTop));
    const { anchor, head } = view.state.selection.main;
    const prev = getSavedPosition(currentFileKey);

    // 防护：Android 切后台瞬间系统可能先重置 scrollTop 为 0，避免用 0 覆盖有效位置
    if (fromBackgroundEvent && scrollTop === 0 && prev && prev.scrollTop > 20) {
      persistPositionToStorage(currentFileKey, {
        ...prev,
        anchor: anchor > 0 ? anchor : prev.anchor,
        head: head > 0 ? head : prev.head,
        updatedAt: Date.now(),
      });
      return;
    }

    const nextPos: EditorPositionState = {
      scrollTop,
      anchor,
      head,
      updatedAt: Date.now(),
    };
    positionCache.set(currentFileKey, nextPos);

    if (immediate) {
      if (savePosTimer) {
        clearTimeout(savePosTimer);
        savePosTimer = null;
      }
      persistPositionToStorage(currentFileKey, nextPos);
    } else {
      if (savePosTimer) clearTimeout(savePosTimer);
      const keySnapshot = currentFileKey;
      savePosTimer = setTimeout(() => {
        persistPositionToStorage(keySnapshot, nextPos);
      }, 180);
    }
  }

  function clearRestoreTimers() {
    for (const t of restoreTimers) clearTimeout(t);
    restoreTimers = [];
  }

  function getBottomComfortMargin(scrollerHeight: number): number {
    const isMobile = typeof window !== 'undefined' && window.innerWidth <= 768;
    if (isMobile) {
      return Math.max(52, Math.min(76, Math.round(scrollerHeight * 0.17)));
    }
    return Math.max(72, Math.min(120, Math.round(scrollerHeight * 0.18)));
  }

  function keepCaretInComfortZone(smooth = true) {
    if (!view) return;
    const scroller = view.scrollDOM;
    const scrollerRect = scroller.getBoundingClientRect();
    if (scrollerRect.height <= 0) return;

    const bottomMargin = getBottomComfortMargin(scrollerRect.height);
    const topMargin = 28;
    const safeBottom = scrollerRect.bottom - bottomMargin;
    const safeTop = scrollerRect.top + topMargin;

    const head = view.state.selection.main.head;
    const caretRect = view.coordsAtPos(head);
    if (!caretRect) {
      view.dispatch({
        effects: EditorView.scrollIntoView(head, {
          y: 'nearest',
          yMargin: bottomMargin,
        }),
      });
      return;
    }

    if (caretRect.bottom > safeBottom + 2) {
      const targetTop = scroller.scrollTop + (caretRect.bottom - safeBottom);
      scroller.scrollTo({
        top: targetTop,
        behavior: smooth ? 'smooth' : 'auto',
      });
    } else if (caretRect.top < safeTop - 2) {
      const targetTop = Math.max(0, scroller.scrollTop - (safeTop - caretRect.top));
      scroller.scrollTo({
        top: targetTop,
        behavior: smooth ? 'smooth' : 'auto',
      });
    }
  }

  function scheduleCaretFollow(smooth = true) {
    if (caretScrollRaf !== null) {
      cancelAnimationFrame(caretScrollRaf);
    }
    caretScrollRaf = requestAnimationFrame(() => {
      caretScrollRaf = null;
      keepCaretInComfortZone(smooth);
    });
  }

  function ensureCaretVisible(center = false) {
    if (!view) return;
    const head = view.state.selection.main.head;
    if (center) {
      view.dispatch({
        effects: EditorView.scrollIntoView(head, { y: 'center' }),
      });
    } else {
      keepCaretInComfortZone(false);
    }
  }

  function restorePosition(key: string, preferCaretVisible = false) {
    if (!view || !key) return;
    const saved = getSavedPosition(key);
    if (!saved) return;

    clearRestoreTimers();
    isRestoringPosition = true;

    const docLen = view.state.doc.length;
    const clampedAnchor = Math.max(0, Math.min(saved.anchor, docLen));
    const clampedHead = Math.max(0, Math.min(saved.head, docLen));

    const currentSel = view.state.selection.main;
    if (currentSel.anchor !== clampedAnchor || currentSel.head !== clampedHead) {
      view.dispatch({
        selection: { anchor: clampedAnchor, head: clampedHead },
      });
    }

    const applyScroll = () => {
      if (!view || currentFileKey !== key) return;
      const maxScroll = Math.max(0, view.scrollDOM.scrollHeight - view.scrollDOM.clientHeight);
      const targetTop = Math.min(saved.scrollTop, maxScroll);
      if (Math.abs(view.scrollDOM.scrollTop - targetTop) > 2) {
        view.scrollDOM.scrollTop = targetTop;
      }
      if (preferCaretVisible || view.hasFocus) {
        ensureCaretVisible(false);
      }
    };

    requestAnimationFrame(applyScroll);
    restoreTimers.push(setTimeout(applyScroll, 80));
    restoreTimers.push(
      setTimeout(() => {
        applyScroll();
        isRestoringPosition = false;
      }, 240)
    );
  }

  const indentLineDeco = Decoration.line({ class: 'cm-novel-indent' });

  const RE_HEADING = /^\s*#{1,6}(?:\s+|$)/;
  const RE_BLOCKQUOTE_OR_LIST = /^\s*(?:>\s?|[-*+]\s+|\d+\.\s+)/;
  const RE_HORIZONTAL_RULE = /^\s*([-*_])(?:\s*\1){2,}\s*$/;

  function buildIndentDecorations(state: EditorState): DecorationSet {
    const builder = new RangeSetBuilder<Decoration>();
    const doc = state.doc;
    let inFence = false;
    let fenceMarker = '';
    let frontMatterEnd = 0;

    // 识别顶部 YAML Front Matter
    if (doc.lines >= 2 && doc.line(1).text.trim() === '---') {
      for (let i = 2; i <= doc.lines; i++) {
        const t = doc.line(i).text.trim();
        if (t === '---' || t === '...') {
          frontMatterEnd = i;
          break;
        }
      }
    }

    for (let i = 1; i <= doc.lines; i++) {
      const line = doc.line(i);
      const text = line.text;

      if (i <= frontMatterEnd) continue;

      const fenceMatch = text.match(/^\s*(```+|~~~+)/);
      if (fenceMatch) {
        const marker = fenceMatch[1].slice(0, 3);
        if (!inFence) {
          inFence = true;
          fenceMarker = marker;
        } else if (marker === fenceMarker) {
          inFence = false;
          fenceMarker = '';
        }
        continue;
      }
      if (inFence) continue;

      const trimmed = text.trim();
      if (!trimmed) continue;
      if (RE_HEADING.test(text) || RE_BLOCKQUOTE_OR_LIST.test(text) || RE_HORIZONTAL_RULE.test(text)) {
        continue;
      }
      // 若源文件本身已存在全角硬缩进，避免叠加成 4 字符缩进
      if (/^[ \t]*　{2}/.test(text)) {
        continue;
      }

      builder.add(line.from, line.from, indentLineDeco);
    }

    return builder.finish();
  }

  const novelIndentPlugin = ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(view: EditorView) {
        this.decorations = buildIndentDecorations(view.state);
      }
      update(update: ViewUpdate) {
        if (update.docChanged) {
          this.decorations = buildIndentDecorations(update.state);
        }
      }
    },
    {
      decorations: (v) => v.decorations,
    }
  );

  const applePaperTheme = EditorView.theme({
    '&': {
      height: '100%',
      backgroundColor: 'transparent',
      color: 'var(--text-primary)',
      fontSize: 'var(--editor-font-size)',
      fontWeight: 'var(--editor-font-weight)',
    },
    '&.cm-focused': {
      outline: 'none',
    },
    '.cm-scroller': {
      overflow: 'auto',
      fontFamily: 'inherit',
      lineHeight: 'var(--editor-line-height)',
      letterSpacing: '0.02em',
    },
    '.cm-content': {
      maxWidth: 'var(--editor-max-width)',
      margin: '0 auto',
      padding: '36px 24px 40vh 24px',
      caretColor: 'var(--accent-primary)',
    },
    '.cm-line': {
      padding: '0',
    },
    '.cm-line.cm-novel-indent': {
      textIndent: '2em',
    },
    '.cm-cursor, .cm-dropCursor': {
      borderLeftColor: 'var(--accent-primary)',
      borderLeftWidth: '2px',
    },
    '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection': {
      backgroundColor: 'var(--bg-active)',
    },
    '.cm-placeholder': {
      color: 'var(--text-tertiary)',
      fontStyle: 'normal',
    },
  });

  function buildEditorState(docText: string): EditorState {
    return EditorState.create({
      doc: docText,
      extensions: [
        history(),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        markdown(),
        EditorView.lineWrapping,
        placeholder('开始写下你的故事……'),
        applePaperTheme,
        EditorView.scrollMargins.of((v) => {
          const h = v.scrollDOM.clientHeight || window.innerHeight;
          return {
            top: 28,
            bottom: getBottomComfortMargin(h),
          };
        }),
        indentCompartment.of(firstLineIndent ? novelIndentPlugin : []),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) {
            onchange(update.state.doc.toString());
            if (!isRestoringPosition && document.visibilityState === 'visible') {
              scheduleCaretFollow(true);
            }
          }
          if (update.selectionSet || update.docChanged) {
            if (onSelectionChange) {
              const { from, to } = update.state.selection.main;
              const sel = from < to ? update.state.sliceDoc(from, to) : '';
              onSelectionChange(sel);
            }
            if (!isRestoringPosition && document.visibilityState === 'visible') {
              capturePosition(false, false);
              if (update.selectionSet && update.view.hasFocus) {
                scheduleCaretFollow(true);
              }
            }
          }
          if (update.geometryChanged && update.view.hasFocus && !isRestoringPosition) {
            scheduleCaretFollow(false);
          }
        }),
      ],
    });
  }

  onMount(() => {
    currentFileKey = fileKey;
    view = new EditorView({
      state: buildEditorState(content),
      parent: editorContainer,
    });
    restorePosition(fileKey, false);

    const onScroll = () => {
      if (document.visibilityState === 'visible' && !isRestoringPosition) {
        capturePosition(false, false);
      }
    };
    view.scrollDOM.addEventListener('scroll', onScroll, { passive: true });

    const onVisibilityChange = () => {
      if (document.visibilityState === 'hidden') {
        capturePosition(true, true);
      } else if (document.visibilityState === 'visible') {
        restorePosition(currentFileKey, Boolean(view?.hasFocus));
      }
    };

    const onWindowBlur = () => {
      capturePosition(true, true);
    };

    const onWindowFocus = () => {
      restorePosition(currentFileKey, Boolean(view?.hasFocus));
    };

    const onViewportResize = () => {
      const nextHeight = window.visualViewport?.height ?? window.innerHeight;
      const shrunk = nextHeight < lastViewportHeight - 50;
      lastViewportHeight = nextHeight;

      if (shrunk && view) {
        // 虚拟键盘弹起：把光标滚动到键盘和底部快捷栏上方可见区
        requestAnimationFrame(() => ensureCaretVisible(false));
        setTimeout(() => ensureCaretVisible(false), 120);
        setTimeout(() => ensureCaretVisible(false), 260);
      }
    };

    const onEditorFocusIn = () => {
      if (!view) return;
      requestAnimationFrame(() => ensureCaretVisible(false));
      setTimeout(() => ensureCaretVisible(false), 180);
    };

    const onComposition = () => {
      if (document.visibilityState === 'visible' && !isRestoringPosition) {
        scheduleCaretFollow(true);
      }
    };

    document.addEventListener('visibilitychange', onVisibilityChange);
    window.addEventListener('pagehide', onWindowBlur);
    window.addEventListener('blur', onWindowBlur);
    window.addEventListener('focus', onWindowFocus);
    window.addEventListener('resize', onViewportResize);
    window.visualViewport?.addEventListener('resize', onViewportResize);
    editorContainer.addEventListener('focusin', onEditorFocusIn);
    view.contentDOM.addEventListener('compositionupdate', onComposition);
    view.contentDOM.addEventListener('compositionend', onComposition);

    return () => {
      clearRestoreTimers();
      if (caretScrollRaf !== null) {
        cancelAnimationFrame(caretScrollRaf);
        caretScrollRaf = null;
      }
      capturePosition(true, false);
      view?.scrollDOM.removeEventListener('scroll', onScroll);
      view?.contentDOM.removeEventListener('compositionupdate', onComposition);
      view?.contentDOM.removeEventListener('compositionend', onComposition);
      document.removeEventListener('visibilitychange', onVisibilityChange);
      window.removeEventListener('pagehide', onWindowBlur);
      window.removeEventListener('blur', onWindowBlur);
      window.removeEventListener('focus', onWindowFocus);
      window.removeEventListener('resize', onViewportResize);
      window.visualViewport?.removeEventListener('resize', onViewportResize);
      editorContainer.removeEventListener('focusin', onEditorFocusIn);
    };
  });

  onDestroy(() => {
    clearRestoreTimers();
    if (caretScrollRaf !== null) {
      cancelAnimationFrame(caretScrollRaf);
      caretScrollRaf = null;
    }
    if (savePosTimer) clearTimeout(savePosTimer);
    view?.destroy();
    view = null;
  });

  $effect(() => {
    if (view && fileKey !== currentFileKey) {
      capturePosition(true, false);
      currentFileKey = fileKey;
      view.setState(buildEditorState(content));
      restorePosition(fileKey, false);
    }
  });

  $effect(() => {
    const enabled = firstLineIndent;
    if (view) {
      view.dispatch({
        effects: indentCompartment.reconfigure(enabled ? novelIndentPlugin : []),
      });
    }
  });

  export function replaceContentWithUndo(formattedText: string) {
    if (!view) return;
    const currentDoc = view.state.doc.toString();
    if (currentDoc === formattedText) return;

    const prevScrollTop = view.scrollDOM.scrollTop;
    const prevHead = Math.min(view.state.selection.main.head, formattedText.length);

    view.dispatch({
      changes: {
        from: 0,
        to: currentDoc.length,
        insert: formattedText,
      },
      selection: { anchor: prevHead },
    });
    requestAnimationFrame(() => {
      if (view) view.scrollDOM.scrollTop = prevScrollTop;
    });
    view.focus();
  }

  export function replaceSelectionWithUndo(replacement: string) {
    if (!view) return;
    const { from, to } = view.state.selection.main;
    view.dispatch({
      changes: { from, to, insert: replacement },
      selection: { anchor: from, head: from + replacement.length },
      scrollIntoView: true,
    });
    view.focus();
  }

  export function insertAtCursorWithUndo(text: string) {
    if (!view) return;
    const { to } = view.state.selection.main;
    const prefix = to > 0 && view.state.sliceDoc(to - 1, to) !== '\n' ? '\n' : '';
    const payload = `${prefix}${text}`;
    view.dispatch({
      changes: { from: to, to, insert: payload },
      selection: { anchor: to + payload.length },
      scrollIntoView: true,
    });
    view.focus();
  }

  export function appendToEndWithUndo(text: string) {
    if (!view) return;
    const docLen = view.state.doc.length;
    const prefix = docLen > 0 ? '\n' : '';
    const payload = `${prefix}${text}`;
    view.dispatch({
      changes: { from: docLen, to: docLen, insert: payload },
      selection: { anchor: docLen + payload.length },
      scrollIntoView: true,
    });
    view.focus();
  }

  export function triggerUndo() {
    if (!view) return;
    undo(view);
    view.focus();
  }

  export function triggerRedo() {
    if (!view) return;
    redo(view);
    view.focus();
  }

  export function insertPair(openStr: string, closeStr: string) {
    if (!view) return;
    const { from, to } = view.state.selection.main;
    const selected = view.state.sliceDoc(from, to);

    if (selected.length > 0) {
      const wrapped = `${openStr}${selected}${closeStr}`;
      view.dispatch({
        changes: { from, to, insert: wrapped },
        selection: { anchor: from + wrapped.length },
        scrollIntoView: true,
      });
    } else {
      const pair = `${openStr}${closeStr}`;
      view.dispatch({
        changes: { from, to, insert: pair },
        selection: { anchor: from + openStr.length },
        scrollIntoView: true,
      });
    }
    view.focus();
  }

  export function insertText(text: string) {
    if (!view) return;
    const { from, to } = view.state.selection.main;
    view.dispatch({
      changes: { from, to, insert: text },
      selection: { anchor: from + text.length },
      scrollIntoView: true,
    });
    view.focus();
  }

  export function moveCursor(delta: number) {
    if (!view) return;
    const docLen = view.state.doc.length;
    const nextPos = Math.max(0, Math.min(docLen, view.state.selection.main.head + delta));
    view.dispatch({
      selection: { anchor: nextPos },
      scrollIntoView: true,
    });
    view.focus();
  }

  export function jumpToLine(lineNum: number) {
    if (!view) return;
    clearRestoreTimers();
    isRestoringPosition = false;
    const clampedLine = Math.max(1, Math.min(lineNum, view.state.doc.lines));
    const line = view.state.doc.line(clampedLine);
    view.dispatch({
      selection: { anchor: line.from },
      effects: EditorView.scrollIntoView(line.from, { y: 'center' }),
    });
    view.focus();
  }
</script>

<div
  bind:this={editorContainer}
  class="editor-shell"
  style:font-family={fontFamily === 'serif' ? 'var(--font-novel-serif)' : 'var(--font-novel-sans)'}
></div>

<style>
  .editor-shell {
    width: 100%;
    height: 100%;
    overflow: hidden;
  }
</style>
