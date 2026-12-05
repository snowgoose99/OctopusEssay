// src/lib/export/novelExporter.ts
import { jsPDF } from 'jspdf';
import { formatNovelText } from '../formatter/formatNovelText';

export type ExportFormat = 'pdf' | 'png-pages' | 'png' | 'html' | 'txt' | 'md';
export type PagePreset = 'mobile-9-16' | 'a4';
export type PaperTheme = 'white' | 'warm' | 'dark';

export interface ExportConfig {
  format: ExportFormat;
  preset: PagePreset;
  fontFamily: 'sans' | 'serif';
  fontSize: number;      // 手机版建议 16，A4 建议 15
  lineHeight: number;    // 建议 1.85
  paddingPx: number;     // 手机版建议 28，A4 建议 56
  firstLineIndent: boolean;
  paperTheme: PaperTheme;
}

export const DEFAULT_EXPORT_CONFIG: ExportConfig = {
  format: 'pdf',
  preset: 'mobile-9-16',
  fontFamily: 'serif',
  fontSize: 16,
  lineHeight: 1.85,
  paddingPx: 28,
  firstLineIndent: true,
  paperTheme: 'warm',
};

const PAPER_STYLES: Record<PaperTheme, { bg: string; fg: string; sub: string; rule: string }> = {
  white: { bg: '#FFFFFF', fg: '#1D1D1F', sub: '#86868B', rule: '#E5E5EA' },
  warm: { bg: '#FAF8F5', fg: '#2C2A29', sub: '#8C857B', rule: '#E6E0D6' },
  dark: { bg: '#1C1C1E', fg: '#E5E5EA', sub: '#8E8E93', rule: '#38383A' },
};

type SemanticBlock =
  | { type: 'h1' | 'h2' | 'h3'; text: string }
  | { type: 'p'; text: string }
  | { type: 'blockquote'; lines: string[] }
  | { type: 'hr' };

// 避头标点（不应孤立出现在新行开头）
const NO_LINE_START_PUNCT = new Set([
  '，', '。', '！', '？', '；', '：', '、', '”', '’', '）', '》', '】', '」', '』', '…', '—',
  ',', '.', '!', '?', ';', ':', ')', ']', '}',
]);

function escapeHtml(str: string): string {
  return str
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');
}

function parseSemanticBlocks(mdText: string): SemanticBlock[] {
  const cleaned = formatNovelText(mdText, { hardIndentInSource: false }).output;
  const withoutFrontMatter = cleaned.replace(/^---[\s\S]*?---\r?\n?/m, '');
  const lines = withoutFrontMatter.replace(/\r\n?/g, '\n').split('\n');

  const blocks: SemanticBlock[] = [];
  let quoteLines: string[] = [];

  const flushQuote = () => {
    if (quoteLines.length > 0) {
      blocks.push({ type: 'blockquote', lines: [...quoteLines] });
      quoteLines = [];
    }
  };

  for (const rawLine of lines) {
    const trimmed = rawLine.trim();
    if (!trimmed) {
      flushQuote();
      continue;
    }

    if (trimmed.startsWith('> ')) {
      quoteLines.push(trimmed.slice(2).trim());
      continue;
    }
    flushQuote();

    if (trimmed.startsWith('### ')) {
      blocks.push({ type: 'h3', text: trimmed.slice(4).trim() });
    } else if (trimmed.startsWith('## ')) {
      blocks.push({ type: 'h2', text: trimmed.slice(3).trim() });
    } else if (trimmed.startsWith('# ')) {
      blocks.push({ type: 'h1', text: trimmed.slice(2).trim() });
    } else if (/^([-*_])(?:\s*\1){2,}$/.test(trimmed)) {
      blocks.push({ type: 'hr' });
    } else {
      // 剥离段首残留的全角或半角空格，统一由渲染引擎按 firstLineIndent 精确控制缩进
      const body = trimmed.replace(/^[ \t\u3000]+/, '');
      if (body) {
        blocks.push({ type: 'p', text: body });
      }
    }
  }
  flushQuote();
  return blocks;
}

function buildFontStack(fontFamily: 'sans' | 'serif'): string {
  return fontFamily === 'serif'
    ? '"LXGW WenKai", "Noto Serif SC", "Source Han Serif SC", "Songti SC", "STSong", serif'
    : '"PingFang SC", "Source Han Sans SC", "Noto Sans CJK SC", "Microsoft YaHei", sans-serif';
}

