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

StarTools 使用 GitHub OAuth Device Flow。官方构建内置公开的 OAuth Client ID，不使用回调
URL 或 Client Secret。Fork 维护者应创建 GitHub OAuth App、启用 Device Flow，并在 Rust
编译时提供自己的公开 Client ID：

```powershell
$env:STARTOOLS_GITHUB_CLIENT_ID='your-client-id'
npm run dev
```

官方构建无需设置该覆盖值。修改后请重新启动 Tauri 开发或构建命令。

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
