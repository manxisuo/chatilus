# Chatilus 技术路线

> **Chatilus**：面向个人的 **AI 工作历史浏览器**（Personal AI Work History Browser）。
>
> 回答的问题不是「我记了什么」，而是 **「我和 AI 一起工作过什么？」**
>
> 对外标语可继续用 *Browse your AI memory*；对内产品边界是 **多源 AI 对话史的本地索引与回顾**，不是 ChatGPT 导出工具、不是 Obsidian 式 PKM、也不是「Memory OS」。

> **阅读说明**：本文记录产品能力的内部里程碑与开发规划（如 v0.5 / v0.6），与对外安装包的 SemVer（当前 0.2.x 内测）不同；历史 schema v1–v9 编号也已合并为现行 schema v1。已发布变更以 [CHANGELOG.md](CHANGELOG.md) 与 [Releases](https://github.com/manxisuo/chatilus/releases) 为准。当前实现细节见 [架构说明](docs/ARCHITECTURE.md)。

## 产品定位与价值路径

### 北极星

当用户需要找回 AI 记忆时，**Chatilus 是默认入口**。

工具类产品不必追求日活；目标是「没有它就难受」——换电脑、找旧讨论、跨平台回忆时第一个想到它。

### 价值四层（演进模型）

```text
Archive（归档）  →  Retrieve（检索）  →  Organize（组织）  →  Insight（理解）
```

| 层次 | 含义 | 典型能力 | 状态（粗估） |
|------|------|----------|--------------|
| **Archive** | 多源数据进库、可读可搜 | 导入、浏览、FTS、图库、过滤、导出 | ~90% |
| **Retrieve** | 跨源、跨时间找到那条记忆 | 全文搜索、来源/时间上下文、钻取到对话 | ~60% |
| **Organize** | 按时间/项目/主题组织记忆 | Timeline、Workspace、Topic、Tag | ~35% |
| **Insight** | 在组织之上理解与回顾 | 可溯源总结、模式发现、主题演变 | 0%（远期） |

检索（Retrieve）贯穿各层：搜索是检索，Timeline 按月浏览也是检索，Workspace 按项目看仍是检索。

### Insight 层原则（远期，不可妥协）

任何 AI 结论必须 **Summary + Evidence** 同时存在：

- 每条总结可点击回到原始会话/消息
- 不可溯源的总结不做

AI 能力放在 `application/ai/`，不进入 domain 核心。

### 与竞品的关系

| 对比 | Chatilus | Obsidian / Logseq |
|------|----------|-------------------|
| 数据性质 | 被动汇聚各平台 AI 对话 | 主动书写笔记 |
| 核心问题 | 「我以前在哪儿和 AI 讨论过这个？」 | 「我的知识网络是什么？」 |

产品原则（技术）：**底层统一，视图分离**——同一 SQLite 库存储所有来源；UI 用 `source` 分组、过滤、标注，不拆库。

详见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。

## 当前重点（Timeline B+ → v0.6 Workspace）

v0.5 **Timeline**、收藏消息列表、图库 **assets 物化**、Search++ **bm25** 与来源索引 **v7** **已完成**。

**进行中 — Timeline B+（钻取与信息密度，先于 Workspace）**

> 在 Timeline 上把「月报」做透：Topic 可点击筛选、来源维度、左侧月份摘要等；**完成后再开 v0.6 Workspace**。

下一里程碑（B+ 之后）：

> **Workspace / Project** —— 将多源会话归入同一工作项目，在项目视图内聚合对话、图片与搜索。

### 多源 Importer（PR4a–c）

- [x] `ImporterRegistry`：自动 `detect` / 选择 Importer（PR4a）
- [x] Cursor 本地 `state.vscdb` 导入（PR4b）
- [x] Codex 本地 `~/.codex`（`state_*.sqlite` + `sessions/**/*.jsonl`）
- [x] Claude 官方导出格式（ZIP / 导出目录）
- [x] Gemini Google Takeout（`My Activity / Gemini Apps` HTML 活动记录）
- [x] DeepSeek / Microsoft Copilot / Grok 官方导出
- [x] OpenCode / Grok Bot / MiMo Desktop / MiniMax Code 本地会话

已注册来源、成熟度与操作方式统一维护于 [README](README.md#支持的数据源) 和 [导入指南](docs/IMPORT_GUIDE.md)，不在路线图重复维护技术输入契约。

### 多源 UI（PR4d，与 Importer 同属 v0.4）

存储与搜索层已统一；下列为**视图层**，让「All Conversations」成为主入口：

- [x] 左侧 **Sources** 导航：`All` / `ChatGPT` / `Cursor` / …（含各源计数）
- [x] 对话列表 **来源徽标**（如 ChatGPT / Cursor 小标签）
- [x] `ConversationListQuery` 增加 `source` 过滤
- [x] 搜索结果展示 **来源**（`SearchHit` + UI）
- [x] 会话列表 `source` 字段贯通 API（已完成部分：消息角色标签已按源显示）
- [x] （可选）图片画廊按对话来源筛选

### 技术配套

- [x] 导入流程去 ChatGPT 硬编码（`import_data` / `zip` 解压后根目录探测）
- [x] 各 Importer 独立 `importer_version`（`Importer::version()`）
- [x] 导入文件选择器支持 `.vscdb`（Cursor）
- [x] 内部 `id` 规范为 `{source}::{source_id}`（schema v4 迁移）

### 性能索引（PR5 + schema v6 assets）

**PR5（schema v5）** — 围绕会话 / 消息 / 标签查询路径：

- [x] `conversations(source, update_time)`：Sources 导航按来源过滤 + 时间排序
- [x] `UNIQUE (source, source_id)`：导入去重业务唯一键
- [x] `messages(create_time)`：为 Timeline 预埋
- [x] `conversation_tags(tag_id, conversation_id)`：按标签筛会话

**schema v6 — 图片资产物化 `assets` 表**

- [x] 物化表 + `created_at` / `conversation_source` / `conversation_id` 索引
- [x] 迁移全库回填；导入时按会话 `reindex_conversation_assets`
- [x] 图库列表 / 统计 / Timeline 月份图片数改查 `assets`（消除 `json_each` 与 `raw_json` 运行时水合）
- [x] Timeline / 对话列表 `has_images` 改查 `assets`

已有、不重复建设：`messages(conversation_id, sort_order)`、`conversations(update_time)`、`conversations(is_starred, update_time)`、`messages_fts`（FTS5）。

EXPLAIN 抽检（本机）：`idx_messages_conversation`、`idx_conversation_tags_tag` 已命中；图库 / Timeline 图片统计已走 `assets` 索引；来源列表过滤已改为 `source = ?` 并新增 `idx_conversations_source_starred_update`（schema v7）。

**明确不在 PR5/v6 范围**：`imports` / `import_jobs` 低优先级索引。

### 明确不做进 v0.4

- **PR4e 智能分析**（总结、向量检索、聚类、RAG）→ **延后至 v0.8+**，不阻塞 Timeline 与 Workspace。见下文版本规划。

### v0.4 收尾与 v0.5 产品化（已完成）

多源闭环之外，近期浏览体验与交互打磨：

- [x] 顶部统计 / Dashboard 条（含最近导入时间）
- [x] 左侧 Filter 区压缩（来源 pill、筛选芯片、标签内联）
- [x] 消息阅读区 Conversation Info 侧栏（宽屏）
- [x] 图片画廊按时间分组 + 灯箱内「打开所属对话」
- [x] 搜索结果增强；搜索模式下保留结果列表、可连续点击命中项
- [x] 搜索场景 `get_conversation` 补全对话信息侧栏
- [x] 外观：浅色 / 深色 / 跟随系统（含 Element Plus 与原生窗口主题）
- [x] 产品定位文案：*Browse your AI memory*
- [x] 核心查询 `EXPLAIN QUERY PLAN` 抽检（2026-06：打开对话 / 标签筛选命中 v5 索引；图库 / Timeline 图片统计已走 `assets` v6 索引）

---

## 后续任务分层

> 排序原则：**Archive 做扎实 → Organize（Timeline / Workspace / Topic）→ Insight（可溯源 AI）**。不做十个浏览小功能替代 Timeline。

### 接下来要做（v0.6：Workspace，待 Timeline B+ 完成）

**主里程碑 — Workspace / Project**

- [ ] 手动或规则将多源会话归入 Workspace（Chatilus、Plum、USV…）
- [ ] 项目视图：会话、图片、标签、搜索在项目内聚合

**v0.5 已完成 — Timeline**

- [x] 新视图：按月份混排 ChatGPT / Cursor / Gemini 等来源的会话
- [x] 月份导航与来源过滤；左侧栏与对话页同宽，内容区限宽居中
- [x] 月 → 日 → 会话三级结构（按活动时间分组）
- [x] 每月来源分布统计（`source_counts`）；月份导航显示图片数
- [x] 从 Timeline 钻取到对话、最新消息、本月/对话图片
- [x] 本月图片数与图库 scoped 统计对齐（按消息 `create_time` 月份）
- [x] 月份跳转滚动定位修复；会话卡片元数据排版
- [x] 收藏消息列表（独立入口，与收藏对话拆分）
- [x] 利用 `conversations(update_time)` 与 `messages(create_time)` 索引

**v0.5 顺延 / 支撑（已完成）**

- [x] Global Search++（第一阶段）：显式 `bm25()` 排序；时间、来源、收藏等权重可后续迭代
- [x] （可选）来源列表查询优化：`COALESCE(source)` → `source = ?`，复合索引 `(source, is_starred, update_time)`（schema v7）

**v0.5 可选增强（Timeline，非阻塞 v0.6）**

- [x] 右侧月度洞察面板（统计摘要 + 来源分布 + Topic 区域）
- [x] Topic Bubble：标题关键词 / 标签聚合（无 AI）

**Timeline B+（钻取，先于 Workspace）**

- [x] **B1** Topic 点击筛选当月对话（月 → Topic → 会话）
- [x] **B2** Topic 来源 breakdown（如 `Docker 3 · ChatGPT 2 / Cursor 1`）
- [ ] **B3** 左侧月份栏来源摘要（`source_counts` 已有，补 UI）
- [ ] **B4**（可选）中间 feed 与右侧洞察分工、减少重复
- [ ] **B5**（延后）热度日历、Topic 环比、活跃时段分布

**Source Context（先于 Workspace，schema v8）**

- [x] `source_contexts` + `conversation_source_contexts` 数据模型
- [x] 导入时保存 ChatGPT Project / Cursor Repository·Folder / Codex Folder·Repository / Gemini Notebook
- [x] 会话列表、时间线、详情轻量展示来源上下文
- [x] 预留 `workspaces` / `workspace_items` / `workspace_source_context_mappings` 表结构（无 UI）

### 再往后（v0.6–v0.7：Organize）

- [ ] **Workspace / Project**：将多源会话归到同一工作项目（如 Chatilus、Plum、USV）；基于 Source Context 映射，而非导入时自动创建
- [ ] 项目视图：项目内聚合对话、图片、标签、搜索结果
- [ ] **Topic（主题）**：从标题/内容统计或提取高频主题（与用户 **Tag** 区分：Tag 手动，Topic 系统发现）
- [ ] Asset 模型增强：`thumbnail_path`，大量图片场景的缩略图缓存
- [ ] 结构化内容块：`MessageContent` 扩展 Code / Link / File，强化「有代码」等过滤
- [ ] 导入历史索引：`imports(source, imported_at)` 等（排错 / 增量，非热路径）

### 将来（v0.8+：Insight 与生态）

- [ ] **AI Insight**（可溯源）：对话总结、主题演变、模式发现——每条结论带证据链跳转
- [ ] 自动标签建议（可选，仍须用户确认）
- [ ] 向量检索 / Hybrid Search：新 `SearchEngine` 实现，不替代 FTS5
- [ ] 本地知识库 / RAG：Organize 层稳定后再评估
- [ ] `Indexer` 编排层：FTS、缩略图、Embedding、摘要等导入后重建
- [ ] 持续完善各来源的兼容性与测试样本；新来源按实际需求评估
- [ ] 插件化 Importer、多端同步：仅本地闭环成熟后考虑

---

## v0.3 交付清单（已完成）

### 产品功能

- [x] 直接导入 zip（含嵌套 zip）
- [x] 导入进度 UI（本地 `ImportJob` + 进度条）
- [x] 多导出包合并 / 去重

### 技术配套

- [x] `meta` 表 + `schema_version`（统一 DB 迁移）
- [x] `ImportJob` 最小模型（`id` / `source_path` / `status` / `progress` / `error`；不做分布式任务队列）
- [x] 导入元数据 `SourceInfo`（`source` + `export_label` + `importer_version`，写入 `imports` 或 `ImportJob`）
- [x] 按需 DB 迁移：`conversations.source`、`conversations.source_id`

---

## 技术栈

| 层级 | 选型 | 说明 |
|------|------|------|
| 桌面壳 | **Tauri 2** | 轻量跨平台，Rust 后端处理大文件与本地 IO |
| 前端 | **Vue 3 + TypeScript + Vite + Element Plus** | 列表/搜索/布局开发效率高 |
| 渲染 | **markdown-it + highlight.js + Mermaid + KaTeX** | Markdown、代码高亮、图表与数学公式 |
| 存储 | **SQLite + FTS5** | 本地索引与全文检索 |
| 解析 | **Rust** | 多源导出与本地会话归一化 |

### 为什么不是 Electron？

Chatilus 只需浏览本地历史数据，不需要内置完整 Chromium。**Tauri 2** 体积更小、内存占用更低，且 Rust 适合处理 GB 级 JSON 分片与 zip 解压。

---

## 架构演进与维护

当前架构、分层、数据契约、数据库 schema、导入流程及索引统一维护在 [架构说明](docs/ARCHITECTURE.md)；开发和构建命令见 [开发指南](docs/DEVELOPMENT.md)。

保留以下长期原则与未完成任务：

- 外部格式变化由独立 Importer 承担，读路径尽量只使用统一的物化数据字段。
- 当前 SQLite 单库、按来源筛选；Workspace 是组织层，不需要为每个来源单独建库。
- [x] 架构收敛 PR 1–5：领域模型与映射、Importer、Repository / application、SearchEngine、Asset。
- [x] 共享附件解析收敛到 infrastructure/attachments/，读取路径不再按源重建 MediaIndex。
- [ ] 消除前端各数据源展示的散落特例，收敛角色标签和来源上下文文案。
- [ ] 在引入非兼容 schema 变更前完善内测用户存量数据迁移及备份验证。
- 插件化 Importer、服务端同步、向量检索、LLM API 配置、分布式任务与统一 Indexer 编排暂不提前建设，按后续产品里程碑逐步评估。

---

## 版本规划

### v0.1 — 最小闭环 ✅

- [x] 项目脚手架（Tauri 2 + Vue 3 + TS）
- [x] 导入解压后的导出目录（`conversations*.json`）
- [x] 会话列表 + 单会话消息浏览
- [x] 基础 Markdown 渲染
- [x] 按更新时间排序
- [x] 关键词全文搜索（FTS5）

### v0.2 — 体验增强 ✅

- [x] 代码块语法高亮
- [x] 收藏会话 / 收藏消息
- [x] 标签
- [x] 导出为 Markdown
- [x] 图片附件展示（`file-*` 本地路径解析）

### v0.3 — 导入增强 ✅

**架构收敛** — PR 1–5，已完成。

**产品 + 技术配套** — 见上文「v0.3 交付清单」。

- zip 直导、导入进度、`ImportJob`
- 多导出包合并 / 去重
- `schema_version`、`SourceInfo`、`conversations.source` / `source_id`

### v0.4 — 多源浏览 ✅

**目标**：用户可在同一库中导入、浏览、搜索 ChatGPT / Cursor / Gemini 等对话；左侧可按来源切换，默认 **All** 混排。

**PR 拆分**

| PR | 内容 | 状态 |
|----|------|------|
| PR4a | `ImporterRegistry` + 去硬编码 | ✅ |
| PR4b | Cursor Importer | ✅ |
| PR4c | Claude / Gemini 等（有样本再做） | Gemini ✅ / Claude ✅ |
| PR4d | 多源 UI：Sources 导航、列表徽标、搜索来源、按源筛选 | ✅ |
| PR5 | schema v5 性能索引（来源 / 标签 / Timeline 预埋 / 导入唯一键） | ✅ |
| PR5+ | schema v6 `assets` 物化（图库 / Timeline 图片性能） | ✅ |

产品化浏览与交互打磨见上文「v0.4 收尾与 v0.5 产品化」。

### v0.5 — Timeline + 图库性能（已完成）

- [x] **Timeline 视图**：跨来源按月份混排会话
- [x] 月份导航 + 来源过滤 + 日分组 + 月内来源统计
- [x] 钻取到对话 / 最新消息 / 图库（本月或所属对话）
- [x] 布局：侧栏对齐对话页、内容区限宽；本月图片数与图库对齐
- [x] 收藏消息列表与跨对话消息定位修复
- [x] **assets 物化**（schema v6）：图库 / 统计 / `has_images` 改查物化表
- [x] Global Search++ 第一阶段：`bm25()` 显式排序
- [x] （可选）来源列表 `source = ?` 查询 + `idx_conversations_source_starred_update`（schema v7）

### v0.6 — Workspace / Project

- [ ] 手动或规则将多源会话归入 Workspace（Chatilus、Plum、USV…）
- [ ] 项目视图：会话、图片、标签、搜索在项目内聚合
- [ ] 搜索权重扩展：时间、来源、收藏、标签
- [ ] `MessageContent` 结构化块；Asset 缩略图

### v0.7 — Topic（主题层）

- [ ] 主题发现：从标题/内容统计高频主题（如 Rust、副业、grpc）
- [ ] 主题页：各来源讨论次数、时间分布、一键钻取
- [ ] 与用户 **Tag** 并存：Tag = 手动标注，Topic = 系统归纳

### v0.8+ — Insight（可溯源智能分析）

全部可选；**每条 Insight 必须可回溯到原始会话**：

- [ ] 对话/时期总结（需用户配置 API Key 或本地模型）
- [ ] 主题演变、关注点位移（如「副业」相关讨论跨年变化）
- [ ] 自动标签建议（须用户确认）
- [ ] 向量检索 / Hybrid Search；本地 RAG（Organize 稳定后再评估）

### v1.0+ — 索引编排与生态（远期愿景）

若索引种类增多，可评估 `Indexer` 编排层。以下仅在本地闭环成熟后考虑：

- [ ] 插件化 Importer（`*.dll` / `*.wasm`）
- [ ] 服务端 / 多端同步
- [ ] LLM API 配置中心

---

## 备选方案

| 方案 | 适用场景 | 评价 |
|------|----------|------|
| **Tauri + Vue + SQLite** | 本项目首选 | 轻、快、可扩展 |
| Electron + Vue + SQLite | 最快出 Demo | 简单但偏重 |
| Qt 6 + QML + C++ | 纯原生桌面 | UI 迭代慢 |
| Python + PySide6 | 内部工具 | 发布体验一般 |
| Web + IndexedDB | 免安装 | 文件访问受限 |

---

## 相关文档

- [README](README.md) — 产品定位与当前支持范围
- [架构说明](docs/ARCHITECTURE.md) — 当前技术实现
- [开发指南](docs/DEVELOPMENT.md) — 开发与构建
- [发布清单](docs/RELEASE_CHECKLIST.md) — 对外发布与验证
