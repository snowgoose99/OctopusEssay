// src/lib/formatter/formatNovelText.test.ts

import { describe, expect, it } from 'vitest';
import { formatNovelText } from './formatNovelText';

describe('formatNovelText 中文小说排版引擎', () => {
  it('1. 删除行尾空格与全角空格，但完整保留代码块内部缩进与尾随空格', () => {
    const input = [
      '窗外的雨停了。   　',
      '',
      '```ts',
      '  const indent = true;   ',
      '```',
    ].join('\n');

    const { output } = formatNovelText(input);
    expect(output).toBe([
      '窗外的雨停了。',
      '',
      '```ts',
      '  const indent = true;   ',
      '```',
    ].join('\n'));
  });

  it('2. 删除普通段首手动缩进空格与全角空格，不丢失任何正文文字', () => {
    const input = '  　　他推开门，看见桌上放着一封信。';
    const { output } = formatNovelText(input);
    expect(output).toBe('他推开门，看见桌上放着一封信。');
  });

  it('3. 连续 3 个或 4 个空行合并为 1 个空行', () => {
    const input = '第一段。\n\n\n\n\n第二段。\n\n\n\n第三段。';
    const { output, stats } = formatNovelText(input);
    expect(output).toBe('第一段。\n\n第二段。\n\n第三段。');
    expect(stats.mergedBlankLines).toBe(5);
  });

  it('4. 去除中文之间的误触空格，并在汉字与英文/数字之间自动补空格', () => {
    const input = '你 好 吗？这是第1次去Paris旅行，共花了300元。';
    const { output } = formatNovelText(input);
    expect(output).toBe('你好吗？这是第 1 次去 Paris 旅行，共花了 300 元。');
  });

  it('5. 英文直引号智能成对转为中文弯引号，同时排除英文单词内部撇号', () => {
    const input = '"你好,"他说,"it\'s fine."';
    const { output } = formatNovelText(input);
    expect(output).toBe('“你好，”他说，“it\'s fine。”');
  });

  it('6. 段落内破折号转为 ——，同时完整保留独占一行的 Markdown 分隔线 ---', () => {
    const input = [
      '他犹豫了一下--还是推开了那扇门---里面空无一人。',
      '',
      '---',
      '',
      '三天后。',
    ].join('\n');

    const { output } = formatNovelText(input);
    expect(output).toBe([
      '他犹豫了一下——还是推开了那扇门——里面空无一人。',
      '',
      '---',
      '',
      '三天后。',
    ].join('\n'));
  });

  it('7. 省略号统一规范为六点中文省略号 ……', () => {
    const input = '我不知道...或许吧。。。算了......';
    const { output } = formatNovelText(input);
    expect(output).toBe('我不知道……或许吧……算了……');
  });

  it('8. Markdown 标题与正文紧挨时自动补 1 个空行', () => {
    const input = '前情提要。\n# 第一章 梅雨\n故事开始于六月。';
    const { output } = formatNovelText(input);
    expect(output).toBe('前情提要。\n\n# 第一章 梅雨\n\n故事开始于六月。');
  });

  it('9. Markdown 链接 URL、行内代码与数字小数点不被误转', () => {
    const input = '详见[参考资料](https://example.com/a,b?x=1:2)，气温36.5度，执行`a,b`即可。';
    const { output } = formatNovelText(input);
    expect(output).toBe('详见[参考资料](https://example.com/a,b?x=1:2)，气温 36.5 度，执行`a,b`即可。');
  });

  it('10. YAML Front Matter 顶部元数据完全不受影响', () => {
    const input = [
      '---',
      'title: "Short Story: Rain"',
      'tags: [fiction, 2026]',
      '---',
      '# 正文',
      '雨落下来,',
    ].join('\n');

    const { output } = formatNovelText(input);
    expect(output).toBe([
      '---',
      'title: "Short Story: Rain"',
      'tags: [fiction, 2026]',
      '---',
      '',
      '# 正文',
      '',
      '雨落下来，',
    ].join('\n'));
  });

  it('11. 严格幂等性验证：连续执行两次整理，第二次输出完全一致且 changes 为空', () => {
    const messyNovel = [
      '  　# 第一章  ',
      '  "你 好,"她说,"今天是2026年12月1日..."   ',
      '',
      '',
      '',
      '他点点头--没有说话。',
      '---',
      '结尾。  ',
    ].join('\n');

    const firstPass = formatNovelText(messyNovel);
    const secondPass = formatNovelText(firstPass.output);

    expect(secondPass.output).toBe(firstPass.output);
    expect(secondPass.changes).toHaveLength(0);
    expect(secondPass.stats).toEqual({
      removedSpaces: 0,
      mergedBlankLines: 0,
      convertedPunctuation: 0,
    });
  });

  it('12. 开启源文件硬缩进选项时，仅普通正文段首添加双全角空格且保持幂等', () => {
    const input = '# 标题\n\n正文第一段。\n\n> 引用段落';
    const first = formatNovelText(input, { hardIndentInSource: true });
    expect(first.output).toBe('# 标题\n\n　　正文第一段。\n\n> 引用段落');

    const second = formatNovelText(first.output, { hardIndentInSource: true });
    expect(second.output).toBe(first.output);
  });

  it('13. 开启清除正文段间空行时，自动检测并清除普通段落间多敲出的 1 个或多个空行，同时保留标题与分割线空行且保持幂等', () => {
    const input = [
      '# 第一章 梅雨',
      '',
      '第一段话。',
      '',
      '第二段话。',
      '',
      '',
      '第三段话。',
      '',
      '---',
      '',
      '第四段话。',
      '',
    ].join('\n');

    const first = formatNovelText(input, { removeParagraphBlankLines: true });
    expect(first.output).toBe([
      '# 第一章 梅雨',
      '',
      '第一段话。',
      '第二段话。',
      '第三段话。',
      '',
      '---',
      '',
      '第四段话。',
    ].join('\n'));
    expect(first.stats.mergedBlankLines).toBe(4);
    expect(first.changes.length).toBeGreaterThan(0);

    const second = formatNovelText(first.output, { removeParagraphBlankLines: true });
    expect(second.output).toBe(first.output);
    expect(second.changes).toHaveLength(0);
  });
});
