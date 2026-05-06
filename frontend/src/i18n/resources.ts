export const resources = {
  en: {
    translation: {
      app: {
        title: "StarTools",
        subtitle: "GitHub Repository Browser + AI Search",
        homeShellReady: "Home shell ready",
        homeShellStatus:
          "Open settings when you need to edit providers or run maintenance actions.",
        githubConnected: "GitHub is connected",
        connectGithubPrompt: "Connect GitHub to start syncing stars",
        failedToLoadSettings: "Failed to load local settings",
        githubDesktopOnly: "GitHub sign-in is only available in the Tauri desktop app.",
        syncDesktopOnly: "This action is only available in the Tauri desktop app.",
        waitingForGithubSignIn: "Waiting for GitHub sign-in",
        openingGithubBrowser: "A browser window will open for GitHub authorization.",
        githubStarsSynced: "GitHub stars synced for {{login}}",
        githubSyncSummary:
          "Synced {{starredSeen}} starred repositories across {{pagesFetched}} pages.",
        githubSignInFailed: "GitHub sign-in failed",
        githubDisconnected: "GitHub disconnected",
        syncingGithubStars: "Syncing GitHub stars",
        githubSyncComplete: "GitHub star sync complete",
        githubSyncQueued:
          "Upserted {{repositoriesUpserted}} repositories and queued {{analysisTasksEnqueued}} analysis tasks.",
        githubSyncQueuedNeedsAi:
          "Upserted {{repositoriesUpserted}} repositories and added {{analysisTasksEnqueued}} analysis tasks. Configure AI to run them automatically.",
        githubSyncFailed: "GitHub star sync failed",
        savingAiSettings: "Saving AI settings",
        aiSettingsSaved: "AI settings saved",
        testingChatConnection: "Testing chat connection",
        chatConnectionSucceeded: "Chat connection succeeded for {{provider}} / {{model}}",
        chatConnectionFailed: "Chat connection failed",
        analyzingRepository: "Analyzing {{name}}",
        queueingRepositoryAnalysis: "Queueing analysis for {{name}}",
        repositoryAnalysisComplete: "Analyzed {{name}}",
        repositoryAnalysisQueued: "Queued analysis for {{name}}",
        noRepositoriesToAnalyze: "No unanalyzed starred repositories.",
        repositoryAnalysisFailed: "Repository analysis failed",
      },
      home: {
        statusLabel: "Status",
        topBar: {
          githubConnected: "Signed in as {{login}}",
          githubConfigured: "GitHub is connected",
          githubDisconnected: "GitHub not connected",
          lastSynced: "Last synced {{date}}",
          neverSynced: "No sync has run yet",
          settings: "Settings",
          localeZhCn: "简体中文",
          localeEn: "English",
        },
        workspace: {
          label: "Workspace",
          github: "GitHub: {{value}}",
          githubConnected: "Connected",
          githubDisconnected: "Not connected",
          lastSynced: "Last synced {{date}}",
          neverSynced: "No sync has run yet",
          stars: "Stars",
          tokens: "Tokens",
          cost: "Cost",
          failures: "Failures",
        },
        mode: {
          ai: "AI Search",
          browse: "Browse",
        },
        ai: {
          title: "AI search is coming next.",
          description: "This shell keeps the home screen ready for the guided finder flow.",
          note:
            "GitHub sync, model settings, and test actions stay available while the finder panel lands in the next task.",
        },
        browse: {
          title: "Repository browser is coming next.",
          description:
            "Browse mode will plug in the repository list and detail flow in the next tasks.",
          note:
            "This shell already exposes the shared contracts, account summary, and localized navigation state.",
        },
      },
      locale: {
        zhCn: "简中",
        en: "English",
      },
      search: {
        ariaLabel: "Semantic search query",
        placeholder: "Search your stars semantically",
        submit: "Search",
        hint: "Semantic search execution will be available in Task 13.",
        panelTitle: "Semantic Search",
        panelDescription:
          "The query field is available for layout review. Search execution arrives in Task 13.",
        empty: "No semantic search results yet.",
        entityType: {
          repository: "Repository",
          collection: "Collection",
        },
        matchSource: {
          repoAnalysisSummary: "AI analysis",
          repoReadmeSummary: "README summary",
          collectionSummary: "Collection summary",
        },
      },
      finder: {
        runtimeUnavailable: "AI search is available in the Tauri desktop app.",
        searchMode: {
          basic: "Basic retrieval mode",
          basicDescription: "Searching local repository metadata only.",
          semantic: "Semantic retrieval mode",
          semanticDescription: "Using local metadata and semantic retrieval together.",
          currentModel: "Current search model: {{model}}",
        },
        query: {
          label: "Describe the project you forgot",
          placeholder: "Example: a maintained Rust desktop framework with good docs.",
          submit: "Find project",
          loading: "Searching...",
        },
        validation: {
          queryRequired: "Enter a query before searching.",
        },
        empty: {
          noStarsTitle: "Sync GitHub stars first",
          noStarsDescription:
            "AI Search searches the repositories already synced to this machine.",
        },
        results: {
          totalLabel: "Candidates",
          total: "{{count}} matches",
          listLabel: "AI search candidates",
          loading: "Finding matching projects...",
          emptyTitle: "No matching projects found",
          emptyDescription: "Try rewriting the description with a use case or technology clue.",
          rewriteHintUseCase: "Describe what the project helped you do.",
          rewriteHintStack: "Mention the language, framework, or runtime you remember.",
          rewriteHintKeyword: "Mention a README keyword, topic, or feature you remember.",
        },
        candidate: {
          score: "Score {{score}}",
          open: "Open repository details",
        },
        evidence: {
          title: "Why this matches",
          selectedLabel: "Selected candidate",
          groups: {
            semantic: "Semantic match",
            metadata: "Name or description match",
            topic: "Topic match",
            summary: "Summary match",
            activity: "Activity signal",
          },
          fields: {
            language: "Language",
            status: "Analysis status",
            starredAt: "Starred",
            lastActive: "Last active",
            topics: "Topics",
            summary: "Saved summary",
          },
        },
      },
      detail: {
        runtimeUnavailable: "Repository detail is available in the Tauri desktop app.",
        loading: "Loading repository detail...",
        emptyTitle: "No repository selected",
        emptyDescription: "Return to results and choose a repository.",
        actions: {
          back: "Back to results",
          openGithub: "Open GitHub",
          openHomepage: "Open homepage",
          analyze: "Analyze repository",
          analyzing: "Analyzing...",
        },
        basics: {
          title: "Repository basics",
          name: "Name",
          owner: "Owner",
          language: "Language",
          license: "License",
          visibility: "Visibility",
          defaultBranch: "Default branch",
          status: "Status",
          active: "Active",
          topics: "Topics",
        },
        analysis: {
          title: "AI analysis",
          status: "Analysis status",
          quality: "Quality score",
          activity: "Activity score",
          risk: "Risk level",
          lastAnalyzed: "Last analyzed",
          noSummary: "No AI summary yet.",
        },
        github: {
          title: "GitHub metadata",
          stars: "Stars",
          forks: "Forks",
          openIssues: "Open issues",
          watchers: "Watchers",
          githubId: "GitHub ID",
          size: "Size",
          createdAt: "Created",
          updatedAt: "Updated",
          pushedAt: "Last pushed",
          starredAt: "Starred",
          issues: "Issues",
          discussions: "Discussions",
          wiki: "Wiki",
          pages: "Pages",
        },
        boolean: {
          yes: "Yes",
          no: "No",
        },
      },
      browse: {
        query: {
          label: "Search repositories",
          placeholder: "Filter by name, description, topic, or language",
        },
        filters: {
          analysisStatus: "Analysis status",
          languages: "Languages",
          topics: "Topics",
          starredFrom: "Starred from",
          starredTo: "Starred to",
          pushedAfter: "Active since",
          archivedOnly: "Archived only",
          noLanguages: "No languages available",
          noTopics: "No topics available",
        },
        activeFilters: {
          label: "Active filters",
          query: "Query: {{value}}",
          analysis: "Analysis: {{value}}",
          language: "Language: {{value}}",
          topic: "Topic: {{value}}",
          intent: "Intent: {{value}}",
          starredFrom: "Starred from: {{value}}",
          starredTo: "Starred to: {{value}}",
          pushedAfter: "Active since: {{value}}",
          archived: "Archived",
          removeQuery: "Remove query",
          removeAnalysis: "Remove analysis status",
          removeLanguage: "Remove language {{value}}",
          removeTopic: "Remove topic {{value}}",
          removeIntent: "Remove intent {{value}}",
          removeStarredFrom: "Remove starred from filter",
          removeStarredTo: "Remove starred to filter",
          removePushedAfter: "Remove active since filter",
          removeArchived: "Remove archived filter",
          clearAll: "Clear all",
        },
        results: {
          totalLabel: "Repositories",
          total: "{{count}} total",
          sort: "Sort repositories",
          tableView: "Table",
          cardView: "Cards",
          tableLabel: "Repository results",
          cardsLabel: "Repository cards",
          loading: "Loading repositories...",
          emptyTitle: "No repositories match these filters",
          emptyDescription: "Adjust the search or remove filters to browse more repositories.",
        },
        columns: {
          repository: "Repository",
          description: "Description",
          language: "Language",
          topics: "Topics",
          starredAt: "Starred at",
          lastActive: "Last active",
          analysis: "Analysis",
          quality: "Quality",
          risk: "Risk",
        },
        analysisStatus: {
          all: "All",
          ready: "Ready",
          pending: "Pending",
        },
        sort: {
          default: "Default",
          recentlyStarred: "Recently starred",
          recentlyActive: "Recently active",
          starCount: "Stars",
          name: "Name",
          aiQuality: "AI quality",
          aiRisk: "AI risk",
        },
        repository: {
          archived: "Archived",
          noDescription: "No description",
          unknown: "Unknown",
          none: "None",
          moreTopics: "+{{count}} more",
        },
        openPending: "Repository {{id}} selected. Detail page arrives in Task 7.",
      },
      progress: {
        stage: "Stage",
        starredRepos: "Starred repos",
        tokens: "Tokens",
        estimatedCost: "Estimated cost",
        failures: "Failures",
      },
      collections: {
        generatingTitle: "Generating AI collections",
        generatingDescription:
          "StarTools is syncing repositories and preparing AI-generated knowledge groups.",
        emptyTitle: "No AI collections yet",
        emptyDescription:
          "Nothing generated yet. Run repository analysis to create your first group.",
        title: "AI Collections",
        readyDescription: "Generated from your starred repositories.",
        updatingDescription: "Collections will update as analysis continues.",
        repositoryCount: "{{count}} repos",
        updatedAt: "Updated {{date}}",
        coreTechnologies: "Core technologies",
        bestFor: "Best for",
        risk: "Risk",
      },
      settings: {
        title: "Settings",
        backToHome: "Back to home",
        language: "Language",
        localCredentialsNotice:
          "Credentials are stored locally on this machine and are not uploaded to an application backend.",
        github: "GitHub",
        configured: "Configured",
        notConfigured: "Not configured",
        aiSection: "AI",
        chatProvider: "Chat provider",
        chatModel: "Chat model",
        openAiCompatible: "OpenAI-compatible API",
        anthropic: "Anthropic",
        chatBaseUrl: "Chat base URL",
        chatApiKey: "Chat API key",
        chatApiKeyConfigured: "Chat API key configured",
        chatApiKeyNotConfigured: "Chat API key not configured",
        showChatApiKey: "Show chat API key",
        hideChatApiKey: "Hide chat API key",
        chatModelName: "Chat model",
        embeddingSection: "Semantic Search",
        embeddingProvider: "Embedding provider",
        localEmbeddingProvider: "Local model",
        embeddingLocalNotice: "First use downloads the model and caches it locally. No cloud embedding API, base URL, or embedding API key is required.",
        embeddingBaseUrl: "Embedding base URL",
        embeddingApiKey: "Embedding API key",
        embeddingApiKeyConfigured: "Embedding API key configured",
        embeddingApiKeyNotConfigured: "Embedding API key not configured",
        embeddingModelName: "Embedding model",
        embeddingModel: "Embedding model",
        embeddingDeferredNotice:
          "Embedding is saved now and used later for search indexing.",
        inputPrice: "Input price / 1M tokens",
        outputPrice: "Output price / 1M tokens",
        connectGitHub: "Connect GitHub",
        reconnectGitHub: "Reconnect GitHub",
        switchGitHubAccount: "Switch account",
        disconnectGitHub: "Disconnect GitHub",
        waitingForBrowser: "Waiting for browser...",
        syncStars: "Sync Stars",
        syncing: "Syncing...",
        saveAiSettings: "Save AI Settings",
        savingAiSettings: "Saving...",
        testChatConnection: "Test Chat Connection",
        testingChatConnection: "Testing...",
      },
    },
  },
  "zh-CN": {
    translation: {
      app: {
        title: "StarTools",
        subtitle: "GitHub 仓库浏览器与 AI 搜索",
        homeShellReady: "主页框架已就绪",
        homeShellStatus: "需要调整模型或执行维护操作时再打开设置。",
        githubConnected: "GitHub 已连接",
        connectGithubPrompt: "连接 GitHub 后即可开始同步 Star",
        failedToLoadSettings: "加载本地设置失败",
        githubDesktopOnly: "GitHub 登录仅在 Tauri 桌面应用中可用。",
        syncDesktopOnly: "该操作仅在 Tauri 桌面应用中可用。",
        waitingForGithubSignIn: "等待 GitHub 登录",
        openingGithubBrowser: "即将打开浏览器进行 GitHub 授权。",
        githubStarsSynced: "已完成 {{login}} 的 GitHub Star 同步",
        githubSyncSummary: "已同步 {{starredSeen}} 个 Star 仓库，共 {{pagesFetched}} 页。",
        githubSignInFailed: "GitHub 登录失败",
        syncingGithubStars: "正在同步 GitHub Star",
        githubSyncComplete: "GitHub Star 同步完成",
        githubSyncQueued:
          "已写入 {{repositoriesUpserted}} 个仓库，并排入 {{analysisTasksEnqueued}} 个分析任务。",
        githubSyncFailed: "GitHub Star 同步失败",
        savingAiSettings: "正在保存 AI 设置",
        aiSettingsSaved: "AI 设置已保存",
        testingChatConnection: "正在测试对话连接",
        chatConnectionSucceeded: "对话连接测试成功：{{provider}} / {{model}}",
        chatConnectionFailed: "对话连接测试失败",
        analyzingRepository: "正在分析 {{name}}",
        repositoryAnalysisComplete: "已完成分析：{{name}}",
        noRepositoriesToAnalyze: "没有待分析的已加星仓库。",
        repositoryAnalysisFailed: "仓库分析失败",
      },
      home: {
        statusLabel: "状态",
        topBar: {
          githubConnected: "已登录 {{login}}",
          githubConfigured: "GitHub 已连接",
          githubDisconnected: "GitHub 尚未连接",
          lastSynced: "上次同步 {{date}}",
          neverSynced: "尚未执行同步",
          settings: "设置",
          localeZhCn: "简体中文",
          localeEn: "English",
        },
        workspace: {
          label: "\u5de5\u4f5c\u533a",
          github: "GitHub: {{value}}",
          githubConnected: "\u5df2\u8fde\u63a5",
          githubDisconnected: "\u672a\u8fde\u63a5",
          lastSynced: "\u4e0a\u6b21\u540c\u6b65 {{date}}",
          neverSynced: "\u5c1a\u672a\u540c\u6b65",
          stars: "\u5df2\u6807\u661f",
          tokens: "Tokens",
          cost: "\u9884\u4f30\u8d39\u7528",
          failures: "\u5931\u8d25\u4efb\u52a1",
        },
        mode: {
          ai: "AI 搜索",
          browse: "浏览",
        },
        ai: {
          title: "AI 搜索功能即将接入。",
          description: "这个主页框架已经为后续的引导式找项目流程准备好了。",
          note: "在找项目面板接入前，GitHub 同步、模型设置和测试操作都仍然可用。",
        },
        browse: {
          title: "仓库浏览功能即将接入。",
          description: "浏览模式会在后续任务中接入仓库列表和详情页流程。",
          note: "这个壳层已经先把共享契约、账户摘要和多语言导航状态准备好了。",
        },
      },
      locale: {
        zhCn: "简中",
        en: "English",
      },
      search: {
        ariaLabel: "语义搜索关键词",
        placeholder: "按语义搜索你的 Star 仓库",
        submit: "搜索",
        hint: "语义搜索执行能力将在任务 13 中接入。",
        panelTitle: "语义搜索",
        panelDescription: "当前查询框仅用于界面预览。搜索执行能力将在任务 13 中接入。",
        empty: "暂无语义搜索结果。",
        entityType: {
          repository: "仓库",
          collection: "合集",
        },
        matchSource: {
          repoAnalysisSummary: "AI 分析",
          repoReadmeSummary: "README 摘要",
          collectionSummary: "合集摘要",
        },
      },
      finder: {
        runtimeUnavailable: "AI 搜索功能仅在 Tauri 桌面应用中可用。",
        query: {
          label: "描述你想构建或研究的内容",
          placeholder: "例如：我需要一个维护良好、文档完善的 Rust 桌面框架。",
          submit: "查找仓库",
          loading: "查找中...",
        },
        clarification: {
          title: "需要补充说明",
          answerLabel: "补充说明",
          submit: "继续查找",
        },
        validation: {
          queryRequired: "请先输入查询内容。",
          clarificationRequired: "请先输入补充说明。",
        },
        results: {
          totalLabel: "AI 候选仓库",
          total: "{{count}} 个候选",
          listLabel: "AI 搜索候选仓库",
          loading: "正在查找匹配仓库...",
          emptyTitle: "没有找到候选仓库",
          emptyDescription: "尝试更宽泛的目标，或先同步更多 Star 仓库。",
        },
        candidate: {
          score: "匹配分 {{score}}",
          matchReasons: "匹配原因",
          noMatchReasons: "未返回匹配原因。",
          open: "打开 {{name}}",
        },
      },
      detail: {
        runtimeUnavailable: "仓库详情仅在 Tauri 桌面应用中可用。",
        loading: "正在加载仓库详情...",
        emptyTitle: "未选择仓库",
        emptyDescription: "返回结果并选择一个仓库。",
        actions: {
          back: "返回结果",
          openGithub: "打开 GitHub",
          openHomepage: "打开主页",
          analyze: "分析仓库",
          analyzing: "分析中...",
        },
        basics: {
          title: "仓库基础信息",
          name: "名称",
          owner: "所有者",
          language: "语言",
          license: "许可证",
          visibility: "可见性",
          defaultBranch: "默认分支",
          status: "状态",
          active: "活跃",
          topics: "主题",
        },
        analysis: {
          title: "AI 分析",
          status: "分析状态",
          quality: "质量分",
          activity: "活跃度分",
          risk: "风险等级",
          lastAnalyzed: "上次分析时间",
          noSummary: "暂无 AI 摘要。",
        },
        github: {
          title: "GitHub 元数据",
          stars: "Stars",
          forks: "Forks",
          openIssues: "Open issues",
          watchers: "Watchers",
          githubId: "GitHub ID",
          size: "大小",
          createdAt: "创建时间",
          updatedAt: "更新时间",
          pushedAt: "最近推送",
          starredAt: "标星时间",
          issues: "Issues",
          discussions: "Discussions",
          wiki: "Wiki",
          pages: "Pages",
        },
        boolean: {
          yes: "是",
          no: "否",
        },
      },
      browse: {
        query: {
          label: "搜索仓库",
          placeholder: "按名称、描述、主题或语言筛选",
        },
        filters: {
          analysisStatus: "分析状态",
          languages: "语言",
          topics: "主题",
          archivedOnly: "仅归档",
          noLanguages: "暂无可选语言",
          noTopics: "暂无可选主题",
        },
        activeFilters: {
          label: "已启用筛选",
          query: "搜索：{{value}}",
          analysis: "分析：{{value}}",
          language: "语言：{{value}}",
          topic: "主题：{{value}}",
          archived: "已归档",
          removeQuery: "移除搜索条件",
          removeAnalysis: "移除分析状态",
          removeLanguage: "移除语言 {{value}}",
          removeTopic: "移除主题 {{value}}",
          removeArchived: "移除归档筛选",
          clearAll: "清除全部",
        },
        results: {
          totalLabel: "仓库",
          total: "共 {{count}} 个",
          sort: "仓库排序",
          tableView: "表格",
          cardView: "卡片",
          tableLabel: "仓库结果",
          cardsLabel: "仓库卡片",
          loading: "正在加载仓库...",
          emptyTitle: "没有仓库匹配当前筛选",
          emptyDescription: "调整搜索条件或移除筛选后继续浏览。",
        },
        columns: {
          repository: "仓库",
          description: "描述",
          language: "语言",
          topics: "主题",
          starredAt: "标星时间",
          lastActive: "最近活跃",
          analysis: "分析",
          quality: "质量",
          risk: "风险",
        },
        analysisStatus: {
          all: "全部",
          ready: "就绪",
          pending: "待分析",
        },
        sort: {
          default: "默认",
          recentlyStarred: "最近标星",
          recentlyActive: "最近活跃",
          starCount: "星标数",
          name: "名称",
          aiQuality: "AI 质量",
          aiRisk: "AI 风险",
        },
        repository: {
          archived: "已归档",
          noDescription: "暂无描述",
          unknown: "未知",
          none: "无",
          moreTopics: "另有 {{count}} 个",
        },
        openPending: "已选择仓库 {{id}}。详情页将在任务 7 接入。",
      },
      progress: {
        stage: "阶段",
        starredRepos: "已标星仓库",
        tokens: "Tokens",
        estimatedCost: "预估费用",
        failures: "失败任务",
      },
      collections: {
        generatingTitle: "正在生成 AI 合集",
        generatingDescription: "StarTools 正在同步仓库，并准备 AI 生成的知识分组。",
        emptyTitle: "尚无 AI 合集",
        emptyDescription: "目前还没有生成内容。运行仓库分析后即可创建你的第一个分组。",
        title: "AI 合集",
        readyDescription: "基于你的 Star 仓库生成。",
        updatingDescription: "分析继续进行时，合集会持续更新。",
        repositoryCount: "{{count}} 个仓库",
        updatedAt: "更新于 {{date}}",
        coreTechnologies: "核心技术",
        bestFor: "适合场景",
        risk: "风险",
      },
      settings: {
        title: "设置",
        backToHome: "\u8fd4\u56de\u9996\u9875",
        language: "语言",
        localCredentialsNotice: "凭据仅保存在当前设备本地，不会上传到应用后端。",
        github: "GitHub",
        configured: "已连接",
        notConfigured: "未连接",
        aiSection: "AI",
        chatProvider: "对话服务",
        chatModel: "对话模型",
        openAiCompatible: "OpenAI \u517c\u5bb9 API",
        anthropic: "Anthropic",
        chatBaseUrl: "对话 Base URL",
        chatApiKey: "对话 API Key",
        chatApiKeyConfigured: "对话 API Key 已配置",
        chatApiKeyNotConfigured: "对话 API Key 未配置",
        chatModelName: "对话模型",
        embeddingSection: "\u8bed\u4e49\u68c0\u7d22",
        embeddingProvider: "向量服务",
        localEmbeddingProvider: "\u672c\u5730\u6a21\u578b",
        embeddingLocalNotice: "\u9996\u6b21\u4f7f\u7528\u4f1a\u4e0b\u8f7d\u6a21\u578b\u5e76\u7f13\u5b58\u5728\u672c\u5730\u3002\u672c\u5730\u68c0\u7d22\u4e0d\u9700\u8981\u4e91\u7aef\u5411\u91cf API\u3001Base URL \u6216\u5411\u91cf API \u5bc6\u94a5\u3002",
        embeddingBaseUrl: "向量 Base URL",
        embeddingApiKey: "向量 API Key",
        embeddingApiKeyConfigured: "向量 API Key 已配置",
        embeddingApiKeyNotConfigured: "向量 API Key 未配置",
        embeddingModelName: "向量模型",
        embeddingModel: "向量模型",
        embeddingDeferredNotice: "向量配置会先保存，后续用于搜索索引。",
        inputPrice: "输入价格 / 百万 Tokens",
        outputPrice: "输出价格 / 百万 Tokens",
        connectGitHub: "连接 GitHub",
        reconnectGitHub: "重新连接 GitHub",
        waitingForBrowser: "等待浏览器授权...",
        syncStars: "同步 Star",
        syncing: "同步中...",
        saveAiSettings: "保存 AI 设置",
        savingAiSettings: "保存中...",
        testChatConnection: "测试对话连接",
        testingChatConnection: "测试中...",
      },
    },
  },
} as const;

