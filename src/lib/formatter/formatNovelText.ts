// src/lib/formatter/formatNovelText.ts

export interface FormatOptions {
  trimTrailingSpaces: boolean;        // 默认 true
  removeLeadingIndent: boolean;       // 默认 true
  collapseBlankLines: boolean;        // 默认 true
  removeParagraphBlankLines?: boolean; // 默认 false（开启后自动清除普通正文段间多余空行，保留标题/分割线/代码块结构空行）
  removeCjkInnerSpaces: boolean;      // 默认 true
  addCjkLatinSpacing: boolean;        // 默认 true
  convertPunctuation: boolean;        // 默认 true
  ensureHeadingBlankLine: boolean;    // 默认 true
  convertToTraditional?: boolean;     // 默认 false
  hardIndentInSource?: boolean;       // 默认 false（危险项，默认关闭）
}

export const DEFAULT_FORMAT_OPTIONS: FormatOptions = {
  trimTrailingSpaces: true,
  removeLeadingIndent: true,
  collapseBlankLines: true,
  removeParagraphBlankLines: false,
  removeCjkInnerSpaces: true,
  addCjkLatinSpacing: true,
  convertPunctuation: true,
  ensureHeadingBlankLine: true,
  convertToTraditional: false,
  hardIndentInSource: false,
};

export interface FormatChange {
  type: string;
  line: number;
  before: string;
  after: string;
}

export interface FormatResult {
  output: string;
  changes: FormatChange[];
  stats: {
    removedSpaces: number;
    mergedBlankLines: number;
    convertedPunctuation: number;
  };
}

const CJK_CHAR = '\\u4e00-\\u9fa5\\u3400-\\u4dbf\\uf900-\\ufaff';
const RE_CJK_INNER_SPACE = new RegExp(`([${CJK_CHAR}])[ \\t\\u3000]+([${CJK_CHAR}])`, 'g');
const RE_CJK_BEFORE_LATIN = new RegExp(`([${CJK_CHAR}])([A-Za-z0-9])`, 'g');
const RE_LATIN_BEFORE_CJK = new RegExp(`([A-Za-z0-9])([${CJK_CHAR}])`, 'g');
const RE_HORIZONTAL_RULE = /^\s*([-*_])(?:\s*\1){2,}\s*$/;
const RE_HEADING = /^\s*#{1,6}(?:\s+|$)/;
const RE_BLOCKQUOTE_OR_LIST = /^\s*(?:>\s?|[-*+]\s+|\d+\.\s+)/;

// 常用简繁对照表（可扩展接入完整词库）
const SIMPLE_TO_TRAD_MAP: Record<string, string> = {
  这: '這', 个: '個', 们: '們', 来: '來', 说: '說', 时: '時', 间: '間',
  门: '門', 开: '開', 关: '關', 听: '聽', 见: '見', 觉: '覺', 得: '得',
  过: '過', 还: '還', 没: '沒', 对: '對', 错: '錯', 爱: '愛', 恋: '戀',
  风: '風', 雨: '雨', 云: '雲', 电: '電', 车: '車', 书: '書', 写: '寫',
  纸: '紙', 笔: '筆', 话: '話', 语: '語', 声: '聲', 音: '音', 影: '影',
  梦: '夢', 醒: '醒', 泪: '淚', 眼: '眼', 脸: '臉', 手: '手', 心: '心',
  里: '裡', 后: '後', 发: '發', 现: '現', 点: '點', 头: '頭', 边: '邊',
  长: '長', 张: '張', 轻: '輕', 远: '遠', 近: '近', 处: '處',
};

function convertSimplifiedToTraditional(text: string): string {
  return text.replace(/[\u4e00-\u9fa5]/g, (ch) => SIMPLE_TO_TRAD_MAP[ch] ?? ch);
}

/**
 * 保护行内代码与 URL，避免标点与空格规则破坏链接或代码片段
 */