function buildInlineCss(config: ExportConfig): string {
  const palette = PAPER_STYLES[config.paperTheme];
  return `
    box-sizing: border-box;
    background-color: ${palette.bg};
    color: ${palette.fg};
    font-family: ${buildFontStack(config.fontFamily)};
    font-size: ${config.fontSize}px;
    line-height: ${config.lineHeight};
    letter-spacing: 0.02em;
    word-break: break-word;
  `;
}

export function generateTextExport(title: string, rawMarkdown: string, config: ExportConfig): string {
  const formatted = formatNovelText(rawMarkdown, { hardIndentInSource: false }).output;

  if (config.format === 'md') {
    return formatted;
  }

  const blocks = parseSemanticBlocks(rawMarkdown);

  if (config.format === 'txt') {
    return blocks
      .map((b) => {
        if (b.type === 'h1' || b.type === 'h2' || b.type === 'h3') return b.text;
        if (b.type === 'hr') return '——————';
        if (b.type === 'blockquote') return b.lines.map((l) => `> ${l}`).join('\n');
        return config.firstLineIndent ? `　　${b.text}` : b.text;
      })
      .join('\n\n');
  }

  const palette = PAPER_STYLES[config.paperTheme];
  const blocksHtml = blocks
    .map((b) => {
      if (b.type === 'h1') return `<h1>${escapeHtml(b.text)}</h1>`;
      if (b.type === 'h2') return `<h2>${escapeHtml(b.text)}</h2>`;
      if (b.type === 'h3') return `<h3>${escapeHtml(b.text)}</h3>`;
      if (b.type === 'hr') return '<hr />';
      if (b.type === 'blockquote') {
        return `<blockquote><p>${b.lines.map(escapeHtml).join('<br />')}</p></blockquote>`;
      }
      return `<p>${escapeHtml(b.text)}</p>`;
    })
    .join('\n');

  return `<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>${escapeHtml(title)}</title>
<style>
  body { margin: 0; padding: 32px 20px; background: ${palette.bg}; color: ${palette.fg}; }
  article { max-width: 680px; margin: 0 auto; ${buildInlineCss(config)} }
  h1 { font-size: 1.55em; margin: 0 0 1.2em 0; font-weight: 700; text-indent: 0; }
  h2 { font-size: 1.28em; margin: 1.6em 0 0.8em 0; font-weight: 600; text-indent: 0; }
  h3 { font-size: 1.12em; margin: 1.4em 0 0.6em 0; font-weight: 600; text-indent: 0; }
  p { margin: 0 0 1em 0; ${config.firstLineIndent ? 'text-indent: 2em;' : ''} }
  blockquote { margin: 1.2em 0; padding-left: 1em; border-left: 3px solid ${palette.rule}; color: ${palette.sub}; }
  blockquote p { text-indent: 0; }
  hr { border: none; border-top: 1px solid ${palette.rule}; margin: 2em auto; width: 36%; }
</style>
</head>
<body><article>${blocksHtml}</article></body>
</html>`;
}

// ==================== 原生 Canvas 2D 中文小说排版引擎 ====================

interface RenderLineItem {
  kind: 'text' | 'hr';
  text?: string;
  font?: string;
  color?: string;
  align?: 'left' | 'center';
  xOffset: number;       // 相对正文左边距的偏移（含首行缩进 2em 或引用缩进）
  height: number;        // 行高
  marginTop: number;     // 行前额外间距（段落/标题上间距）
  marginBottom: number;  // 行后额外间距（段落/标题下间距）
  quoteBar?: boolean;    // 是否绘制左侧引用竖线
}

function ensureDocumentTitleBlock(blocks: SemanticBlock[], title: string): SemanticBlock[] {
  const cleanTitle = title.trim();
  if (!cleanTitle) return blocks;
  if (blocks.length > 0 && blocks[0].type === 'h1') {
    return blocks;
  }
  return [{ type: 'h1', text: cleanTitle }, ...blocks];
}

