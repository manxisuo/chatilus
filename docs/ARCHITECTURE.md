# Chatilus 架构说明

[返回 README](../README.md) · [开发指南](DEVELOPMENT.md) · [产品路线图](../ROADMAP.md)

本文描述当前源码实现及设计边界，不以路线图里程碑或已公开安装包版本代替实现状态。

## 1. 设计原则

**外部数据源可以变化，内部模型尽量稳定；底层统一，视图分离。**

- 不同来源的会话、消息、附件和来源上下文归一化到同一个本地 SQLite 库，通过来源筛选提供独立视图；目前无多 Library 管理。
- 外部格式变化由 Importer 适配；存储细节由 Repository 处理；全文检索通过 SearchEngine 隔离。
- 导入阶段解析并物化可重复使用的数据；浏览、查询和图库尽量只读取统一数据，不重复解析外部导出。
- 前端使用稳定的 View DTO，不直接依赖来源 JSON 字段或数据库表结构。避免过早引入完整插件系统、服务端及分布式任务平台。
- AI 能力仍为远期计划：若实现，应位于 application 编排层；结论必须可回溯到原消息（Summary + Evidence），不污染稳定领域模型。

## 2. 总体分层

```mermaid
flowchart TB
    subgraph Presentation["Presentation"]
        Vue["Vue 3 / components / composables"]
        API["api.ts / types.ts"]
        CMD["Tauri commands.rs"]
    end
    subgraph Application["Application"]
        Use["导入、浏览、Timeline、图库、搜索、标签"]
        Job["import_runner / import_job_store"]
    end
    subgraph Domain["Domain"]
        Model["Conversation / Message / Asset / DataSource"]
        Port["Importer / Repository / SearchEngine"]
        Package["ImportPackage / View mappers"]
    end
    subgraph Infra["Infrastructure"]
        Registry["ImporterRegistry / 各来源 Importer"]
        IO["archive / media / attachments / path_guard"]
        Store["Repositories / DbPool"]
        FTS["SQLite FTS5"]
    end
    Files["不同来源的 ZIP、目录、数据库、会话记录"]
    DB[("chatlens.db")]
    Vue --> API --> CMD --> Use
    Use --> Job
    Use --> Model
    Use --> Port
    Use --> Package
    Registry -.->|实现| Port
    Store -.->|实现| Port
    FTS -.->|实现| Port
    Job --> Registry
    Registry --> IO --> Files
    Store --> DB
    FTS --> DB
```

领域模型与端口是稳定中心。application 层负责用例编排，目前也通过具体 Database 和基础设施入口接入实现；这是轻量分层，不宣称已实现完全严格的依赖倒置。

### 目录与职责

| 路径 | 职责 |
|------|------|
| `src/components/`、`src/composables/` | 桌面交互、消息阅读、图库、Timeline、状态与阅读位置 |
| `src/api.ts`、`src/types.ts` | Tauri 调用封装与前端数据契约 |
| `src-tauri/src/commands.rs`、`models.rs` | Tauri 入口、AppState、View DTO |
| `application/` | 用例、导入编排、导入任务及进度、Timeline |
| `domain/models/`、`domain/ports/`、`domain/mappers/` | 领域模型、端口、归一化数据契约和映射 |
| `infrastructure/importers/` | 各源解析器、注册表、导入向导 |
| `infrastructure/archive/`、`media/`、`attachments/`、`path_guard.rs` | 输入解析、文件引用、附件归一化、路径访问校验 |
| `infrastructure/db/`、`search/` | SQLite 连接池、Schema、Repository、物化索引与 FTS |
| `src-tauri/tests/fixtures/`、`src/utils/__tests__/` | 便携测试样本与前端单测 |

## 3. 领域模型与端口

| 概念 | 当前职责 |
|------|------|
| `Conversation` | 来源、源 ID、标题、时间、计数、收藏等 |
| `Message` / `MessageContent` | 消息角色、正文、排序、附件引用；内容块目前为 Text 和 ImageRef |
| `Asset` / 附件 | 统一资产抽象，AssetType 包含 Image、File、Code、Prompt、Link；当前图库主要使用图片资产，枚举预留不代表所有类型已实现专门视图 |
| `DataSource` | 外部来源身份，定义于 domain/models/source.rs |
| `ImportJob` / `SourceInfo` | 本地导入状态、进度及来源元数据 |
| `ImportPackage` | 导入器输出的归一化会话、消息、附件和来源上下文 |
| `Importer` | detect / preview / import 以及导入向导 |
| `ConversationRepository`、`MessageRepository`、`AssetRepository` | 会话、消息、资产的持久化和读取 |
| `SearchEngine` | 检索与索引抽象，当前 SQLite FTS5 |

当前有 12 个对外数据源入口（ChatGPT 新旧格式由统一入口选择），注册顺序、能力及成熟度由 infrastructure/importers/registry.rs 与各 Importer 的 import_guide 定义。用户侧输入方式见 [导入指南](IMPORT_GUIDE.md)。不要在核心用例或 UI 通用读路径写各平台的 JSON 字段特例。

### View DTO（API 契约）

| DTO | 用途 |
|------|------|
| ConversationSummary | 对话列表 |
| MessageView / AttachmentView | 消息阅读及附件 |
| ImageGalleryItem | 图片图库 |
| SearchHit | 全文搜索与消息定位 |
| TagView | 标签 |
| ImportResult | 导入结果 |
| SourceContextView | 来源上下文 |

领域类型与前端 DTO 并存，边界映射用于避免外部格式及数据库字段变化直接影响 UI；例如 domain 中的 is_favorite 与 DB 列 is_starred 通过映射衔接。

