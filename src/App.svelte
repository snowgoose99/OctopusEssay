<!-- src/App.svelte -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import {
    FolderOpen,
    FilePlus,
    FileText,
    GripVertical,
    Copy,
    Trash2,
    Pencil,
    RotateCcw,
    ShieldAlert,
    Sparkles,
    Wand2,
  } from 'lucide-svelte';

  import './styles/tokens.css';
  import TopBar from './components/TopBar.svelte';
  import NovelEditor from './components/NovelEditor.svelte';
  import SearchModal from './components/SearchModal.svelte';
  import SnapshotModal from './components/SnapshotModal.svelte';
  import ExportModal from './components/ExportModal.svelte';
  import FolderPickerModal from './components/FolderPickerModal.svelte';
  import FormatModal from './components/FormatModal.svelte';
  import SyncModal, { type SyncReport } from './components/SyncModal.svelte';
  import AiDrawer from './components/AiDrawer.svelte';
  import TrashModal from './components/TrashModal.svelte';
  import MobileAccessoryBar from './components/MobileAccessoryBar.svelte';
  import {
    DEFAULT_FORMAT_OPTIONS,
    formatNovelText,
    type FormatOptions,
  } from './lib/formatter/formatNovelText';

  interface PlatformInfo {
    isAndroid: boolean;
    externalRoot: string;
    defaultWorkspaceDir: string;
    downloadDir: string;
  }

  interface NovelFileEntry {
    name: string;
    path: string;
    updatedAt: number;
  }

  const STORAGE_KEYS = {
    workspace: 'nw_last_workspace',
    lastFile: 'nw_last_active_file',
    theme: 'nw_theme',
    font: 'nw_font',
    fontSize: 'nw_font_size',
    fontWeight: 'nw_font_weight',
    formatOpts: 'nw_format_options',
    previewIndent: 'nw_preview_indent',
  };

  let platform = $state<PlatformInfo>({
    isAndroid: false,
    externalRoot: '',
    defaultWorkspaceDir: '',
    downloadDir: '',
  });

  let workspaceDir = $state('');
  let files = $state<NovelFileEntry[]>([]);
  let activeFile = $state<NovelFileEntry | null>(null);
  let content = $state('');

  const DEFAULT_UI_FORMAT_OPTIONS: FormatOptions = {
    ...DEFAULT_FORMAT_OPTIONS,
    removeParagraphBlankLines: true,
  };

  let sidebarOpen = $state(typeof window !== 'undefined' ? window.innerWidth > 768 : true);
  let isPreview = $state(false);
  let theme = $state<'light' | 'dark'>('light');
  let fontFamily = $state<'sans' | 'serif'>('sans');
  let editorFontSize = $state<number>(17);
  let editorFontWeight = $state<300 | 400 | 600>(400);
  let previewIndent = $state(true);
  let formatOptions = $state<FormatOptions>({ ...DEFAULT_UI_FORMAT_OPTIONS });
  let storageGranted = $state(true);

  let saveStatus = $state<'saved' | 'saving' | 'unsaved'>('saved');
  let copiedPublish = $state(false);
  let toastMessage = $state('');
  let showUndoFormat = $state(false);

  let searchOpen = $state(false);
  let snapshotOpen = $state(false);
  let exportOpen = $state(false);
  let folderPickerOpen = $state(false);
  let formatModalOpen = $state(false);
  let syncOpen = $state(false);
  let syncing = $state(false);
  let aiOpen = $state(false);
  let selectedText = $state('');
  let aiExternalPrompt = $state('');
  let trashOpen = $state(false);
  let trashCount = $state(0);

  let isCreating = $state(false);
  let newFileName = $state('');
  let renamingPath = $state<string | null>(null);
  let renameValue = $state('');

  let topBarRef = $state<TopBar | null>(null);
  let editorRef = $state<NovelEditor | null>(null);
  let fileListEl = $state<HTMLDivElement | null>(null);
  let draggingPath = $state<string | null>(null);
  let dragPointerId: number | null = null;
  let dragMoved = false;
  let lastBackPressAt = 0;
  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let orderSyncTimer: ReturnType<typeof setTimeout> | null = null;
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    document.documentElement.setAttribute('data-theme', theme);
    invoke('set_system_bars_theme', { isDark: theme === 'dark' }).catch(() => {});
  });

  $effect(() => {
    document.documentElement.style.setProperty('--editor-font-size', `${editorFontSize}px`);
    document.documentElement.style.setProperty('--editor-font-weight', String(editorFontWeight));
  });

  // 纯净正文字数统计：剔除 YAML 元数据、代码块与 Markdown 标记，按“汉字/标点 + 英文单词数”统计
  let pureWordCount = $derived.by(() => {
    if (!content) return 0;
    const stripped = content
      .replace(/^---[\s\S]*?---\r?\n?/m, '')
      .replace(/```[\s\S]*?```/g, '')
      .replace(/[#>*`~\-\[\]()!]/g, ' ');
    const latinWords = stripped.match(/[A-Za-z0-9]+(?:'[A-Za-z0-9]+)*/g) ?? [];
    const nonLatin = stripped
      .replace(/[A-Za-z0-9]+(?:'[A-Za-z0-9]+)*/g, '')
      .replace(/\s+/g, '');
    return nonLatin.length + latinWords.length;
  });

  let readingMinutes = $derived(Math.max(1, Math.ceil(pureWordCount / 400)));

  function loadPersistedSettings() {
    try {
      const savedTheme = localStorage.getItem(STORAGE_KEYS.theme);
      if (savedTheme === 'light' || savedTheme === 'dark') {
        theme = savedTheme;
      } else if (window.matchMedia?.('(prefers-color-scheme: dark)').matches) {
        theme = 'dark';
      }

      const savedFont = localStorage.getItem(STORAGE_KEYS.font);
      if (savedFont === 'sans' || savedFont === 'serif') fontFamily = savedFont;

      const savedSize = Number(localStorage.getItem(STORAGE_KEYS.fontSize));
      if (!Number.isNaN(savedSize) && savedSize >= 13 && savedSize <= 26) {
        editorFontSize = savedSize;
      }

      const savedWeight = Number(localStorage.getItem(STORAGE_KEYS.fontWeight));
      if (savedWeight === 300 || savedWeight === 400 || savedWeight === 600) {
        editorFontWeight = savedWeight;
      }

      const savedIndent = localStorage.getItem(STORAGE_KEYS.previewIndent);
      if (savedIndent !== null) previewIndent = savedIndent === 'true';

      const savedOpts = localStorage.getItem(STORAGE_KEYS.formatOpts);
      if (savedOpts) {
        formatOptions = { ...DEFAULT_UI_FORMAT_OPTIONS, ...JSON.parse(savedOpts) };
      }
    } catch {
      // ignore localStorage read errors
    }
  }

  async function refreshStoragePermission() {
    try {
      storageGranted = await invoke<boolean>('check_storage_permission');
    } catch {
      storageGranted = true;
    }
  }

  async function handleGrantStorage() {
    try {
      await invoke('request_storage_permission');
    } catch (err) {
      showToast(`无法打开权限设置：${err}`);
    }
  }

  onMount(() => {
    loadPersistedSettings();

    if (window.innerWidth <= 768) {
      sidebarOpen = false;
    }

    (async () => {
      try {
        platform = await invoke<PlatformInfo>('get_platform_info');
      } catch {
        // default desktop
      }
      await refreshStoragePermission();

      const lastDir = localStorage.getItem(STORAGE_KEYS.workspace);
      if (lastDir && storageGranted) {
        try {
          await openWorkspacePath(lastDir, true);
        } catch {
          localStorage.removeItem(STORAGE_KEYS.workspace);
        }
      }
    })();

    const onVisibilityChange = async () => {
      if (document.visibilityState === 'visible') {
        const wasGranted = storageGranted;
        await refreshStoragePermission();
        if (!wasGranted && storageGranted && !workspaceDir && platform.defaultWorkspaceDir) {
          showToast('存储权限已开启，可点击按钮进入写作空间');
        }
        if (workspaceDir && storageGranted) {
          runSilentSync(workspaceDir);
        }
      }
    };
    document.addEventListener('visibilitychange', onVisibilityChange);

    const onKeyDown = async (e: KeyboardEvent) => {
      const isMod = e.ctrlKey || e.metaKey;
      if (isMod && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        if (workspaceDir) searchOpen = !searchOpen;
      } else if (isMod && e.key.toLowerCase() === 's') {
        e.preventDefault();
        if (activeFile && workspaceDir) {
          if (saveTimer) clearTimeout(saveTimer);
          await flushSave(activeFile.path, content);
          await invoke('create_snapshot', {
            dirPath: workspaceDir,
            fileName: activeFile.name,
            content,
          });
          showToast('已保存并创建版本快照');
        }
      } else if (isMod && e.key === '\\') {
        e.preventDefault();
        sidebarOpen = !sidebarOpen;
      } else if (e.key === 'Escape') {
        if (folderPickerOpen) folderPickerOpen = false;
        else if (trashOpen) trashOpen = false;
        else if (syncOpen) syncOpen = false;
        else if (formatModalOpen) formatModalOpen = false;
        else if (exportOpen) exportOpen = false;
        else if (snapshotOpen) snapshotOpen = false;
        else if (searchOpen) searchOpen = false;
        else if (topBarRef?.closeMenuIfOpen()) { /* closed menu */ }
        else if (aiOpen) { aiOpen = false; aiExternalPrompt = ''; }
      }
    };
    window.addEventListener('keydown', onKeyDown);

    // 注册 Android 系统返回键 / 侧滑返回层级处理逻辑
    (window as unknown as { __handleAndroidBack?: () => 'handled' | 'exit' }).__handleAndroidBack = () => {
      // 1. 优先关闭最顶层弹窗或更多菜单
      if (folderPickerOpen) { folderPickerOpen = false; return 'handled'; }
      if (trashOpen) { trashOpen = false; return 'handled'; }
      if (syncOpen) { syncOpen = false; return 'handled'; }
      if (formatModalOpen) { formatModalOpen = false; return 'handled'; }
      if (exportOpen) { exportOpen = false; return 'handled'; }
      if (snapshotOpen) { snapshotOpen = false; return 'handled'; }
      if (searchOpen) { searchOpen = false; return 'handled'; }
      if (topBarRef?.closeMenuIfOpen()) { return 'handled'; }

      // 2. 收起 AI 润色抽屉或取消内联重命名/新建输入
      if (aiOpen) { aiOpen = false; aiExternalPrompt = ''; return 'handled'; }
      if (renamingPath) { renamingPath = null; return 'handled'; }
      if (isCreating) { isCreating = false; return 'handled'; }

      // 3. 阅读预览模式 -> 返回写作编辑模式
      if (isPreview) { isPreview = false; return 'handled'; }

      // 4. 写文界面 -> 展开左侧文件列表（退回目录层级）
      if (activeFile && !sidebarOpen) {
        if (saveTimer && saveStatus === 'unsaved') {
          clearTimeout(saveTimer);
          flushSave(activeFile.path, content);
        }
        sidebarOpen = true;
        return 'handled';
      }

      // 5. 最外层双击返回才退回桌面（2 秒内再次按返回确认）
      const now = Date.now();
      if (now - lastBackPressAt < 2000) {
        lastBackPressAt = 0;
        return 'exit';
      }
      lastBackPressAt = now;
      showToast('再按一次返回桌面');
      return 'handled';
    };

    return () => {
      document.removeEventListener('visibilitychange', onVisibilityChange);
      window.removeEventListener('keydown', onKeyDown);
      delete (window as unknown as { __handleAndroidBack?: unknown }).__handleAndroidBack;
    };
  });

  function showToast(msg: string, withUndo = false) {
    toastMessage = msg;
    showUndoFormat = withUndo;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toastMessage = '';
      showUndoFormat = false;
    }, 4500);
  }

  async function openWorkspacePath(dirPath: string, silent = false) {
    const loadedFiles = await invoke<NovelFileEntry[]>('init_workspace', { dirPath });
    workspaceDir = dirPath;
    localStorage.setItem(STORAGE_KEYS.workspace, dirPath);
    files = loadedFiles;

    if (files.length > 0) {
      const lastFilePath = localStorage.getItem(STORAGE_KEYS.lastFile);
      const restoredFile = lastFilePath ? files.find((f) => f.path === lastFilePath) : null;
      await selectFile(restoredFile ?? files[0]);
    } else {
      activeFile = null;
      content = '';
      if (!silent && window.innerWidth <= 768) {
        sidebarOpen = true;
      }
    }
    refreshTrashCount(dirPath);
    runSilentSync(dirPath);
  }

  async function refreshTrashCount(dirPath: string) {
    if (!dirPath) {
      trashCount = 0;
      return;
    }
    try {
      const trashed = await invoke<unknown[]>('list_trash_files', { dirPath });
      trashCount = trashed.length;
    } catch {
      trashCount = 0;
    }
  }

  async function runSilentSync(dirPath: string) {
    if (syncing || !dirPath) return;
    try {
      const cfg = await invoke<{ enabled: boolean }>('get_webdav_config');
      if (!cfg?.enabled) return;
      syncing = true;
      const report = await invoke<SyncReport>('sync_workspace_webdav', { dirPath });
      await handleSyncCompleted(report, true);
    } catch {
      // 静默同步失败不打断写作
    } finally {
      syncing = false;
    }
  }

  async function handleSyncCompleted(report: SyncReport, silent = false) {
    if (!workspaceDir) return;
    const latestFiles = await invoke<NovelFileEntry[]>('list_markdown_files', {
      dirPath: workspaceDir,
    });
    files = latestFiles;

    if (activeFile) {
      const stillExists = latestFiles.find((f) => f.path === activeFile?.path);
      if (stillExists && report.downloaded > 0) {
        const refreshed = await invoke<string>('read_novel_file', { filePath: stillExists.path });
        if (refreshed !== content) {
          content = refreshed;
          editorRef?.replaceContentWithUndo(refreshed);
        }
      }
    } else if (latestFiles.length > 0) {
      await selectFile(latestFiles[0]);
    }

    if (report.conflictFiles.length > 0) {
      showToast(`同步发现 ${report.conflictFiles.length} 个冲突，已另存为冲突副本`);
    } else if (!silent || report.uploaded > 0 || report.downloaded > 0) {
      showToast(`云同步完成：上传 ${report.uploaded} · 下载 ${report.downloaded}`);
    }
  }

  function triggerQuickAiPolish(prompt: string) {
    aiOpen = true;
    aiExternalPrompt = '';
    setTimeout(() => {
      aiExternalPrompt = prompt;
    }, 20);
  }

  async function handleQuickStartAndroid() {
    if (!storageGranted) {
      await handleGrantStorage();
      return;
    }
    try {
      const targetDir = platform.defaultWorkspaceDir || '/storage/emulated/0/NovelWriter';
      const ensured = await invoke<string>('ensure_directory', { dirPath: targetDir });
      await openWorkspacePath(ensured, true);
      if (files.length === 0) {
        const starter = await invoke<NovelFileEntry>('create_novel_file', {
          dirPath: ensured,
          fileName: '第一篇短篇.md',
        });
        files = [starter];
        await selectFile(starter);
      }
      showToast(`已打开 ${ensured}`);
    } catch (err) {
      showToast(`初始化目录失败：${err}`);
    }
  }

  async function handleOpenFolder() {
    if (!storageGranted) {
      await handleGrantStorage();
      return;
    }

    if (platform.isAndroid) {
      folderPickerOpen = true;
      return;
    }

    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: '选择短篇小说项目文件夹',
      });

      if (typeof selected === 'string') {
        await openWorkspacePath(selected);
      }
    } catch {
      folderPickerOpen = true;
    }
  }

  async function selectFile(file: NovelFileEntry, targetLine?: number) {
    if (saveTimer && activeFile && saveStatus === 'unsaved') {
      clearTimeout(saveTimer);
      await flushSave(activeFile.path, content);
    }

    const text = await invoke<string>('read_novel_file', { filePath: file.path });
    activeFile = file;
    localStorage.setItem(STORAGE_KEYS.lastFile, file.path);
    content = text;
    saveStatus = 'saved';
    isPreview = false;

    if (window.innerWidth <= 768) {
      sidebarOpen = false;
    }

    if (targetLine && editorRef) {
      setTimeout(() => {
        editorRef?.jumpToLine(targetLine);
      }, 40);
    }
  }

  async function flushSave(filePath: string, textToSave: string) {
    saveStatus = 'saving';
    try {
      await invoke('atomic_save_file', { filePath, content: textToSave });
      saveStatus = 'saved';
    } catch (err) {
      saveStatus = 'unsaved';
      showToast(`保存失败：${err}`);
    }
  }

  function handleEditorChange(newVal: string) {
    content = newVal;
    saveStatus = 'unsaved';

    if (saveTimer) clearTimeout(saveTimer);
    const targetPath = activeFile?.path;
    if (!targetPath) return;

    saveTimer = setTimeout(() => {
      flushSave(targetPath, newVal);
    }, 1500);
  }

  async function handleCreateFile() {
    if (!workspaceDir || !newFileName.trim()) {
      isCreating = false;
      return;
    }
    try {
      const created = await invoke<NovelFileEntry>('create_novel_file', {
        dirPath: workspaceDir,
        fileName: newFileName.trim(),
      });
      files = [created, ...files];
      isCreating = false;
      newFileName = '';
      await selectFile(created);
    } catch (err) {
      showToast(`${err}`);
    }
  }

  async function handleRenameFile(file: NovelFileEntry) {
    if (!renameValue.trim() || renameValue.trim() === file.name.replace(/\.md$/i, '')) {
      renamingPath = null;
      return;
    }
    try {
      const updated = await invoke<NovelFileEntry>('rename_novel_file', {
        oldPath: file.path,
        newName: renameValue.trim(),
      });
      files = files.map((f) => (f.path === file.path ? updated : f));
      if (activeFile?.path === file.path) {
        activeFile = updated;
      }
      renamingPath = null;
    } catch (err) {
      showToast(`${err}`);
    }
  }

  async function handleDuplicateFile(file: NovelFileEntry) {
    try {
      if (activeFile?.path === file.path && saveStatus === 'unsaved') {
        if (saveTimer) clearTimeout(saveTimer);
        await flushSave(file.path, content);
      }
      const duplicated = await invoke<NovelFileEntry>('duplicate_novel_file', {
        filePath: file.path,
      });
      files = [duplicated, ...files];
      await persistFileOrder();
      showToast(`已复制为《${duplicated.name.replace(/\.md$/i, '')}》`);
    } catch (err) {
      showToast(`复制失败：${err}`);
    }
  }

  async function persistFileOrder(triggerCloudSync = false) {
    if (!workspaceDir) return;
    try {
      await invoke('save_file_order', {
        dirPath: workspaceDir,
        fileNames: files.map((f) => f.name),
      });
      if (triggerCloudSync) {
        if (orderSyncTimer) clearTimeout(orderSyncTimer);
        const dirSnapshot = workspaceDir;
        orderSyncTimer = setTimeout(() => {
          runSilentSync(dirSnapshot);
        }, 1200);
      }
    } catch {
      // 忽略顺序写入异常，不影响正文写作
    }
  }

  function handleDragStart(e: PointerEvent, file: NovelFileEntry) {
    if (e.pointerType === 'mouse' && e.button !== 0) return;
    if (renamingPath) return;
    e.stopPropagation();
    e.preventDefault();
    (e.currentTarget as HTMLElement | null)?.setPointerCapture?.(e.pointerId);
    draggingPath = file.path;
    dragPointerId = e.pointerId;
    dragMoved = false;
  }

  function handleDragMove(e: PointerEvent) {
    if (!draggingPath || dragPointerId !== e.pointerId || !fileListEl) return;
    e.preventDefault();

    const listRect = fileListEl.getBoundingClientRect();
    if (e.clientY < listRect.top + 28) {
      fileListEl.scrollTop -= 8;
    } else if (e.clientY > listRect.bottom - 28) {
      fileListEl.scrollTop += 8;
    }

    const fromIndex = files.findIndex((f) => f.path === draggingPath);
    if (fromIndex === -1) return;

    const itemEls = Array.from(
      fileListEl.querySelectorAll<HTMLElement>('.file-item[data-file-path]')
    );
    if (itemEls.length <= 1) return;

    let targetIndex = itemEls.length - 1;
    for (let i = 0; i < itemEls.length; i++) {
      const rect = itemEls[i].getBoundingClientRect();
      if (e.clientY < rect.top + rect.height / 2) {
        targetIndex = i;
        break;
      }
    }

    if (targetIndex !== fromIndex) {
      const next = [...files];
      const [moved] = next.splice(fromIndex, 1);
      next.splice(targetIndex, 0, moved);
      files = next;
      dragMoved = true;
    }
  }

  async function handleDragEnd(e: PointerEvent) {
    if (!draggingPath || dragPointerId !== e.pointerId) return;
    try {
      (e.currentTarget as HTMLElement | null)?.releasePointerCapture?.(e.pointerId);
    } catch {
      // ignore if capture already released
    }
    const shouldSave = dragMoved;
    draggingPath = null;
    dragPointerId = null;
    dragMoved = false;

    if (shouldSave) {
      await persistFileOrder(true);
    }
  }

  async function handleDeleteFile(file: NovelFileEntry) {
    try {
      if (activeFile?.path === file.path && saveTimer) {
        clearTimeout(saveTimer);
      }
      await invoke('delete_novel_file', { filePath: file.path });
      files = files.filter((f) => f.path !== file.path);
      trashCount += 1;
      showToast(`已将《${file.name.replace(/\.md$/i, '')}》移入废纸篓`);
      if (activeFile?.path === file.path) {
        activeFile = files[0] ?? null;
        content = activeFile
          ? await invoke<string>('read_novel_file', { filePath: activeFile.path })
          : '';
        saveStatus = 'saved';
      }
    } catch (err) {
      showToast(`${err}`);
    }
  }

  async function handleFormat() {
    if (!activeFile) return;

    const result = formatNovelText(content, formatOptions);
    if (result.changes.length === 0) {
      showToast('排版已很规范，无需调整');
      return;
    }

    if (workspaceDir) {
      await invoke('create_snapshot', {
        dirPath: workspaceDir,
        fileName: activeFile.name,
        content,
      });
    }

    if (editorRef) {
      editorRef.replaceContentWithUndo(result.output);
    } else {
      content = result.output;
      await flushSave(activeFile.path, result.output);
    }
    const { convertedPunctuation, removedSpaces, mergedBlankLines } = result.stats;
    showToast(
      `已整理 ${result.changes.length} 处（标点 ${convertedPunctuation}、空格 ${removedSpaces}、空行 ${mergedBlankLines}）`,
      Boolean(editorRef)
    );
  }

  async function copyToClipboardSafe(text: string): Promise<boolean> {
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(text);
        return true;
      }
    } catch {
      // fallback below for Android WebView
    }
    try {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.style.position = 'fixed';
      ta.style.left = '-9999px';
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand('copy');
      document.body.removeChild(ta);
      return ok;
    } catch {
      return false;
    }
  }

  async function handleCopyPublish() {
    if (!content) return;
    const formatted = formatNovelText(content, {
      ...formatOptions,
      hardIndentInSource: false,
    }).output;
    const publishLines = formatted.split('\n').map((line) => {
      const trimmed = line.trim();
      if (!trimmed) return '';
      if (/^#{1,6}\s+/.test(trimmed)) return trimmed.replace(/^#{1,6}\s+/, '');
      if (/^([-*_])(?:\s*\1){2,}$/.test(trimmed)) return '——————';
      if (trimmed.startsWith('> ')) return trimmed;
      return `　　${trimmed.replace(/^[ \t\u3000]+/, '')}`;
    });

    const ok = await copyToClipboardSafe(publishLines.join('\n'));
    if (ok) {
      copiedPublish = true;
      showToast('已复制带段首双全角空格的发布格式');
      setTimeout(() => (copiedPublish = false), 2200);
    } else {
      showToast('复制剪贴板失败');
    }
  }

  function escapePreviewHtml(str: string): string {
    return str
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');
  }

  let previewHtml = $derived.by(() => {
    const raw = content.replace(/^---[\s\S]*?---\r?\n?/m, '');
    const lines = raw.replace(/\r\n?/g, '\n').split('\n');
    const out: string[] = [];
    let quoteLines: string[] = [];

    const flushQuote = () => {
      if (quoteLines.length > 0) {
        out.push(`<blockquote><p>${quoteLines.map(escapePreviewHtml).join('<br />')}</p></blockquote>`);
        quoteLines = [];
      }
    };

    for (const line of lines) {
      const trimmed = line.trim();
      if (!trimmed) {
        flushQuote();
        continue;
      }
      if (trimmed.startsWith('> ')) {
        quoteLines.push(trimmed.slice(2));
        continue;
      }
      flushQuote();
      if (trimmed.startsWith('### ')) {
        out.push(`<h3>${escapePreviewHtml(trimmed.slice(4))}</h3>`);
      } else if (trimmed.startsWith('## ')) {
        out.push(`<h2>${escapePreviewHtml(trimmed.slice(3))}</h2>`);
      } else if (trimmed.startsWith('# ')) {
        out.push(`<h1>${escapePreviewHtml(trimmed.slice(2))}</h1>`);
      } else if (/^([-*_])(?:\s*\1){2,}$/.test(trimmed)) {
        out.push('<hr />');
      } else {
        // 若开启 CSS 2em 首行缩进，自动去除段首已有的全角空格以防双重缩进
        const body = previewIndent ? trimmed.replace(/^[ \t\u3000]+/, '') : trimmed;
        out.push(`<p>${escapePreviewHtml(body)}</p>`);
      }
    }
    flushQuote();
    return out.join('\n');
  });
</script>

<div class="app-shell">
  {#if sidebarOpen}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="mobile-drawer-backdrop" onclick={() => (sidebarOpen = false)}></div>
  {/if}

  <aside class="sidebar" class:collapsed={!sidebarOpen}>
    <div class="sidebar-header">
      <button class="folder-btn" onclick={handleOpenFolder} title="打开本地短篇项目文件夹">
        <FolderOpen size={16} strokeWidth={1.6} />
        <span class="folder-name">
          {workspaceDir ? workspaceDir.split(/[/\\]/).filter(Boolean).pop() : '打开文件夹…'}
        </span>
      </button>

      {#if workspaceDir}
        <button
          class="new-file-btn"
          onclick={() => {
            isCreating = true;
            newFileName = '';
          }}
          title="新建短篇"
        >
          <FilePlus size={16} strokeWidth={1.6} />
        </button>
      {/if}
    </div>

    <div class="file-list" bind:this={fileListEl}>
      {#if isCreating}
        <div class="inline-input-row">
          <!-- svelte-ignore a11y_autofocus -->
          <input
            type="text"
            class="apple-input"
            placeholder="输入篇名，回车创建…"
            bind:value={newFileName}
            onkeydown={(e) => {
              if (e.key === 'Enter') handleCreateFile();
              if (e.key === 'Escape') isCreating = false;
            }}
            onblur={handleCreateFile}
            autofocus
          />
        </div>
      {/if}

      {#each files as file (file.path)}
        <div
          class="file-item"
          class:active={activeFile?.path === file.path}
          class:dragging={draggingPath === file.path}
          data-file-path={file.path}
          onclick={() => {
            if (!draggingPath) selectFile(file);
          }}
          role="button"
          tabindex="0"
          onkeydown={(e) => e.key === 'Enter' && selectFile(file)}
        >
          {#if renamingPath === file.path}
            <!-- svelte-ignore a11y_autofocus -->
            <input
              type="text"
              class="apple-input"
              bind:value={renameValue}
              onclick={(e) => e.stopPropagation()}
              onkeydown={(e) => {
                if (e.key === 'Enter') handleRenameFile(file);
                if (e.key === 'Escape') renamingPath = null;
              }}
              onblur={() => handleRenameFile(file)}
              autofocus
            />
          {:else}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <span
              class="drag-handle"
              title="按住上下拖动调整顺序"
              onpointerdown={(e) => handleDragStart(e, file)}
              onpointermove={handleDragMove}
              onpointerup={handleDragEnd}
              onpointercancel={handleDragEnd}
              onclick={(e) => e.stopPropagation()}
            >
              <GripVertical size={14} strokeWidth={1.6} />
            </span>
            <FileText size={15} strokeWidth={1.5} class="file-icon" />
            <span class="file-title">{file.name.replace(/\.md$/i, '')}</span>
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class="file-actions" onclick={(e) => e.stopPropagation()}>
              <button
                class="mini-action"
                title="复制副本"
                onclick={() => handleDuplicateFile(file)}
              >
                <Copy size={13} strokeWidth={1.5} />
              </button>
              <button
                class="mini-action"
                title="重命名"
                onclick={() => {
                  renamingPath = file.path;
                  renameValue = file.name.replace(/\.md$/i, '');
                }}
              >
                <Pencil size={13} strokeWidth={1.5} />
              </button>
              <button
                class="mini-action danger"
                title="移入废纸篓"
                onclick={() => handleDeleteFile(file)}
              >
                <Trash2 size={13} strokeWidth={1.5} />
              </button>
            </div>
          {/if}
        </div>
      {/each}
    </div>

    {#if workspaceDir}
      <div class="sidebar-footer">
        <button
          class="trash-entry-btn"
          onclick={() => {
            trashOpen = true;
            if (window.innerWidth <= 768) sidebarOpen = false;
          }}
        >
          <span class="trash-entry-left">
            <Trash2 size={15} strokeWidth={1.6} />
            <span>废纸篓</span>
          </span>
          {#if trashCount > 0}
            <span class="trash-badge">{trashCount}</span>
          {/if}
        </button>
      </div>
    {/if}
  </aside>

  <main class="main-stage">
    <TopBar
      bind:this={topBarRef}
      {sidebarOpen}
      hasWorkspace={Boolean(workspaceDir)}
      fileName={activeFile?.name ?? ''}
      {saveStatus}
      {isPreview}
      {theme}
      {fontFamily}
      fontSize={editorFontSize}
      fontWeight={editorFontWeight}
      {copiedPublish}
      {pureWordCount}
      {readingMinutes}
      {syncing}
      onToggleSidebar={() => (sidebarOpen = !sidebarOpen)}
      onOpenSearch={() => (searchOpen = true)}
      onFormat={handleFormat}
      onOpenFormatSettings={() => (formatModalOpen = true)}
      onCopyPublish={handleCopyPublish}
      onOpenSnapshots={() => (snapshotOpen = true)}
      onOpenExport={() => (exportOpen = true)}
      onOpenSync={() => (syncOpen = true)}
      onOpenAi={() => {
        aiExternalPrompt = '';
        aiOpen = !aiOpen;
      }}
      onTogglePreview={() => (isPreview = !isPreview)}
      onToggleTheme={() => {
        theme = theme === 'light' ? 'dark' : 'light';
        localStorage.setItem(STORAGE_KEYS.theme, theme);
      }}
      onToggleFont={() => {
        fontFamily = fontFamily === 'sans' ? 'serif' : 'sans';
        localStorage.setItem(STORAGE_KEYS.font, fontFamily);
      }}
      onChangeFontSize={(size) => {
        editorFontSize = size;
        localStorage.setItem(STORAGE_KEYS.fontSize, String(size));
      }}
      onChangeFontWeight={(weight) => {
        editorFontWeight = weight;
        localStorage.setItem(STORAGE_KEYS.fontWeight, String(weight));
      }}
    />

    {#if !storageGranted}
      <div class="permission-banner">
        <div class="perm-text">
          <ShieldAlert size={16} strokeWidth={1.7} />
          <span>需要开启“所有文件访问权限”才能直接读写本地文件夹</span>
        </div>
        <button class="perm-btn" onclick={handleGrantStorage}>去开启</button>
      </div>
    {/if}

    <div class="canvas-area">
      {#if !workspaceDir}
        <div class="empty-state">
          <p class="empty-heading">纯净本地短篇写作空间</p>
          <p class="empty-sub">打开本地文件夹即可开始创作，所有稿件均以纯 Markdown 存储</p>
          <div class="cta-group">
            {#if platform.isAndroid}
              <button class="open-cta" onclick={handleQuickStartAndroid}>
                <Sparkles size={15} strokeWidth={1.7} />
                <span>一键进入默认写作空间</span>
              </button>
              <button class="secondary-cta" onclick={handleOpenFolder}>
                浏览选择其他本地文件夹…
              </button>
            {:else}
              <button class="open-cta" onclick={handleOpenFolder}>选择项目文件夹</button>
            {/if}
          </div>
        </div>
      {:else if !activeFile}
        <div class="empty-state">
          <p class="empty-heading">暂无打开的短篇</p>
          <p class="empty-sub">点击下方按钮或在左侧侧边栏新建你的第一篇故事</p>
          <button
            class="open-cta"
            onclick={() => {
              sidebarOpen = true;
              isCreating = true;
              newFileName = '';
            }}
          >
            新建第一篇短篇
          </button>
        </div>
      {:else if isPreview}
        <div
          class="preview-scroller"
          style:font-family={fontFamily === 'serif' ? 'var(--font-novel-serif)' : 'var(--font-novel-sans)'}
        >
          <article class="novel-prose" class:indent-enabled={previewIndent}>
            {@html previewHtml}
          </article>
        </div>
      {:else}
        <NovelEditor
          bind:this={editorRef}
          fileKey={activeFile.path}
          {content}
          {fontFamily}
          firstLineIndent={previewIndent}
          onchange={handleEditorChange}
          onSelectionChange={(sel) => (selectedText = sel)}
        />

        <div class="mobile-word-badge" aria-label="当前字数">{pureWordCount}</div>

        {#if selectedText.trim().length >= 2 && !aiOpen}
          <div class="selection-ai-pill">
            <button
              class="sel-ai-btn"
              onpointerdown={(e) => {
                e.preventDefault();
                triggerQuickAiPolish('请用克制、自然的白描手法润色这段文字，保留原意与情绪张力，去除生硬的翻译腔或冗余修饰。');
              }}
            >
              <Wand2 size={13} strokeWidth={1.8} />
              <span>AI 润色选中（{selectedText.trim().length} 字）</span>
            </button>
          </div>
        {/if}
      {/if}

      {#if toastMessage}
        <div class="toast-capsule">
          <span>{toastMessage}</span>
          {#if showUndoFormat}
            <button
              class="undo-btn"
              onclick={() => {
                editorRef?.triggerUndo();
                toastMessage = '';
                showUndoFormat = false;
              }}
            >
              <RotateCcw size={13} strokeWidth={1.8} />
              <span>撤销</span>
            </button>
          {/if}
        </div>
      {/if}
    </div>

    {#if activeFile}
      <footer class="statusbar" class:hide-mobile-editing={!isPreview}>
        <span>{pureWordCount} 字</span>
        <span class="dot">·</span>
        <span>约 {readingMinutes} 分钟读完</span>
      </footer>
    {/if}

    <MobileAccessoryBar
      visible={Boolean(activeFile && !isPreview && !sidebarOpen)}
      onInsertQuotes={() => editorRef?.insertPair('“', '”')}
      onInsertParens={() => editorRef?.insertPair('（', '）')}
      onInsertDash={() => editorRef?.insertText('——')}
      onInsertEllipsis={() => editorRef?.insertText('……')}
      onInsertExclamation={() => editorRef?.insertText('！')}
      onInsertQuestion={() => editorRef?.insertText('？')}
      onFormat={handleFormat}
      onUndo={() => editorRef?.triggerUndo()}
      onRedo={() => editorRef?.triggerRedo()}
    />
  </main>

  <FolderPickerModal
    open={folderPickerOpen}
    externalRoot={platform.externalRoot}
    defaultWorkspaceDir={platform.defaultWorkspaceDir}
    currentWorkspaceDir={workspaceDir}
    onClose={() => (folderPickerOpen = false)}
    onSelect={(dirPath) => {
      openWorkspacePath(dirPath).catch((err) => showToast(`打开目录失败：${err}`));
    }}
  />

  <FormatModal
    open={formatModalOpen}
    {content}
    options={formatOptions}
    {previewIndent}
    onUpdateOptions={(next) => {
      formatOptions = next;
      localStorage.setItem(STORAGE_KEYS.formatOpts, JSON.stringify(next));
    }}
    onUpdatePreviewIndent={(val) => {
      previewIndent = val;
      localStorage.setItem(STORAGE_KEYS.previewIndent, String(val));
    }}
    onApplyFormat={handleFormat}
    onClose={() => (formatModalOpen = false)}
  />

  <SearchModal
    open={searchOpen}
    {files}
    activeFilePath={activeFile?.path ?? ''}
    activeContent={content}
    onClose={() => (searchOpen = false)}
    onSelectResult={(filePath, line) => {
      const hit = files.find((f) => f.path === filePath);
      if (hit) selectFile(hit, line);
    }}
  />

  <SnapshotModal
    open={snapshotOpen}
    {workspaceDir}
    activeFileName={activeFile?.name ?? ''}
    currentContent={content}
    onClose={() => (snapshotOpen = false)}
    onRestore={(snapshotText) => {
      if (editorRef) {
        editorRef.replaceContentWithUndo(snapshotText);
        showToast('已恢复快照版本（可随时撤销）', true);
      } else if (activeFile) {
        content = snapshotText;
        flushSave(activeFile.path, snapshotText);
        showToast('已恢复快照版本并保存');
      }
    }}
  />

  <ExportModal
    open={exportOpen}
    fileName={activeFile?.name ?? ''}
    {content}
    isAndroid={platform.isAndroid}
    downloadDir={platform.downloadDir}
    {workspaceDir}
    {copiedPublish}
    onCopyPublish={handleCopyPublish}
    onClose={() => (exportOpen = false)}
    onSuccess={(msg) => showToast(msg)}
  />

  <SyncModal
    open={syncOpen}
    {workspaceDir}
    onClose={() => (syncOpen = false)}
    onSynced={(report) => handleSyncCompleted(report, false)}
  />

  <TrashModal
    open={trashOpen}
    {workspaceDir}
    onClose={() => (trashOpen = false)}
    onRestored={(restored) => {
      files = [restored, ...files.filter((f) => f.path !== restored.path)];
      if (!activeFile) {
        selectFile(restored);
      }
    }}
    onChanged={(remaining, msg) => {
      trashCount = remaining;
      if (msg) showToast(msg);
    }}
  />

  <AiDrawer
    open={aiOpen}
    fullContent={content}
    {selectedText}
    externalPrompt={aiExternalPrompt}
    {formatOptions}
    onClose={() => {
      aiOpen = false;
      aiExternalPrompt = '';
    }}
    onReplaceSelection={(text) => {
      editorRef?.replaceSelectionWithUndo(text);
      showToast('已替换选中段落（可随时撤销）', true);
    }}
    onInsertAtCursor={(text) => {
      editorRef?.insertAtCursorWithUndo(text);
      showToast('已插入到光标处（可随时撤销）', true);
    }}
    onAppendToEnd={(text) => {
      editorRef?.appendToEndWithUndo(text);
      showToast('已追加到文末（可随时撤销）', true);
    }}
  />
</div>

<style>
  :global(html, body, #app) {
    margin: 0;
    padding: 0;
    height: 100%;
    overflow: hidden;
    font-family: var(--font-ui);
    background: var(--bg-canvas);
    color: var(--text-primary);
    -webkit-font-smoothing: antialiased;
  }

  .app-shell {
    display: flex;
    height: 100%;
    width: 100vw;
    overflow: hidden;
    background: var(--bg-canvas);
    position: relative;
  }

  .mobile-drawer-backdrop {
    display: none;
  }

  .sidebar {
    width: 240px;
    background: var(--bg-sidebar);
    border-right: 1px solid var(--border-hairline);
    display: flex;
    flex-direction: column;
    padding-top: env(safe-area-inset-top, 0px);
    transition: width var(--duration-normal) var(--ease-apple),
      transform var(--duration-normal) var(--ease-apple),
      opacity var(--duration-fast) var(--ease-apple);
    overflow: hidden;
    flex-shrink: 0;
    z-index: 48;
  }

  .sidebar.collapsed {
    width: 0;
    border-right: none;
    opacity: 0;
  }

  @media (max-width: 768px) {
    .mobile-drawer-backdrop {
      display: block;
      position: fixed;
      inset: 0;
      background: rgba(0, 0, 0, 0.25);
      z-index: 46;
    }

    .sidebar {
      position: fixed;
      top: 0;
      bottom: 0;
      left: 0;
      width: 268px;
      box-shadow: var(--shadow-popover);
    }

    .sidebar.collapsed {
      width: 268px;
      transform: translateX(-100%);
      opacity: 0;
      visibility: hidden;
      box-shadow: none;
      pointer-events: none;
    }
  }

  .sidebar-header {
    height: 52px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--border-hairline);
  }

  .folder-btn {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 13px;
    font-weight: 600;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    cursor: pointer;
    max-width: 195px;
  }

  .folder-btn:hover {
    background: var(--bg-hover);
  }

  .folder-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .new-file-btn {
    width: 28px;
    height: 28px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--accent-primary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .new-file-btn:hover {
    background: var(--bg-active);
  }

  .file-list {
    flex: 1;
    overflow-y: auto;
    padding: 10px 8px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .file-item {
    height: 38px;
    padding: 0 8px 0 4px;
    border-radius: var(--radius-sm);
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-secondary);
    font-size: 13.5px;
    cursor: pointer;
    user-select: none;
    transition: background var(--duration-fast) var(--ease-apple),
      box-shadow var(--duration-fast) var(--ease-apple),
      transform var(--duration-fast) var(--ease-apple);
  }

  .file-item:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .file-item.active {
    background: var(--bg-active);
    color: var(--accent-primary);
    font-weight: 500;
  }

  .file-item.dragging {
    background: var(--bg-active);
    color: var(--accent-primary);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.14);
    transform: scale(1.015);
    position: relative;
    z-index: 3;
  }

  .drag-handle {
    width: 20px;
    height: 32px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-tertiary);
    opacity: 0.35;
    cursor: grab;
    touch-action: none;
    user-select: none;
    flex-shrink: 0;
    border-radius: 4px;
    transition: opacity var(--duration-fast) var(--ease-apple),
      color var(--duration-fast) var(--ease-apple);
  }

  .file-item:hover .drag-handle,
  .file-item.active .drag-handle {
    opacity: 0.8;
  }

  .file-item.dragging .drag-handle {
    cursor: grabbing;
    opacity: 1;
    color: var(--accent-primary);
  }

  .file-title {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .file-actions {
    display: none;
    align-items: center;
    gap: 2px;
  }

  .file-item:hover .file-actions,
  .file-item.active .file-actions {
    display: flex;
  }

  @media (hover: none), (max-width: 768px) {
    .file-actions {
      display: flex;
    }

    .drag-handle {
      width: 26px;
      height: 38px;
      opacity: 0.55;
    }
  }

  .sidebar-footer {
    padding: 10px 10px calc(18px + env(safe-area-inset-bottom, 0px)) 10px;
    border-top: 1px solid var(--border-hairline);
    flex-shrink: 0;
  }

  .trash-entry-btn {
    width: 100%;
    height: 42px;
    padding: 0 10px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-secondary);
    font-size: 13px;
    font-weight: 500;
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: pointer;
    transition: background var(--duration-fast) var(--ease-apple),
      color var(--duration-fast) var(--ease-apple);
  }

  .trash-entry-btn:hover,
  .trash-entry-btn:active {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .trash-entry-left {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .trash-badge {
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: var(--radius-pill);
    background: var(--bg-active);
    color: var(--accent-primary);
    font-size: 11px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .mini-action {
    width: 24px;
    height: 24px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-tertiary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .mini-action:hover {
    background: var(--border-subtle);
    color: var(--text-primary);
  }

  .mini-action.danger:hover {
    color: #ff3b30;
    background: rgba(255, 59, 48, 0.14);
  }

  .inline-input-row {
    padding: 4px 2px;
  }

  .apple-input {
    width: 100%;
    box-sizing: border-box;
    height: 32px;
    padding: 0 8px;
    border-radius: 6px;
    border: 1px solid var(--accent-primary);
    background: var(--bg-canvas);
    color: var(--text-primary);
    font-size: 13px;
    outline: none;
  }

  .main-stage {
    flex: 1;
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    min-width: 0;
    position: relative;
  }

  .permission-banner {
    padding: 8px 16px;
    background: var(--bg-active);
    border-bottom: 1px solid var(--border-hairline);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: 13px;
    color: var(--accent-primary);
  }

  .perm-text {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .perm-btn {
    height: 28px;
    padding: 0 12px;
    border: none;
    border-radius: var(--radius-pill);
    background: var(--accent-primary);
    color: var(--accent-text);
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
    flex-shrink: 0;
  }

  .canvas-area {
    flex: 1;
    min-height: 0;
    position: relative;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  .preview-scroller {
    flex: 1;
    overflow-y: auto;
    padding: 44px 28px 140px 28px;
  }

  .empty-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 24px;
    text-align: center;
  }

  .empty-heading {
    margin: 0 0 8px 0;
    font-size: 18px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .empty-sub {
    margin: 0 0 22px 0;
    font-size: 13.5px;
    color: var(--text-tertiary);
    max-width: 320px;
    line-height: 1.5;
  }

  .cta-group {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }

  .open-cta {
    height: 38px;
    padding: 0 20px;
    border: none;
    border-radius: var(--radius-pill);
    background: var(--accent-primary);
    color: var(--accent-text);
    font-size: 14px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    transition: background var(--duration-fast) var(--ease-apple);
  }

  .open-cta:hover {
    background: var(--accent-hover);
  }

  .secondary-cta {
    height: 34px;
    padding: 0 16px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-pill);
    background: var(--bg-sidebar);
    color: var(--text-secondary);
    font-size: 13px;
    cursor: pointer;
  }

  .toast-capsule {
    position: absolute;
    bottom: 24px;
    left: 50%;
    transform: translateX(-50%);
    padding: 8px 16px;
    border-radius: var(--radius-pill);
    background: var(--bg-elevated);
    backdrop-filter: var(--blur-glass);
    -webkit-backdrop-filter: var(--blur-glass);
    border: 1px solid var(--border-subtle);
    box-shadow: var(--shadow-capsule);
    font-size: 13px;
    color: var(--text-primary);
    display: flex;
    align-items: center;
    gap: 12px;
    z-index: 55;
    max-width: 88vw;
  }

  .mobile-word-badge {
    display: none;
  }

  @media (max-width: 768px) {
    .mobile-word-badge {
      display: inline-flex;
      align-items: center;
      position: absolute;
      top: 8px;
      right: 12px;
      padding: 2px 8px;
      border-radius: var(--radius-pill);
      background: var(--bg-elevated);
      border: 1px solid var(--border-hairline);
      color: var(--text-tertiary);
      font-size: 11px;
      font-weight: 500;
      pointer-events: none;
      z-index: 20;
    }

    .toast-capsule {
      bottom: 16px;
    }

    .statusbar.hide-mobile-editing {
      display: none;
    }
  }

  .undo-btn {
    border: none;
    background: transparent;
    color: var(--accent-primary);
    font-size: 13px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
    padding: 0;
    flex-shrink: 0;
  }

  .statusbar {
    height: 30px;
    padding: 0 18px env(safe-area-inset-bottom, 0px) 18px;
    border-top: 1px solid var(--border-hairline);
    background: var(--bg-canvas);
    color: var(--text-tertiary);
    font-size: 12px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    user-select: none;
    flex-shrink: 0;
  }

  .dot {
    opacity: 0.5;
  }

  .selection-ai-pill {
    position: absolute;
    top: 12px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 35;
  }

  .sel-ai-btn {
    height: 32px;
    padding: 0 14px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    backdrop-filter: var(--blur-glass);
    -webkit-backdrop-filter: var(--blur-glass);
    box-shadow: var(--shadow-capsule);
    color: var(--accent-primary);
    font-size: 12.5px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
  }
</style>
