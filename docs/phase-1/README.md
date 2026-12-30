# 阶段 1：可用 MVP（第一批实现）

本阶段已经从空仓库建立第一批可执行项目骨架。根据仓库约定，以下代码只在
GitHub Actions 中安装依赖、编译、测试和 typecheck；本机没有执行这些任务。

## 已落地

### 桌面端

- `package.json`、Vite、React 18 和 Tauri 2 项目入口。
- CC Switch 风格的侧栏、Agent 导航、页头、Provider 卡片、空状态、弹窗和网关
  状态卡片。
- 浅色主题、语义颜色 token、紧凑布局、窄窗口基础响应式规则和键盘可见焦点。
- Tauri Rust 命令边界：
  - `list_agents`
  - `list_providers`
  - `save_provider`
  - `delete_provider`
  - `switch_provider`
  - `export_data`
  - `list_backups`
  - `restore_backup`
  - `gateway_status`
  - `start_gateway`
  - `stop_gateway`

### 本地数据和密钥

- `src-tauri/src/lib.rs` 初始化 SQLite 数据库和 schema 表。
- Provider 元数据写入 SQLite；API key 通过 `keyring` 写入系统凭据库，不进入
  SQLite、导出 JSON 或 UI 状态。
- Provider 导出明确排除密钥。
- 数据库表已预留 Agent binding、设置和迁移版本边界。

### Agent 原生配置适配器与恢复

- `src-tauri/src/adapters.rs` 已提供五个首发 Agent 的基础适配器：
  - Claude Code：`.claude/settings.json` 的 `env`。
  - Codex：`.codex/config.toml` 的 `model_provider` 和 `model_providers`。
  - OpenCode：`.config/opencode/opencode.json` 的 Provider 和默认模型。
  - Pi：`.pi/agent/models.json` 与 `settings.json`。
  - Oh My Pi：`.omp/agent/models.yml` 与 `config.yml`。
- 适配器只写入 `bettrouter` 管理的 Provider 和本地网关地址，Agent 配置中使用
  `bettrouter` 占位 key，不把真实上游 key 写入 Agent 文件。
- 每次切换前将受影响文件保存到 `AppData/backups/agents`，写入前比较文件快照，
  写入使用同目录临时文件和平台原子替换。
- 多文件写入失败时会回滚已写入文件；恢复时会先创建当前状态的安全备份。
- 桌面端增加了备份恢复入口和 `list_backups` / `restore_backup` 命令。

### Go 网关

- `gateway/main.go` 实现 Rust 子进程启动握手和 loopback HTTP 服务。
- 提供 `/healthz`、`/readyz`、`/internal/status`、`/internal/providers`、
  `/v1/models` 和 `/v1/chat/completions`。
- Provider 配置通过一次性本机 bootstrap token 传递；网关管理端点拒绝无 token
  的请求。
- 当前实现支持 OpenAI Chat Completions 上游和流式响应透传。
- 日志只记录路径、耗时和脱敏错误，不记录 API key 或完整请求正文。

### CI

- `.github/workflows/ci.yml` 负责在 Actions 中安装 Node.js、Go 和 Rust。
- CI 覆盖前端 typecheck/build、Go vet/test/build、Windows x64 Tauri 构建和
  Windows ARM64 可行性构建。

## 当前边界

这一批实现是阶段 1 的基础闭环，还没有宣称完成全部 MVP：

- 五个适配器已完成基础 Provider 写入，但仍需按各 Agent 的版本差异补充原生字段、
  JSONC/YAML 注释保留策略和可重复的格式兼容验证。
- 导出、备份列表、恢复和多文件失败回滚已具备基础实现；数据库导入和跨版本备份
  迁移尚未完成。
- 网关当前只支持 OpenAI Chat 上游；Anthropic Messages、Responses 和 Gemini
  协议转换尚未完成。
- 网关当前不实现故障转移、路由组、用量统计或语义选模。
- Tauri 打包依赖 `gateway/bin/bettrouter-gateway(.exe)`，由 CI 在构建前生成。
- 前端在非 Tauri 浏览器中会显示预览提示；正式桌面入口通过 Tauri commands
  连接 SQLite 和网关。

## 安全约束

- 所有 Provider key 只通过系统凭据库读取。
- 导出 JSON 不包含 key。
- 网关只绑定 loopback。
- 网关管理请求必须携带 bootstrap token。
- 任何新的日志字段都必须先确认不会泄露 key、Authorization、prompt 或响应正文。

## 下一批阶段 1 工作范围

1. 补充五个 Agent 的版本差异、JSONC/YAML 注释保留和配置格式兼容验证。
2. 完成数据库导入、备份清理策略和跨版本恢复检查。
3. 完成 Anthropic Messages 或 OpenAI Responses 其中一种协议转换，并为网关增加
   contract smoke test。
4. 补全 GitHub Actions 的启动/退出、端口冲突、崩溃恢复和敏感日志检查。