function wrapTextToLines(
  ctx: CanvasRenderingContext2D,
  text: string,
  maxWidth: number,
  firstLineIndentPx: number
): string[] {
  const chars = Array.from(text);
  const lines: string[] = [];
  let current = '';
  let isFirst = true;

  for (let i = 0; i < chars.length; i++) {
    const ch = chars[i];
    const limit = isFirst ? Math.max(40, maxWidth - firstLineIndentPx) : maxWidth;
    const candidate = current + ch;

    if (current.length > 0 && ctx.measureText(candidate).width > limit) {
      // 避头标点处理：若当前字符是行首禁则标点，尽量附着在本行末尾
      if (NO_LINE_START_PUNCT.has(ch) && ctx.measureText(candidate).width <= limit + 16) {
        lines.push(candidate);
        current = '';
        isFirst = false;
      } else {
        lines.push(current);
        current = ch;
        isFirst = false;
      }
    } else {
      current = candidate;
    }
  }

  if (current.length > 0) {
    lines.push(current);
  }
  return lines.length > 0 ? lines : [''];
}

function layoutBlocksToLines(
  ctx: CanvasRenderingContext2D,
  blocks: SemanticBlock[],
  contentWidth: number,
  config: ExportConfig,
  palette: { bg: string; fg: string; sub: string; rule: string }
): RenderLineItem[] {
  const items: RenderLineItem[] = [];
  const fontStack = buildFontStack(config.fontFamily);
  const baseFontSize = config.fontSize;
  const baseLineHeight = Math.round(baseFontSize * config.lineHeight);
  const indentPx = config.firstLineIndent ? baseFontSize * 2 : 0;

  blocks.forEach((block, blockIdx) => {
    const isFirstBlock = blockIdx === 0;

    if (block.type === 'hr') {
      items.push({
        kind: 'hr',
        xOffset: 0,
        height: 24,
        marginTop: isFirstBlock ? 0 : 12,
        marginBottom: 14,
      });
      return;
    }

    if (block.type === 'h1' || block.type === 'h2' || block.type === 'h3') {
      const isDocTitle = block.type === 'h1' && isFirstBlock;
      const scale = isDocTitle ? 1.75 : block.type === 'h1' ? 1.5 : block.type === 'h2' ? 1.25 : 1.1;
      const weight = block.type === 'h1' ? 700 : 600;
      const size = Math.round(baseFontSize * scale);
      const lh = Math.round(size * 1.42);
      const font = `${weight} ${size}px ${fontStack}`;
      ctx.font = font;

      const wrapped = wrapTextToLines(ctx, block.text, contentWidth, 0);
      wrapped.forEach((line, idx) => {
        items.push({
          kind: 'text',
          text: line,
          font,
          color: palette.fg,
          align: isDocTitle ? 'center' : 'left',
          xOffset: 0,
          height: lh,
          marginTop: isDocTitle
            ? idx === 0
              ? Math.round(baseFontSize * 0.45)
              : 0
            : idx === 0 && !isFirstBlock
              ? Math.round(size * 0.65)
              : 0,
          marginBottom: isDocTitle
            ? idx === wrapped.length - 1
              ? Math.round(baseFontSize * 1.35)
              : 0
            : idx === wrapped.length - 1
              ? Math.round(size * 0.55)
              : 0,
        });
      });
      return;
    }

    if (block.type === 'blockquote') {
      const font = `400 ${Math.round(baseFontSize * 0.95)}px ${fontStack}`;
      const lh = Math.round(baseFontSize * 0.95 * config.lineHeight);
      const quoteIndent = 16;
      ctx.font = font;

      const allQuoteWrapped: string[] = [];
      for (const ql of block.lines) {
        allQuoteWrapped.push(...wrapTextToLines(ctx, ql, contentWidth - quoteIndent, 0));
      }

      allQuoteWrapped.forEach((line, idx) => {
        items.push({
          kind: 'text',
          text: line,
          font,
          color: palette.sub,
          xOffset: quoteIndent,
          height: lh,
          marginTop: idx === 0 && !isFirstBlock ? 8 : 0,
          marginBottom: idx === allQuoteWrapped.length - 1 ? 14 : 0,
          quoteBar: true,
        });
      });
      return;
    }

    // 普通正文段落：严格支持首行缩进 2 字符（2 * fontSize）
    const font = `400 ${baseFontSize}px ${fontStack}`;
    ctx.font = font;
    const wrapped = wrapTextToLines(ctx, block.text, contentWidth, indentPx);

    wrapped.forEach((line, idx) => {
      items.push({
        kind: 'text',
        text: line,
        font,
        color: palette.fg,
        xOffset: idx === 0 ? indentPx : 0,
        height: baseLineHeight,
        marginTop: 0,
        marginBottom: idx === wrapped.length - 1 ? Math.round(baseFontSize * 0.72) : 0,
      });
    });
  });

  return items;
}

