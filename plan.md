# BettRouter 项目计划

> 状态：调研草案（首发方向已确认，路由范围待确认）  
> 更新日期：2026-12-31

## 1. 项目概述

BettRouter 是一个面向多种 AI 编程工具的开源桌面管理器，目标是整合 Magpie 的多 Provider / 多 Agent / 本地网关等能力，并采用 CC Switch 的桌面交互模式和可复用实现。

### 已确认的产品方向

- 在一个桌面应用中管理多种 AI Agent、Provider、API Key 与模型。
- 提供本地网关，让 Agent 能通过统一入口访问不同上游协议和 Provider。
- 管理 MCP、Skills、Prompts 等可跨工具复用的配置。
- 提供配置备份、使用量查看和平台适配等日常管理能力。
- 首发优先 Windows，同时支持 x64（x86-64）和 ARM64。
- 首发 Agent：Claude Code、Codex、OpenCode、Pi、Oh My Pi（OMP）。
- 暂不实现账号/订阅接入；MVP 暂不要求 MCP、Skills、Prompts 等管理功能。
- 桌面采用 Rust + Tauri 与 Go 服务组合。
- UI 必须优先对齐 CC Switch 的界面风格、布局、交互和组件实现；这属于核心验收目标，而非后续美化项。
- 不实现 Magpie 的智能路由：不包含 `smart` 策略及按请求意图自动选模型的 Intent Routing。
- 用量统计、路由组和故障转移属于产品目标，但排在 MVP 之后；策略按阶段增加，避免与智能选模混淆。

## 2. 调研结论

### Magpie（`yetone/magpie`）

- 仓库：<https://github.com/yetone/magpie>
- 当前 README 标注 MIT License。
- 项目定位为多 Agent 本地网关和统一管理应用；覆盖 Provider / 订阅账号、Agent 配置接入、协议转换、MCP/Skills/Instructions、用量与配额、插件、隐私遮罩、CLI/TUI/Web UI 等。
- README 展示的网关支持 OpenAI Chat、OpenAI Responses、Anthropic Messages 和 Gemini 等协议，并提供路由组策略（`smart`、`order`、`rotate`、`usage`、`pace`）及 Intent Routing。
- Magpie 路由组策略含 `order`、`rotate`、`usage`、`pace` 与 `smart`，另有 Intent Routing。它们负责多个路由组成员之间的挑选；Intent Routing 则根据请求意图挑模型。
- BettRouter 排除 `smart` 和 Intent Routing。路由组、故障转移与策略会在 MVP 后按阶段纳入；`usage` / `pace` 依赖用量数据，需在用量统计基础能力之后实现。

### CC Switch（`farion1231/cc-switch`）

- 仓库：<https://github.com/farion1231/cc-switch>
- 当前 README 标注 MIT License。
- README 技术栈：Tauri 2、Rust、React 18、TypeScript、SQLite。
- 项目已有 Provider 管理、工具配置切换、本地路由/故障转移、MCP/Prompts/Skills、用量统计、会话管理、同步、备份、自动更新及多语言等模块。
- BettRouter 将 CC Switch 的桌面布局、导航结构、设置页和资源管理交互列为首要 UI 基线，并优先复用可许可的组件实现；具体复用范围需通过上游代码盘点和视觉验收确定。

## 3. 许可与代码复用

两项目仓库在调研时均标注 MIT。MIT 允许复制、修改、合并、发布、分发和再许可，但分发软件或其重要部分时必须保留原许可文本及版权声明。

执行复用时应：

1. 在 BettRouter 根目录提供自身 `LICENSE`，并保留被复用项目要求的版权声明和 MIT 文本（可放入 `THIRD_PARTY_NOTICES` 或相应文件头）。
2. 记录复制或改编的源仓库、源文件/模块、版本或 commit、许可证及本地修改。
3. 对 npm / Cargo 等依赖、字体、图标、图片、文案、预设数据和子模块分别核对许可证；上游项目的 MIT 不会自动覆盖其依赖或第三方素材。
4. 不将上游项目名称、商标、官网文案或品牌素材误作 BettRouter 自有资产；商标和署名另行核对。
5. 发布前生成依赖清单并复核许可证兼容性及版权声明完整性。

