// src/lib/export/novelExporter.test.ts
import { describe, expect, it } from 'vitest';
import {
  DEFAULT_EXPORT_CONFIG,
  generateTextExport,
  type ExportConfig,
} from './novelExporter';

describe('novelExporter 文本与排版导出逻辑', () => {
  const sampleStory = [
    '# 雨夜车站',
    '第一段话，他推开了玻璃门。',
    '第二段话，窗外下着细密的雨。',
    '',
    '　　第三段话，原本带了全角空格。',
    '',
    '> 引用段落不应当被首行缩进',
    '',
    '---',
    '',
    '最后一段。',
  ].join('\n');

  it('1. TXT 导出开启首行缩进时，单换行与双换行段落都准确缩进两个全角空格，且不重复缩进', () => {
    const cfg: ExportConfig = { ...DEFAULT_EXPORT_CONFIG, format: 'txt', firstLineIndent: true };
    const out = generateTextExport('雨夜车站', sampleStory, cfg);
    expect(out).toContain('雨夜车站\n\n　　第一段话，他推开了玻璃门。');
    expect(out).toContain('　　第二段话，窗外下着细密的雨。');
    expect(out).toContain('　　第三段话，原本带了全角空格。');
    expect(out).not.toContain('　　　　第三段话');
    expect(out).toContain('> 引用段落不应当被首行缩进');
    expect(out).toContain('——————');
  });

  it('2. TXT 导出关闭首行缩进时，段落前不加全角空格', () => {
    const cfg: ExportConfig = { ...DEFAULT_EXPORT_CONFIG, format: 'txt', firstLineIndent: false };
    const out = generateTextExport('雨夜车站', sampleStory, cfg);
    expect(out).not.toContain('　　');
    expect(out).toContain('第一段话，他推开了玻璃门。');
  });

  it('3. HTML 导出将单换行正文拆分为独立 <p> 标签，并应用 text-indent: 2em', () => {
    const cfg: ExportConfig = { ...DEFAULT_EXPORT_CONFIG, format: 'html', firstLineIndent: true };
    const out = generateTextExport('雨夜车站', sampleStory, cfg);
    expect(out).toContain('text-indent: 2em;');
    expect(out).toContain('<h1>雨夜车站</h1>');
    expect(out).toContain('<p>第一段话，他推开了玻璃门。</p>');
    expect(out).toContain('<p>第二段话，窗外下着细密的雨。</p>');
    expect(out).toContain('<p>第三段话，原本带了全角空格。</p>');
    expect(out).toContain('<blockquote><p>引用段落不应当被首行缩进</p></blockquote>');
    expect(out).toContain('<hr />');
  });
});
