# 架构决策记录

状态：已采纳（阶段 0）
日期：2026-12-31

## ADR-001：桌面壳与网关分进程

### 决策

BettRouter 使用 Tauri 2 作为桌面壳，Rust 负责桌面生命周期、Agent 配置写入、
本地凭据库调用和前端 IPC；Go 网关作为随应用发行的受控子进程运行。Rust 不
直接把网关内部状态暴露给 UI，UI 只通过 Rust 定义的命令和网关 HTTP/IPC 契约
读取状态或发起操作。

```
React/TypeScript UI
        │ Tauri invoke/events
        ▼
Rust desktop boundary ── process stdin/stdout or loopback API ── Go gateway
        │                                                │
        ├── SQLite/config/credential boundary             ├── protocol translation
        └── Agent adapter boundary                        └── upstream request/fallback
```

### 原因

- Go 网关可以复用 Magpie 已验证的协议处理边界，避免阶段 0 就全面移植到 Rust。
- Rust 适合处理 Windows 窗口、子进程、文件原子写入和系统凭据库。
- 进程边界使启动、退出、端口冲突、崩溃恢复和日志可以独立验证。
- UI 与网关状态机分离，避免把路由重试、流式响应和故障处理逻辑放进 React。

### MVP 进程约束

1. Go 子进程必须由 Rust 启动，路径来自应用安装目录，不依赖用户自行安装 Go。
2. 默认只监听 `127.0.0.1`，端口由 Rust 分配或从本地设置读取；MVP 不开放局域网
   监听和远程网关。
3. Rust 生成一次性实例标识和本机访问凭据，通过环境变量或受保护的启动参数传给
   Go；不得把 API key 写入命令行日志。
4. stdout/stderr 由 Rust 收集并写入脱敏的本地日志。日志中不得出现原始密钥、
   `Authorization`、完整请求体或上游敏感响应。
5. 停止顺序是：停止接收新请求 → 等待有限时间内的活动请求 → 请求 Go 优雅退出
   → 超时后按平台 API 终止 → 清理状态文件。
6. Go 退出后，Rust 记录退出码和原因，并按退避策略重新启动；连续失败时显示异常
   状态和日志入口，不无限重启。
7. 端口冲突不能静默改写 Agent 配置。启动失败时保留旧配置，UI 提供可解释的修复
   入口。

### 路由能力注册

路由策略必须在网关能力注册表中显式声明。MVP 只注册：

- `direct`：一个显式 Provider 的直连或协议转发。
- `order`：后续阶段的用户显式顺序队列和故障转移。

以下能力在注册表中保持未注册，不能通过上游依赖间接启用：

- Magpie `smart`。
- Intent Routing 或任何基于请求语义自动选模型/Provider 的能力。

`rotate`、`usage` 和 `pace` 需要用量/额度数据后再评估；它们不能作为 MVP 的
隐式默认行为。

## ADR-002：上游代码只在锁定提交后复用

### 决策

CC Switch 只作为 UI 布局、组件和交互的参考基线，Magpie 只作为网关/Agent 能力
的参考基线。任何复制或实质改编都必须先记录仓库、完整 commit、源文件路径、MIT
声明和本地修改，再进入 `THIRD_PARTY_NOTICES` 和发布清单。

### 当前锁定提交

| 项目 | 仓库 | Commit | License |
| --- | --- | --- | --- |
| CC Switch | `farion1231/cc-switch` | `72f771a66f8aedafb08afe6332881ed6c99e96f9` | MIT |
| Magpie | `yetone/magpie` | `74cf6e77920ae8830dfd1eb01d990ccf852ec7c6` | MIT |

锁定的是阶段 0 的参考快照，不代表复制了其中任何文件。上游更新后要重新盘点，
不能用浮动的 `main` 作为源文件依据。

## ADR-003：本地数据与 Agent 配置分层

SQLite 保存 BettRouter 的结构化实体、状态、日志索引和迁移版本；每个 Agent 的
原生配置仍由对应适配器读取和写入。密钥只保存引用或加密后的受保护值，具体边界
见 [数据模型](data-model.md)。写入 Agent 配置前必须生成可恢复备份，并使用临时
文件 + 原子替换；检测到外部并发修改时拒绝覆盖并让用户处理冲突。
