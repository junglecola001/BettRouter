# UI 复用与参考清单

状态：阶段 0 盘点完成，尚未复制代码
参考基线：CC Switch `72f771a66f8aedafb08afe6332881ed6c99e96f9`

## 复用等级

- **参考**：只吸收信息架构、交互规则或视觉指标，不复制实现。
- **适配**：后续可以复制/改编的独立实现，必须在使用前登记源文件和许可证。
- **排除**：与 BettRouter MVP 范围或安全边界不一致，不进入实现。

## CC Switch 盘点

| BettRouter 目标 | CC Switch 参考路径 | 等级 | 处理说明 |
| --- | --- | --- | --- |
| 应用壳、侧栏、页头、窗口布局 | `src/components/shell/`、`src/App.tsx` | 参考/适配 | 首先对齐布局、导航层级和窄窗口行为；不复制业务状态 |
| Provider 列表和卡片 | `src/components/providers/ProviderList.tsx`、`ProviderCard.tsx`、`ProviderCardActions.tsx` | 参考/适配 | 复用卡片密度、操作位置、空状态和确认交互 |
| Provider 表单 | `src/components/providers/forms/` | 参考 | 只引入 BettRouter 所需字段；Agent 适配器负责落盘格式 |
| 直连/路由模式切换 | `src/components/providers/mode/ModeTabs.tsx`、`SwitchModePanel.tsx` | 参考 | MVP 先展示显式模式；不带入 Stack/聚合和智能选模 |
| 路由设置 | `src/components/providers/mode/RouteSettingsSheet.tsx`、`src/components/proxy/AutoFailoverConfigPanel.tsx` | 参考 | 顺序故障转移后置；MVP 只预留入口契约 |
| 设置页 | `src/components/settings/` | 参考/适配 | 保持设置目录、分组、表单反馈和保存状态一致 |
| 通用控件 | `src/components/ui/`、`src/components/ConfirmDialog.tsx` | 适配候选 | 逐个核对依赖、可访问性和许可证后再复制 |
| Provider/Agent 图标 | `src/components/ProviderIcon.tsx`、`src/components/BrandIcons.tsx`、`src/icons/` | 排除直接复制 | 品牌素材和图标许可证单独核对；初版用自有中性图标占位 |
| 用量/会话/账号 | `src/components/usage/`、`src/components/sessions/`、`src/components/settings/auth/` | 后续参考 | 不阻塞 MVP；不用账号/订阅能力扩张首发范围 |
| MCP、Skills、Prompts、Plugins | `src/components/mcp/`、`skills/`、`prompts/`、`plugins/` | 排除 | 计划明确不纳入 MVP |

## Magpie 盘点

| BettRouter 目标 | Magpie 参考路径 | 等级 | 处理说明 |
| --- | --- | --- | --- |
| 协议网关 | `internal/gateway/` | 参考/适配 | 评估以 Go 子进程集成；先抽取稳定 API，不复制整个桌面应用 |
| Provider/模型目录 | `internal/provider/`、`internal/catalog/` | 参考 | 只保留 Provider、模型和协议转换所需的最小能力 |
| Agent 发现/配置 | `internal/agent/` | 参考 | BettRouter 自己实现五个首发 Agent 的适配器和原子写入 |
| 请求统计和可观测性 | `internal/usage/`、`internal/stats/` | 参考 | MVP 先记录请求状态、耗时和错误；完整用量后置 |
| 路由与故障转移 | `internal/gateway/`、`docs/subsystems/gateway-routing.md` | 参考 | 只允许显式 `order`；不接入 `smart` 或 Intent Routing |
| GUI 壳 | `internal/gui/`、`docs/subsystems/gui-shell.md` | 排除实现复用 | Magpie 使用 Wails，BettRouter 使用 Tauri；仅参考生命周期和 API 分层 |
| Library、插件、账号/订阅 | `internal/plugin/`、`internal/library/`、账号相关模块 | 排除 | 超出首发范围或涉及未确认的账号能力 |

## 视觉验收顺序

实现每个页面时，按以下顺序验收：

1. 壳布局：侧栏宽度、页头高度、内容滚动区和窗口控制位置。
2. 信息层级：页面标题、分组、卡片密度、主操作和危险操作位置。
3. 交互反馈：加载、空状态、错误、保存中、成功提示、确认弹窗和键盘焦点。
4. 主题与密度：浅色/深色、紧凑/舒适、文本对比度和模式色语义。
5. 窄窗口：内容不被侧栏或浮动操作遮挡，表格/拓扑可以降级为可滚动布局。

## 复用登记要求

复制或实质改编上游文件时，PR 必须同时更新：

- 文件头或附近注释中的来源仓库、commit、源路径和许可证。
- `THIRD_PARTY_NOTICES` 中的文件清单和本地修改说明。
- 依赖/素材清单中的间接依赖许可证。
- 视觉差异记录，说明 BettRouter 为什么修改了交互或样式。
