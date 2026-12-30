# MVP 初步数据模型

目标是让 BettRouter 的结构化数据、密钥引用和 Agent 原生配置互不混淆。SQLite
只保存应用拥有的元数据和可审计状态；Agent 配置由适配器以原子方式写入。

## 数据分层

```text
SQLite
├── agents / agent_configs      Agent 发现结果与适配器状态
├── providers / models          Provider、端点和模型元数据
├── profiles                    可选的配置组合快照
├── gateway_config              本地网关生命周期和监听配置
├── request_logs                脱敏请求状态、延迟和路由结果
├── provider_health             健康/熔断状态
└── schema_migrations           版本与迁移记录

OS credential store
└── provider secret material    API key、OAuth refresh token 等敏感值

Agent-owned files
└── Claude/Codex/OpenCode/Pi/OMP 原生配置
```

## 核心实体

### `agents`

| 字段 | 说明 |
| --- | --- |
| `id` | 稳定枚举值：`claude-code`、`codex`、`opencode`、`pi`、`omp` |
| `display_name` | UI 名称，不作为配置路径依据 |
| `executable_path` | 发现到的可执行文件路径，可为空 |
| `config_root` | 用户确认或发现的配置目录，可为空 |
| `status` | `installed`、`missing`、`unreadable`、`unknown` |
| `adapter_version` | 适配器版本，用于迁移/兼容判断 |
| `last_seen_at` | 最近发现时间 |

### `providers`

Provider 是用户可选择的上游配置，不保存明文 secret。

| 字段 | 说明 |
| --- | --- |
| `id` | UUID 或稳定随机 ID |
| `name` | 用户可编辑名称 |
| `protocol` | `anthropic-messages`、`openai-chat`、`openai-responses` 或 `gemini` |
| `base_url` | 经过规范化的上游地址，不包含 key |
| `secret_ref` | OS 凭据库中的引用；无 key 时为空 |
| `models_json` | 模型 ID、别名和能力元数据 |
| `enabled` | 是否可被显式选择 |
| `sort_order` | UI 顺序和后续 `order` 队列顺序 |
| `created_at` / `updated_at` | 审计时间 |

原始 Provider 配置中未知字段应在 `metadata_json` 中保留，避免编辑器覆盖用户
尚未支持的字段。`secret_ref` 不得出现在导出文件、日志、错误消息或前端缓存中。

### `agent_provider_bindings`

记录 Agent 当前使用的 Provider 和待写入配置版本：

- `agent_id`
- `provider_id`
- `mode`：MVP 使用 `direct`；后续可用 `route`
- `config_revision`
- `last_written_hash`
- `last_write_at`

这个表是 BettRouter 的意图记录，不取代 Agent 配置文件。适配器每次写入前必须
读取现状并计算外部修改冲突。

### `gateway_config`

单例配置包含：

- `listen_host`：默认 `127.0.0.1`。
- `listen_port`：固定端口或自动分配结果。
- `enabled`、`log_level`、`request_log_enabled`。
- `child_process_path`：发行包内 Go 可执行文件的相对/解析路径。
- `restart_policy` 和 `shutdown_timeout_ms`。
- `config_revision` 与 `updated_at`。

MVP 不保存远程网关地址，也不允许把监听范围默认扩大到局域网。

### `request_logs`

只保存用于本地观察和后续用量统计的最小信息：

- `request_id`、`started_at`、`finished_at`、`duration_ms`、`first_byte_ms`。
- `agent_id`、`requested_model`、`resolved_model`、`provider_id`。
- `protocol_in`、`protocol_out`、`status_code`、`streaming`。
- `route_reason`：`direct` 或显式 `order-fallback`，不允许写入语义选模理由。
- `error_class`、`error_message_sanitized`。
- `input_tokens`、`output_tokens`、缓存 token 字段可为空。

默认不保存 prompt、响应正文、完整请求头或 Authorization。诊断日志必须使用
同一套脱敏函数，不能通过 debug 开关绕过。

### `provider_health`

按 Provider 保存：

- `state`：`unknown`、`healthy`、`degraded`、`open`、`probing`。
- 连续成功/失败计数、最后成功/失败时间、下一次探测时间。
- 脱敏的最后错误类别和 `updated_at`。

健康状态是网关运行状态，不写回 Provider 原始配置，也不作为隐式智能选模依据。

## 配置写入事务

1. 读取 Agent 原文件、文件元数据和当前 binding revision。
2. 检测外部修改；冲突时停止，不覆盖。
3. 将原文件复制到带时间戳的备份目录，并校验备份可读。
4. 通过临时文件写入完整内容，flush 后使用同目录原子替换。
5. 重新读取并验证关键字段，成功后更新 binding revision。
6. 任一步失败都保留原文件和备份，并把错误记录为不含密钥的事件。

SQLite 的多表变更使用事务和 schema version；网关配置变更要先持久化，再按契约
重启/重载子进程。不能出现 UI 显示新端口而网关仍监听旧端口且没有错误提示的状态。

## 导入/导出边界

- 导出默认只包含 Provider 元数据、模型、Agent 绑定和 profiles。
- secret 必须由用户单独确认导出，并使用加密容器或明确的临时性密文机制。
- 导入先校验 schema/version、URL 和字段类型，写入前展示影响范围。
- 未知字段保留在 metadata 中；不认识的 Agent 字段不删除。
- 导入失败必须回滚 SQLite 事务和待写入配置文件。

## 迁移规则

- 每次结构变更增加 schema version 和可重复执行的迁移步骤。
- 旧版本中缺失的可选字段使用明确默认值；未知字段不丢失。
- 迁移前生成数据库备份，失败时恢复备份并阻止继续启动写入。
- 迁移日志只记录版本、耗时和错误类别，不记录表中的 secret 或原始配置。
