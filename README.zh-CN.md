# StarTools

<p align="center">
  <img src="src-tauri/icons/icon.png" alt="StarTools logo" width="128" height="128">
</p>

StarTools 是一个基于 Tauri 的桌面应用，用于管理 GitHub Stars，并提供 AI 仓库分析、后台任务处理与语义搜索能力。

应用必须先通过 GitHub 登录，才能进入项目工作区。应用使用 SQLite 保存 GitHub 仓库元数据和 AI 分析结果。向量搜索数据被视为可重建缓存：每个 embedding 模型都有独立的 LanceDB 索引版本，当前激活的 embedding 模型决定 AI 搜索实际使用哪个索引。

英文文档见 [README.md](README.md)。

## 开发环境

依赖：

- Node.js 和 npm
- Rust stable 工具链
- Tauri 桌面开发所需的 Windows WebView2 Runtime
- Windows 上需要 Visual Studio C++ Build Tools

## GitHub OAuth 配置

StarTools 通过 GitHub OAuth App 登录。

创建 GitHub OAuth App 时，callback URL 设置为：

```text
http://127.0.0.1:38081/github/oauth/callback
```

本地开发时，可以在设置页填写 OAuth client ID 和 client secret，也可以在构建时通过环境变量内置：

```powershell
$env:STARTOOLS_GITHUB_CLIENT_ID='your-client-id'
$env:STARTOOLS_GITHUB_CLIENT_SECRET='your-client-secret'
npm run dev
```

内置 OAuth 凭据优先级高于本地设置页保存的值。StarTools 默认请求 `read:user user:email` 权限，不请求较宽泛的 `repo` 权限。

## Ollama 配置

使用本地 Ollama 聊天模型：

1. 安装并启动 Ollama。
2. 拉取聊天模型，例如：

```powershell
ollama pull qwen3.6:27b
```

3. 在设置页选择 `Ollama` 作为聊天提供商。
4. API Key 留空。
5. Base URL 可以填写 `http://localhost:11434`，也可以留空使用该默认值。

安装前端依赖：

```powershell
npm --prefix frontend install
```

启动开发环境：

```powershell
npm run dev
```

运行前端检查：

```powershell
npm --prefix frontend ci
npm --prefix frontend test
npm --prefix frontend run build
```

运行 Rust 检查：

```powershell
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
```

运行完整本地验证：

```powershell
npm --prefix frontend ci
npm --prefix frontend run test
npm --prefix frontend run build
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npm --prefix frontend audit --audit-level=moderate
git diff --check
```

本地构建 Windows 安装包：

```powershell
npm run build
```

NSIS 安装包输出目录：

```text
src-tauri/target/release/bundle/nsis/
```

## 发布

GitHub Release 由版本 tag 触发：

```powershell
git tag v0.1.0
git push origin v0.1.0
```

Release workflow 会构建 Windows 安装包，并上传生成的文件。如果希望官方构建内置 OAuth 凭据，需要在创建 tag 前配置以下仓库 secrets：

- `STARTOOLS_GITHUB_CLIENT_ID`
- `STARTOOLS_GITHUB_CLIENT_SECRET`

如果没有配置这些 secrets，用户仍然可以在设置页手动填写 OAuth 凭据。

如果 Windows 上测试时遇到 MSVC `link.exe` 的 PDB/debug-info 损坏问题，可以关闭调试信息后重新运行：

```powershell
$env:RUSTFLAGS='-C debuginfo=0'
cargo test --manifest-path src-tauri/Cargo.toml
```

## 存储结构

控制器级别的设置和账号身份信息存放在 Tauri 管理的应用数据目录中。每个 GitHub 账号都有独立的账号存储：

```text
accounts/<github_id>/app.sqlite
accounts/<github_id>/vectors/
```

本地 embedding 运行时文件存放在应用或安装根目录下：

```text
startools-data/local-embedding-models.json
startools-data/fastembed-cache/
```

`local-embedding-models.json` 可由用户编辑，用于控制应用中可显示、可下载、可选择的本地 embedding 模型。如果该文件缺失或无效，后端会在本次运行中回退到内置模型目录。

普通退出登录只会清除当前会话。“清理并退出”会删除当前账号记录、账号 SQLite 数据库和账号向量数据，然后回到登录/配置流程。

## AI 提供商

聊天分析和 embedding 搜索是分开配置的。

支持的聊天提供商：

- OpenAI
- Anthropic
- OpenAI-compatible APIs
- Ollama

Ollama 是显式提供商。它不走 OpenAI-compatible 路径，不需要 API Key，并且使用 Ollama 原生 `/api/chat` 接口。如果 Ollama base URL 为空，默认使用 `http://localhost:11434`。

支持的 embedding 提供商：

- OpenAI
- OpenAI-compatible APIs
- 本地 FastEmbed 模型

## 后台任务

长时间运行的工作由 `jobs` 和 `job_items` 表示：

- GitHub Star 同步
- README/context 拉取
- 仓库 AI 分析
- embedding 生成
- LanceDB 向量索引写入
- 本地 embedding 模型下载

仓库分析和向量索引写入是两条独立的 Job 管线。分析 Job 只负责调用 LLM 完成仓库分析，并把结构化结果写入 SQLite。向量索引 Job 会扫描已经完成分析、但还没有写入 embedding/向量索引的仓库，并独立处理。某个仓库一旦写入当前 active 向量索引，就可以被 AI 搜索命中，不需要等待全部仓库都处理完成。

前端从 SQLite 读取 Job 状态，并监听 Job/activity 事件。这样可以避免 Tauri command 在长任务执行期间阻塞。Job 详情会展示每个 JobItem 的状态、尝试次数、输入、结果、最近事件和失败原因，用于定位卡住或失败的仓库。

重试失败的 JobItem 会把失败项重新入队等待 worker 处理，不会覆盖当前正在运行的任务。仓库分析项有固定 LLM 超时时间，超时错误会记录仓库、provider 和 model，便于 Debug。

## Embedding 索引

SQLite 是仓库数据和 AI 分析结果的主数据源。LanceDB 是可重建的向量索引缓存。

模型切换本质上是切换索引版本：

```text
active_embedding_model = 当前搜索使用的索引
desired embedding model = 设置页面中选择的模型
```

当选择的 embedding 模型发生变化时，应用会基于 SQLite 中已有的分析结果构建或恢复对应索引。仅重建向量索引时不会重新调用 LLM 分析。

不同模型的索引不会混用。搜索使用 active 模型索引。如果新的 desired 模型正在构建，旧的 active ready 索引可以继续用于搜索，直到新索引完成并被提升为 active。

## 手动验证清单

接受构建前建议验证：

- GitHub 登录会拦截工作区；首次登录且没有账号数据时，会进入配置流程。
- 登录、同步 Stars，并确认仓库分析 Job 出现在 Job Center 中。
- Job Center 的进度、worker lane、展开后的 JobItem、最近事件和失败原因会随任务运行更新。
- 失败 JobItem 可以重试，并且不会替换当前正在运行的任务。
- 切换本地 embedding 模型会启动或恢复 embedding 索引 Job。
- AI 搜索区域显示当前实际使用的 active embedding 模型。
- 已经写入 active 向量索引的仓库可以被 AI 搜索命中，即使还有其他仓库仍在等待处理。
- OpenAI-compatible 和 Ollama 聊天设置是两个独立提供商。
- “清理并退出”会删除当前账号数据并返回登录。
- 设置页面底部保留账号、存储、退出登录相关操作。
