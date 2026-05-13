# Proxy Pool Tauri

基于 **Tauri 2 + React 19 + TypeScript + Rust** 的代理池管理桌面应用。

## 功能概览
- 代理抓取：支持 `regex / json / xpath` 源
- 代理校验：HTTP/HTTPS 可用性检查
- 池管理：查询、删除、获取、弹出代理
- 调度任务：抓取与校验定时调度
- 租约系统：lease/release/report + 粘性 affinity
- 冷却与评分：按上报结果自动调整 score/fail/cooldown
- API Key：创建、列表、撤销、绑定 client
- 管理看板：事件分布、风险代理、基础统计

## Dashboard 页面
- `Overview`：全局指标、5分钟事件图表、风险代理列表
- `Pool`：抓取/校验/列表管理
- `Lease Lab`：租约调试台 + API Key 管理

## 技术栈
- Frontend: React, TypeScript, Tailwind CSS, shadcn-style UI, React Router, Recharts
- Backend: Rust, Tauri, rusqlite, reqwest, regex, scraper
- Database: SQLite

## 本地运行
### 1) 安装依赖
```bash
pnpm install
```

### 2) 前端开发
```bash
pnpm dev
```

### 3) Tauri 开发（桌面）
```bash
pnpm tauri dev
```

### 4) 构建
```bash
pnpm build
```

## Rust 检查与测试
```bash
cd src-tauri
cargo check
cargo test
```

## 环境变量（可选）
Rust 端支持以下变量覆盖默认配置：
- `SQLITE_PATH`
- `SOURCES_FILE`
- `FETCH_INTERVAL`
- `CHECK_INTERVAL`
- `VERIFY_TIMEOUT`
- `MAX_FAIL_COUNT`
- `POOL_SIZE_MIN`
- `API_KEY`
- `RATE_LIMIT_PER_MINUTE`
- `TARGET_COOLDOWN_BAN`
- `TARGET_COOLDOWN_FORBIDDEN`
- `TARGET_COOLDOWN_TIMEOUT`
- `TARGET_COOLDOWN_FAIL`

## 数据与配置
- 抓取源配置：`src-tauri/sources.json`
- 核心后端：`src-tauri/src/`
- 前端页面：`src/pages/`

## 注意事项
- 当前 `target/` 与 `dist/` 为构建产物目录，不建议手工修改。
- 若新增策略逻辑，请同步添加 Rust 单元测试。
