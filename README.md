# Novel Writer MVP (短篇小说写作软件 - 苹果极简自用版)

本压缩包包含《短篇小说写作软件 MVP》从阶段一到阶段五的全部完整源码、设计令牌、单元测试与 Tauri 2 (Windows + Android) 后端实现。

## 给电脑端 AI Agent 的接手说明

1. **查看完整规格**：请先阅读根目录下的 `SPEC.md`，了解产品的纯文本设计原则、苹果极简 UI 规范与排版引擎边界条件。
2. **目录说明**：
   - `src/styles/tokens.css`：苹果风浅色纸白 / 深色岩灰 Design Tokens 与预览区 `text-indent: 2em` 排印规则。
   - `src/lib/formatter/formatNovelText.ts`：核心中文小说一键排版引擎（严格幂等、状态机弯引号、破折号/分割线隔离、代码块与 URL 保护）。
   - `src/lib/formatter/formatNovelText.test.ts`：Vitest 12 项完整单元测试。
   - `src/lib/search/fullTextSearch.ts`：无索引文件内存即时全文检索。
   - `src/lib/export/novelExporter.ts`：支持 9:16 手机阅读预设与 A4 打印预设的智能块级分页 PDF / PNG 长图 / HTML / TXT / MD 导出器。
   - `src/components/NovelEditor.svelte`：CodeMirror 6 无边框稿纸编辑器（含撤销/重做栈集成、成对弯引号光标定位与搜索行跳转）。
   - `src/components/TopBar.svelte`：毛玻璃顶栏。
   - `src/components/SearchModal.svelte`：Spotlight 风格全文检索弹窗。
   - `src/components/SnapshotModal.svelte`：`.writer/snapshots/` 历史版本查看与安全回退弹窗。
   - `src/components/ExportModal.svelte`：iOS 分段控件导出设置面板。
   - `src/components/MobileAccessoryBar.svelte`：Android 键盘上方 6 键防失焦悬浮胶囊快捷栏。
   - `src/App.svelte`：完整总装主界面（含防抖原子自动保存、一键复制发布格式、Android 权限横幅）。
   - `src-tauri/src/fs_commands.rs` & `src-tauri/src/lib.rs`：Rust 原子写入（写 `.tmp` 后 `rename`）、快照管理、二进制导出落盘及 Android `MANAGE_EXTERNAL_STORAGE` JNI 检查与跳转。
   - `src-tauri/AndroidManifest.reference.xml`：运行 `npx tauri android init` 后需合并进原生 Android 工程的权限与 `adjustResize` 配置参考。
3. **字体补充建议**：如需在 Windows 与 Android 导出 PDF/PNG 时获得完全一致的楷体效果，可将开源字体 `LXGWWenKai-Regular.ttf` 放入 `public/fonts/` 并在 `tokens.css` 中添加 `@font-face`。
