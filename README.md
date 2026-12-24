<div align="center">
  <img src="app-icon.png" alt="章鱼随笔图标" width="128" height="128" />
  <h1>章鱼随笔（OctopusEssay）</h1>
  <p>本地优先、苹果极简风的 Windows + Android 跨端短篇小说与随笔写作应用（<code>com.personal.novelwriter</code>）</p>
  <p>
    <strong>Tauri 2 + Rust</strong> ·
    <strong>Svelte 5</strong> ·
    <strong>CodeMirror 6</strong> ·
    <strong>自定义 AI 写作助手</strong> ·
    <strong>坚果云 WebDAV 同步</strong>
  </p>
</div>

---

## 核心特性

### 1. 苹果极简风纯文本稿纸
- **护眼双主题与居中版心**：提供微暖纸白（`#FBFBFD`）与深岩灰（`#1C1C1E`）自适应主题，正文列最大宽度 `700px` 水平居中，支持一键收起侧边栏进入沉浸式专注写作模式。
- **纯本地 Markdown 文件夹即项目**：所有文稿以标准 `.md` 文件保存在本地文件夹（支持目录选择器随时切换工作区），不使用私有数据库锁死正文，兼容 Syncthing、Git 或网盘工具配合管理。
- **纯净统计状态栏**：实时统计纯净正文字数与预计阅读时长，兼顾无干扰写作与字数掌控。

### 2. 中文小说一键排版引擎 & 移动端快捷输入栏
- **幂等中文排版引擎**：内置规则开关与修改前后 Diff 预览（完整接入编辑器撤销栈），支持：
  - 状态机弯引号匹配与成对引号补全；
  - 半角标点智能转中文全角标点、破折号 / 省略号 / 分割线隔离；
  - 中英文及数字间自动加空格、清理汉字间多余空格、合并冗余空行与简繁转换；
  - 代码块与 URL 保护，避免误伤技术片段与链接。
- **Android 键盘悬浮胶囊栏**：手机端软键盘上方固定 6 键防失焦快捷输入栏（`“”`、`——`、`……`、`一键排版`、`撤销`、`重做`），长篇手机输入同样跟手。

### 3. 自定义 API 厂商的 AI 写作助手抽屉
- **多厂商与多协议自由接入**：不绑定默认模型，支持添加、管理并一键切换多个自定义 API 厂商配置；内置 **DeepSeek** 快捷预置，全面兼容 **OpenAI 兼容接口**（含 DeepSeek、各类中转站及本地 Ollama/LM Studio）、**Anthropic** 与 **Gemini 原生协议**。
- **灵活配置与模型拉取**：所有 API Key 与配置仅安全保存在本机；支持自定义 Base URL、模型 ID（支持一键拉取厂商可用模型列表或自由输入）、本地代理地址与全局 System Prompt。
- **流式响应与双模式指令**：基于 Rust 后端 `ai-stream` 实时流式输出，支持可中断生成：
  - **选区润色指令**：克制白描润色、精简冗余字句、增强感官细节、优化对话潜台词；
  - **全文辅助指令**：梳理三幕大纲、卡文顺接下文、诊断节奏与漏洞、拟定 5 个篇名。
- **一键回写正文**：生成结果可一键替换选区、光标处插入或追加至文末，支持应用前自动触发中文排版。

### 4. 坚果云 WebDAV 多端双向同步
- **开箱即用 WebDAV 同步**：内置坚果云等标准 WebDAV 服务配置、连通性测试与一键双向增量同步，自动处理本地与远端新增、删除与冲突文件保护（生成冲突副本提示，防止覆盖心血）。

### 5. 防丢保护、废纸篓与即时全文检索
- **防抖原子写入 + 历史快照**：每次编辑自动防抖后通过写 `.tmp` 再 `rename` 原子落盘；内置 `.writer/snapshots/` 历史版本快照查看与安全回退。
- **废纸篓回收站**：删除文稿先进入工作区废纸篓，支持查看字数与摘要预览、一键恢复、单条彻底删除或清空废纸篓。
- **无索引即时全文检索**：Spotlight 风格全局搜索弹窗，直接内存遍历项目文件夹内所有 `.md` 文件并跳转定位对应行，避免跨端同步产生索引冲突。

### 6. 多格式导出与社交平台分发
- **一键复制发布格式**：自动在每段段首添加两个全角空格并写入剪贴板，不修改本地 `.md` 源文件，方便直接粘贴至社交平台。
- **多格式与双预设导出**：支持导出 `PDF`、`PNG 分页图 / 长图`、`HTML`、`TXT` 与 `Markdown`；PDF 与图片导出提供 **手机竖屏阅读（9:16）** 与 **A4 打印版** 预设，支持白纸 / 暖纸 / 暗夜三种纸张主题及无衬线 / 衬线字体、字号、行距与页边距调节（支持避头标点断行处理）。

