# tieba-sign

[![Release](https://github.com/yenharvey/tieba-sign/actions/workflows/release.yml/badge.svg)](https://github.com/yenharvey/tieba-sign/actions/workflows/release.yml)
[![Latest Release](https://img.shields.io/github/v/release/yenharvey/tieba-sign)](https://github.com/yenharvey/tieba-sign/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

百度贴吧签到 CLI 工具，Rust 编写。本地保存 Cookie 完成签到，不需要账号密码。

## 功能

- 浏览器 Cookie 作为登录态，多账号、防重复导入。
- 单吧签到、批量签到、按吧名或自动选择第一个未签到吧。
- 批量签到每吧之间加随机抖动延迟。
- 内置 daemon，每天定时对所有启用账号执行批量签到。

## Cookie

添加账号时粘贴浏览器请求头里的完整 `Cookie`，不要只填单个 `BDUSS`：

```text
PSTM=...; BIDUPSID=...; BDUSS=...; BDUSS_BFESS=...; STOKEN=...; TIEBAUID=...; ...
```

缺关键字段会出现未登录、列表为空或签到失败。Cookie 失效后从浏览器重新复制完整 Cookie，用同名 `account add` 覆盖即可。

## 安装与运行

```bash
cargo run -- <命令>          # 开发运行
cargo build --release        # 构建二进制
./target/release/tieba-sign <命令>
```

## 配置

优先级从高到低：环境变量 > `config/local.toml` > `config/default.toml`。环境变量前缀 `TIEBA_SIGN`，层级用双下划线分隔：

```bash
TIEBA_SIGN__SCHEDULER__DAILY_AT=10:30 cargo run -- daemon
```

主要配置项：

```toml
[app]
data_dir = "./data"

[database]
path = "./data/tieba-sign.db"

[logging]
dir = "./logs"
console_level = "info"
file_level = "info"

[scheduler]
daily_at = "09:00"
base_delay_seconds = 3
jitter_seconds = 5

[http]
timeout_seconds = 20
user_agent = "..."
```

批量签到每吧之间等待 `base_delay_seconds + random(0..=jitter_seconds)` 秒，默认 3–8 秒。

## 命令

```bash
cargo run -- account add --name default --cookie 'PSTM=...; BDUSS=...; STOKEN=...; ...'
cargo run -- account list
cargo run -- check-cookie --account default
cargo run -- forums --account default
cargo run -- sign --account default                       # 交互选择
cargo run -- sign --account default --forum 孙笑川         # 按吧名
cargo run -- sign --account default --default-first       # 第一个未签到吧
cargo run -- sign-all --account default
cargo run -- sign-all --account default --delay-seconds 8 --jitter-seconds 12
cargo run -- daemon
cargo run -- daemon --run-on-start                        # 启动即补签一次
```

### account add

参数：

- `--name <名称>`：本地账号别名，必填。
- `--cookie <完整Cookie>`：必填。
- `--enabled <true|false>`：默认 `true`。

同名账号再次执行会更新 Cookie；不同别名导入同一 Cookie 会被拒绝。添加后会同步账号资料。

### account list

输出本地账号别名、贴吧用户名/UID、`cookie_hash` 前 8 位、是否启用、最近状态、最近更新时间。

### check-cookie

请求贴吧 PC 页面判断 Cookie 是否仍登录，通过后顺手刷新账号资料。

### forums

按页拉取并展示账号的关注吧（自动翻页）。

### sign

签一个吧。三种选择方式：交互、`--forum <吧名>`、`--default-first`（第一个未签到吧）。

### sign-all

签所有今天未签到的关注吧。`--delay-seconds` / `--jitter-seconds` 临时覆盖配置里的延迟。

### daemon

按 `scheduler.daily_at` 每天对所有启用账号执行 `sign-all`，进程持续运行直到 Ctrl+C。`--run-on-start` 让进程起来时立即先签一轮。

## Docker 部署

镜像发布在 GHCR：`ghcr.io/yenharvey/tieba-sign:latest`，由仓库的 GitHub Actions 在打 tag 时自动构建。

### 启动

```bash
docker compose up -d --build                              # 本地构建
docker compose -f docker-compose.prod.yml up -d           # 拉 GHCR 镜像
```

容器默认运行 `daemon --run-on-start`。

### 持久化与配置

`docker-compose.yml` 把宿主机 `./data` 和 `./logs` 挂进容器，分别保存 SQLite 库和日志。compose 启动时自动创建这两个目录，初始 owner 为 `root`。

环境变量从仓库根目录的 `.env` 读取，由 compose 用 `env_file:` 注入到进程环境（不是把文件挂进容器，`.env` 也不会 build 进镜像）：

```text
TIEBA_SIGN__SCHEDULER__DAILY_AT=09:00
TIEBA_SIGN__LOGGING__CONSOLE_LEVEL=info
TIEBA_SIGN__LOGGING__FILE_LEVEL=info
```

### 账号管理

容器是 daemon 长跑，账号增删与一次性命令用 `docker compose exec`：

```bash
docker compose exec tieba-sign /app/tieba-sign account add --name default --cookie '...'
docker compose exec tieba-sign /app/tieba-sign account list
docker compose exec tieba-sign /app/tieba-sign sign-all --account default
```

## 常见问题

### `account add` 提示重复 Cookie？

这串 Cookie 已被其他别名保存。`account list` 找到原别名直接用；如果只是想刷新同名账号的 Cookie，用同一个 `--name` 再 `account add` 覆盖即可。

### `sign` 和 `sign-all` 区别？

`sign` 只签一个吧（交互 / 按名 / 第一个未签到）；`sign-all` 签所有今天未签到的关注吧。

## 协议

[MIT License](LICENSE)。
