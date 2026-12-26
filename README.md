# Chatilus

**Browse your AI memory** — 轻量、本地优先的多源 AI 对话历史浏览器。支持 ChatGPT 导出、Cursor、Gemini Takeout 等数据导入本地 SQLite，统一浏览、搜索与图片回顾。

> **早期内测 v0.2.x** — Windows 安装包见 [Releases](https://github.com/manxisuo/chatilus/releases)。欢迎试用并通过 [Issues](https://github.com/manxisuo/chatilus/issues) 反馈（请勿粘贴完整对话内容）。

## 下载与安装

| 平台 | 状态 | 说明 |
|------|------|------|
| **Windows 10/11** | 内测 | 从 [Releases](https://github.com/manxisuo/chatilus/releases) 下载 `.msi` 或 `.exe` 安装包 |
| macOS / Linux | 未正式支持 | 可自行克隆仓库后 `npm run tauri build` |

安装后首次使用：点击「导入数据」→ 选择 **ChatGPT** → 选择官方导出 ZIP 或解压目录。

新版和旧版导出都使用 **ChatGPT** 入口，Chatilus 会自动识别格式。再次导入可补充语音转写文本和 `library_files.json` 中有原文件的生成图片。缺少原消息时，图片按文件上传时间放回所属会话，同一来源消息的多张图片一起显示。

增量导入会保留历史附件。通过解压目录导入时，Chatilus 直接引用目录中的原文件，请保留旧目录。若已移动，可将原文件恢复到原路径，或重新导入包含这些图片的旧导出包。

## 使用

左侧导航依次打开对话、时间线和图片。点击顶栏右侧的色点可切换孔雀青（默认）、靛蓝或深海蓝。主题色保存在本机，独立于「更多 → 外观」中的浅色、深色和跟随系统设置。

| 快捷键 | 操作 |
|---|---|
| Ctrl + K | 聚焦全局搜索，按 Enter 查看结果 |
| Ctrl + F | 在当前对话中查找 |
| Enter / Shift + Enter | 查找下一处 / 上一处 |
| Esc | 在搜索框内退出搜索 |
| Ctrl + B | 展开或收起会话列表 |

拖动会话列表右侧的分隔线调整宽度，双击恢复默认。对话侧栏提供信息、大纲和附件，窄窗口可点击对话标题旁的侧栏按钮打开。切换页面时保留浏览位置。最近 100 个会话的阅读位置保存在本机，仅记录会话和消息标识、滚动位置，不保存正文。

在「更多 → 阅读与布局」调整字号、正文最大宽度和紧凑模式。图库左侧可以调整缩略图大小。打开图片后，滚轮以光标为中心缩放，双击切换两倍和适应窗口，放大后可拖动。键盘支持 `+`、`-` 和 `0`，缩放百分比以适应窗口时的显示尺寸为基准。

时间线左侧可按年份跳转，月份下方的短条代表当月会话量相对于最活跃月份的比例。点击「最新」返回最近月份。

1. 从 ChatGPT / Cursor / Gemini 等处导出或定位本地数据
2. 启动 Chatilus，点击「导入数据」
3. 按来源浏览对话、搜索消息、回顾图片；支持收藏与标签
4. 可将当前对话导出为 Markdown 文件

**数据源成熟度（0.2.0）**

| 来源 | 状态 |
|------|------|
| ChatGPT | Stable |
| Cursor、Gemini | Beta |
| Codex、Grok、Grok Bot、DeepSeek、OpenCode、MiMo Desktop | Experimental |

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
npm install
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
- Rust 解析器 + SQLite FTS5