### 已获上游复用授权

项目作者已确认并批准 BettRouter 在遵守各自许可证、保留版权声明、记录来源
commit/文件路径/本地修改并完成依赖与素材许可证核对的前提下，复制、改编和
随项目发行以下两个项目中的源码、图片、字体和图标：

- `farion1231/cc-switch`
- `yetone/magpie`

该授权不自动覆盖两个项目的依赖、嵌套第三方库、品牌商标、赞助素材或其他
第三方资产；这些内容仍须逐项核对。授权确认应在项目的私下沟通记录中留档，
发行时以锁定的上游 commit 及其仓库内许可证文本为准。

## 4. 产品范围建议

### 纳入路线图

- Agent 发现与管理：查看已安装工具，为不同工具写入其所需的配置。
- Provider 与模型管理：预设/自定义 Provider、API Key、模型列表、模型别名及导入导出。
- 配置档案：保存并切换 Agent / Provider 配置组合。
- 本地网关：统一监听入口、上游 Provider 转发、必要的协议转换、流式响应、工具调用及错误处理。
- 后续路由能力：用户显式创建并选择路由组，配置上游成员和失败处理。先实现可解释的顺序故障转移，再评估轮询及基于用量/额度的策略；不做意图识别选模。
- 首发 Agent 配置适配器：Claude Code、Codex、OpenCode、Pi、Oh My Pi（OMP）。
- 使用量和费用：作为后续阶段候选，优先解析本地 Agent 会话日志；网关请求日志和配额/余额查询分阶段支持。
- 桌面应用能力：首发优先 Windows x64 与 ARM64；macOS/Linux 作为后续平台候选。系统托盘、主题、自动备份和数据迁移按 MVP 验收范围排期。

### 明确排除（当前假设）

- Magpie `smart` 路由策略及按额度重置时间等条件自动挑选 Provider 的能力。
- Intent Routing，以及任何基于请求语义自动挑选模型/Provider 的功能。
- 账号/订阅能力（用户已确认暂不做）。
- MCP、Skills、Prompts 等功能（用户已确认首版可以不做，可在后续阶段评估）。
- 未经产品确认的云端账户体系、服务端托管、远程网关或自动上传用户数据。

> 项目不做按请求语义自动选模型的 Intent Routing 或 Magpie `smart` 策略。路由组和自动故障转移仍是后续目标；`usage` / `pace` 虽然不做语义判断，但会根据统计信息自动选择成员，因此单独排期并展示选择原因。

### 路由策略术语

- **`order`（顺序）**：按用户配置的优先级尝试成员；当前成员失败后按队列尝试后续成员。适合可预测的主备故障转移。
- **`rotate`（轮询）**：每轮切换到下一个可用成员以分摊请求；Magpie 会在缓存仍有价值时让会话留在已服务它的成员，BettRouter 是否采用会话粘性需另行定义。
- **`usage`（低用量优先）**：优先选择累计用量较少的成员；必须定义统计窗口与用量指标，并展示选择依据。
- **`pace`（额度节奏）**：比较各成员在额度重置前的剩余额度/可用时间，优先选当前使用节奏更宽裕的成员；依赖可用的配额与重置时间数据。
- **`smart` / Intent Routing**：根据配额重置状态或请求内容/意图进行智能选择；BettRouter 不实现。

## 5. 技术方案（建议）

### 桌面端