function drawItemsOnCanvas(
  ctx: CanvasRenderingContext2D,
  items: RenderLineItem[],
  startX: number,
  startY: number,
  contentWidth: number,
  palette: { bg: string; fg: string; sub: string; rule: string }
) {
  let y = startY;
  ctx.textBaseline = 'middle';

  for (const item of items) {
    y += item.marginTop;

    if (item.kind === 'hr') {
      const lineW = Math.round(contentWidth * 0.36);
      const lineX = startX + Math.round((contentWidth - lineW) / 2);
      const lineY = Math.round(y + item.height / 2);
      ctx.strokeStyle = palette.rule;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(lineX, lineY);
      ctx.lineTo(lineX + lineW, lineY);
      ctx.stroke();
    } else {
      if (item.quoteBar) {
        ctx.fillStyle = palette.rule;
        ctx.fillRect(startX, y + 2, 3, item.height - 2);
      }
      ctx.font = item.font ?? '';
      ctx.fillStyle = item.color ?? palette.fg;
      if (item.align === 'center') {
        ctx.textAlign = 'center';
        ctx.fillText(item.text ?? '', startX + contentWidth / 2, y + item.height / 2);
        ctx.textAlign = 'left';
      } else {
        ctx.textAlign = 'left';
        ctx.fillText(item.text ?? '', startX + item.xOffset, y + item.height / 2);
      }
    }

    y += item.height + item.marginBottom;
  }
}

function dataUrlToUint8Array(dataUrl: string): Uint8Array {
  const base64 = dataUrl.split(',')[1] ?? '';
  const binStr = atob(base64);
  const out = new Uint8Array(binStr.length);
  for (let i = 0; i < binStr.length; i++) {
    out[i] = binStr.charCodeAt(i);
  }
  return out;
}

function paginateItems(
  allItems: RenderLineItem[],
  maxBodyHeight: number
): RenderLineItem[][] {
  const pages: RenderLineItem[][] = [[]];
  let currentY = 0;

  for (const item of allItems) {
    const isPageStart = pages[pages.length - 1].length === 0;
    const effectiveTop = isPageStart ? 0 : item.marginTop;
    const needed = effectiveTop + item.height + item.marginBottom;

    if (!isPageStart && currentY + needed > maxBodyHeight) {
      pages.push([{ ...item, marginTop: 0 }]);
      currentY = item.height + item.marginBottom;
    } else {
      pages[pages.length - 1].push(isPageStart ? { ...item, marginTop: 0 } : item);
      currentY += needed;
    }
  }
  return pages;
}

function renderSinglePageToCanvas(
  pageCtx: CanvasRenderingContext2D,
  pageItems: RenderLineItem[],
  pageIndex: number,
  totalPages: number,
  title: string,
  pageWidth: number,
  pageHeight: number,
  padX: number,
  padTop: number,
  padBottom: number,
  contentWidth: number,
  renderScale: number,
  palette: { bg: string; fg: string; sub: string; rule: string }
) {
  pageCtx.setTransform(1, 0, 0, 1, 0, 0);
  pageCtx.scale(renderScale, renderScale);
  pageCtx.fillStyle = palette.bg;
  pageCtx.fillRect(0, 0, pageWidth, pageHeight);

  drawItemsOnCanvas(pageCtx, pageItems, padX, padTop, contentWidth, palette);

  const footerY = pageHeight - Math.round(padBottom * 0.65);
  pageCtx.font = `400 11px ${buildFontStack('sans')}`;
  pageCtx.fillStyle = palette.sub;
  pageCtx.textBaseline = 'middle';
  pageCtx.textAlign = 'left';
  pageCtx.fillText(title, padX, footerY);
  pageCtx.textAlign = 'right';
  pageCtx.fillText(`${pageIndex + 1} / ${totalPages}`, pageWidth - padX, footerY);
  pageCtx.textAlign = 'left';
}

