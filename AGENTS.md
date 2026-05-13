# AGENTS.md

## 目标
本项目是 **Tauri + React + TypeScript + Rust** 的代理池桌面应用，核心目标：
- 在 Rust 侧维护代理池核心能力（抓取、校验、租约、上报、评分、冷却、API Key、管理统计）
- 在 React 侧提供可操作的 Dashboard（Overview / Pool / Lease Lab）

## 协作规则
- 默认优先修改现有模块，不重复造轮子。
- 前端调用后端统一使用 Tauri `invoke` 命令。
- Rust 业务逻辑集中在 `src-tauri/src/`，React 页面集中在 `src/pages/`。
- 新增功能时，优先补充最小单元测试（尤其是策略类逻辑）。
- 数据库变更必须兼容已有字段（通过 `init_schema` + `ensure_columns` 演进）。

## 代码约定
- TypeScript：开启 strict，不允许未使用变量。
- UI：使用 Tailwind + 本地 shadcn 风格组件（`src/components/ui`）。
- 路由：页面使用 `React.lazy` 进行按页代码分割。
- 图表：统一放在 `src/components/charts`，页面只做数据组装。
- Rust：所有 Tauri command 在 `src-tauri/src/lib.rs` 注册。

## 后端能力边界（当前）
- 抓取源：`regex/json/xpath`（xpath 为兼容现有源配置的表格提取实现）
- 校验：HTTP + HTTPS 探测
- 租约：加权选取、粘性 affinity、target cooldown
- 上报：success/ban/forbidden/timeout/fail 策略
- 鉴权：API Key 创建/校验/撤销
- 管理：lease_stats + admin_dashboard

## 开发命令
- 前端开发：`pnpm dev`
- 前端构建：`pnpm build`
- Tauri 开发：`pnpm tauri dev`
- Rust 检查：`cd src-tauri && cargo check`
- Rust 测试：`cd src-tauri && cargo test`

## 提交流程建议
1. 功能改动后先跑 `cargo test` 与 `pnpm build`
2. 确认 UI 主流程可用（Overview / Pool / Lease Lab）
3. 再提交变更
