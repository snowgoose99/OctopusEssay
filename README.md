<div align="center">
  <img src="app-icon.png" alt="章鱼随笔图标" width="120" height="120" />
  <h1>章鱼随笔（OctopusEssay）</h1>
  <p>本地优先、苹果极简风的 Windows + Android 跨端短篇小说与随笔写作工具</p>
  <p>
    <strong>Tauri 2 + Rust</strong> ·
    <strong>Svelte 5</strong> ·
    <strong>CodeMirror 6</strong> ·
    <strong>多厂商 AI 写作助手</strong> ·
    <strong>WebDAV 多端同步</strong>
  </p>
  <p>
    <a href="https://github.com/snowgoose99/OctopusEssay/releases"><strong>下载最新发行版 (v0.4.1)</strong></a>
  </p>
</div>

---

## 简介

**章鱼随笔（OctopusEssay）** 是一款专为中文短篇小说与随笔创作打造的跨端写作软件（`com.personal.novelwriter`）。坚持纯本地 Markdown 文件管理与克制的纸感排印界面，不锁死正文、无账号绑定，同时内置中文一键排版、可自由接入任意 API 厂商的 AI 写作助手、WebDAV 双向同步与多格式精美导出。

---

## 核心功能

### 1. 极简纸感编辑器与纯本地工作区
- **护眼双主题与居中版心**：微暖纸白（`#FBFBFD`）与深岩灰（`#1C1C1E`）双主题，正文列最大宽度 `700px` 水平居中，支持收起侧边栏进入沉浸式写作。
- **文件夹即项目**：所有文稿以标准 `.md` 文件保存在本地目录，随时切换工作区，天然兼容 Git、Syncthing 与各类网盘。
- **防丢与回溯**：编辑防抖原子落盘（写 `.tmp` 后 `rename`）、`.writer/snapshots/` 历史版本快照回退、废纸篓回收站恢复，以及 Spotlight 风格无索引即时全文检索。

### 2. 中文小说一键排版引擎 & 手机快捷栏
- **幂等中文排版引擎**：提供规则开关、修改前后 Diff 预览与完整撤销栈支持，涵盖弯引号状态机配对、全角标点修正、破折号 / 省略号规范、中英文及数字自动加空格、多余空格与空行清理、简繁转换，并自动保护代码块与 URL。
- **Android 键盘悬浮胶囊栏**：软键盘上方固定 6 键防失焦快捷栏（`“”`、`——`、`……`、`一键排版`、`撤销`、`重做`），移动端长文输入同样顺手。

### 3. 自定义 API 厂商的 AI 写作助手
- **完全自由的多厂商配置**：不绑定默认模型，支持添加、保存并在创作时一键切换多个自定义 API 厂商配置。
- **开箱预置与三协议兼容**：内置 **DeepSeek** 一键预置，全面支持 **OpenAI 兼容接口**（含 DeepSeek、各类中转站及本地 Ollama / LM Studio）、**Anthropic** 与 **Gemini 原生协议**。
- **本地安全存储与模型拉取**：所有 API Key 与配置仅存本机，支持自定义 Base URL、模型 ID（支持一键拉取厂商模型列表或手动输入）、本地代理与全局 System Prompt。
- **流式润色与一键回写**：基于 Rust 后端 `ai-stream` 实时流式输出且可随时中断，内置选区润色（白描润色、精简字句、增强细节、优化对话）与全文辅助（三幕大纲、顺接下文、诊断节奏、拟定篇名）快捷指令；结果支持替换选区、光标插入、追加文末，并可在应用前自动执行中文排版。

### 4. WebDAV 多端双向同步
- 支持坚果云等标准 WebDAV 服务，提供连通性测试与一键双向增量同步，自动检测冲突并保留冲突副本，防止跨端覆盖文稿。

### 5. 多格式导出与发布复制
- **一键复制发布格式**：仅在剪贴板中自动为每段段首添加两个全角空格，不污染本地 `.md` 源文件。
- **多格式智能排版导出**：支持导出 `PDF`、`PNG 分页图 / 长图`、`HTML`、`TXT` 与 `Markdown`；提供 **手机竖屏（9:16）** 与 **A4 打印版** 双预设，支持白纸 / 暖纸 / 暗夜纸张、字体字号行距页边距微调与避头标点断行处理。

