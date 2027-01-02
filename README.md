![Chatilus — Browse your AI memory](./assets/chatilus-banner.png)

# Chatilus

**把散落在各个平台的 AI 对话，变成自己的本地历史库。**

Chatilus 是一款本地优先的 AI 对话历史浏览器（Personal AI Work History Browser）。它帮助你找回以前和 AI 讨论过的问题、写过的代码和生成的图片，并按时间回顾自己与 AI 一起完成的工作。

[官网](https://chatilus.app) · [下载最新版本](https://github.com/manxisuo/chatilus/releases/latest) · [导入指南](docs/IMPORT_GUIDE.md) · [反馈问题](https://github.com/manxisuo/chatilus/issues)

## 核心功能

- **多源归档** — 将不同平台的历史导出和本地会话导入同一个本地库，按来源浏览、筛选。
- **本地全文搜索** — 跨来源查找会话标题和消息内容，命中结果可跳回对应消息。
- **对话阅读** — 支持 Markdown、代码高亮、Mermaid 图表、数学公式、对话内查找、阅读位置记忆及阅读布局设置。
- **图片图库** — 浏览导入记录中可用的图片，按生成 / 上传类型筛选、放大，并返回原对话。
- **Timeline** — 按月回顾跨来源会话、活动及图片，按年份跳转。
- **整理与导出** — 收藏对话或单条消息、添加标签、将对话导出为 Markdown。
- **本地存储** — 使用 SQLite / FTS5，无需远程索引或外部大模型；支持中英文与浅色、深色外观。

实际产品界面见 [Chatilus 官网](https://chatilus.app)。

## 下载与安装

目前处于 0.2.x 早期内测阶段。

| 平台 | 支持状态 | 安装方式 |
|------|------|------|
| Windows 10/11 x64 | 内测 · 推荐 | `-setup.exe` 或 `.msi`，任选其一 |
| Linux x86_64 | 实验性 | `.AppImage` 或 `.deb`；AppImage 需先授予执行权限 |
| macOS | 暂未正式支持 | 无预编译安装包 |

请从 [GitHub Releases](https://github.com/manxisuo/chatilus/releases/latest) 下载已公开发布的安装包。更新内容见 [CHANGELOG.md](CHANGELOG.md)，升级前建议备份本地库。

## 支持的数据源

点击「导入数据」，选择来源，再按照导入向导选择文件或目录。以下列出当前源码中已经注册的来源；公开安装包可能暂未包含尚未发布的改动，请以所安装版本的导入向导和 Release Notes 为准。

| 数据来源 | 成熟度 | 导入方式 |
|------|------|------|
| ChatGPT | Stable | 官方 ZIP 或解压目录 |
| Claude | Experimental | 官方 ZIP 或导出目录 |
| Codex | Experimental | 本地 `.codex` 数据目录 / SQLite |
| Cursor | Beta | 本地 `state.vscdb` / User 目录 |
| DeepSeek | Experimental | 官方 ZIP 或解压目录 |
| Gemini | Beta | Google Takeout 的 Gemini Apps 活动目录 |
| Grok | Experimental | 官方 ZIP 或解压目录 |
| Grok Bot | Experimental | 桌面端本地会话目录 |
| Microsoft Copilot | Experimental | 活动历史 CSV 或目录 |
| MiMo Desktop | Experimental | 本地 `mimocode.db` 或数据目录 |
| MiniMax Code | Experimental | 本地 `.minimax` 数据目录 / SQLite |
| OpenCode | Experimental | 本地 `opencode.db` 或数据目录 |

**Stable**：优先维护的成熟来源；**Beta**：已支持主要场景，仍需更多样本验证；**Experimental**：格式变化或边缘场景可能影响导入。

各来源的准备步骤、路径、支持范围和注意事项统一见 [导入指南](docs/IMPORT_GUIDE.md)。

## 快速上手

1. 安装并打开 Chatilus。
2. 选择「导入数据」，导入已有记录，查看导入报告。
3. 使用全局搜索找到一条旧消息，或进入 Timeline、图库回顾历史。
4. 收藏重要的对话或消息，按需添加标签。

阅读设置、快捷键、图片浏览以及数据备份见 [使用指南](docs/USER_GUIDE.md)。

## 隐私与数据

- 对话在本机处理、存储和检索；当前版本不调用外部大模型 API，不收集使用统计。
- 主库为系统应用数据目录中的 `chatlens.db`。部分导入会缓存到同级 `imports/` 目录，图片通常以文件路径索引。
- 原始导出以及本地会话数据可能仍被图片索引引用，请保留相关文件。卸载不会自动删除库。
- 应用内「隐私与数据」可查看实际数据库位置；备份和删除方法见 [使用指南](docs/USER_GUIDE.md#隐私与数据管理)。

## 文档

| 面向 | 文档 |
|------|------|
| 用户 | [导入指南](docs/IMPORT_GUIDE.md) · [使用指南](docs/USER_GUIDE.md) · [已知问题](KNOWN_ISSUES.md) |
| 版本 | [更新日志](CHANGELOG.md) · [Releases](https://github.com/manxisuo/chatilus/releases) |
| 开发者 | [开发指南](docs/DEVELOPMENT.md) · [架构说明](docs/ARCHITECTURE.md) · [产品路线图](ROADMAP.md) |
| 维护者 | [发布清单](docs/RELEASE_CHECKLIST.md) · [内测招募](docs/BETA_RECRUITMENT.md) |

## 反馈与开发

欢迎通过 [GitHub Issues](https://github.com/manxisuo/chatilus/issues) 报告问题或提出建议。请提供版本、系统、来源、复现步骤和脱敏错误信息，不要上传完整聊天记录。

技术栈：Tauri 2、Vue 3、TypeScript、Element Plus、Rust、SQLite / FTS5、Markdown-it、Highlight.js、Mermaid、KaTeX。开发环境与构建方法见 [开发指南](docs/DEVELOPMENT.md)。
