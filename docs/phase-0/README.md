# 阶段 0：范围与技术验证

本目录记录 BettRouter 在开始实现前的阶段 0 产物。当前仓库尚未引入
Tauri、Rust、Go 或前端依赖，因此这里的结论可以在不安装本机工具链的情况下
复核。

## 已完成

- 锁定 CC Switch 视觉与组件参考提交：
  `72f771a66f8aedafb08afe6332881ed6c99e96f9`。
- 锁定 Magpie 网关能力参考提交：
  `74cf6e77920ae8830dfd1eb01d990ccf852ec7c6`。
- 形成桌面端、Go 网关和本地数据的边界决策：见
  [架构决策](architecture-decision.md)。
- 形成可复用 UI 模块清单和复用登记规则：见
  [UI 复用清单](ui-reuse-inventory.md)。
- 形成 CC Switch 风格的视觉验收基线：见
  [视觉验收基线](visual-acceptance-baseline.md)。
- 形成 MVP 初步数据模型和敏感数据边界：见
  [数据模型](data-model.md)。
- 形成 Tauri ↔ Go 网关的进程/API 契约草案：见
  [网关契约](gateway-contract.md)。
- 添加 BettRouter 自身 MIT 许可及第三方声明：见根目录 `LICENSE` 和
  `THIRD_PARTY_NOTICES`。

## 当前未做

- 没有复制上游源代码、图片、字体或图标。
- 没有在本机安装依赖、编译、打包、测试或运行 typecheck。
- 没有把 Magpie 的账号/订阅、`smart`、Intent Routing、MCP、Skills 或
  Prompts 带入 BettRouter 的 MVP。
- 还没有提交可执行的桌面壳或 Go 服务；下一步应先建立最小项目骨架，随后
  在 GitHub Actions 中验证 Windows x64/ARM64 的构建和服务生命周期。

## 阶段 0 复核记录

| 项目 | 结论 |
| --- | --- |
| 首发平台 | Windows x64（AMD64）和 ARM64 |
| 首发 Agent | Claude Code、Codex、OpenCode、Pi、Oh My Pi（OMP） |
| 桌面技术 | Tauri 2 + Rust + React + TypeScript |
| 网关边界 | 随应用发行的 Go 子进程，受本机 loopback/API 契约约束 |
| 本地存储 | SQLite 元数据 + Agent 原生配置文件 + 原子备份 |
| 路由首发范围 | 单 Provider 直连、协议转发和可观察性；顺序故障转移后置 |
| 明确排除 | `smart`、Intent Routing、账号/订阅、MCP、Skills、Prompts |