const zhBrowseFilters = resources["zh-CN"].translation.browse.filters as Record<string, string>;
zhBrowseFilters["starredFrom"] = "\u6807\u661f\u81ea";
zhBrowseFilters["starredTo"] = "\u6807\u661f\u81f3";
zhBrowseFilters["pushedAfter"] = "\u6d3b\u8dc3\u81ea";

const zhBrowseActiveFilters = resources["zh-CN"].translation.browse.activeFilters as Record<
  string,
  string
>;
zhBrowseActiveFilters["starredFrom"] = "\u6807\u661f\u81ea\uff1a{{value}}";
zhBrowseActiveFilters["starredTo"] = "\u6807\u661f\u81f3\uff1a{{value}}";
zhBrowseActiveFilters["pushedAfter"] = "\u6d3b\u8dc3\u81ea\uff1a{{value}}";
zhBrowseActiveFilters["intent"] = "\u610f\u56fe\uff1a{{value}}";
zhBrowseActiveFilters["removeStarredFrom"] = "\u79fb\u9664\u6807\u661f\u81ea\u7b5b\u9009";
zhBrowseActiveFilters["removeStarredTo"] = "\u79fb\u9664\u6807\u661f\u81f3\u7b5b\u9009";
zhBrowseActiveFilters["removePushedAfter"] = "\u79fb\u9664\u6d3b\u8dc3\u81ea\u7b5b\u9009";
zhBrowseActiveFilters["removeIntent"] = "\u79fb\u9664\u610f\u56fe {{value}}";