---

## 目录结构

```text
src/
├── App.svelte                                # 主应用壳层、工作区管理、自动保存与状态栏统计
├── main.ts                                   # 前端挂载入口
├── styles/
│   └── tokens.css                            # 苹果风浅/深色 Design Tokens 与稿纸排印规则
├── components/
│   ├── TopBar.svelte                         # 毛玻璃顶栏与功能入口
│   ├── NovelEditor.svelte                    # CodeMirror 6 无边框稿纸编辑器与引号定位
│   ├── MobileAccessoryBar.svelte             # Android 键盘上方 6 键悬浮胶囊快捷栏
│   ├── FormatModal.svelte                    # 中文一键排版规则开关与 Diff 预览弹窗
│   ├── AiDrawer.svelte                       # 多厂商自定义 AI 流式写作助手抽屉与配置面板
│   ├── SyncModal.svelte                      # 坚果云 WebDAV 多端同步配置与状态弹窗
│   ├── SearchModal.svelte                    # Spotlight 风格即时全文检索弹窗
│   ├── SnapshotModal.svelte                  # 历史版本快照查看与回退弹窗
│   ├── TrashModal.svelte                     # 废纸篓恢复与清理弹窗
│   ├── ExportModal.svelte                    # PDF / PNG / HTML / TXT / MD 导出设置面板
│   └── FolderPickerModal.svelte              # 跨端本地项目文件夹选择器
└── lib/
    ├── formatter/
    │   ├── formatNovelText.ts                # 幂等中文小说一键排版核心引擎
    │   └── formatNovelText.test.ts           # 排版引擎单元测试
    ├── search/
    │   └── fullTextSearch.ts                 # 无索引内存即时全文检索
    └── export/
        ├── novelExporter.ts                  # 智能语义分页 PDF / PNG / HTML / TXT / MD 导出器
        └── novelExporter.test.ts             # 导出分页与避头标点单元测试

src-tauri/src/
├── lib.rs                                    # Tauri 2 插件初始化与前后端命令注册
├── main.rs                                   # Windows 桌面端入口
├── fs_commands.rs                            # 原子写入、快照、废纸篓与 Android 存储权限桥接
├── ai_assistant.rs                           # 多厂商多协议 AI 流式生成、模型拉取、连接测试与取消控制
└── webdav_sync.rs                            # WebDAV 双向增量同步与冲突处理
```

---

## 下载与安装说明

前往 Gitee 仓库 **[发行版（Releases）](https://gitee.com/yu438348218/OctopusEssay/releases)** 页面下载对应平台的安装包：

| 安装包 | 适用平台 | 说明 |
| --- | --- | --- |
| `章鱼随笔-v0.4.0-windows-setup.exe` | Windows 64 位 | 标准桌面安装程序 |
| `章鱼随笔-v0.4.0-windows-portable.exe` | Windows 64 位 | 绿色便携版，免安装直接运行 |
| `章鱼随笔-v0.4.0-android.apk` | Android 64 位（`aarch64`） | 安卓手机正式版安装包 |

---

## 本地开发、测试与打包指南

### 1. 环境准备
- Node.js（支持 Vite 5 / Svelte 5）
- Rust 工具链与 Tauri 2 CLI（`@tauri-apps/cli`）
- 如需构建 Android APK，还需配置 Android SDK / NDK 及 Rust `aarch64-linux-android` 编译目标

### 2. 安装依赖与运行单元测试
```powershell
npm install
npx vitest run
```

### 3. 本地开发与跨端打包
```powershell
# Windows 桌面端开发与打包
npm run tauri dev
npm run tauri build

# Android 端初始化与打包（首次需先执行 init 并合并 AndroidManifest.reference.xml 权限）
npx tauri android init
npx tauri android dev
npx tauri android build --apk --target aarch64
```

> **字体与详细设计说明**：如需在导出 PDF/PNG 时获得完全一致的楷体阅读体验，可将开源字体 `LXGWWenKai-Regular.ttf` 放入 `public/fonts/` 并配置 `@font-face`。产品设计规范与排版边界详见 [SPEC.md](SPEC.md)。

---

## 版本更新记录

- **v0.4.0**
  - **章鱼随笔（OctopusEssay）** 正式发布，提供 Windows 安装版 / 便携版与 Android APK 跨端安装包。
  - 完整覆盖中文一键排版引擎、CodeMirror 6 无边框稿纸编辑、自定义 API 厂商 AI 流式写作助手（预置 DeepSeek 并兼容 OpenAI / Anthropic / Gemini 协议）、坚果云 WebDAV 双向同步、废纸篓回收站、历史快照及 PDF/PNG/HTML/TXT/MD 多格式导出。