- Tauri 2 + Rust + React + TypeScript，沿用 CC Switch 已验证的桌面应用技术路线。
- UI 以 CC Switch 当前实现为首要参考基线：优先复用布局、导航、表单、Provider 卡片、设置项、弹窗、表格等组件，并保持一致的密度、交互反馈、主题和页面组织。首版验收应包含逐页视觉/交互对照，而不只检查功能完整性。
- 路由页额外参考用户提供的 Magpie 路由截图的信息结构，采用 CC Switch 的视觉语言重做：顶部路由状态与设置入口；Agent → BettRouter 本地网关 → Provider/API Key 的实时拓扑；请求指标和最近决策/时延分解；上下文与缓存用量可视化；请求日志筛选列表；底部 Provider/API Key 健康状态卡片。页面要区分当前路由、故障切换和统计信息，并提供加载、空状态、异常及窄窗口布局。
- 复用前锁定上游 commit，建立 BettRouter 自身组件边界，并核对组件耦合和许可声明。
- SQLite 用于本地结构化数据；配置/密钥文件继续遵循各 Agent 约定格式，并采用原子写入和可恢复备份。

### 网关与 Magpie 能力整合

- 先评估 Magpie Go 网关是否能通过本地子进程/IPC 或独立服务方式集成；桌面应用通过稳定 API 管理其生命周期与配置。
- 若集成边界、平台打包或维护成本不合适，再评估将网关模块移植/重写为 Rust。不要在计划初期默认全面重写。
- 桌面 UI 和网关采用清晰边界：配置管理、进程生命周期、网关 API、日志/指标分别定义接口。
- 设计中将所有路由策略注册为明确能力，确保 `smart` 和 Intent Routing 不会被悄悄带入依赖模块。

### Go + Rust 组合边界

- Rust/Tauri 负责桌面生命周期、系统集成、Agent 配置写入、凭据库调用及桌面 IPC。
- Go 服务负责拟复用的 Magpie 网关/协议处理能力，通过本机受限监听或明确定义的 IPC/API 与桌面端通信。
- MVP 原型验证服务启动/退出、端口冲突、崩溃恢复、日志、配置传递，以及 Windows x64/ARM64 的打包可行性。
- Go 服务随应用发行；用户无需自行安装 Go 或 Rust 工具链。

## 6. 分阶段计划

### 阶段 0：范围与技术验证

- 首发平台和 Agent 已确定为 Windows AMD64/ARM64 与 Claude Code、Codex、OpenCode、Pi、OMP。
- 盘点两个仓库的目录结构、关键模块、许可证文件、依赖许可证和可复用 UI 组件。
- 做 Tauri/Rust 调用 Go 网关进程的最小原型，验证 Windows x64/ARM64 打包、启动/退出、日志和配置交互。
- 产出架构决策记录、UI 复用清单、视觉验收基线和初步数据模型。

### 阶段 1：可用 MVP

> 进度（2026-12-31）：已建立第一批桌面端/Go 网关/SQLite/CI 骨架，Provider
> 基础 CRUD、系统凭据库写入、网关启动握手、OpenAI Chat 流式转发接口、五个
> Agent 的基础原生配置写入、配置备份/恢复入口已进入代码；导入导出增强、完整
> 协议转换和发布验收仍在进行中。

- 桌面壳、导航、主题和本地数据存储；UI 关键页面达到 CC Switch 风格/组件对照验收。
- 首发五个 Agent 的基础配置适配器，以及 Provider / 模型的增删改查、导入导出和一键切换。
- 本地网关最小闭环：配置上游、转发至少一种目标协议、流式响应、健康检查和可查看错误日志。
- 备份/恢复、原子写入、基础设置和安全存储。
- 不将账号/订阅、MCP、Skills、Prompts、用量统计、故障转移和路由组纳入 MVP 阻塞项。

### 阶段 2：日常管理能力

- 扩展 Agent 和 Provider 协议覆盖。
- 实现本地用量统计与请求日志，为路由页提供指标和可解释数据。
- 增加用户显式配置的路由组、顺序故障转移、健康状态及路由可视化。
- 按产品反馈评估 MCP、Prompts/Instructions、Skills 管理及同步；增加配置档案、托盘快捷操作。