const zhFinder = resources["zh-CN"].translation.finder as Record<string, unknown>;
zhFinder["runtimeUnavailable"] = "AI \u627e\u9879\u76ee\u529f\u80fd\u4ec5\u5728 Tauri \u684c\u9762\u5e94\u7528\u4e2d\u53ef\u7528\u3002";
zhFinder["searchMode"] = {
  basic: "\u57fa\u7840\u68c0\u7d22\u6a21\u5f0f",
  basicDescription: "\u5f53\u524d\u4ec5\u4f7f\u7528\u672c\u5730\u4ed3\u5e93\u5143\u6570\u636e\u68c0\u7d22\u3002",
  semantic: "\u8bed\u4e49\u68c0\u7d22\u6a21\u5f0f",
  semanticDescription: "\u5f53\u524d\u540c\u65f6\u4f7f\u7528\u672c\u5730\u5143\u6570\u636e\u4e0e\u8bed\u4e49\u68c0\u7d22\u3002",
  currentModel: "\u5f53\u524d\u5b9e\u9645\u641c\u7d22\u6a21\u578b\uff1a{{model}}",
};
zhFinder["query"] = {
  label: "\u63cf\u8ff0\u4f60\u5fd8\u8bb0\u7684\u9879\u76ee",
  placeholder: "\u4f8b\u5982\uff1a\u4e00\u4e2a\u7ef4\u62a4\u826f\u597d\u3001\u6587\u6863\u5b8c\u5584\u7684 Rust \u684c\u9762\u6846\u67b6\u3002",
  submit: "\u67e5\u627e\u9879\u76ee",
  loading: "\u6b63\u5728\u67e5\u627e...",
};
zhFinder["validation"] = {
  queryRequired: "\u8bf7\u5148\u8f93\u5165\u67e5\u8be2\u63cf\u8ff0\u3002",
};
zhFinder["empty"] = {
  noStarsTitle: "\u8bf7\u5148\u540c\u6b65 GitHub Star",
  noStarsDescription:
    "AI \u627e\u9879\u76ee\u53ea\u4f1a\u641c\u7d22\u5df2\u540c\u6b65\u5230\u672c\u673a\u7684\u4ed3\u5e93\u3002",
};
zhFinder["results"] = {
  totalLabel: "\u5019\u9009\u9879\u76ee",
  total: "{{count}} \u4e2a\u5339\u914d",
  listLabel: "AI \u627e\u9879\u76ee\u5019\u9009\u5217\u8868",
  loading: "\u6b63\u5728\u67e5\u627e\u5339\u914d\u7684\u9879\u76ee...",
  emptyTitle: "\u6ca1\u627e\u5230\u5339\u914d\u9879\u76ee",
  emptyDescription: "\u8bd5\u8bd5\u6362\u4e2a\u7528\u9014\u3001\u6280\u672f\u6808\u6216 README \u5173\u952e\u8bcd\u63cf\u8ff0\u3002",
  rewriteHintUseCase: "\u63cf\u8ff0\u8fd9\u4e2a\u9879\u76ee\u5e2e\u4f60\u505a\u4ec0\u4e48\u3002",
  rewriteHintStack: "\u8865\u5145\u4f60\u8bb0\u5f97\u7684\u8bed\u8a00\u3001\u6846\u67b6\u6216\u8fd0\u884c\u65f6\u3002",
  rewriteHintKeyword: "\u8865\u5145 README \u5173\u952e\u8bcd\u3001topic \u6216\u529f\u80fd\u70b9\u3002",
};
zhFinder["candidate"] = {
  score: "\u5f97\u5206 {{score}}",
  open: "\u6253\u5f00\u4ed3\u5e93\u8be6\u60c5",
};
zhFinder["evidence"] = {
  title: "\u547d\u4e2d\u4f9d\u636e",
  selectedLabel: "\u5df2\u9009\u4e2d\u5019\u9009",
  groups: {
    semantic: "\u8bed\u4e49\u547d\u4e2d",
    metadata: "\u540d\u79f0\u6216\u63cf\u8ff0\u547d\u4e2d",
    topic: "Topic \u547d\u4e2d",
    summary: "\u6458\u8981\u547d\u4e2d",
    activity: "\u6d3b\u8dc3\u4fe1\u53f7",
  },
  fields: {
    language: "\u8bed\u8a00",
    status: "\u5206\u6790\u72b6\u6001",
    starredAt: "\u6807\u661f\u65f6\u95f4",
    lastActive: "\u6700\u8fd1\u6d3b\u8dc3",
    topics: "Topics",
    summary: "\u5df2\u4fdd\u5b58\u6458\u8981",
  },
};
const enTasks = resources.en.translation as Record<string, unknown>;
enTasks["tasks"] = {
  title: "Task Center",
  openCenter: "Open Task Center",
  openFailed: "Open failed tasks",
  overview: {
    running: "Running",
    pending: "Pending",
    failed: "Failed",
    completed: "Recently Completed",
  },
  activeStages: {
    idle: "Idle",
  },
  activeStage: "Active stage: {{value}}",
  filters: {
    all: "All",
    running: "Running",
    failed: "Failed",
  },
  loading: "Loading task center...",
  empty: "No task data available yet.",
  emptyTitle: "No tasks yet",
  emptyDescription: "Sync GitHub stars or run repository analysis to populate the queue.",
  repositoryFallback: "No repository",
  status: "Status",
  updatedAt: "Updated",
  lastError: "Last error",
  noError: "No error",
  statuses: {
    pending: "Pending",
    running: "Running",
    failed: "Failed",
    succeeded: "Succeeded",
    paused: "Paused",
  },
};