---

## 下载与安装

前往 **[GitHub Releases](https://github.com/snowgoose99/OctopusEssay/releases)** 下载 `v0.4.1` 对应平台的安装包：

| 安装包 | 适用平台 | 说明 |
| --- | --- | --- |
| `OctopusEssay-v0.4.1-windows-setup.exe` | Windows 64 位 | 标准桌面安装程序 |
| `OctopusEssay-v0.4.1-windows-portable.exe` | Windows 64 位 | 绿色便携版，免安装直接运行 |
| `OctopusEssay-v0.4.1-android.apk` | Android 64 位（`aarch64`） | 安卓手机正式版安装包 |

---

## 目录结构

```text
src/
├── App.svelte                                # 主应用壳层、工作区管理、自动保存与字数统计
├── main.ts                                   # 前端挂载入口
├── styles/tokens.css                         # 浅/深色 Design Tokens 与稿纸排印样式
├── components/
│   ├── TopBar.svelte                         # 毛玻璃顶栏与功能入口
│   ├── NovelEditor.svelte                    # CodeMirror 6 无边框稿纸编辑器
│   ├── MobileAccessoryBar.svelte             # Android 键盘上方 6 键悬浮胶囊栏
│   ├── AiDrawer.svelte                       # 多厂商自定义 AI 写作助手抽屉与配置面板
│   ├── FormatModal.svelte                    # 中文一键排版规则与 Diff 预览弹窗
│   ├── SyncModal.svelte                      # WebDAV 多端同步配置与状态弹窗
│   ├── SearchModal.svelte                    # Spotlight 风格即时全文检索弹窗
│   ├── SnapshotModal.svelte                  # 历史版本快照查看与回退弹窗
│   ├── TrashModal.svelte                     # 废纸篓恢复与清理弹窗
│   ├── ExportModal.svelte                    # PDF / PNG / HTML / TXT / MD 导出面板
│   └── FolderPickerModal.svelte              # 跨端本地项目文件夹选择器
└── lib/
    ├── formatter/                            # 幂等中文小说排版引擎与单元测试
    ├── search/                               # 无索引内存即时全文检索
    └── export/                               # 智能语义分页导出器与单元测试

src-tauri/src/
├── lib.rs                                    # Tauri 2 插件初始化与命令注册
├── main.rs                                   # Windows 桌面端入口
├── fs_commands.rs                            # 原子写入、快照、废纸篓与 Android 存储权限桥接
├── ai_assistant.rs                           # 多厂商多协议 AI 流式生成、模型拉取与连接测试
└── webdav_sync.rs                            # WebDAV 双向增量同步与冲突保护
```

---

## 本地开发与构建

### 环境要求
- Node.js（支持 Vite 5 / Svelte 5）
- Rust 工具链与 Tauri 2 CLI
- 构建 Android APK 需配置 JDK、Android SDK / NDK 及 Rust `aarch64-linux-android` 目标

### 常用命令
```powershell
# 安装依赖并运行单元测试
npm install
npx vitest run

# Windows 桌面端开发与打包
npm run tauri dev
npm run tauri build

# Android 端开发与打包
npx tauri android dev
npx tauri android build --apk --target aarch64
```

---

## 更新日志

### v0.4.1
- **AI 写作助手全面升级**：取消默认 Gemini 模型，新增自定义 API 厂商管理与创作页一键切换功能。
- **多协议与预置支持**：内置 DeepSeek 快捷预置，全面支持 OpenAI 兼容、Anthropic 与 Gemini 原生协议，支持一键拉取厂商可用模型列表与本地模型免 Key 接入。
- **流式解析优化**：重构 Rust 后端 SSE 字节行缓冲解析，避免多字节中文流式分块乱码。

### v0.4.0
- 正式发布 **章鱼随笔（OctopusEssay）** Windows 安装版 / 便携版与 Android APK 跨端版本，提供完整中文一键排版、稿纸编辑、WebDAV 同步、历史快照、废纸篓与多格式导出体验。