function maskInlineProtected(line: string): { masked: string; tokens: string[] } {
  const tokens: string[] = [];
  const stash = (match: string) => {
    const id = tokens.length;
    tokens.push(match);
    return `\uE000${id}\uE001`;
  };

  const masked = line
    // 1. 行内代码 `...`
    .replace(/`[^`]+`/g, stash)
    // 2. Markdown 链接与图片中的 (url) 部分（连同圆括号一并保护，防止半角括号被转为全角破坏语法）
    .replace(/(\]\()([^)\s]+\))/g, (_full, bracketCloseAndOpenParen, rest) => `]${stash('(' + rest)}`)
    // 3. 裸露的 http/https 链接
    .replace(/https?:\/\/[^\s)）\]】」』>]+/g, stash);

  return { masked, tokens };
}

function unmaskInlineProtected(masked: string, tokens: string[]): string {
  return masked.replace(/\uE000(\d+)\uE001/g, (_full, idx) => tokens[Number(idx)] ?? '');
}

interface QuoteState {
  inDouble: boolean;
  inSingle: boolean;
}

/**
 * 转换中文标点（含智能配对弯引号状态机、行内破折号、省略号与全角常规标点）
 */
function convertChinesePunctuation(
  text: string,
  state: QuoteState,
  onCount: (n: number) => void
): string {
  let count = 0;

  // 1. 省略号规范化：...... / ... / 。。。 -> ……
  let out = text.replace(/\.{6}|\.{3}|。{3,}/g, () => {
    count++;
    return '……';
  });

  // 2. 段落内破折号：-- 或 --- -> ——（注：独占一行的分割线已在调用前过滤）
  out = out.replace(/---?/g, () => {
    count++;
    return '——';
  });

  // 3. 常规半角标点转全角（跳过小数点如 3.14）
  out = out
    .replace(/,/g, () => { count++; return '，'; })
    .replace(/(?<!\d)\.(?!\d)/g, () => { count++; return '。'; })
    .replace(/\?/g, () => { count++; return '？'; })
    .replace(/!/g, () => { count++; return '！'; })
    .replace(/:/g, () => { count++; return '：'; })
    .replace(/;/g, () => { count++; return '；'; })
    .replace(/\(/g, () => { count++; return '（'; })
    .replace(/\)/g, () => { count++; return '）'; });

  // 4. 引号智能配对状态机
  // 若段落一开头就出现直双引号，视为新起一段对话，重置为开引号状态，防止跨段错乱
  if (/^\s*"/.test(out)) {
    state.inDouble = false;
  }
  if (/^\s*'/.test(out)) {
    state.inSingle = false;
  }

  let result = '';
  for (let i = 0; i < out.length; i++) {
    const ch = out[i];
    const prev = i > 0 ? out[i - 1] : '';
    const next = i + 1 < out.length ? out[i + 1] : '';

    if (ch === '"') {
      count++;
      if (!state.inDouble) {
        result += '“';
        state.inDouble = true;
      } else {
        result += '”';
        state.inDouble = false;
      }
    } else if (ch === "'") {
      // 排除英文单词内部的撇号（如 it's, don't）
      const isEnglishApostrophe = /[A-Za-z]/.test(prev) && /[A-Za-z]/.test(next);
      if (isEnglishApostrophe) {
        result += ch;
      } else {
        count++;
        if (!state.inSingle) {
          result += '‘';
          state.inSingle = true;
        } else {
          result += '’';
          state.inSingle = false;
        }
      }
    } else {
      result += ch;
    }
  }

  onCount(count);
  return result;
}

export function formatNovelText(
  input: string,
  partialOptions: Partial<FormatOptions> = {}
): FormatResult {
  const options: FormatOptions = { ...DEFAULT_FORMAT_OPTIONS, ...partialOptions };
  const normalized = input.replace(/\r\n?/g, '\n');
  const rawLines = normalized.split('\n');

  const stats = {
    removedSpaces: 0,
    mergedBlankLines: 0,
    convertedPunctuation: 0,
  };
  const changes: FormatChange[] = [];

  // 第一步：识别保护区块（YAML Front Matter 与围栏代码块）
  const isProtected = new Array<boolean>(rawLines.length).fill(false);
  let idx = 0;

  // 检测顶部 YAML Front Matter
  if (rawLines.length > 0 && rawLines[0].trim() === '---') {
    for (let j = 1; j < rawLines.length; j++) {
      const trimmed = rawLines[j].trim();
      if (trimmed === '---' || trimmed === '...') {
        for (let k = 0; k <= j; k++) {
          isProtected[k] = true;
        }
        idx = j + 1;
        break;
      }
    }
  }

  // 检测围栏代码块 ``` 或 ~~~
  let inFence = false;
  let fenceMarker = '';
  for (let i = idx; i < rawLines.length; i++) {
    const line = rawLines[i];
    const fenceMatch = line.match(/^\s*(```+|~~~+)/);
    if (fenceMatch) {
      const marker = fenceMatch[1].slice(0, 3);
      if (!inFence) {
        inFence = true;
        fenceMarker = marker;
        isProtected[i] = true;
      } else if (marker === fenceMarker) {
        isProtected[i] = true;
        inFence = false;
        fenceMarker = '';
      } else {
        isProtected[i] = true;
      }
    } else if (inFence) {
      isProtected[i] = true;
    }
  }

  // 第二步：逐行执行正文排版规则
  const quoteState: QuoteState = { inDouble: false, inSingle: false };
  const processedLines: string[] = [];

  for (let i = 0; i < rawLines.length; i++) {
    const originalLine = rawLines[i];

    if (isProtected[i]) {
      processedLines.push(originalLine);
      continue;
    }

    let line = originalLine;

    // 1. 去除行尾空格（半角空格、全角空格、Tab）
    if (options.trimTrailingSpaces) {
      const trimmedEnd = line.replace(/[ \t\u3000]+$/g, '');
      if (trimmedEnd.length !== line.length) {
        stats.removedSpaces += line.length - trimmedEnd.length;
        line = trimmedEnd;
      }
    }

    // 若为纯粹空行，直接记录
    if (line.trim() === '') {
      processedLines.push('');
      continue;
    }

    // 2. 删除段首手动缩进空格（保留引用块与列表的结构前导空格）
    if (options.removeLeadingIndent && !RE_BLOCKQUOTE_OR_LIST.test(line)) {
      const trimmedStart = line.replace(/^[ \t\u3000]+/g, '');
      if (trimmedStart.length !== line.length) {
        stats.removedSpaces += line.length - trimmedStart.length;
        line = trimmedStart;
      }
    }

    // 若该行是 Markdown 分割线（如 --- / *** / ___），仅保留结构不做标点转换
    if (RE_HORIZONTAL_RULE.test(line)) {
      if (line !== originalLine) {
        changes.push({ type: 'trim-spaces', line: i + 1, before: originalLine, after: line });
      }
      processedLines.push(line);
      continue;
    }

    // 隔离行内代码与 URL
    const { masked, tokens } = maskInlineProtected(line);
    let working = masked;

    // 3. 去除中文之间的多余空格（标题行保留章节名空格，如“# 第一章 梅雨”）
    if (options.removeCjkInnerSpaces && !RE_HEADING.test(line)) {
      let prevWorking: string;
      do {
        prevWorking = working;
        working = working.replace(RE_CJK_INNER_SPACE, (_m, c1, c2) => {
          stats.removedSpaces += 1;
          return `${c1}${c2}`;
        });
      } while (working !== prevWorking);
    }

    // 4. 中英文 / 数字之间自动补一个半角空格
    if (options.addCjkLatinSpacing) {
      working = working
        .replace(RE_CJK_BEFORE_LATIN, '$1 $2')
        .replace(RE_LATIN_BEFORE_CJK, '$1 $2');
    }

    // 5. 中文标点转换（含智能配对弯引号、破折号、省略号、全角标点）
    if (options.convertPunctuation) {
      working = convertChinesePunctuation(working, quoteState, (n) => {
        stats.convertedPunctuation += n;
      });
    }

    // 6. 可选简繁转换
    if (options.convertToTraditional) {
      working = convertSimplifiedToTraditional(working);
    }

    // 还原行内保护片段
    line = unmaskInlineProtected(working, tokens);

    // 7. 可选源文件硬缩进（仅当用户显式开启时，对普通正文段落补两个全角空格）
    const isPlainParagraph =
      !RE_HEADING.test(line) &&
      !RE_BLOCKQUOTE_OR_LIST.test(line) &&
      !RE_HORIZONTAL_RULE.test(line);

    if (options.hardIndentInSource && isPlainParagraph) {
      line = `　　${line}`;
    }

    if (line !== originalLine) {
      changes.push({
        type: 'format-line',
        line: i + 1,
        before: originalLine,
        after: line,
      });
    }

    processedLines.push(line);
  }

  // 第三步：段落级空行规则（标题前后空行 + 合并连续空行 / 清除正文段间空行）
  interface TaggedLine {
    text: string;
    protectedLine: boolean;
  }

  let structuralLines: TaggedLine[] = processedLines.map((text, idx) => ({
    text,
    protectedLine: isProtected[idx] ?? false,
  }));

  if (options.ensureHeadingBlankLine) {
    const withHeadingSpacing: TaggedLine[] = [];
    for (let i = 0; i < structuralLines.length; i++) {
      const curr = structuralLines[i];
      const isHeadingLine = !curr.protectedLine && RE_HEADING.test(curr.text);

      if (isHeadingLine && withHeadingSpacing.length > 0) {
        const prev = withHeadingSpacing[withHeadingSpacing.length - 1];
        if (prev.text !== '') {
          withHeadingSpacing.push({ text: '', protectedLine: false });
          changes.push({
            type: 'heading-blank-line',
            line: i + 1,
            before: curr.text,
            after: `\n${curr.text}`,
          });
        }
      }

      withHeadingSpacing.push(curr);

      if (isHeadingLine && i + 1 < structuralLines.length) {
        const next = structuralLines[i + 1];
        if (next.text !== '') {
          withHeadingSpacing.push({ text: '', protectedLine: false });
          changes.push({
            type: 'heading-blank-line',
            line: i + 1,
            before: curr.text,
            after: `${curr.text}\n`,
          });
        }
      }
    }
    structuralLines = withHeadingSpacing;
  }

  const isPlainBodyLine = (item: TaggedLine | undefined): boolean => {
    if (!item || item.protectedLine || item.text === '') return false;
    return (
      !RE_HEADING.test(item.text) &&
      !RE_HORIZONTAL_RULE.test(item.text) &&
      !RE_BLOCKQUOTE_OR_LIST.test(item.text)
    );
  };

  if (options.removeParagraphBlankLines) {
    const cleaned: TaggedLine[] = [];
    for (let i = 0; i < structuralLines.length; i++) {
      const curr = structuralLines[i];
      if (!curr.protectedLine && curr.text === '') {
        // 找到前一个和后一个非空行
        const prevNonBlank = [...cleaned].reverse().find((l) => l.text !== '');
        let nextNonBlank: TaggedLine | undefined;
        for (let j = i + 1; j < structuralLines.length; j++) {
          if (structuralLines[j].text !== '') {
            nextNonBlank = structuralLines[j];
            break;
          }
        }

        // 若空行位于两段普通正文之间，或位于文末/文首冗余位置，直接移除
        const betweenPlainParagraphs =
          isPlainBodyLine(prevNonBlank) && isPlainBodyLine(nextNonBlank);
        const isLeadingOrTrailingBlank = !prevNonBlank || !nextNonBlank;

        if (betweenPlainParagraphs || isLeadingOrTrailingBlank) {
          stats.mergedBlankLines += 1;
          changes.push({
            type: 'remove-paragraph-blank-line',
            line: i + 1,
            before: '（空行）',
            after: '（移除段间多余空行）',
          });
          continue;
        }
      }
      cleaned.push(curr);
    }
    structuralLines = cleaned;
  }

  if (options.collapseBlankLines) {
    const collapsed: TaggedLine[] = [];
    let consecutiveBlankCount = 0;

    for (let i = 0; i < structuralLines.length; i++) {
      const curr = structuralLines[i];
      if (!curr.protectedLine && curr.text === '') {
        consecutiveBlankCount++;
        if (consecutiveBlankCount <= 1) {
          collapsed.push(curr);
        } else {
          stats.mergedBlankLines += 1;
          changes.push({
            type: 'merge-blank-line',
            line: i + 1,
            before: '',
            after: '(removed blank line)',
          });
        }
      } else {
        consecutiveBlankCount = 0;
        collapsed.push(curr);
      }
    }
    structuralLines = collapsed;
  }

  return {
    output: structuralLines.map((l) => l.text).join('\n'),
    changes,
    stats,
  };
}
