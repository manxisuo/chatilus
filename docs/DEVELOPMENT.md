# 开发指南

[返回 README](../README.md) · [架构说明](ARCHITECTURE.md) · [发布清单](RELEASE_CHECKLIST.md)

## 技术栈与环境

- Tauri 2 + Rust stable；Windows 安装配置 C++ 构建工具与 WebView2。
- Vue 3 + TypeScript + Vite + Element Plus；Node.js 22（与 CI 一致），npm。
- SQLite + FTS5；Markdown-it + Highlight.js + Mermaid + KaTeX。
- Linux 构建依赖见仓库 [Release workflow](../.github/workflows/release.yml)，当前构建目标为 Ubuntu 22.04；并不代表所有发行版都已验证。

## 本地运行

在仓库根目录执行：

```bash
npm ci
npm run tauri dev
```

使用 `npm run dev` 可以单独启动 Vite 前端，但需要 Tauri 运行时支持的本地数据功能仍需在桌面应用中测试。

## 检查与测试

```bash
npm test
npm run build
cd src-tauri
cargo test --lib
cargo clippy --all-targets
```

CI 在 Ubuntu 运行前端类型检查、单测与生产构建，在 Windows 运行 Rust 单测及 Clippy。Clippy 当前用于提供警告，不将所有历史 lint 警告视为错误。

## 打包

在项目根目录执行：

```bash
npm run tauri build
```

默认产物位于 `src-tauri/target/release/bundle/`（显式指定 target 时目录会有所不同）。应使用相应平台的构建环境。维护者发布时遵循 [发布清单](RELEASE_CHECKLIST.md)，不要仅创建无安装包的 Release。

## 接入新数据源

1. 在 `src-tauri/src/infrastructure/importers/` 增加独立的 Importer 实现，处理输入识别、解析及附件路径。
2. 必要时扩展 `DataSource`、注册表、导入向导和前端来源元数据 / 翻译。
3. 输出统一的 `NormalizedImportResult`；不要把外部格式透传到通用读取逻辑或页面。
4. 准备经过脱敏的小样本，并测试路径识别、缺字段、重复导入、时间戳及附件场景。
5. 同步更新 [README 的来源列表](../README.md#支持的数据源)、[导入指南](IMPORT_GUIDE.md)、[已知问题](../KNOWN_ISSUES.md) 和 [Changelog](../CHANGELOG.md)；未广泛验证的来源不要标为 Stable。

开发使用的版本与用户实际安装的版本可能不同。测试不使用真实导出、密钥或个人会话作为可提交测试样本。