### 阶段 3：增强与发布

- 账号/订阅接入目前不在计划内；只有用户重新确认后才重新评估。
- 在用量/配额数据完备后评估 `rotate`、`usage` 和 `pace` 策略；不实现 `smart` 或 Intent Routing。
- 更多本地日志解析、成本与配额查询、同步能力、CLI 等可选模块。
- 多平台安装包、自动更新、签名、崩溃诊断、文档和贡献指南。
- 发布前完成许可证审计、安全审查、迁移测试及回归验证。

## 7.1 构建与发布约束

- 编译、打包、自动化测试和 typecheck 均通过 GitHub Actions 执行；不在开发者本机运行编译或 typecheck。
- 不要求开发者本机安装 Rust、Go、Node.js、Tauri 或其他构建工具链；构建依赖由 GitHub Actions workflow 安装/缓存。
- PR/提交触发 CI，至少覆盖格式/静态检查、单元测试（如有）、Windows x64 构建及 ARM64 构建可行性检查；Release workflow 负责生成并上传正式发行产物。
- Windows ARM64 产物须在 CI 中验证目标架构、签名/打包和运行时依赖；如 GitHub-hosted runner 不支持所需验证，计划中记录可行 runner 方案，不转为本机编译。
- 发布需保留 workflow 日志、构建产物和版本对应的源代码 commit，确保可追溯。

## 7. 关键质量要求

- **配置安全**：不覆盖用户无关配置；修改前备份；失败时可恢复；对并发修改进行检测。
- **密钥保护**：使用操作系统凭据库或明确的加密方案；日志不得输出原始密钥；密钥导出需明确提示。
- **兼容性**：Agent 配置格式升级时兼容旧数据；未知字段尽量保留；对每个适配器建立可重复验证流程。
- **可观测性**：网关错误、请求路径和切换原因可在本地查看；敏感头和请求内容默认脱敏。
- **可维护性**：Provider、Agent 适配器和协议转换按边界组织；UI 不直接承担网关状态机逻辑。
- **许可合规**：所有复制/改编代码可追踪来源，发行包与源代码仓库都携带必要声明。

## 8. 需要确认的问题

以下为当前仍未确定、会影响计划或架构的事项：

1. **MVP 网关范围**：已确认 MVP 必须包含本地网关。
2. **后续策略优先级**：当前计划优先做用量统计、路由组和顺序故障转移，再评估轮询及 usage/pace；如你有不同的后续顺序可再调整。
3. **UI 验收基线**：以哪个 CC Switch 版本/commit 作为逐页对照基线？阶段 0 会在仓库复核时锁定。
4. **AMD64**：已按 Windows AMD64 + ARM64 记录，不包含 32 位 Windows。

## 9. 参考来源

- Magpie README：<https://github.com/yetone/magpie/blob/main/README.md>
- Magpie License：<https://github.com/yetone/magpie/blob/main/LICENSE>
- Magpie Reference：<https://github.com/yetone/magpie/blob/main/docs/reference.md>
- CC Switch README：<https://github.com/farion1231/cc-switch/blob/main/README.md>
- CC Switch License：<https://github.com/farion1231/cc-switch/blob/main/LICENSE>
- CC Switch 贡献与开发说明：<https://github.com/farion1231/cc-switch/blob/main/CONTRIBUTING.md>

> 仓库和许可证信息基于 2026-12-30 调研时可访问的上游内容；开始复制代码前应锁定具体 commit，并以该 commit 内的 LICENSE、文件头与依赖声明为准。

## 10. 仓库与协作约定

- 目标 GitHub 仓库：<https://github.com/junglecola001/BettRouter>（公开仓库，默认分支 `main`）。
- 项目计划已推送至该仓库；后续工作继续推送到此远端，不覆盖或丢弃未检查的远端改动。
- 所有构建、编译和 typecheck 仅在 GitHub Actions 中执行；本机不运行这些任务，也不安装构建工具链。
