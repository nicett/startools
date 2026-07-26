# StarTools

<p align="center">
  <img src="src-tauri/icons/app-icon-source.png" alt="StarTools logo" width="128" height="128">
</p>

StarTools 是一个基于 Tauri 的桌面应用，用于把 GitHub Stars 变成可 AI 搜索的个人仓库资料库。

它可以同步你标星的仓库，运行 AI 仓库分析，构建本地语义索引，并支持按意图搜索 Stars，而不只是按名称或 topic 搜索。

英文文档见 [README.md](README.md)。

## 功能

- GitHub 登录与 Star 同步。
- AI 辅助仓库摘要和元数据增强。
- 对已分析的标星仓库进行语义搜索。
- 后台作业中心，支持进度、重试和失败详情。
- 按账号隔离的本地 SQLite 和向量数据。
- 支持 OpenAI、Anthropic、OpenAI-compatible、Ollama 和本地 FastEmbed。
- 基于 Tauri 的跨平台打包：Windows NSIS、macOS DMG、Linux DEB 和 AppImage。

## 环境要求

- Node.js 和 npm
- Rust stable 工具链
- Windows WebView2 Runtime
- Windows 上需要 Visual Studio C++ Build Tools

## 快速开始

安装前端依赖：

```powershell
npm --prefix frontend ci
```

StarTools 使用 GitHub Web OAuth。请创建 GitHub OAuth App，并注册以下精确回调 URL：

```text
http://127.0.0.1/github/oauth/callback
```

创建被忽略的本地配置文件，然后编辑 `.env`，同时填写
`STARTOOLS_GITHUB_CLIENT_ID` 和 `STARTOOLS_GITHUB_CLIENT_SECRET`：

```powershell
Copy-Item .env.example .env
```

**进程环境变量优先级：** 进程环境变量会覆盖 `.env` 中对应的值。OAuth 凭据会编译进桌面
应用，修改后必须重新运行 `npm run dev` 或重新构建。

**发布双变量要求：** 每次 release 构建都必须通过 repository Secrets 同时提供两个 OAuth
变量。

**独立 OAuth App：** 官方发布和 Fork 必须各自使用自己的 OAuth App。

**泄露 Secret 撤销：** 忽略 `.env` 只能防止意外提交到源码仓库，无法使桌面应用中的
Client Secret 保密。任何曾被提交、记录到日志、共享或包含在已发布构建中的 Client Secret
都必须撤销并替换。

启动应用：

```powershell
npm run dev
```

StarTools 默认请求 GitHub 的 `read:user user:email` 权限。

## AI 配置

支持的聊天提供商：

- OpenAI
- Anthropic
- OpenAI-compatible APIs
- Ollama

支持的 embedding 提供商：

- OpenAI
- OpenAI-compatible APIs
- 本地 FastEmbed 模型

使用 Ollama 时，在设置页选择 `Ollama`，API Key 留空，Base URL 填写 `http://localhost:11434` 或留空使用默认值。

## 开发

运行前端检查：

```powershell
npm --prefix frontend run test
npm --prefix frontend run build
npm --prefix frontend run e2e
```

Chromium 工作流测试需要本地浏览器。首次运行 E2E 前执行一次
`npm --prefix frontend exec playwright install chromium`。

运行 Rust 检查：

```powershell
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

完整本地验证流程见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 打包

构建当前操作系统对应的安装包：

```powershell
npm run build
```

发布自动化会生成以下平台产物：

- Windows：NSIS 安装包
- macOS：DMG 磁盘映像
- Linux：DEB 软件包和 AppImage

构建产物位于 `src-tauri/target/release/bundle/` 下。正式发布的 Windows 和 macOS
产物必须签名，详见[发布签名指南](docs/release/signing.md)。

## 贡献

提交 PR 前请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。安全问题请按照 [SECURITY.md](SECURITY.md) 报告。

## 许可证

StarTools 使用 [MIT License](LICENSE)。