const zhTasks = resources["zh-CN"].translation as Record<string, unknown>;
zhTasks["tasks"] = {
  title: "任务中心",
  openCenter: "打开任务中心",
  openFailed: "打开失败任务",
  overview: {
    running: "运行中",
    pending: "待处理",
    failed: "失败",
    completed: "最近完成",
  },
  activeStages: {
    idle: "空闲",
  },
  activeStage: "当前阶段：{{value}}",
  filters: {
    all: "全部",
    running: "运行中",
    failed: "失败",
  },
  loading: "正在加载任务中心...",
  empty: "暂无任务数据。",
  emptyTitle: "暂无任务",
  emptyDescription: "同步 GitHub Star 或运行仓库分析后，后台任务会显示在这里。",
  repositoryFallback: "无仓库",
  status: "状态",
  updatedAt: "更新时间",
  lastError: "最后错误",
  noError: "无",
  statuses: {
    pending: "待处理",
    running: "运行中",
    failed: "失败",
    succeeded: "成功",
    paused: "已暂停",
  },
};
const enTasksObject = enTasks["tasks"] as Record<string, unknown>;
enTasksObject["runtimeUnavailable"] = "Task center is available in the Tauri desktop app.";
enTasksObject["task"] = "Task";
enTasksObject["type"] = "Task Type";
enTasksObject["details"] = "Details";
enTasksObject["retryFailed"] = "Retry failed tasks";
enTasksObject["clearFailed"] = "Clear failed records";

