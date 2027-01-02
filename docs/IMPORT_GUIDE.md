# 数据导入指南

[返回 README](../README.md) · [使用指南](USER_GUIDE.md) · [已知问题](../KNOWN_ISSUES.md)

Chatilus 将不同来源的会话归档到同一个本地库。本文按来源分别说明输入格式与导入边界。以下以当前源码为准；旧安装包中的来源和选项可能不同，实际操作以应用内导入向导为准。

## 通用步骤

1. 准备官方导出文件或本地会话数据；尽可能先保持原始副本。
2. 在 Chatilus 中点击「导入数据」，选择对应来源。
3. 选择向导提供的文件或目录；如果检测到本机默认路径，也可以直接使用该路径。
4. 开始导入并查看报告，抽查几条会话、时间、消息与附件。

本地客户端若正在写数据库，建议先退出该源客户端或使用完整、可读取的备份。本文的默认路径只描述源数据所在位置，并不表示 Chatilus 在该操作系统上正式受支持。Windows 路径中的 `%USERPROFILE%`、`%APPDATA%` 为系统变量，`~` 代表用户主目录。

## 官方导出类

### ChatGPT · Stable

- **准备**：通过 ChatGPT 官方数据导出功能获取 ZIP；也支持已解压的导出目录（含 `conversations.json` 或 `conversations-*.json`）。
- **导入**：使用统一的 ChatGPT 入口，选择原始 ZIP 或解压目录，无需自行区分新旧格式。
- **范围**：对话、可用附件与语音转写；可从 `library_files.json` 补充能够找到原文件的生成图片。缺少原消息的图片会按文件上传时间归入所属会话，同一来源消息的多张图片一起展示。
- **注意**：增量导入保留历史附件。导入解压目录时保留原目录，原导出中未提供的图片无法凭空恢复。Project 名称等元数据取决于样本是否完整。

### Claude · Experimental

- **准备**：使用 Claude 官方数据导出功能（Settings → Privacy → Export data）下载导出文件。
- **导入**：推荐选择包含多个 `conversations-*.zip` 的下载目录；也可选择单个 conversations ZIP 或含 `conversations.json` 的解压目录。
- **范围**：对话正文、可见思考、附件文件名；支持提取部分工具输出中的 SVG 图像并在消息中预览。
- **注意**：官方导出通常不含附件原文件，项目、记忆、artifacts 与用量记录不单独入库。重复导入按完整会话快照替换旧消息；已导入对话需要重新导入才能使用新版 SVG 提取和占位块清理能力。

### DeepSeek · Experimental

- **准备**：从 DeepSeek 官方数据导出功能下载数据。
- **导入**：选择原始 ZIP 或含 `conversations.json`、`user.json` 的解压目录。
- **范围**：解析导出中的 `mapping` / `fragments` 对话树；不是本地 DeepSeek Harness 的会话导入器。

### Gemini · Beta

- **准备**：通过 Google Takeout 导出 Gemini Apps 活动记录，解压下载包。
- **导入**：选择包含 HTML 活动记录的 Gemini Apps 目录，例如 `Takeout/我的活动/Gemini Apps`（目录名可能因导出语言而异）。
- **范围**：从活动 HTML 重建记录；导入效果取决于导出中实际包含的历史活动。

### Grok · Experimental

- **准备**：下载 xAI Grok 账户隐私门户的聊天数据导出。
- **导入**：选择 ZIP 或解压后的目录，导出结构包含 `30d/export_data/<用户ID>/prod-grok-backend.json`。
- **范围**：解析 conversations / responses，并关联 `prod-mc-asset-server` 中可用的图片附件。Grok Bot 桌面端请使用独立入口。

### Microsoft Copilot · Experimental

