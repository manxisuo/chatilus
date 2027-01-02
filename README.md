![Chatilus — Browse your AI memory](./assets/chatilus-banner.png)

# Chatilus

Chatilus 是一款本地优先的 AI 对话历史浏览器。把 ChatGPT、Cursor、Gemini 等来源的记录导入本机后，你可以跨平台搜索消息，按月回顾对话，或从图库返回图片所在的对话。

> **Windows 内测中** · [官网](https://chatilus.app) · [下载安装包](https://github.com/manxisuo/chatilus/releases) · [反馈问题](https://github.com/manxisuo/chatilus/issues)（请勿粘贴完整对话）
>
> **[v0.2.2](https://github.com/manxisuo/chatilus/releases/tag/v0.2.2)** 新增 MiniMax Code 本地会话导入（实验性），并统一更新应用与安装包图标。继续支持 Mermaid 图表、数学公式、阅读位置记忆、主题色切换，以及 ChatGPT 生成图片导入。

## 下载与安装

| 平台 | 状态 | 说明 |
|------|------|------|
| **Windows 10/11** | 内测 | 从 [Releases](https://github.com/manxisuo/chatilus/releases) 下载 `.msi` 或 `.exe` 安装包 |
| Linux x86_64 | 实验性 | 提供 `.AppImage` 和 `.deb`，尚未正式支持 |
| macOS | 未正式支持 | 暂无预编译安装包 |

## 导入对话

点击「导入数据」，选择数据来源，按提示选择文件或目录。以 **ChatGPT** 为例，可以直接选择官方导出的 ZIP 文件，也可以选择解压后的目录。

| 数据来源 | 支持状态 |
|------|------|
| ChatGPT | 稳定 |
| Cursor、Gemini Takeout | Beta |
| Claude、Codex、Microsoft Copilot、Grok、Grok Bot、DeepSeek、OpenCode、MiMo Desktop、MiniMax Code | 实验性 |

新版和旧版导出都使用 **ChatGPT** 入口，Chatilus 会自动识别格式。再次导入可补充语音转写文本和 `library_files.json` 中有原文件的生成图片。缺少原消息时，图片按文件上传时间放回所属会话，同一来源消息的多张图片一起显示。

Claude 官方导出请选择包含多个 ZIP 的下载目录。导入后，对话中的 SVG 会显示为图像；若仍看到 “This block is not supported on your current device yet.”，请用当前版本重新导入。

增量导入会保留历史附件。通过解压目录导入时，Chatilus 直接引用目录中的原文件，请保留旧目录。若已移动，可将原文件恢复到原路径，或重新导入包含这些图片的旧导出包。

### MiniMax Code（实验性）

支持导入 MiniMax Code 桌面端 / CLI 的本地会话。选择 MiniMax Code 来源后，可使用自动检测的目录，或手动选择实际数据目录：

- Windows：`%USERPROFILE%\.minimax`
- Linux：`~/.minimax`
- 自定义数据位置：选择包含 `v2/sessions` 的数据目录，而不是 `.minimax-code` 安装目录。也可以直接选择其中的 `v2/sqlite/runtime-state.sqlite`，Chatilus 会定位对应的会话目录。

Chatilus 读取会话消息和可用的标题、工作目录等元数据，合并上下文压缩产生的快照，并跳过内部任务。此来源仍处于实验阶段，格式变化可能影响导入。

## 浏览与搜索

左侧导航可切换对话、时间线和图片。你可以按来源筛选对话，收藏对话或单条消息，给对话添加标签，也可以把当前对话导出为 Markdown 文件。

### 图表与数学公式

打开已导入的对话即可查看图表和公式，无需重新导入。

- **Mermaid**：标记为 `mermaid` 的代码块会显示为图表。点击代码块标题可展开源码，也可以直接复制代码。图表无法显示时，源码会自动展开。
- **SVG**：Claude 导入的 `svg` 代码块会显示为图像。无法显示时，源码会自动展开。已导入的 Claude 对话需要重新导入后才会出现这些图像。
- **数学公式**：KaTeX 支持行内公式 `\( ... \)`、`$ ... $` 和独立公式 `\[ ... \]`、`$$ ... $$`。无法解析的公式保留原文，代码块中的公式保持原样。

### 快捷键

| 快捷键 | 操作 |
|---|---|
| Ctrl + K | 聚焦全局搜索，按 Enter 查看结果 |
| Ctrl + F | 在当前对话中查找 |
| Enter / Shift + Enter | 查找下一处 / 上一处 |
| Esc | 在搜索框内退出搜索 |
| Ctrl + B | 展开或收起会话列表 |

### 阅读与外观

点击顶栏右侧的色点可切换孔雀青（默认）、靛蓝或深海蓝。主题色保存在本机，独立于「更多 → 外观」中的浅色、深色和跟随系统设置。在「更多 → 阅读与布局」可调整字号、正文最大宽度和紧凑模式。

拖动会话列表右侧的分隔线调整宽度，双击恢复默认。对话侧栏提供信息、大纲和附件，窄窗口可点击对话标题旁的侧栏按钮打开。切换页面时保留浏览位置。最近 100 个会话的阅读位置保存在本机，仅记录会话和消息标识、滚动位置，不保存正文。

### 图库与时间线

图库可按生成图片或上传图片筛选，左侧可以调整缩略图大小。打开图片后，滚轮以光标为中心缩放，双击切换两倍和适应窗口，放大后可拖动。键盘支持 `+`、`-` 和 `0`，缩放百分比以适应窗口时的显示尺寸为基准。

时间线左侧可按年份跳转，月份下方的短条代表当月会话量相对于最活跃月份的比例。点击「最新」返回最近月份。

## 隐私与数据

- **本地优先**：对话内容默认不上传；浏览与搜索在本机 SQLite 完成
- **无外部 AI / 无 telemetry**：当前版本不调用大模型 API，不收集使用统计
- **存储位置**：Windows 下约为 `%APPDATA%\com.manxi.chatlens\chatlens.db`（应用内「⋯ → 隐私与数据」可查看实际路径）
- **导入缓存**：部分导入会在数据库同级 `imports/` 目录缓存导出副本
- **删除数据**：退出应用后删除 `chatlens.db` 与 `imports/` 文件夹；卸载应用不会自动删除

详见应用内 **隐私与数据**，或 [发布清单](docs/RELEASE_CHECKLIST.md)。

## 反馈

- [报告 Bug / 问题](https://github.com/manxisuo/chatilus/issues/new?template=bug_report.yml)
- [已知问题](KNOWN_ISSUES.md)
- [更新日志](CHANGELOG.md)

## 开发

```bash
npm ci
npm run tauri dev
```

## 打包

```bash
npm run tauri build
```

产物位于 `src-tauri/target/release/bundle/`。

## 文档

- [ROADMAP.md](./ROADMAP.md) — 产品与技术路线
- [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) — 架构说明
- [docs/RELEASE_CHECKLIST.md](./docs/RELEASE_CHECKLIST.md) — 发布任务清单
- [docs/BETA_RECRUITMENT.md](./docs/BETA_RECRUITMENT.md) — 内测招募文案

## 技术栈

- Tauri 2 + Vue 3 + TypeScript + Element Plus
- Markdown-it + Highlight.js + Mermaid + KaTeX
- Rust 解析器 + SQLite FTS5