const zhTasksObject = zhTasks["tasks"] as Record<string, unknown>;
zhTasksObject["runtimeUnavailable"] = "\u4efb\u52a1\u4e2d\u5fc3\u4ec5\u5728 Tauri \u684c\u9762\u5e94\u7528\u4e2d\u53ef\u7528\u3002";
zhTasksObject["task"] = "任务";
zhTasksObject["type"] = "任务类型";
zhTasksObject["details"] = "详情";
zhTasksObject["retryFailed"] = "\u91cd\u8bd5\u5931\u8d25\u4efb\u52a1";
zhTasksObject["clearFailed"] = "\u6e05\u9664\u5931\u8d25\u8bb0\u5f55";
const enApp = resources.en.translation.app as Record<string, unknown>;
enApp["githubSyncQueuedNeedsAi"] =
  "Upserted {{repositoriesUpserted}} repositories and added {{analysisTasksEnqueued}} analysis tasks. Configure AI to run them automatically.";
enApp["queueingRepositoryAnalysis"] = "Queueing analysis for {{name}}";
enApp["repositoryAnalysisQueued"] = "Queued analysis for {{name}}";
const zhApp = resources["zh-CN"].translation.app as Record<string, unknown>;
zhApp["githubSyncQueuedNeedsAi"] =
  "\u5df2\u5199\u5165 {{repositoriesUpserted}} \u4e2a\u4ed3\u5e93\uff0c\u5e76\u52a0\u5165 {{analysisTasksEnqueued}} \u4e2a\u5f85\u5206\u6790\u4efb\u52a1\u3002\u914d\u7f6e AI \u540e\u4f1a\u81ea\u52a8\u6267\u884c\u3002";
zhApp["queueingRepositoryAnalysis"] = "\u6b63\u5728\u5c06 {{name}} \u52a0\u5165\u5206\u6790\u961f\u5217";
zhApp["repositoryAnalysisQueued"] = "\u5df2\u5c06 {{name}} \u52a0\u5165\u5206\u6790\u961f\u5217";
const enSync = resources.en.translation as Record<string, unknown>;
enSync["sync"] = {
  title: "Sync center",
  description: "Review the latest sync result and inspect prior runs.",
  requestSync: "Sync now",
  requesting: "Syncing...",
  current: {
    title: "Current run",
    badge: "Running",
  },
  latest: {
    title: "Latest run",
  },
  history: {
    title: "History",
    count: "{{count}} runs",
    empty: "No sync history yet.",
    runLabel: "History run {{id}}",
  },
  run: {
    empty: "No sync run selected.",
    stage: "Stage",
    startedAt: "Started at",
    finishedAt: "Finished at",
    changes: "Changes",
    changeCount: "{{count}} changes",
    repositories: "Repository changes",
    repositorySummary: "{{upserted}} updated, {{removed}} removed",
    error: "Error",
    noError: "No error",
    open: "In progress",
  },
  changes: {
    title: "Changes",
    empty: "No repository changes recorded.",
  },
  statuses: {
    pending: "Pending",
    running: "Running",
    succeeded: "Succeeded",
    failed: "Failed",
    interrupted: "Interrupted",
  },
  stages: {
    preparing: "Preparing",
    fetching_user: "Fetching user",
    fetching_stars: "Fetching stars",
    reconciling: "Reconciling",
    queueing_analysis: "Queueing analysis",
    completed: "Completed",
    failed: "Failed",
  },
  changeKinds: {
    starred_added: "Star added",
    starred_removed: "Star removed",
    metadata_updated: "Metadata updated",
  },
};

const zhSync = resources["zh-CN"].translation as Record<string, unknown>;
zhSync["sync"] = {
  title: "同步中心",
  description: "查看最近一次同步结果，并展开历史运行细节。",
  requestSync: "立即同步",
  requesting: "同步中...",
  current: {
    title: "当前运行",
    badge: "运行中",
  },
  latest: {
    title: "最近结果",
  },
  history: {
    title: "历史记录",
    count: "{{count}} 次运行",
    empty: "暂无同步历史。",
    runLabel: "历史运行 {{id}}",
  },
  run: {
    empty: "未选择同步记录。",
    stage: "阶段",
    startedAt: "开始时间",
    finishedAt: "结束时间",
    changes: "变更",
    changeCount: "{{count}} 项变更",
    repositories: "仓库变更",
    repositorySummary: "{{upserted}} 个更新，{{removed}} 个移除",
    error: "错误",
    noError: "无错误",
    open: "进行中",
  },
  changes: {
    title: "变更明细",
    empty: "暂无仓库变更记录。",
  },
  statuses: {
    pending: "等待中",
    running: "运行中",
    succeeded: "成功",
    failed: "失败",
    interrupted: "已中断",
  },
  stages: {
    preparing: "准备中",
    fetching_user: "获取用户",
    fetching_stars: "获取 Star",
    reconciling: "同步对账",
    queueing_analysis: "排队分析",
    completed: "已完成",
    failed: "失败",
  },
  changeKinds: {
    starred_added: "已新增 Star",
    starred_removed: "已移除 Star",
    metadata_updated: "元数据已更新",
  },
};

const enBrowseTopicFilters = (
  (resources.en.translation as Record<string, unknown>)["browse"] as Record<string, unknown>
)["filters"] as Record<string, unknown>;
enBrowseTopicFilters["topicSearch"] = "Search topics";
enBrowseTopicFilters["topicSearchPlaceholder"] = "Type to find topics";
enBrowseTopicFilters["topicMatches"] = "Matching topics";

const zhBrowseTopicFilters = (
  (resources["zh-CN"].translation as Record<string, unknown>)["browse"] as Record<string, unknown>
)["filters"] as Record<string, unknown>;
zhBrowseTopicFilters["topicSearch"] = "搜索主题";
zhBrowseTopicFilters["topicSearchPlaceholder"] = "输入后筛选主题";
zhBrowseTopicFilters["topicMatches"] = "匹配主题";