/**
 * 导出按手机竖屏 (9:16) 或 A4 纸尺寸精准分页的单张 PNG 图片数组
 */
export async function generatePaginatedPngExport(
  title: string,
  rawMarkdown: string,
  config: ExportConfig
): Promise<Uint8Array[]> {
  if (config.fontFamily === 'serif' && typeof document !== 'undefined' && document.fonts?.load) {
    try {
      await document.fonts.load(`400 ${config.fontSize}px "LXGW WenKai"`);
      await document.fonts.load(`700 ${Math.round(config.fontSize * 1.5)}px "LXGW WenKai"`);
    } catch {
      // 忽略预加载异常
    }
  }

  const palette = PAPER_STYLES[config.paperTheme];
  const blocks = ensureDocumentTitleBlock(parseSemanticBlocks(rawMarkdown), title);
  const pageWidth = config.preset === 'mobile-9-16' ? 390 : 794;
  const pageHeight = config.preset === 'mobile-9-16' ? 693 : 1123;
  const padX = config.paddingPx;
  const padTop = Math.round(config.paddingPx * 1.15);
  const padBottom = Math.round(config.paddingPx * 1.05);
  const contentWidth = pageWidth - padX * 2;
  const footerHeight = 28;
  const maxBodyHeight = pageHeight - padTop - padBottom - footerHeight;

  const measureCanvas = document.createElement('canvas');
  const measureCtx = measureCanvas.getContext('2d');
  if (!measureCtx) throw new Error('当前环境不支持 Canvas 2D 排版渲染');

  const allItems = layoutBlocksToLines(measureCtx, blocks, contentWidth, config, palette);
  const pages = paginateItems(allItems, maxBodyHeight);

  const renderScale = config.preset === 'mobile-9-16' ? 2.5 : 2;
  const pageCanvas = document.createElement('canvas');
  pageCanvas.width = Math.round(pageWidth * renderScale);
  pageCanvas.height = Math.round(pageHeight * renderScale);
  const pageCtx = pageCanvas.getContext('2d');
  if (!pageCtx) throw new Error('创建 PNG 分页画布失败');

  const outputs: Uint8Array[] = [];
  for (let i = 0; i < pages.length; i++) {
    renderSinglePageToCanvas(
      pageCtx,
      pages[i],
      i,
      pages.length,
      title,
      pageWidth,
      pageHeight,
      padX,
      padTop,
      padBottom,
      contentWidth,
      renderScale,
      palette
    );
    outputs.push(dataUrlToUint8Array(pageCanvas.toDataURL('image/png')));
  }
  return outputs;
}

