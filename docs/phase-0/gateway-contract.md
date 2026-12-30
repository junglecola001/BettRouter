# Tauri ↔ Go 网关契约草案

这是最小原型的边界定义。它描述可实现和可在 GitHub Actions 验证的接口，不代表
当前仓库已经包含可执行网关。

## 启动握手

Rust 启动 Go 子进程时传入受保护的运行配置：

```json
{
  "protocolVersion": 1,
  "instanceId": "opaque-instance-id",
  "listenHost": "127.0.0.1",
  "listenPort": 0,
  "logLevel": "info"
}
```

实际传输可以是 stdin 的一条 JSON 消息或受保护的 loopback bootstrap 请求；实现时
二选一并固定，不要同时维护两套语义。任何传输方式都不能包含 Provider API key。

Go 准备好监听后返回：

```json
{
  "protocolVersion": 1,
  "instanceId": "opaque-instance-id",
  "state": "ready",
  "listenUrl": "http://127.0.0.1:PORT",
  "capabilities": ["direct", "health-check"],
  "pid": 1234
}
```

## 生命周期状态

Rust 和 UI 使用以下有限状态：

`stopped → starting → ready → stopping → stopped`

异常路径使用 `failed`，并携带 `errorCode`、用户可读消息和可选的重试时间。状态
转换必须单调地带 revision，旧事件不能覆盖新状态。

错误码至少包括：

- `PORT_IN_USE`
- `BOOTSTRAP_REJECTED`
- `PROCESS_EXITED`
- `HEALTH_CHECK_FAILED`
- `SHUTDOWN_TIMEOUT`
- `CONFIG_INVALID`

## Rust 管理 API

前端通过 Tauri commands 调用 Rust，不直接访问 Go：

| Command | 作用 |
| --- | --- |
| `gateway_get_status` | 返回当前生命周期、地址、PID、能力和最近错误 |
| `gateway_start` | 校验配置并启动网关；已运行时返回当前实例 |
| `gateway_stop` | 优雅停止并在超时后报告结果 |
| `gateway_restart` | 原子更新配置后重启；失败时保留旧实例状态 |
| `gateway_get_logs` | 返回脱敏、分页的本地网关日志 |
| `gateway_health_check` | 对本机健康端点执行检查，不发送上游请求 |

## Go HTTP API

MVP 只约定 loopback 端点：

- `GET /healthz`：进程和 HTTP 服务是否可用，不检查上游 key。
- `GET /readyz`：配置加载完成且可以接收请求。
- `GET /v1/models`：返回当前已启用且允许展示的模型元数据；不返回 key。
- `POST /v1/chat/completions`：最小 OpenAI Chat 转发闭环，支持流式 SSE。
- `POST /v1/messages`：后续协议适配端点；是否进入 MVP 取决于 CI 原型验证。
- `GET /internal/status`：只接受 Rust bootstrap credential，返回路由/请求计数摘要。

所有 API 错误使用统一 envelope：

```json
{
  "error": {
    "code": "UPSTREAM_UNAVAILABLE",
    "message": "上游暂时不可用",
    "requestId": "local-request-id",
    "retryable": true
  }
}
```

`message` 必须经过脱敏；上游响应正文和认证头不应原样透传到 UI。

## 路由契约

每个请求的内部 trace 至少包括：

- `requestId`、`agentId`、请求协议和响应协议。
- 请求模型、解析后的 Provider ID、实际模型（若已知）。
- 选择理由：`direct` 或 `order-fallback`。
- 每次尝试的开始/结束时间、状态码和脱敏错误类别。

MVP 不允许 `route_reason` 为 `smart`、`intent` 或类似语义自动选择值。顺序故障
转移开启时，按用户保存的队列依次尝试；响应已经开始流式输出后不得切换到下一家，
避免拼接两个上游响应。

## GitHub Actions 验证矩阵

当最小项目骨架落地后，workflow 负责运行：

- Rust/TypeScript/Go 的格式和静态检查。
- 单元测试（如有）和 gateway contract smoke test。
- Windows x64 构建与启动/退出/端口冲突/日志测试。
- Windows ARM64 构建可行性检查和运行时依赖记录。

这些命令只写入 workflow，不要求开发者本机安装工具链或执行编译/typecheck。