const enFinderHints = (resources.en.translation as Record<string, unknown>)["finder"] as Record<string, unknown>;
enFinderHints["fallbackExpansionUsed"] = "English query expansion improved this Chinese search.";
enFinderHints["localModelRequired"] =
  "Install a local embedding model in Settings to enable semantic retrieval. Basic retrieval stays available.";
enFinderHints["vectorIndexBlocked"] =
  "Semantic vector index is {{status}} ({{progress}}). Basic retrieval is still available.";
enFinderHints["vectorIndexStatus"] = {
  missing: "missing",
  ready: "ready",
  rebuilding: "rebuilding",
  pending: "pending",
  running: "running",
  completed: "ready",
  failed: "failed",
};
enFinderHints["aiSearchUnavailable"] = "AI search is unavailable: {{reason}}";
enFinderHints["embeddingUnavailableReason"] = {
  no_active_embedding_model: "no active embedding index is ready",
  active_model_not_installed: "the active local embedding model is not installed",
  active_index_missing: "the active vector index is missing",
  active_index_building: "the active vector index is still building",
  active_index_failed: "the active vector index failed to build",
  active_index_unavailable: "the active vector index is unavailable",
};

const zhFinderHints = (resources["zh-CN"].translation as Record<string, unknown>)["finder"] as Record<string, unknown>;
zhFinderHints["fallbackExpansionUsed"] = "英文查询扩展提升了这次中文搜索的召回效果。";
zhFinderHints["localModelRequired"] =
  "\u8bf7\u5148\u5728\u8bbe\u7f6e\u4e2d\u5b89\u88c5\u672c\u5730\u5411\u91cf\u6a21\u578b\uff0c\u4ee5\u542f\u7528\u8bed\u4e49\u68c0\u7d22\u3002\u5f53\u524d\u4ecd\u53ef\u4f7f\u7528\u57fa\u7840\u68c0\u7d22\u3002";
zhFinderHints["vectorIndexBlocked"] =
  "\u8bed\u4e49\u5411\u91cf\u7d22\u5f15\u72b6\u6001\uff1a{{status}}\uff08{{progress}}\uff09\u3002\u5f53\u524d\u4ecd\u53ef\u4f7f\u7528\u57fa\u7840\u68c0\u7d22\u3002";
zhFinderHints["vectorIndexStatus"] = {
  missing: "\u672a\u5efa\u7acb",
  ready: "\u53ef\u7528",
  rebuilding: "\u91cd\u5efa\u4e2d",
  pending: "\u7b49\u5f85\u4e2d",
  running: "\u6784\u5efa\u4e2d",
  completed: "\u53ef\u7528",
  failed: "\u5931\u8d25",
};
zhFinderHints["aiSearchUnavailable"] = "AI \u641c\u7d22\u6682\u4e0d\u53ef\u7528\uff1a{{reason}}";
zhFinderHints["embeddingUnavailableReason"] = {
  no_active_embedding_model: "\u6ca1\u6709\u5df2\u5c31\u7eea\u7684\u5f53\u524d\u5411\u91cf\u7d22\u5f15",
  active_model_not_installed: "\u5f53\u524d\u672c\u5730\u5411\u91cf\u6a21\u578b\u5c1a\u672a\u5b89\u88c5",
  active_index_missing: "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u7f3a\u5931",
  active_index_building: "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u6b63\u5728\u6784\u5efa",
  active_index_failed: "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u6784\u5efa\u5931\u8d25",
  active_index_unavailable: "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u4e0d\u53ef\u7528",
};
const enTaskOverrides = (resources.en.translation as Record<string, unknown>)["tasks"] as Record<
  string,
  unknown
>;
enTaskOverrides["title"] = "Analysis Tasks";
enTaskOverrides["openCenter"] = "Open Analysis Tasks";
enTaskOverrides["runtimeUnavailable"] = "Analysis tasks are available in the Tauri desktop app.";

const zhTaskOverrides = (
  resources["zh-CN"].translation as Record<string, unknown>
)["tasks"] as Record<string, unknown>;
zhTaskOverrides["title"] = "\u5206\u6790\u4efb\u52a1";
zhTaskOverrides["openCenter"] = "\u6253\u5f00\u5206\u6790\u4efb\u52a1";
zhTaskOverrides["runtimeUnavailable"] =
  "\u5206\u6790\u4efb\u52a1\u4ec5\u5728 Tauri \u684c\u9762\u5e94\u7528\u4e2d\u53ef\u7528\u3002";

const enSettings = resources.en.translation.settings as Record<string, unknown>;
enSettings["storageSection"] = "Local storage usage";
enSettings["storageSQLite"] = "SQLite database";
enSettings["storageVector"] = "Vector search index";
enSettings["storageTotal"] = "Total local storage";
enSettings["storageUpdated"] = "Updated {{date}}";
enSettings["accountStorageSection"] = "Account and Storage";
enSettings["accountStorageNotice"] =
  "Signing out keeps the local analysis and vector data for this account so the same account can reuse it on the next login.";
enSettings["purgeWarning"] =
  "Purging deletes the local analysis and vector data for the current account on this device.";
enSettings["signOut"] = "Sign out";
enSettings["purgeAndSignOut"] = "Purge and Sign out";
enSettings["purgeConfirmLabel"] = 'Type "{{text}}" to continue';
enSettings["signOutSuccess"] = "Signed out. Local data for this account was kept.";
enSettings["purgeSuccess"] = "Purged local data for the current account and signed out.";
enSettings["showChatApiKey"] = "Show chat API key";
enSettings["hideChatApiKey"] = "Hide chat API key";
enSettings["localEmbeddingCacheLocation"] = "Cache location";
enSettings["localEmbeddingModel"] = "Local embedding model";
enSettings["localEmbeddingOptionLabel"] = "{{label}} ({{status}})";
enSettings["localEmbeddingRecommended"] = "Recommended";
enSettings["localEmbeddingInstalled"] = "Installed";
enSettings["localEmbeddingNotInstalled"] = "Not installed";
enSettings["localEmbeddingInstallRequired"] =
  "Install this model before saving it as the active local embedding model.";
enSettings["localEmbeddingDownloadedBytes"] = "Downloaded: {{size}} / {{total}} ({{percent}}%)";
enSettings["localEmbeddingTotalUnknown"] = "Unknown";
enSettings["localEmbeddingPercentUnknown"] = "--";
enSettings["localEmbeddingDownloadSpeed"] = "Speed: {{speed}}/s";
enSettings["localEmbeddingSpeedPending"] = "Calculating";
enSettings["localEmbeddingSelected"] = "Selected";
enSettings["localEmbeddingSelect"] = "Select";
enSettings["installLocalEmbeddingModel"] = "Install";
enSettings["installingLocalEmbeddingModel"] = "Installing...";
enSettings["deleteLocalEmbeddingModel"] = "Delete";
enSettings["activeEmbeddingModel"] = "Active search index";
enSettings["vectorIndexBuilding"] = "Building vector index: {{indexed}} / {{total}}";
enSettings["vectorIndexReady"] = "Vector index ready: {{indexed}} / {{total}}";
enSettings["vectorIndexMissing"] = "Vector index has not been built for the selected model.";
enSettings["vectorIndexFailed"] = "Vector index build failed. {{error}}";
enSettings["embeddingIndexStatusTitle"] = "Embedding index status";
enSettings["selectedEmbeddingModel"] = "Selected embedding model";
enSettings["actualSearchModel"] = "Actual search model";
enSettings["selectedModelIndex"] = "Selected model index";
enSettings["currentSearchIndex"] = "Current search index: {{model}}";
enSettings["selectedIndexBuilding"] = "Building selected index: {{indexed}} / {{total}}";
enSettings["selectedIndexReady"] = "Selected index ready: {{indexed}} / {{total}}";
enSettings["selectedIndexMissing"] = "Selected model index has not been built.";
enSettings["openActivityCenter"] = "Open activity center";

