<!-- src/components/ExportModal.svelte -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { save } from '@tauri-apps/plugin-dialog';
  import { Share, X, Smartphone, FileSpreadsheet, Copy, Check } from 'lucide-svelte';
  import {
    DEFAULT_EXPORT_CONFIG,
    generateTextExport,
    generateVisualExport,
    generatePaginatedPngExport,
    type ExportConfig,
    type ExportFormat,
  } from '../lib/export/novelExporter';

  interface Props {
    open: boolean;
    fileName: string;
    content: string;
    isAndroid: boolean;
    downloadDir: string;
    workspaceDir: string;
    copiedPublish?: boolean;
    onCopyPublish?: () => void;
    onClose: () => void;
    onSuccess: (msg: string) => void;
  }

  let {
    open,
    fileName,
    content,
    isAndroid,
    downloadDir,
    workspaceDir,
    copiedPublish = false,
    onCopyPublish,
    onClose,
    onSuccess,
  }: Props = $props();

  let config = $state<ExportConfig>({ ...DEFAULT_EXPORT_CONFIG });
  let exporting = $state(false);
  let exportError = $state('');
  let androidDest = $state<'download' | 'workspace'>('download');

  $effect(() => {
    if (open) {
      exportError = '';
    }
  });

  function uint8ToBase64(bytes: Uint8Array): string {
    const chunkSize = 0x8000;
    const chunks: string[] = [];
    for (let i = 0; i < bytes.length; i += chunkSize) {
      const slice = bytes.subarray(i, i + chunkSize);
      chunks.push(String.fromCharCode(...slice));
    }
    return btoa(chunks.join(''));
  }

  const FORMAT_OPTIONS: { id: ExportFormat; label: string }[] = [
    { id: 'pdf', label: 'PDF' },
    { id: 'png-pages', label: 'PNG 单页' },
    { id: 'png', label: 'PNG 长图' },
    { id: 'txt', label: 'TXT' },
    { id: 'md', label: 'MD' },
    { id: 'html', label: 'HTML' },
  ];

  const isVisualFormat = $derived(
    config.format === 'pdf' || config.format === 'png' || config.format === 'png-pages'
  );

  async function resolveTargetPath(defaultFileName: string): Promise<string | null> {
    if (isAndroid) {
      const baseFolder =
        androidDest === 'workspace' && workspaceDir
          ? `${workspaceDir.replace(/\/+$/, '')}/exports`
          : downloadDir || '/storage/emulated/0/Download';
      await invoke('ensure_directory', { dirPath: baseFolder });
      return `${baseFolder}/${defaultFileName}`;
    }

    const ext = config.format === 'png-pages' ? 'png' : config.format;
    const picked = await save({
      defaultPath: defaultFileName,
      filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
    });
    return picked ?? null;
  }

  async function handleExport() {
    if (!content.trim()) {
      exportError = '当前文稿内容为空，无法导出';
      return;
    }
    exporting = true;
    exportError = '';

    try {
      const baseTitle = (fileName.replace(/\.md$/i, '') || '未命名短篇')
        .replace(/[/\\:*?"<>|]/g, '_')
        .trim() || '未命名短篇';
      const presetTag = config.preset === 'mobile-9-16' ? '_手机竖屏' : '_A4';
      const suffix = isVisualFormat ? presetTag : '';
      const ext = config.format === 'png-pages' ? 'png' : config.format;
      const defaultFileName = `${baseTitle}${suffix}.${ext}`;

      const targetPath = await resolveTargetPath(defaultFileName);
      if (!targetPath) {
        exporting = false;
        return;
      }

      if (config.format === 'png-pages') {
        const pageBytesList = await generatePaginatedPngExport(baseTitle, content, config);
        const total = pageBytesList.length;
        const baseNoExt = targetPath.replace(/\.png$/i, '');

        for (let i = 0; i < total; i++) {
          const pagePath = total === 1 ? `${baseNoExt}.png` : `${baseNoExt}_第${i + 1}页.png`;
          await invoke('save_binary_file_base64', {
            filePath: pagePath,
            base64Data: uint8ToBase64(pageBytesList[i]),
          });
        }

        const dirHint = targetPath.replace(/[/\\][^/\\]+$/, '');
        onSuccess(
          total === 1
            ? `已保存单张 PNG 至 ${baseNoExt}.png`
            : `已导出共 ${total} 张单页 PNG 至 ${dirHint}`
        );
        onClose();
      } else if (config.format === 'pdf' || config.format === 'png') {
        const bytes = await generateVisualExport(baseTitle, content, config);
        const base64Data = uint8ToBase64(bytes);
        await invoke('save_binary_file_base64', {
          filePath: targetPath,
          base64Data,
        });
        onSuccess(isAndroid ? `已保存至 ${targetPath}` : `已导出 ${defaultFileName}`);
        onClose();
      } else {
        const textOut = generateTextExport(baseTitle, content, config);
        await invoke('atomic_save_file', {
          filePath: targetPath,
          content: textOut,
        });
        onSuccess(isAndroid ? `已保存至 ${targetPath}` : `已导出 ${defaultFileName}`);
        onClose();
      }
    } catch (err) {
      exportError = `导出失败：${err instanceof Error ? err.message : String(err)}`;
    } finally {
      exporting = false;
    }
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="modal-backdrop" onclick={onClose}>
    <div class="export-sheet" onclick={(e) => e.stopPropagation()}>
      <header class="sheet-header">
        <div class="title-row">
          <Share size={17} strokeWidth={1.6} />
          <span>导出文稿</span>
        </div>
        <button class="close-btn" onclick={onClose}>
          <X size={17} strokeWidth={1.6} />
        </button>
      </header>

      <div class="sheet-body">
        {#if onCopyPublish}
          <button class="quick-copy-card" onclick={onCopyPublish}>
            <div class="qc-left">
              {#if copiedPublish}
                <Check size={16} strokeWidth={1.9} />
              {:else}
                <Copy size={16} strokeWidth={1.6} />
              {/if}
              <div class="qc-text">
                <span class="qc-title">{copiedPublish ? '已复制到剪贴板' : '一键复制为发布格式'}</span>
                <span class="qc-sub">自动补段首双全角空格，可直接粘贴至微信/微博</span>
              </div>
            </div>
          </button>
        {/if}

        <div class="field-group">
          <span class="field-label">导出格式</span>
          <div class="segmented-control">
            {#each FORMAT_OPTIONS as opt (opt.id)}
              <button
                class="seg-btn"
                class:active={config.format === opt.id}
                onclick={() => (config.format = opt.id)}
              >
                {opt.label}
              </button>
            {/each}
          </div>
        </div>

        {#if isAndroid}
          <div class="field-group">
            <span class="field-label">保存位置</span>
            <div class="segmented-control">
              <button
                class="seg-btn"
                class:active={androidDest === 'download'}
                onclick={() => (androidDest = 'download')}
              >
                系统 Download 目录
              </button>
              <button
                class="seg-btn"
                class:active={androidDest === 'workspace'}
                onclick={() => (androidDest = 'workspace')}
              >
                项目 exports 子目录
              </button>
            </div>
          </div>
        {/if}

        {#if isVisualFormat}
          <div class="field-group">
            <span class="field-label">版面尺寸预设</span>
            <div class="preset-grid">
              <button
                class="preset-card"
                class:active={config.preset === 'mobile-9-16'}
                onclick={() => {
                  config.preset = 'mobile-9-16';
                  config.paddingPx = 28;
                }}
              >
                <Smartphone size={18} strokeWidth={1.5} />
                <div class="preset-info">
                  <span class="preset-title">手机竖屏 (9:16)</span>
                  <span class="preset-desc">适合微信分享与手机阅读</span>
                </div>
              </button>

              <button
                class="preset-card"
                class:active={config.preset === 'a4'}
                onclick={() => {
                  config.preset = 'a4';
                  config.paddingPx = 56;
                }}
              >
                <FileSpreadsheet size={18} strokeWidth={1.5} />
                <div class="preset-info">
                  <span class="preset-title">标准 A4 打印版</span>
                  <span class="preset-desc">适合电脑审阅与打印归档</span>
                </div>
              </button>
            </div>
          </div>

          <div class="field-row">
            <div class="field-group half">
              <span class="field-label">字体风格</span>
              <div class="segmented-control">
                <button
                  class="seg-btn"
                  class:active={config.fontFamily === 'serif'}
                  onclick={() => (config.fontFamily = 'serif')}
                >
                  霞鹜文楷
                </button>
                <button
                  class="seg-btn"
                  class:active={config.fontFamily === 'sans'}
                  onclick={() => (config.fontFamily = 'sans')}
                >
                  思源黑体
                </button>
              </div>
            </div>

            <div class="field-group half">
              <span class="field-label">纸张底色</span>
              <div class="theme-dots">
                <button
                  class="swatch white"
                  class:active={config.paperTheme === 'white'}
                  onclick={() => (config.paperTheme = 'white')}
                  title="纯白纸张"
                ></button>
                <button
                  class="swatch warm"
                  class:active={config.paperTheme === 'warm'}
                  onclick={() => (config.paperTheme = 'warm')}
                  title="微暖护眼纸"
                ></button>
                <button
                  class="swatch dark"
                  class:active={config.paperTheme === 'dark'}
                  onclick={() => (config.paperTheme = 'dark')}
                  title="夜间深岩灰"
                ></button>
              </div>
            </div>
          </div>

          <div class="field-row">
            <div class="field-group half">
              <span class="field-label">字号：{config.fontSize}px</span>
              <input type="range" min="14" max="20" step="1" bind:value={config.fontSize} />
            </div>
            <div class="field-group half">
              <span class="field-label">行距：{config.lineHeight}</span>
              <input type="range" min="1.6" max="2.2" step="0.05" bind:value={config.lineHeight} />
            </div>
          </div>
        {/if}

        <label class="toggle-row">
          <span>段落首行缩进 2 个中文字符（2em）</span>
          <input type="checkbox" bind:checked={config.firstLineIndent} />
        </label>

        {#if exportError}
          <div class="export-error">{exportError}</div>
        {/if}
      </div>

      <footer class="sheet-footer">
        <button class="primary-export-btn" disabled={exporting} onclick={handleExport}>
          {exporting
            ? '正在生成排版文件…'
            : config.format === 'png-pages'
              ? '导出单页 PNG 图片'
              : `导出 ${config.format.toUpperCase()}`}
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
    z-index: 60;
  }

  .export-sheet {
    width: min(460px, 94vw);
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

  .field-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .field-row {
    display: flex;
    gap: 14px;
  }

  .half {
    flex: 1;
  }

  .field-label {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .segmented-control {
    display: flex;
    padding: 3px;
    border-radius: 10px;
    background: var(--bg-sidebar);
    border: 1px solid var(--border-hairline);
  }

  .seg-btn {
    flex: 1;
    height: 28px;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    transition: all var(--duration-fast) var(--ease-apple);
  }

  .seg-btn.active {
    background: var(--bg-canvas);
    color: var(--text-primary);
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.08);
  }

  .preset-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .preset-card {
    padding: 11px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-sidebar);
    color: var(--text-primary);
    display: flex;
    align-items: flex-start;
    gap: 8px;
    text-align: left;
    cursor: pointer;
    transition: all var(--duration-fast) var(--ease-apple);
  }

  .preset-card.active {
    border-color: var(--accent-primary);
    background: var(--bg-active);
  }

  .preset-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .preset-title {
    font-size: 12.5px;
    font-weight: 600;
  }

  .preset-desc {
    font-size: 11px;
    color: var(--text-tertiary);
  }

  .theme-dots {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 34px;
  }

  .swatch {
    width: 26px;
    height: 26px;
    border-radius: var(--radius-pill);
    border: 2px solid var(--border-subtle);
    cursor: pointer;
  }

  .swatch.white { background: #FFFFFF; }
  .swatch.warm { background: #FAF8F5; }
  .swatch.dark { background: #1C1C1E; }

  .swatch.active {
    border-color: var(--accent-primary);
    transform: scale(1.1);
  }

  .toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 13.5px;
    color: var(--text-primary);
    padding-top: 4px;
    cursor: pointer;
  }

  .sheet-footer {
    padding: 10px 20px 18px;
    flex-shrink: 0;
  }

  .primary-export-btn {
    width: 100%;
    height: 38px;
    border: none;
    border-radius: var(--radius-pill);
    background: var(--accent-primary);
    color: var(--accent-text);
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
  }

  .primary-export-btn:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .primary-export-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .export-error {
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--diff-del-bg);
    color: var(--diff-del-text);
    font-size: 12.5px;
    line-height: 1.45;
    word-break: break-all;
  }

  .quick-copy-card {
    width: 100%;
    padding: 11px 13px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-sidebar);
    color: var(--text-primary);
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: pointer;
    text-align: left;
    transition: background var(--duration-fast) var(--ease-apple);
  }

  .quick-copy-card:hover,
  .quick-copy-card:active {
    background: var(--bg-active);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .qc-left {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .qc-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .qc-title {
    font-size: 13.5px;
    font-weight: 600;
  }

  .qc-sub {
    font-size: 11.5px;
    color: var(--text-tertiary);
  }
</style>
