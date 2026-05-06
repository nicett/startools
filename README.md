# StarTools

## 中文

StarTools 是一个基于 Tauri 的桌面应用，用于管理 GitHub Stars，并提供 AI 仓库分析与语义搜索能力。

应用使用 SQLite 保存 GitHub 仓库元数据和 AI 分析结果。向量搜索数据被视为可重建缓存：每个 embedding 模型都有独立的 LanceDB 索引版本，当前激活的 embedding 模型决定 AI 搜索实际使用哪个索引。

### 开发环境

依赖：

- Node.js 和 npm
- Rust stable 工具链
- Tauri 桌面开发所需的 Windows WebView2 Runtime
- Windows 上需要 Visual Studio C++ Build Tools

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
npm --prefix frontend test
npm --prefix frontend run build
```

运行 Rust 检查：

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
```

如果 Windows 上测试时遇到 MSVC `link.exe` 的 PDB/debug-info 损坏问题，可以关闭调试信息后重新运行：

```powershell
$env:RUSTFLAGS='-C debuginfo=0'
cargo test --manifest-path src-tauri/Cargo.toml
```

### 存储结构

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

### 后台任务

长时间运行的工作由 `jobs` 和 `job_items` 表示：

- GitHub Star 同步
- README/context 拉取
- 仓库 AI 分析
- embedding 生成
- LanceDB 向量索引写入
- 本地 embedding 模型下载

前端从 SQLite 读取 Job 状态，并监听 Job/activity 事件。这样可以避免 Tauri command 在长任务执行期间阻塞。

旧的 `tasks` 行只作为兼容迁移输入保留。应用启动时，未完成的旧仓库分析任务或向量索引任务会被转换成确定性的 Job/JobItem 记录，然后标记为已转换，避免继续由旧队列执行。

### Embedding 索引

SQLite 是仓库数据和 AI 分析结果的主数据源。LanceDB 是可重建的向量索引缓存。

模型切换本质上是切换索引版本：

```text
active_embedding_model = 当前搜索使用的索引
desired embedding model = 设置页面中选择的模型
```

当选择的 embedding 模型发生变化时，应用会基于 SQLite 中已有的分析结果构建或恢复对应索引。仅重建向量索引时不会重新调用 LLM 分析。

不同模型的索引不会混用。搜索只会在 active 模型索引就绪后使用该模型。如果选择的模型索引缺失或未完成，AI 搜索会在该索引构建完成前保持不可用。

### 手动验证清单

接受构建前建议验证：

- 登录并同步 Stars。
- 仓库分析 Job 会出现在后台活动 UI 中，并能正常完成。
- 切换本地 embedding 模型会启动或恢复 embedding 索引 Job。
- AI 搜索区域显示当前实际使用的 active embedding 模型。
- AI 搜索只在 active 模型索引就绪后可用。
- 清理或重试失败后台任务只影响 Job/JobItem 状态，不受旧 task 行影响。
- 设置页面底部保留账号、存储、退出登录相关操作。

## English

StarTools is a Tauri desktop app for managing GitHub Stars with AI-assisted repository analysis and semantic search.

The app stores GitHub repository metadata and AI analysis results in SQLite. Vector search data is treated as a rebuildable cache: each embedding model has its own LanceDB index version, and the active embedding model determines which index AI Search actually uses.

### Development

Requirements:

- Node.js and npm
- Rust stable toolchain
- Windows WebView2 Runtime for Tauri desktop development
- Visual Studio C++ Build Tools on Windows

Install frontend dependencies:

```powershell
npm --prefix frontend install
```

Run the app in development:

```powershell
npm run dev
```

Run frontend checks:

```powershell
npm --prefix frontend test
npm --prefix frontend run build
```

Run Rust checks:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
```

On Windows, if MSVC `link.exe` fails with PDB/debug-info corruption during tests, rerun Rust verification with debug info disabled:

```powershell
$env:RUSTFLAGS='-C debuginfo=0'
cargo test --manifest-path src-tauri/Cargo.toml
```

### Storage Layout

Controller-level settings and account identity data live in the app data location managed by Tauri. Each GitHub account has isolated account storage:

```text
accounts/<github_id>/app.sqlite
accounts/<github_id>/vectors/
```

Local embedding runtime files are stored under the application or installation root:

```text
startools-data/local-embedding-models.json
startools-data/fastembed-cache/
```

`local-embedding-models.json` is user-editable and controls which local embedding models are shown, downloadable, and selectable in the app. If it is missing or invalid, the backend falls back to the built-in catalog for that run.

### Background Jobs

Long-running work is represented by `jobs` and `job_items`:

- GitHub Star sync
- README/context fetching
- repository AI analysis
- embedding generation
- LanceDB vector index writes
- local embedding model download

The UI reads Job state from SQLite and listens for Job/activity events. This avoids blocking Tauri commands while long tasks are running.

Legacy `tasks` rows are compatibility input only. On startup, unfinished legacy repository analysis or vector-index tasks are converted into deterministic Job/JobItem records, then marked converted so they are not executed by the old queue.

### Embedding Indexes

SQLite is the source of truth for repositories and AI analysis results. LanceDB is a rebuildable vector index cache.

Model switching works by switching index versions:

```text
active_embedding_model = current search index
desired embedding model = selected model in settings
```

When the selected embedding model changes, the app builds or resumes the corresponding index from existing SQLite analysis data. It does not rerun the LLM analysis just to rebuild embeddings.

Indexes from different models are not mixed. Search only uses the active model after its index is ready. If the selected model index is missing or incomplete, AI Search remains unavailable for that model until the index build completes.

### Manual Verification Checklist

Before accepting a build, verify:

- Sign in and sync Stars.
- Repository analysis Jobs appear in the background activity UI and complete.
- Changing the local embedding model starts or resumes an embedding index Job.
- AI Search shows the actual active embedding model.
- AI Search works only after the active model index is ready.
- Clearing or retrying failed background jobs affects Job/JobItem state, not legacy task rows.
- The Settings page keeps account, storage, and logout controls at the bottom.