const zhSettings = resources["zh-CN"].translation.settings as Record<string, unknown>;
zhSettings["storageSection"] = "\u672c\u5730\u5b58\u50a8\u5360\u7528";
zhSettings["storageSQLite"] = "SQLite \u6570\u636e\u5e93";
zhSettings["storageVector"] = "\u5411\u91cf\u68c0\u7d22\u7d22\u5f15";
zhSettings["storageTotal"] = "\u672c\u5730\u603b\u5b58\u50a8";
zhSettings["storageUpdated"] = "\u66f4\u65b0\u4e8e {{date}}";
zhSettings["accountStorageSection"] = "\u8d26\u53f7\u4e0e\u5b58\u50a8";
zhSettings["accountStorageNotice"] =
  "\u9000\u51fa\u767b\u5f55\u4e0d\u4f1a\u5220\u9664\u5f53\u524d\u8d26\u53f7\u7684\u672c\u5730\u5206\u6790\u4e0e\u5411\u91cf\u6570\u636e\uff0c\u540c\u4e00\u8d26\u53f7\u4e0b\u6b21\u767b\u5f55\u65f6\u53ef\u76f4\u63a5\u590d\u7528\u3002";
zhSettings["purgeWarning"] =
  "\u6e05\u7406\u4f1a\u5220\u9664\u5f53\u524d\u8d26\u53f7\u5728\u672c\u673a\u7684\u672c\u5730\u5206\u6790\u4e0e\u5411\u91cf\u6570\u636e\u3002";
zhSettings["signOut"] = "\u9000\u51fa\u767b\u5f55";
zhSettings["purgeAndSignOut"] = "\u6e05\u7406\u5e76\u9000\u51fa";
zhSettings["purgeConfirmLabel"] = '\u8f93\u5165\u201c{{text}}\u201d\u4ee5\u7ee7\u7eed';
zhSettings["signOutSuccess"] =
  "\u5df2\u9000\u51fa\u767b\u5f55\uff0c\u5f53\u524d\u8d26\u53f7\u7684\u672c\u5730\u6570\u636e\u5df2\u4fdd\u7559\u3002";
zhSettings["purgeSuccess"] =
  "\u5df2\u6e05\u7406\u5f53\u524d\u8d26\u53f7\u7684\u672c\u5730\u6570\u636e\u5e76\u9000\u51fa\u767b\u5f55\u3002";
zhSettings["showChatApiKey"] = "\u663e\u793a\u5bf9\u8bdd API Key";
zhSettings["hideChatApiKey"] = "\u9690\u85cf\u5bf9\u8bdd API Key";
zhSettings["localEmbeddingCacheLocation"] = "\u7f13\u5b58\u4f4d\u7f6e";
zhSettings["localEmbeddingModel"] = "\u672c\u5730\u5411\u91cf\u6a21\u578b";
zhSettings["localEmbeddingOptionLabel"] = "{{label}}\uff08{{status}}\uff09";
zhSettings["localEmbeddingRecommended"] = "\u63a8\u8350";
zhSettings["localEmbeddingInstalled"] = "\u5df2\u5b89\u88c5";
zhSettings["localEmbeddingNotInstalled"] = "\u672a\u5b89\u88c5";
zhSettings["localEmbeddingInstallRequired"] =
  "\u8bf7\u5148\u5b89\u88c5\u8be5\u6a21\u578b\uff0c\u518d\u5c06\u5b83\u4fdd\u5b58\u4e3a\u5f53\u524d\u672c\u5730\u5411\u91cf\u6a21\u578b\u3002";
zhSettings["localEmbeddingDownloadedBytes"] =
  "\u5df2\u4e0b\u8f7d\uff1a{{size}} / {{total}}\uff08{{percent}}%\uff09";
zhSettings["localEmbeddingTotalUnknown"] = "\u672a\u77e5";
zhSettings["localEmbeddingPercentUnknown"] = "--";
zhSettings["localEmbeddingDownloadSpeed"] = "\u901f\u5ea6\uff1a{{speed}}/s";
zhSettings["localEmbeddingSpeedPending"] = "\u8ba1\u7b97\u4e2d";
zhSettings["localEmbeddingSelected"] = "\u5df2\u9009\u62e9";
zhSettings["localEmbeddingSelect"] = "\u9009\u62e9";
zhSettings["installLocalEmbeddingModel"] = "\u5b89\u88c5";
zhSettings["installingLocalEmbeddingModel"] = "\u5b89\u88c5\u4e2d...";
zhSettings["deleteLocalEmbeddingModel"] = "\u5220\u9664";
zhSettings["activeEmbeddingModel"] = "\u5f53\u524d\u641c\u7d22\u7d22\u5f15";
zhSettings["vectorIndexBuilding"] =
  "\u6b63\u5728\u6784\u5efa\u5411\u91cf\u7d22\u5f15\uff1a{{indexed}} / {{total}}";
zhSettings["vectorIndexReady"] =
  "\u5411\u91cf\u7d22\u5f15\u5df2\u5c31\u7eea\uff1a{{indexed}} / {{total}}";
zhSettings["vectorIndexMissing"] =
  "\u5f53\u524d\u9009\u62e9\u7684\u6a21\u578b\u5c1a\u672a\u6784\u5efa\u5411\u91cf\u7d22\u5f15\u3002";
zhSettings["vectorIndexFailed"] =
  "\u5411\u91cf\u7d22\u5f15\u6784\u5efa\u5931\u8d25\u3002{{error}}";
zhSettings["embeddingIndexStatusTitle"] = "\u5411\u91cf\u7d22\u5f15\u72b6\u6001";
zhSettings["selectedEmbeddingModel"] = "\u5f53\u524d\u9009\u62e9\u6a21\u578b";
zhSettings["actualSearchModel"] = "\u5b9e\u9645\u641c\u7d22\u6a21\u578b";
zhSettings["selectedModelIndex"] = "\u5df2\u9009\u6a21\u578b\u7d22\u5f15";
zhSettings["currentSearchIndex"] = "\u5f53\u524d\u641c\u7d22\u7d22\u5f15\uff1a{{model}}";
zhSettings["selectedIndexBuilding"] =
  "\u6b63\u5728\u6784\u5efa\u5df2\u9009\u6a21\u578b\u7d22\u5f15\uff1a{{indexed}} / {{total}}";
zhSettings["selectedIndexReady"] =
  "\u5df2\u9009\u6a21\u578b\u7d22\u5f15\u5df2\u5c31\u7eea\uff1a{{indexed}} / {{total}}";
zhSettings["selectedIndexMissing"] =
  "\u5df2\u9009\u6a21\u578b\u5c1a\u672a\u6784\u5efa\u7d22\u5f15\u3002";
zhSettings["openActivityCenter"] = "\u6253\u5f00\u6d3b\u52a8\u4e2d\u5fc3";

const enBrowseFilterOverrides = (
  (resources.en.translation as Record<string, unknown>)["browse"] as Record<string, unknown>
)["filters"] as Record<string, unknown>;
enBrowseFilterOverrides["suggestedTopics"] = "Suggested topics";
enBrowseFilterOverrides["recommendedFilters"] = "Recommended filters";
enBrowseFilterOverrides["helpfulMatches"] = "Helpful matches";
enBrowseFilterOverrides["topicSearchPlaceholder"] = "Type in English or Chinese to find topics";

const zhBrowseFilterOverrides = (
  (resources["zh-CN"].translation as Record<string, unknown>)["browse"] as Record<string, unknown>
)["filters"] as Record<string, unknown>;
zhBrowseFilterOverrides["suggestedTopics"] = "\u5efa\u8bae\u4e3b\u9898";
zhBrowseFilterOverrides["recommendedFilters"] = "\u63a8\u8350\u7b5b\u9009";
zhBrowseFilterOverrides["helpfulMatches"] = "\u8f85\u52a9\u5339\u914d";
zhBrowseFilterOverrides["topicSearchPlaceholder"] =
  "\u8f93\u5165\u82f1\u6587\u6216\u4e2d\u6587\u67e5\u627e topic";