- **准备**：在 [Microsoft 账户隐私门户](https://account.microsoft.com/privacy/copilot) 获取 Copilot 活动历史，解压导出包。
- **导入**：选择 `copilot-activity-history.csv`，或包含该 CSV 的目录。
- **范围**：读取 Conversation、Time、Author、Message 字段，按会话标题聚合消息；不等同于 GitHub Copilot IDE 历史。

## 本地会话类

### Codex · Experimental

- **导入**：选择 Codex 数据目录（同时保留 `sessions/` 和 `state_*.sqlite`），或选择其中的 state SQLite 文件。
- **默认路径**：Windows `%USERPROFILE%\.codex`；Linux / macOS `~/.codex`。若设置 `CODEX_HOME`，以真实数据目录为准。
- **范围**：线程索引、rollout JSONL、可用的 generated_images、附件和内嵌截图；不要只复制 SQLite 而遗漏会话目录。

### Cursor · Beta

- **导入**：推荐选择全局状态数据库 `state.vscdb`，也可选择包含 `globalStorage/state.vscdb` 的 Cursor User 目录。
- **默认路径**：
  - Windows：`%APPDATA%\Cursor\User\globalStorage\state.vscdb`
  - Linux：`~/.config/Cursor/User/globalStorage/state.vscdb`
  - macOS：`~/Library/Application Support/Cursor/User/globalStorage/state.vscdb`
- **范围**：工作区相关元数据、会话及消息；Cursor 版本变更可能影响数据库格式。

### Grok Bot · Experimental

- **导入**：选择 `sand-client-persistence` 或其上一级 Grok Bot 数据目录。
- **默认路径**：
  - Windows：`%APPDATA%\Grok Bot\sand-client-persistence`
  - Linux：`~/.config/Grok Bot/sand-client-persistence`
  - macOS：`~/Library/Application Support/Grok Bot/sand-client-persistence`
- **范围**：会话列表、transcript replicas 中的文本、选项、表单和可在本机找到的图片；安装目录并非会话目录。

### MiMo Desktop · Experimental

- **导入**：选择包含 `mimocode.db` 的目录，或直接选择该数据库。
- **默认路径**：Windows `%USERPROFILE%\.local\share\mimocode`；Linux / macOS `~/.local/share/mimocode`。也支持通过 `MIMOCODE_HOME` 或 `XDG_DATA_HOME` 调整默认位置。
- **范围**：只导入 version 以 `desktop-` 开头的桌面端会话，重建文本、推理、工具调用、补丁与可用的图片附件。

### MiniMax Code · Experimental

- **导入**：选择包含 `v2/sessions` 的 `.minimax` 数据目录，或直接选择 `v2/sqlite/runtime-state.sqlite`。
- **默认路径**：Windows `%USERPROFILE%\.minimax`；Linux / macOS `~/.minimax`。支持 `MINIMAX_DATA_DIR`，以及桌面端配置中的自定义数据目录。
- **范围**：桌面端与 CLI 的 `messages.jsonl` 及标题、工作目录、模型等元数据；合并压缩前快照，跳过隐藏和内部任务会话。不要选择 `.minimax-code` 安装目录。

### OpenCode · Experimental

- **导入**：选择包含 `opencode.db` 的数据目录，或直接选择该数据库文件。
- **默认路径**：Windows `%USERPROFILE%\.local\share\opencode`；Linux / macOS `~/.local/share/opencode`。支持 `OPENCODE_DB` 或 `XDG_DATA_HOME` 指定不同位置。
- **范围**：读取 session / message / part 表，重建文本、推理及工具调用内容。

## 重新导入与缺失附件

- 相同来源及会话 ID 用于识别已有会话；一般会更新并去重消息，而不是创建重复副本。不同来源之间不会自动按正文去重。
- 导入策略因来源而异：例如 ChatGPT 增量合并、Claude 完整快照替换。不要把其中一种策略当成所有来源的行为。
- 从解压目录或本地数据目录导入时，一些媒体会继续引用原路径；ZIP 导入可能缓存到本地库的 `imports/` 中。部分导入器也会在来源目录写入 `.chatlens-extracted` 等媒体缓存。
- 图片无法查看时，检查原文件是否还在。必要时将原文件恢复到原路径，或重新导入包含该文件的原始导出。
- 来源服务更新格式可能造成解析失败、信息缺失或时间异常，尤其是 Beta / Experimental 来源。请在报告问题时提供版本、来源、文件类型和脱敏错误信息，勿上传完整导出包。

进一步了解：[使用指南](USER_GUIDE.md) · [已知问题](../KNOWN_ISSUES.md)