## 4. 导入生命周期

```mermaid
sequenceDiagram
    participant UI as Vue / Tauri
    participant J as Import runner
    participant R as Resolver / Registry
    participant I as Importer
    participant DB as SQLite
    UI->>J: start_import(path, importer_id)
    J-->>UI: job_id
    J->>R: 识别输入 / 解压 / 解析路径
    R-->>J: ResolvedImportPath
    J->>I: import(ImportInput)
    I-->>J: NormalizedImportResult
    J->>DB: persist_import
    Note over DB: 会话/消息写入，重建 FTS、assets、来源上下文
    J-->>UI: import-progress / import-complete
```

- start_import 启动后台任务；get_import_job 查询状态。任务状态保存在内存 registry 和 import_jobs 表中。这是轻量本地任务，不是跨进程、可重试的分布式工作流。
- 支持直接目录、数据库文件或 ZIP 等，由来源与路径解析器决定。临时解压的导出目录按需缓存到 imports/；图片可能保留外部路径引用。
- 会话存储 ID 是 `{source}::{source_id}`，消息存储 ID 是 `{conversation_id}::{message_id}`。各源保留自己的原始 ID；跨源不按内容自动去重。
- 包内去重与写入阶段更新已有记录，重新整理消息顺序、计数和索引。ChatGPT 的增量导入合并历史附件；Claude 完整快照会移除本次快照不再包含的旧消息。
- 解析与写入的关键入口分别为 application/import_runner.rs、application/import_data.rs、infrastructure/db/conversation_repository/save.rs。

## 5. 数据库与索引

主库通过 Tauri app_data_dir() 定位，名称保留为 chatlens.db（bundle identifier com.manxi.chatlens），避免品牌名称变化造成旧库路径变更。

完整 DDL 的权威位置是 infrastructure/db/schema.rs、asset_index.rs、source_context_index.rs。下表只说明主要数据职责，不另行维护重复字段定义。

| 数据表 / 集合 | 职责 |
|------|------|
| `meta` | 记录 schema_version、app_version、一次性数据修复标记 |
| `imports` / `import_jobs` | 导入历史、来源元数据、任务状态和进度 |
| `conversations` | 会话、来源、源 ID、标题、时间、模型、收藏等 |
| `messages` | 正文、角色、时间、顺序、原始 JSON、收藏和附件 |
| `tags` / `conversation_tags` | 标签与多对多会话关联 |
| `messages_fts` | FTS5 虚拟表，索引标题、正文，保留消息与会话标识 |
| `assets` | 图片物化索引；主键 (message_id, file_key)，保留图片本地路径、来源、时间等 |
| `source_contexts` / `conversation_source_contexts` | 外部 Project、工作目录等来源上下文与关联 |
| `workspaces` / `workspace_items` / `workspace_source_context_mappings` | 为跨源 Workspace 预留的数据结构，当前没有完整用户界面 |

### Schema 演进策略

当前 CURRENT_SCHEMA_VERSION = 1（开发期将历史 v1–v9 迁移脚本合并为当前完整 DDL）。migration.rs 记录版本与应用版本，当前仅接受匹配的 schema 或新库，并含一次性图片索引回填修复。历史路线图中的 schema v5/v6/v7 等是当时的演进编号，不是当前数据库版本。

由于目前已开始内测，未来不兼容变更需要明确迁移和备份方案；不能要求内测用户无备份删除唯一库，也不能把重新导入视为对收藏和标签的完整恢复。在真正引入新 schema 版本时补充迁移和覆盖旧库的测试。

### 并发、检索与读路径

- SQLite 开启 WAL、外键约束，通过 DbPool 分配连接；导入事务写入，查询走独立连接。
- 会话唯一键为 (source, source_id)；列表、收藏、消息时间、标签和资产通过相应复合索引访问。
- 全文搜索采用 FTS5（unicode61 tokenizer），使用 BM25 排序；现阶段无向量检索或语义检索。
- 导入时重建当前会话的 FTS 与 assets 索引。图库与 Timeline 图片统计使用物化表，无需运行时重新解析全部原始 JSON。
- 前端通过 Tauri API 获取 View DTO；src-tauri/src/models.rs 与 src/types.ts 是契约对照位置。保留来源及原消息定位信息，用于搜索结果、图库与 Timeline 返回对话。

## 6. 扩展和未来边界

当索引种类增多时，再评估独立 Indexer 的必要性：SearchEngine 负责查询抽象，Indexer 负责编排导入后 FTS、缩略图、Embedding、Summary 等构建或重建任务。当前同步重建 FTS 和 assets 已能覆盖核心用例，不提前引入 Indexer trait。


- 已完成核心收敛（领域模型/映射、Importer、Repository/Application、SearchEngine、Asset）。维护原则：新格式进 Importer、新检索方式进 SearchEngine。
- **Source Context 不等同于 Workspace**：来源上下文是原始平台的 Project 或工作目录，跨平台 Workspace 属于主动组织层。预留表不代表功能已经上线。
- AI 总结、自动标签、向量检索、统一 Indexer 编排、插件化、多端同步、多库切换等均非当前承诺。计划、依赖和优先级见 [路线图](../ROADMAP.md)。
- 当前选择先维护 Archive / Retrieve 和 Timeline 的稳定性，再推进 Workspace / Topic，避免无证据的智能分析。

详细的开发和发布操作：[开发指南](DEVELOPMENT.md) · [发布清单](RELEASE_CHECKLIST.md)。