const enBrowseOverrides = (resources.en.translation as Record<string, unknown>)["browse"] as Record<
  string,
  unknown
>;
enBrowseOverrides["topicIntents"] = {
  desktopApps: "Desktop apps",
  uiComponents: "UI and components",
};

const zhBrowseOverrides = (
  resources["zh-CN"].translation as Record<string, unknown>
)["browse"] as Record<string, unknown>;
zhBrowseOverrides["topicIntents"] = {
  desktopApps: "\u684c\u9762\u5e94\u7528",
  uiComponents: "UI \u4e0e\u7ec4\u4ef6",
};

const enSyncOverrides = (resources.en.translation as Record<string, unknown>)["sync"] as Record<
  string,
  unknown
>;
enSyncOverrides["navTitle"] = "Sync Tasks";

const zhSyncOverrides = (
  resources["zh-CN"].translation as Record<string, unknown>
)["sync"] as Record<string, unknown>;
zhSyncOverrides["navTitle"] = "\u540c\u6b65\u4efb\u52a1";

const enActivity = ((resources.en.translation as Record<string, unknown>)["activity"] =
  {}) as Record<string, unknown>;
enActivity["open"] = "Open background activity";
enActivity["idle"] = "No background activity";
enActivity["none"] = "Idle";
enActivity["activeCount"] = "{{count}} active";
enActivity["failedCount"] = "{{count}} failed";
enActivity["drawerTitle"] = "Background activity";
enActivity["close"] = "Close background activity";
enActivity["loading"] = "Loading activity";
enActivity["empty"] = "No background work is running.";
enActivity["updated"] = "Updated {{timestamp}}";
enActivity["status"] = {
  idle: "Idle",
  pending: "Pending",
  running: "Running",
  waiting: "Waiting",
  succeeded: "Completed",
  completed: "Completed",
  failed: "Failed",
};
enActivity["kind"] = {
  sync: "Sync",
  sync_stars: "Sync",
  analysis: "Analysis",
  repository_analysis: "Analysis",
  embedding_index: "Vector index",
  model_download: "Model download",
};
enActivity["embedding"] = {
  title: "Embedding search",
  current: "Current search index: {{model}}",
  switching: "Building selected index: {{model}}",
};

const zhActivity = ((resources["zh-CN"].translation as Record<string, unknown>)["activity"] =
  {}) as Record<string, unknown>;
zhActivity["open"] = "\u6253\u5f00\u540e\u53f0\u6d3b\u52a8";
zhActivity["idle"] = "\u6682\u65e0\u540e\u53f0\u6d3b\u52a8";
zhActivity["none"] = "\u7a7a\u95f2";
zhActivity["activeCount"] = "{{count}} \u4e2a\u6d3b\u52a8";
zhActivity["failedCount"] = "{{count}} \u4e2a\u5931\u8d25";
zhActivity["drawerTitle"] = "\u540e\u53f0\u6d3b\u52a8";
zhActivity["close"] = "\u5173\u95ed\u540e\u53f0\u6d3b\u52a8";
zhActivity["loading"] = "\u6b63\u5728\u52a0\u8f7d\u6d3b\u52a8";
zhActivity["empty"] =
  "\u5f53\u524d\u6ca1\u6709\u6b63\u5728\u8fd0\u884c\u7684\u540e\u53f0\u4efb\u52a1\u3002";
zhActivity["updated"] = "\u66f4\u65b0\u4e8e {{timestamp}}";
zhActivity["status"] = {
  idle: "\u7a7a\u95f2",
  pending: "\u7b49\u5f85",
  running: "\u8fd0\u884c\u4e2d",
  waiting: "\u7b49\u5f85\u4f9d\u8d56",
  succeeded: "\u5b8c\u6210",
  completed: "\u5b8c\u6210",
  failed: "\u5931\u8d25",
};
zhActivity["kind"] = {
  sync: "\u540c\u6b65",
  sync_stars: "\u540c\u6b65",
  analysis: "\u5206\u6790",
  repository_analysis: "\u5206\u6790",
  embedding_index: "\u5411\u91cf\u7d22\u5f15",
  model_download: "\u6a21\u578b\u4e0b\u8f7d",
};
zhActivity["embedding"] = {
  title: "\u5411\u91cf\u641c\u7d22",
  current: "\u5f53\u524d\u641c\u7d22\u7d22\u5f15\uff1a{{model}}",
  switching: "\u6b63\u5728\u6784\u5efa\u5df2\u9009\u7d22\u5f15\uff1a{{model}}",
};

const enJobs = ((resources.en.translation as Record<string, unknown>)["jobs"] =
  {}) as Record<string, unknown>;
enJobs["title"] = "Background Jobs";
enJobs["openCenter"] = "Open Background Jobs";
enJobs["openFailed"] = "Open failed background jobs";
enJobs["overview"] = {
  running: "Running",
  failed: "Failed",
  completed: "Recent Completed",
};
enJobs["filters"] = {
  all: "All",
  running: "Running",
  failed: "Failed",
};
enJobs["job"] = "Job";
enJobs["kind"] = "Type";
enJobs["status"] = "Status";
enJobs["message"] = "Message";
enJobs["progress"] = "Progress";
enJobs["updatedAt"] = "Updated";
enJobs["error"] = "Error";
enJobs["noMessage"] = "No message";
enJobs["noProgress"] = "No progress";
enJobs["noError"] = "No error";
enJobs["loading"] = "Loading background jobs...";
enJobs["emptyTitle"] = "No background jobs";
enJobs["emptyDescription"] = "Background work will appear here when sync, analysis, downloads, or indexing starts.";

const zhJobs = ((resources["zh-CN"].translation as Record<string, unknown>)["jobs"] =
  {}) as Record<string, unknown>;
zhJobs["title"] = "\u540e\u53f0\u4efb\u52a1";
zhJobs["openCenter"] = "\u6253\u5f00\u540e\u53f0\u4efb\u52a1";
zhJobs["openFailed"] = "\u6253\u5f00\u5931\u8d25\u540e\u53f0\u4efb\u52a1";
zhJobs["overview"] = {
  running: "\u8fd0\u884c\u4e2d",
  failed: "\u5931\u8d25",
  completed: "\u6700\u8fd1\u5b8c\u6210",
};
zhJobs["filters"] = {
  all: "\u5168\u90e8",
  running: "\u8fd0\u884c\u4e2d",
  failed: "\u5931\u8d25",
};
zhJobs["job"] = "\u4efb\u52a1";
zhJobs["kind"] = "\u7c7b\u578b";
zhJobs["status"] = "\u72b6\u6001";
zhJobs["message"] = "\u6d88\u606f";
zhJobs["progress"] = "\u8fdb\u5ea6";
zhJobs["updatedAt"] = "\u66f4\u65b0\u65f6\u95f4";
zhJobs["error"] = "\u9519\u8bef";
zhJobs["noMessage"] = "\u65e0\u6d88\u606f";
zhJobs["noProgress"] = "\u65e0\u8fdb\u5ea6";
zhJobs["noError"] = "\u65e0\u9519\u8bef";
zhJobs["loading"] = "\u6b63\u5728\u52a0\u8f7d\u540e\u53f0\u4efb\u52a1...";
zhJobs["emptyTitle"] = "\u6682\u65e0\u540e\u53f0\u4efb\u52a1";
zhJobs["emptyDescription"] =
  "\u540c\u6b65\u3001\u5206\u6790\u3001\u4e0b\u8f7d\u6216\u7d22\u5f15\u5f00\u59cb\u540e\u4f1a\u663e\u793a\u5728\u8fd9\u91cc\u3002";
