# Changelog

本文件记录 Chatilus 的版本变更。格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.0.0/)。

## [Unreleased]

## [0.2.2] - 2027-01-02

### 新增

- Claude 官方导出导入器（支持下载目录中的多个 ZIP，或解压后的 `conversations.json`）
- Claude 对话中的 SVG 图像：从 `visualize:show_widget` 和 `create_file` 提取并在消息中预览
- Claude 导入改为读取结构化消息，去掉导出里的 “This block is not supported on your current device yet.” 占位块
- Claude 再次导入会按完整快照替换旧消息，避免留下过期占位块
- MiniMax Code 本地导入器（实验性）：读取 `.minimax/v2/sessions` 的 `messages.jsonl`，并用 `runtime-state.sqlite` 补全标题与工作目录。支持桌面端 / CLI 会话，合并压缩快照并跳过内部任务。

### 改进

- 更新应用品牌标识、favicon 和 Tauri 桌面应用及安装包图标资源。
- 重整 README、数据源导入指南、使用与开发文档；同步平台限制、架构和发布流程。

### 修复

- 会话末尾几问滚不到顶部时，「上一问 / 下一问」和大纲仍停在更早的问题。
- Windows 安装包显式设置发行者为 manxisuo，保留现有应用标识。

## [0.2.1] - 2026-12-28

### 新增

- 对话支持 Mermaid 图表和 KaTeX 数学公式，已有对话无需重新导入。
- 支持在对话内查找、记住最近 100 个会话的阅读位置，以及调整字号、正文宽度和紧凑模式。
- 新增孔雀青、靛蓝和深海蓝三种主题色，可与浅色、深色外观搭配。

### 改进

- ChatGPT 导入可补充语音转写和生成图片，增量导入保留历史附件。
- 图库支持调节缩略图尺寸、缩放和平移图片，时间线支持按年份跳转。
- 改进对话导航、代码复制、宽表格显示和窄窗口布局。

## [0.2.0] - 2026-07-07

### 新增

- OpenCode 本地导入器（读取 `~/.local/share/opencode/opencode.db` 的 session / message / part）
- 导入完成结构化报告对话框（统计摘要、「开始搜索」「打开 Timeline」）
- 应用内「隐私与数据」说明页（本地存储、无 telemetry、删除方式）
- 工具栏「反馈问题」入口（GitHub Issues）
- 图库图片类型筛选：全部 / 仅生成 / 仅上传
- 图库灯箱「下一张」在末尾可触发加载更多
- 窄窗口下对话信息 Drawer 入口
- 里程碑 A 发布文档：`CHANGELOG`、`KNOWN_ISSUES`、Issue 模板

### 改进

- 导入数据源成熟度标签：Stable / Beta / Experimental
- 消息区 Markdown 字体层级与侧栏密度统一
- 图片灯箱左右切换按钮固定于屏幕两侧
- ChatGPT 会话时间戳解析与归一化（修复导出元数据 stale / 毫秒异常）

### 数据源支持状态（0.2.0）

| 来源 | 状态 |
|------|------|
| ChatGPT | Stable |
| Cursor | Beta |
| Gemini | Beta |
| Codex / Copilot / Grok / DeepSeek | Experimental |

## [0.1.0] - 2026-06 及更早

### 新增

- 多源 AI 对话导入（ChatGPT、Cursor、Gemini、Codex 等）
- 会话列表、详情、全文搜索（FTS5）
- 图片图库、Timeline 月度回顾
- 收藏对话/消息、标签、Markdown 导出
- 浅色/深色/跟随系统主题，中英文界面

[Unreleased]: https://github.com/manxisuo/chatilus/compare/v0.2.2...HEAD
[0.2.2]: https://github.com/manxisuo/chatilus/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/manxisuo/chatilus/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/manxisuo/chatilus/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/manxisuo/chatilus/releases/tag/v0.1.0
