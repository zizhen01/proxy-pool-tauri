# structure.md

## 根目录
- `src/` 前端代码
- `src-tauri/` Rust 后端与 Tauri 配置
- `public/` 静态资源
- `dist/` 前端构建输出

## 前端结构（src）
- `App.tsx`
  - 应用壳层（Sidebar + Router）
  - 全局状态与后端 invoke 封装
- `main.tsx`
  - React 入口
- `index.css`
  - Tailwind 入口与主题变量
- `types/dashboard.ts`
  - 前端共享类型定义

### 页面（按路由懒加载）
- `pages/OverviewPage.tsx`
  - 指标卡片
  - 事件图表
  - 风险代理表
- `pages/PoolPage.tsx`
  - 抓取/校验按钮
  - 代理表格与删除
  - get/pop 调试
- `pages/LeaseLabPage.tsx`
  - lease/report/release 调试台
  - API Key 管理区

### 组件
- `components/ui/`
  - `button.tsx`
  - `card.tsx`
  - `badge.tsx`
  - `table.tsx`
  - `input.tsx`
- `components/charts/`
  - `events-bar-chart.tsx`
  - `source-tier-pie-chart.tsx`

## 后端结构（src-tauri/src）
- `lib.rs`
  - Tauri command 注册与 AppState 管理
- `settings.rs`
  - 环境变量配置加载
- `models.rs`
  - 后端数据结构定义
- `store.rs`
  - SQLite 访问层（schema、CRUD、策略数据写入）
- `fetch_engine.rs`
  - 代理源加载与抓取实现（regex/json/xpath）
- `service.rs`
  - 业务编排层（fetch/check/lease/report/api key/dashboard/scheduler）
- `main.rs`
  - Tauri 入口

## 配置与资源（src-tauri）
- `Cargo.toml` Rust 依赖
- `tauri.conf.json` Tauri 配置
- `sources.json` 抓取源配置

## 数据流（简述）
1. 前端通过 `invoke` 调用 `lib.rs` command
2. `lib.rs` 转发到 `service.rs`
3. `service.rs` 编排抓取/校验/租约/上报策略
4. `store.rs` 负责 SQLite 持久化
5. 结果返回前端，页面组件更新展示