export async function generateVisualExport(
  title: string,
  rawMarkdown: string,
  config: ExportConfig
): Promise<Uint8Array> {
  // 确保内嵌的霞鹜文楷字体已在 Canvas 渲染前加载就绪
  if (config.fontFamily === 'serif' && typeof document !== 'undefined' && document.fonts?.load) {
    try {
      await document.fonts.load(`400 ${config.fontSize}px "LXGW WenKai"`);
      await document.fonts.load(`700 ${Math.round(config.fontSize * 1.75)}px "LXGW WenKai"`);
    } catch {
      // 忽略字体预加载异常，回退系统衬线体
    }
  }

  const palette = PAPER_STYLES[config.paperTheme];
  const blocks = ensureDocumentTitleBlock(parseSemanticBlocks(rawMarkdown), title);

  // 逻辑版心像素尺寸
  const pageWidth = config.preset === 'mobile-9-16' ? 390 : 794;
  const pageHeight = config.preset === 'mobile-9-16' ? 693 : 1123;
  const padX = config.paddingPx;
  const padTop = Math.round(config.paddingPx * 1.15);
  const padBottom = Math.round(config.paddingPx * 1.05);
  const contentWidth = pageWidth - padX * 2;

  const measureCanvas = document.createElement('canvas');
  const measureCtx = measureCanvas.getContext('2d');
  if (!measureCtx) {
    throw new Error('当前环境不支持 Canvas 2D 排版渲染');
  }

  const allItems = layoutBlocksToLines(measureCtx, blocks, contentWidth, config, palette);

  // 1. PNG 长图导出
  if (config.format === 'png') {
    let totalBodyHeight = 0;
    for (const item of allItems) {
      totalBodyHeight += item.marginTop + item.height + item.marginBottom;
    }
    const footerSpace = 36;
    const totalHeight = Math.max(240, padTop + totalBodyHeight + padBottom + footerSpace);

    // 防止超长小说超过 Android WebView Canvas 单边最大纹理尺寸（16384px）
    const maxCanvasDim = 14000;
    const scale = Math.min(2.2, maxCanvasDim / Math.max(pageWidth, totalHeight));

    const canvas = document.createElement('canvas');
    canvas.width = Math.round(pageWidth * scale);
    canvas.height = Math.round(totalHeight * scale);
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('创建 PNG 画布失败');

    ctx.scale(scale, scale);
    ctx.fillStyle = palette.bg;
    ctx.fillRect(0, 0, pageWidth, totalHeight);

    drawItemsOnCanvas(ctx, allItems, padX, padTop, contentWidth, palette);

    // 长图底部署名水印栏
    ctx.font = `400 11px ${buildFontStack('sans')}`;
    ctx.fillStyle = palette.sub;
    ctx.textBaseline = 'middle';
    ctx.fillText(title, padX, totalHeight - Math.round(padBottom * 0.65));

    const dataUrl = canvas.toDataURL('image/png');
    return dataUrlToUint8Array(dataUrl);
  }

  // 2. PDF 按行智能分页导出（使用标准 pt 单位，彻底规避 jsPDF px 缩放裁剪问题）
  const footerHeight = 28;
  const maxBodyHeight = pageHeight - padTop - padBottom - footerHeight;
  const pages: RenderLineItem[][] = [[]];
  let currentY = 0;

  for (const item of allItems) {
    const isPageStart = pages[pages.length - 1].length === 0;
    const effectiveTop = isPageStart ? 0 : item.marginTop;
    const needed = effectiveTop + item.height + item.marginBottom;

    if (!isPageStart && currentY + needed > maxBodyHeight) {
      pages.push([{ ...item, marginTop: 0 }]);
      currentY = item.height + item.marginBottom;
    } else {
      pages[pages.length - 1].push(isPageStart ? { ...item, marginTop: 0 } : item);
      currentY += needed;
    }
  }

  const pdfW = config.preset === 'mobile-9-16' ? 360 : 595.28;
  const pdfH = config.preset === 'mobile-9-16' ? 640 : 841.89;

  const pdf = new jsPDF({
    orientation: 'portrait',
    unit: 'pt',
    format: [pdfW, pdfH],
    compress: true,
  });

  const renderScale = 2;
  const pageCanvas = document.createElement('canvas');
  pageCanvas.width = pageWidth * renderScale;
  pageCanvas.height = pageHeight * renderScale;
  const pageCtx = pageCanvas.getContext('2d');
  if (!pageCtx) throw new Error('创建 PDF 渲染画布失败');

  for (let i = 0; i < pages.length; i++) {
    if (i > 0) {
      pdf.addPage([pdfW, pdfH], 'portrait');
    }

    pageCtx.setTransform(1, 0, 0, 1, 0, 0);
    pageCtx.scale(renderScale, renderScale);
    pageCtx.fillStyle = palette.bg;
    pageCtx.fillRect(0, 0, pageWidth, pageHeight);

    drawItemsOnCanvas(pageCtx, pages[i], padX, padTop, contentWidth, palette);

    // 页脚：左侧篇名，右侧页码
    const footerY = pageHeight - Math.round(padBottom * 0.65);
    pageCtx.font = `400 11px ${buildFontStack('sans')}`;
    pageCtx.fillStyle = palette.sub;
    pageCtx.textBaseline = 'middle';
    pageCtx.textAlign = 'left';
    pageCtx.fillText(title, padX, footerY);
    pageCtx.textAlign = 'right';
    pageCtx.fillText(`${i + 1} / ${pages.length}`, pageWidth - padX, footerY);
    pageCtx.textAlign = 'left';

    const imgData = pageCanvas.toDataURL('image/jpeg', 0.92);
    pdf.addImage(imgData, 'JPEG', 0, 0, pdfW, pdfH);
  }

  return new Uint8Array(pdf.output('arraybuffer'));
}
