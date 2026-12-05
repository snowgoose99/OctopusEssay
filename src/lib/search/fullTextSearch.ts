// src/lib/search/fullTextSearch.ts
import { invoke } from '@tauri-apps/api/core';

export interface SearchableFile {
  name: string;
  path: string;
}

export interface SearchMatchItem {
  filePath: string;
  fileName: string;
  line: number;
  before: string;
  matched: string;
  after: string;
}

export interface FileSearchGroup {
  filePath: string;
  fileName: string;
  titleMatched: boolean;
  matches: SearchMatchItem[];
}

/**
 * 内存即时全文搜索：直接并发读取当前项目下的 .md 文件并匹配关键词
 */
export async function searchWorkspaceInMemory(
  files: SearchableFile[],
  rawQuery: string,
  activeFileOverride?: { path: string; content: string }
): Promise<FileSearchGroup[]> {
  const query = rawQuery.trim();
  if (!query) return [];

  const lowerQuery = query.toLowerCase();
  const groups: FileSearchGroup[] = [];

  await Promise.all(
    files.map(async (file) => {
      const content =
        activeFileOverride && activeFileOverride.path === file.path
          ? activeFileOverride.content
          : await invoke<string>('read_novel_file', { filePath: file.path }).catch(() => '');

      const titleMatched = file.name
        .replace(/\.md$/i, '')
        .toLowerCase()
        .includes(lowerQuery);

      const matches: SearchMatchItem[] = [];
      const lines = content.split(/\r?\n/);

      for (let i = 0; i < lines.length; i++) {
        const lineText = lines[i];
        const lowerLine = lineText.toLowerCase();
        let searchFrom = 0;

        while (searchFrom < lowerLine.length) {
          const hitIdx = lowerLine.indexOf(lowerQuery, searchFrom);
          if (hitIdx === -1) break;

          const startCtx = Math.max(0, hitIdx - 18);
          const endCtx = Math.min(lineText.length, hitIdx + query.length + 26);

          matches.push({
            filePath: file.path,
            fileName: file.name,
            line: i + 1,
            before: (startCtx > 0 ? '…' : '') + lineText.slice(startCtx, hitIdx),
            matched: lineText.slice(hitIdx, hitIdx + query.length),
            after: lineText.slice(hitIdx + query.length, endCtx) + (endCtx < lineText.length ? '…' : ''),
          });

          searchFrom = hitIdx + query.length;
          if (matches.length >= 20) break;
        }
        if (matches.length >= 20) break;
      }

      if (titleMatched || matches.length > 0) {
        groups.push({
          filePath: file.path,
          fileName: file.name,
          titleMatched,
          matches,
        });
      }
    })
  );

  groups.sort((a, b) => {
    if (a.titleMatched !== b.titleMatched) return a.titleMatched ? -1 : 1;
    return b.matches.length - a.matches.length;
  });

  return groups;
}
