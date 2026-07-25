export const resources = {
  "en": {
    "translation": {
      "app": {
        "title": "StarTools",
        "subtitle": "GitHub Repository Browser + AI Search",
        "homeShellReady": "Home shell ready",
        "homeShellStatus": "Open settings when you need to edit providers or run maintenance actions.",
        "githubConnected": "GitHub is connected",
        "connectGithubPrompt": "Connect GitHub to start syncing stars",
        "failedToLoadSettings": "Failed to load local settings",
        "githubDesktopOnly": "GitHub sign-in is only available in the Tauri desktop app.",
        "syncDesktopOnly": "This action is only available in the Tauri desktop app.",
        "waitingForGithubSignIn": "Waiting for GitHub sign-in",
        "openingGithubBrowser": "A browser window will open for GitHub authorization.",
        "githubStarsSynced": "GitHub stars synced for {{login}}",
        "githubSyncSummary": "Synced {{starredSeen}} starred repositories across {{pagesFetched}} pages.",
        "githubSignInFailed": "GitHub sign-in failed",
        "githubDisconnected": "GitHub disconnected",
        "syncingGithubStars": "Syncing GitHub stars",
        "githubSyncComplete": "GitHub star sync complete",
        "githubSyncQueued": "Upserted {{repositoriesUpserted}} repositories and queued {{analysisTasksEnqueued}} analysis jobs.",
        "githubSyncQueuedNeedsAi": "Upserted {{repositoriesUpserted}} repositories and added {{analysisTasksEnqueued}} analysis jobs. Configure AI to run them automatically.",
        "githubSyncFailed": "GitHub star sync failed",
        "savingAiSettings": "Saving AI settings",
        "aiSettingsSaved": "AI settings saved",
        "testingChatConnection": "Testing chat connection",
        "chatConnectionSucceeded": "Chat connection succeeded for {{provider}} / {{model}}",
        "chatConnectionFailed": "Chat connection failed",
        "analyzingRepository": "Analyzing {{name}}",
        "queueingRepositoryAnalysis": "Queueing analysis for {{name}}",
        "repositoryAnalysisComplete": "Analyzed {{name}}",
        "repositoryAnalysisQueued": "Queued analysis for {{name}}",
        "noRepositoriesToAnalyze": "No unanalyzed starred repositories.",
        "repositoryAnalysisFailed": "Repository analysis failed",
        "githubConnectedReady": "GitHub connected. Use Sync after checking your settings.",
        "configureAiBeforeSync": "GitHub connected. Configure AI before syncing or analyzing repositories.",
        "retryFailedJobsStatus": "Requeued {{count}} failed jobs.",
        "retrySelectedJobsStatus": "Requeued {{count}} selected jobs.",
        "signedOut": "Signed out",
        "purgedAndSignedOut": "Purged local data for the current account and signed out."
      },
      "home": {
        "statusLabel": "Status",
        "topBar": {
          "githubConnected": "Signed in as {{login}}",
          "githubConfigured": "GitHub is connected",
          "githubDisconnected": "GitHub not connected",
          "lastSynced": "Last synced {{date}}",
          "neverSynced": "No sync has run yet",
          "settings": "Settings",
          "localeZhCn": "\u7b80\u4f53\u4e2d\u6587",
          "localeEn": "English"
        },
        "workspace": {
          "label": "Workspace",
          "github": "GitHub: {{value}}",
          "githubConnected": "Connected",
          "githubDisconnected": "Not connected",
          "lastSynced": "Last synced {{date}}",
          "neverSynced": "No sync has run yet",
          "stars": "Stars",
          "tokens": "Tokens",
          "cost": "Cost",
          "failures": "Failures"
        },
        "mode": {
          "ai": "AI Search",
          "browse": "Browse"
        },
        "ai": {
          "title": "AI search is coming next.",
          "description": "This shell keeps the home screen ready for the guided finder flow.",
          "note": "GitHub sync, model settings, and test actions stay available while the finder panel lands in the next task."
        },
        "browse": {
          "title": "Repository browser is coming next.",
          "description": "Browse mode will plug in the repository list and detail flow in the next tasks.",
          "note": "This shell already exposes the shared contracts, account summary, and localized navigation state."
        }
      },
      "locale": {
        "zhCn": "\u7b80\u4e2d",
        "en": "English"
      },
      "search": {
        "ariaLabel": "Semantic search query",
        "placeholder": "Search your stars semantically",
        "submit": "Search",
        "hint": "Semantic search execution will be available in Task 13.",
        "panelTitle": "Semantic Search",
        "panelDescription": "The query field is available for layout review. Search execution arrives in Task 13.",
        "empty": "No semantic search results yet.",
        "entityType": {
          "repository": "Repository",
          "collection": "Collection"
        },
        "matchSource": {
          "repoAnalysisSummary": "AI analysis",
          "repoReadmeSummary": "README summary",
          "collectionSummary": "Collection summary"
        }
      },
      "finder": {
        "runtimeUnavailable": "AI search is available in the Tauri desktop app.",
        "searchMode": {
          "basic": "Basic retrieval mode",
          "basicDescription": "Searching local repository metadata only.",
          "semantic": "Semantic retrieval mode",
          "semanticDescription": "Using local metadata and semantic retrieval together.",
          "currentModel": "Current search model: {{model}}"
        },
        "query": {
          "label": "Describe the project you forgot",
          "placeholder": "Example: a maintained Rust desktop framework with good docs.",
          "submit": "Find project",
          "loading": "Searching..."
        },
        "validation": {
          "queryRequired": "Enter a query before searching."
        },
        "empty": {
          "noStarsTitle": "Sync GitHub stars first",
          "noStarsDescription": "AI Search searches the repositories already synced to this machine."
        },
        "results": {
          "totalLabel": "Candidates",
          "total": "{{count}} matches",
          "listLabel": "AI search candidates",
          "loading": "Finding matching projects...",
          "emptyTitle": "No matching projects found",
          "emptyDescription": "Try rewriting the description with a use case or technology clue.",
          "rewriteHintUseCase": "Describe what the project helped you do.",
          "rewriteHintStack": "Mention the language, framework, or runtime you remember.",
          "rewriteHintKeyword": "Mention a README keyword, topic, or feature you remember."
        },
        "candidate": {
          "score": "Score {{score}}",
          "open": "Open repository details"
        },
        "evidence": {
          "title": "Why this matches",
          "selectedLabel": "Selected candidate",
          "groups": {
            "semantic": "Semantic match",
            "metadata": "Name or description match",
            "topic": "Topic match",
            "summary": "Summary match",
            "activity": "Activity signal"
          },
          "fields": {
            "language": "Language",
            "status": "Analysis status",
            "starredAt": "Starred",
            "lastActive": "Last active",
            "topics": "Topics",
            "summary": "Saved summary"
          }
        },
        "fallbackExpansionUsed": "English query expansion improved this Chinese search.",
        "localModelRequired": "Install a local embedding model in Settings to enable semantic retrieval. Basic retrieval stays available.",
        "vectorIndexBlocked": "Semantic vector index is {{status}} ({{progress}}). Basic retrieval is still available.",
        "vectorIndexStatus": {
          "missing": "missing",
          "ready": "ready",
          "rebuilding": "rebuilding",
          "pending": "pending",
          "running": "running",
          "completed": "ready",
          "failed": "failed"
        },
        "aiSearchUnavailable": "AI search is unavailable: {{reason}}",
        "embeddingUnavailableReason": {
          "no_active_embedding_model": "no active embedding index is ready",
          "active_model_not_installed": "the active local embedding model is not installed",
          "active_index_missing": "the active vector index is missing",
          "active_index_building": "the active vector index is still building",
          "active_index_failed": "the active vector index failed to build",
          "active_index_unavailable": "the active vector index is unavailable"
        }
      },
      "detail": {
        "runtimeUnavailable": "Repository detail is available in the Tauri desktop app.",
        "loading": "Loading repository detail...",
        "emptyTitle": "No repository selected",
        "emptyDescription": "Return to results and choose a repository.",
        "actions": {
          "back": "Back to results",
          "openGithub": "Open GitHub",
          "openHomepage": "Open homepage",
          "analyze": "Analyze repository",
          "analyzing": "Analyzing..."
        },
        "basics": {
          "title": "Repository basics",
          "name": "Name",
          "owner": "Owner",
          "language": "Language",
          "license": "License",
          "visibility": "Visibility",
          "defaultBranch": "Default branch",
          "status": "Status",
          "active": "Active",
          "topics": "Topics"
        },
        "analysis": {
          "title": "AI analysis",
          "status": "Analysis status",
          "quality": "Quality score",
          "activity": "Activity score",
          "risk": "Risk level",
          "lastAnalyzed": "Last analyzed",
          "noSummary": "No AI summary yet."
        },
        "github": {
          "title": "GitHub metadata",
          "stars": "Stars",
          "forks": "Forks",
          "openIssues": "Open issues",
          "watchers": "Watchers",
          "githubId": "GitHub ID",
          "size": "Size",
          "createdAt": "Created",
          "updatedAt": "Updated",
          "pushedAt": "Last pushed",
          "starredAt": "Starred",
          "issues": "Issues",
          "discussions": "Discussions",
          "wiki": "Wiki",
          "pages": "Pages"
        },
        "boolean": {
          "yes": "Yes",
          "no": "No"
        }
      },
      "browse": {
        "query": {
          "label": "Search repositories",
          "placeholder": "Filter by name, description, topic, or language"
        },
        "filters": {
          "analysisStatus": "Analysis status",
          "languages": "Languages",
          "topics": "Topics",
          "starredFrom": "Starred from",
          "starredTo": "Starred to",
          "pushedAfter": "Active since",
          "archivedOnly": "Archived only",
          "noLanguages": "No languages available",
          "noTopics": "No topics available",
          "topicSearch": "Search topics",
          "topicSearchPlaceholder": "Type in English or Chinese to find topics",
          "topicMatches": "Matching topics",
          "suggestedTopics": "Suggested topics",
          "recommendedFilters": "Recommended filters",
          "helpfulMatches": "Helpful matches"
        },
        "activeFilters": {
          "label": "Active filters",
          "query": "Query: {{value}}",
          "analysis": "Analysis: {{value}}",
          "language": "Language: {{value}}",
          "topic": "Topic: {{value}}",
          "intent": "Intent: {{value}}",
          "starredFrom": "Starred from: {{value}}",
          "starredTo": "Starred to: {{value}}",
          "pushedAfter": "Active since: {{value}}",
          "archived": "Archived",
          "removeQuery": "Remove query",
          "removeAnalysis": "Remove analysis status",
          "removeLanguage": "Remove language {{value}}",
          "removeTopic": "Remove topic {{value}}",
          "removeIntent": "Remove intent {{value}}",
          "removeStarredFrom": "Remove starred from filter",
          "removeStarredTo": "Remove starred to filter",
          "removePushedAfter": "Remove active since filter",
          "removeArchived": "Remove archived filter",
          "clearAll": "Clear all"
        },
        "results": {
          "totalLabel": "Repositories",
          "total": "{{count}} total",
          "sort": "Sort repositories",
          "tableView": "Table",
          "cardView": "Cards",
          "tableLabel": "Repository results",
          "cardsLabel": "Repository cards",
          "loading": "Loading repositories...",
          "emptyTitle": "No repositories match these filters",
          "emptyDescription": "Adjust the search or remove filters to browse more repositories."
        },
        "columns": {
          "repository": "Repository",
          "description": "Description",
          "language": "Language",
          "topics": "Topics",
          "starredAt": "Starred at",
          "lastActive": "Last active",
          "analysis": "Analysis",
          "quality": "Quality",
          "risk": "Risk"
        },
        "analysisStatus": {
          "all": "All",
          "ready": "Ready",
          "pending": "Pending"
        },
        "sort": {
          "default": "Default",
          "recentlyStarred": "Recently starred",
          "recentlyActive": "Recently active",
          "starCount": "Stars",
          "name": "Name",
          "aiQuality": "AI quality",
          "aiRisk": "AI risk"
        },
        "repository": {
          "archived": "Archived",
          "noDescription": "No description",
          "unknown": "Unknown",
          "none": "None",
          "moreTopics": "+{{count}} more"
        },
        "openPending": "Repository {{id}} selected. Detail page arrives in Task 7.",
        "topicIntents": {
          "desktopApps": "Desktop apps",
          "uiComponents": "UI and components"
        }
      },
      "progress": {
        "stage": "Stage",
        "starredRepos": "Starred repos",
        "tokens": "Tokens",
        "estimatedCost": "Estimated cost",
        "failures": "Failures"
      },
      "collections": {
        "generatingTitle": "Generating AI collections",
        "generatingDescription": "StarTools is syncing repositories and preparing AI-generated knowledge groups.",
        "emptyTitle": "No AI collections yet",
        "emptyDescription": "Nothing generated yet. Run repository analysis to create your first group.",
        "title": "AI Collections",
        "readyDescription": "Generated from your starred repositories.",
        "updatingDescription": "Collections will update as analysis continues.",
        "repositoryCount": "{{count}} repos",
        "updatedAt": "Updated {{date}}",
        "coreTechnologies": "Core technologies",
        "bestFor": "Best for",
        "risk": "Risk"
      },
      "settings": {
        "title": "Settings",
        "backToHome": "Back to home",
        "language": "Language",
        "localCredentialsNotice": "Credentials are stored locally on this machine and are not uploaded to an application backend.",
        "github": "GitHub",
        "configured": "Configured",
        "notConfigured": "Not configured",
        "aiSection": "AI",
        "chatProvider": "Chat provider",
        "chatModel": "Chat model",
        "openAiCompatible": "OpenAI-compatible API",
        "ollama": "Ollama",
        "anthropic": "Anthropic",
        "chatBaseUrl": "Chat base URL",
        "chatApiKey": "Chat API key",
        "chatApiKeyConfigured": "Chat API key configured",
        "chatApiKeyNotConfigured": "Chat API key not configured",
        "showChatApiKey": "Show chat API key",
        "hideChatApiKey": "Hide chat API key",
        "chatModelName": "Chat model",
        "embeddingSection": "Semantic Search",
        "embeddingProvider": "Embedding provider",
        "localEmbeddingProvider": "Local model",
        "embeddingLocalNotice": "First use downloads the model and caches it locally. No cloud embedding API, base URL, or embedding API key is required.",
        "embeddingBaseUrl": "Embedding base URL",
        "embeddingApiKey": "Embedding API key",
        "embeddingApiKeyConfigured": "Embedding API key configured",
        "embeddingApiKeyNotConfigured": "Embedding API key not configured",
        "embeddingModelName": "Embedding model",
        "embeddingModel": "Embedding model",
        "embeddingDeferredNotice": "Embedding is saved now and used later for search indexing.",
        "inputPrice": "Input price / 1M tokens",
        "outputPrice": "Output price / 1M tokens",
        "priceValidationError": "Enter a non-negative number.",
        "connectGitHub": "Connect GitHub",
        "reconnectGitHub": "Reconnect GitHub",
        "switchGitHubAccount": "Switch account",
        "disconnectGitHub": "Disconnect GitHub",
        "waitingForBrowser": "Waiting for browser...",
        "syncStars": "Sync Stars",
        "syncing": "Syncing...",
        "saveAiSettings": "Save AI Settings",
        "savingAiSettings": "Saving...",
        "testChatConnection": "Test Chat Connection",
        "testingChatConnection": "Testing...",
        "storageSection": "Local storage usage",
        "storageSQLite": "SQLite database",
        "storageVector": "Vector search index",
        "storageTotal": "Total local storage",
        "storageUpdated": "Updated {{date}}",
        "accountStorageSection": "Account and Storage",
        "accountStorageNotice": "Signing out keeps the local analysis and vector data for this account so the same account can reuse it on the next login.",
        "purgeWarning": "Purging deletes the local analysis and vector data for the current account on this device.",
        "signOut": "Sign out",
        "purgeAndSignOut": "Purge and Sign out",
        "purgingAndSigningOut": "Purging...",
        "purgeConfirmWord": "CONFIRM",
        "purgeConfirmLabel": "Type \"{{text}}\" to continue",
        "purgeConfirmMismatch": "Confirmation text does not match.",
        "signOutSuccess": "Signed out. Local data for this account was kept.",
        "purgeSuccess": "Purged local data for the current account and signed out.",
        "localEmbeddingCacheLocation": "Cache location",
        "localEmbeddingModel": "Local embedding model",
        "localEmbeddingOptionLabel": "{{label}} ({{status}})",
        "localEmbeddingRecommended": "Recommended",
        "localEmbeddingInstalled": "Installed",
        "localEmbeddingNotInstalled": "Not installed",
        "localEmbeddingInstallRequired": "Install this model before saving it as the active local embedding model.",
        "localEmbeddingDownloadedBytes": "Downloaded: {{size}} / {{total}} ({{percent}}%)",
        "localEmbeddingTotalUnknown": "Unknown",
        "localEmbeddingPercentUnknown": "--",
        "localEmbeddingDownloadSpeed": "Speed: {{speed}}/s",
        "localEmbeddingSpeedPending": "Calculating",
        "localEmbeddingSelected": "Selected",
        "localEmbeddingSelect": "Select",
        "installLocalEmbeddingModel": "Install",
        "installingLocalEmbeddingModel": "Installing...",
        "deleteLocalEmbeddingModel": "Delete",
        "deletingLocalEmbeddingModel": "Deleting...",
        "activeEmbeddingModel": "Active search index",
        "vectorIndexBuilding": "Building vector index: {{indexed}} / {{total}}",
        "vectorIndexReady": "Vector index ready: {{indexed}} / {{total}}",
        "vectorIndexMissing": "Vector index has not been built for the selected model.",
        "vectorIndexFailed": "Vector index build failed. {{error}}",
        "embeddingIndexStatusTitle": "Embedding index status",
        "selectedEmbeddingModel": "Selected embedding model",
        "actualSearchModel": "Actual search model",
        "selectedModelIndex": "Selected model index",
        "currentSearchIndex": "Current search index: {{model}}",
        "selectedIndexBuilding": "Building selected index: {{indexed}} / {{total}}",
        "selectedIndexReady": "Selected index ready: {{indexed}} / {{total}}",
        "selectedIndexMissing": "Selected model index has not been built.",
        "openActivityCenter": "Open activity center"
      },
      "tasks": {
        "title": "Background Jobs",
        "openCenter": "Open Background Jobs",
        "openFailed": "Open failed jobs",
        "overview": {
          "running": "Running",
          "pending": "Pending",
          "failed": "Failed",
          "completed": "Recently Completed"
        },
        "activeStages": {
          "idle": "Idle"
        },
        "activeStage": "Active stage: {{value}}",
        "filters": {
          "all": "All",
          "running": "Running",
          "failed": "Failed"
        },
        "loading": "Loading background jobs...",
        "empty": "No job data available yet.",
        "emptyTitle": "No jobs yet",
        "emptyDescription": "Sync GitHub stars or run repository analysis to create background jobs.",
        "repositoryFallback": "No repository",
        "status": "Status",
        "updatedAt": "Updated",
        "lastError": "Last error",
        "noError": "No error",
        "statuses": {
          "pending": "Pending",
          "running": "Running",
          "failed": "Failed",
          "succeeded": "Succeeded",
          "paused": "Paused"
        },
        "runtimeUnavailable": "Background jobs are available in the Tauri desktop app.",
        "task": "Job",
        "type": "Job Type",
        "details": "Details",
        "retryFailed": "Retry failed jobs",
        "clearFailed": "Clear failed records"
      },
      "sync": {
        "title": "Sync center",
        "description": "Review the latest sync result and inspect prior runs.",
        "requestSync": "Sync now",
        "requesting": "Syncing...",
        "current": {
          "title": "Current run",
          "badge": "Running"
        },
        "latest": {
          "title": "Latest run"
        },
        "history": {
          "title": "History",
          "count": "{{count}} runs",
          "empty": "No sync history yet.",
          "runLabel": "History run {{id}}"
        },
        "run": {
          "empty": "No sync run selected.",
          "stage": "Stage",
          "startedAt": "Started at",
          "finishedAt": "Finished at",
          "changes": "Changes",
          "changeCount": "{{count}} changes",
          "repositories": "Repository changes",
          "repositorySummary": "{{upserted}} updated, {{removed}} removed",
          "error": "Error",
          "noError": "No error",
          "open": "In progress"
        },
        "changes": {
          "title": "Changes",
          "empty": "No repository changes recorded."
        },
        "statuses": {
          "pending": "Pending",
          "running": "Running",
          "succeeded": "Succeeded",
          "failed": "Failed",
          "interrupted": "Interrupted"
        },
        "stages": {
          "preparing": "Preparing",
          "fetching_user": "Fetching user",
          "fetching_stars": "Fetching stars",
          "reconciling": "Reconciling",
          "queueing_analysis": "Queueing analysis",
          "completed": "Completed",
          "failed": "Failed"
        },
        "changeKinds": {
          "starred_added": "Star added",
          "starred_removed": "Star removed",
          "metadata_updated": "Metadata updated"
        },
        "navTitle": "Sync Jobs"
      },
      "login": {
        "title": "Sign in with GitHub",
        "description": "Connect your GitHub account before opening the StarTools workspace.",
        "continueWithGitHub": "Continue with GitHub",
        "waitingForBrowser": "Waiting for device authorization",
        "loadingSession": "Checking local session",
        "device": {
          "title": "Authorize GitHub",
          "description": "Enter this one-time code on GitHub to authorize StarTools.",
          "reauthorization": "Your local library is still available. Authorize GitHub again to resume syncing.",
          "codeLabel": "One-time code",
          "copy": "Copy code",
          "copyStatus": {
            "copied": "Code copied",
            "failed": "Could not copy the code"
          },
          "openGithub": "Open GitHub",
          "browserOpenFailed": "GitHub did not open automatically.",
          "expiryLabel": "Expires at {{time}}",
          "cancel": "Cancel",
          "close": "Close",
          "status": {
            "waiting": "Waiting for authorization",
            "cancelled": "Authorization cancelled",
            "success": "GitHub account {{login}} connected",
            "expired": "Authorization expired",
            "denied": "Authorization denied"
          },
          "failure": {
            "device_flow_disabled": "Device Flow is disabled for this GitHub OAuth app",
            "invalid_client": "The GitHub OAuth client ID is invalid",
            "network": "Could not connect to GitHub",
            "storage": "Could not store the GitHub authorization securely",
            "generic": "GitHub authorization could not be completed"
          }
        }
      },
      "activity": {
        "open": "Open background activity",
        "idle": "No background activity",
        "none": "Idle",
        "activeCount": "{{count}} active",
        "failedCount": "{{count}} failed",
        "drawerTitle": "Background activity",
        "close": "Close background activity",
        "loading": "Loading activity",
        "empty": "No background work is running.",
        "updated": "Updated {{timestamp}}",
        "status": {
          "idle": "Idle",
          "pending": "Pending",
          "running": "Running",
          "waiting": "Waiting",
          "succeeded": "Completed",
          "completed": "Completed",
          "failed": "Failed"
        },
        "kind": {
          "sync": "Sync",
          "sync_stars": "Sync",
          "analysis": "Analysis",
          "repository_analysis": "Analysis",
          "embedding_index": "Vector index",
          "model_download": "Model download"
        },
        "embedding": {
          "title": "Embedding search",
          "current": "Current search index: {{model}}",
          "switching": "Building selected index: {{model}}"
        }
      },
      "jobs": {
        "title": "Background Jobs",
        "openCenter": "Open Background Jobs",
        "openFailed": "Open failed background jobs",
        "overview": {
          "running": "Running",
          "failed": "Failed",
          "completed": "Recent Completed"
        },
        "pipeline": {
          "title": "Workflow pipeline",
          "analysisWaiting": "Waiting for analysis",
          "analysisWaitingDescription": "Repositories queued for LLM analysis.",
          "analyzing": "Analyzing",
          "analyzingDescription": "Repositories currently using the LLM.",
          "vectorWaiting": "Waiting for vector index",
          "vectorWaitingDescription": "Analyzed repositories waiting for embedding.",
          "searchable": "Searchable",
          "searchableDescription": "Repositories already available to AI search.",
          "failed": "Failed",
          "failedDescription": "Items that need retry or configuration changes."
        },
        "filters": {
          "all": "All",
          "running": "Running",
          "waiting": "Waiting",
          "failed": "Failed",
          "completed": "Completed"
        },
        "summary": {
          "analysis": "Analysis",
          "vector": "Vector",
          "failed": "Failed"
        },
        "drawer": {
          "title": "Background jobs",
          "recentFailures": "Recent failures",
          "noFailures": "No recent failures"
        },
        "worker": {
          "noCurrentItem": "No running item",
          "lastUpdate": "Updated {{value}}"
        },
        "job": "Job",
        "kind": "Type",
        "status": "Status",
        "stage": "Stage",
        "message": "Message",
        "progress": "Progress",
        "updatedAt": "Updated",
        "error": "Error",
        "expand": "Expand",
        "collapse": "Collapse",
        "jobId": "Job ID",
        "rawStage": "Raw stage",
        "payload": "Payload",
        "result": "Result",
        "noMessage": "No message",
        "noProgress": "No progress",
        "noError": "No error",
        "details": "Job item details",
        "recentEvents": "Event history",
        "retryFailed": "Retry failed jobs",
        "retryingFailed": "Retrying...",
        "retryAllFailed": "Retry all failed jobs",
        "retrySelected": "Retry selected jobs",
        "attempts": "Attempts {{count}}",
        "attemptsHeader": "Attempts",
        "selectAllFailed": "Select all failed jobs",
        "failurePanel": {
          "title": "Failed job items",
          "description": "{{count}} failed items need attention."
        },
        "countLabels": {
          "queued": "Queued",
          "running": "Running",
          "failed": "Failed",
          "done": "Done"
        },
        "counts": {
          "succeeded": "Succeeded {{count}}",
          "failed": "Failed {{count}}",
          "running": "Running {{count}}",
          "pending": "Pending {{count}}"
        },
        "stages": {
          "analysis_pending": "Waiting for analysis",
          "analysis_claimed": "Analysis claimed",
          "analysis_refreshing_metadata": "Refreshing repository metadata",
          "analysis_running_llm": "Running LLM analysis",
          "analysis_saving_result": "Saving analysis result",
          "analysis_ready": "Analysis ready",
          "analysis_failed": "Analysis failed",
          "analysis_waiting": "Analysis paused",
          "embedding_pending": "Waiting for vector index",
          "embedding_preparing": "Preparing vector index",
          "embedding_generating": "Generating embeddings",
          "embedding_writing_index": "Writing vector index",
          "embedding_ready": "Vector index ready",
          "embedding_failed": "Vector index failed"
        },
        "loading": "Loading background jobs...",
        "emptyTitle": "No background jobs",
        "emptyDescription": "Background work will appear here when sync, analysis, downloads, or indexing starts.",
        "empty": {
          "configureAiTitle": "Configure AI first",
          "configureAiDescription": "GitHub is connected, but repository analysis needs AI settings before jobs can run.",
          "syncStarsTitle": "Sync GitHub Stars first",
          "syncStarsDescription": "AI is configured, but there are no synced repositories yet.",
          "noJobsTitle": "No background jobs",
          "noJobsDescription": "Background work will appear here when sync, analysis, downloads, or indexing starts."
        }
      }
    }
  },
  "zh-CN": {
    "translation": {
      "app": {
        "title": "StarTools",
        "subtitle": "GitHub \u4ed3\u5e93\u6d4f\u89c8\u5668\u4e0e AI \u641c\u7d22",
        "homeShellReady": "\u4e3b\u9875\u6846\u67b6\u5df2\u5c31\u7eea",
        "homeShellStatus": "\u9700\u8981\u8c03\u6574\u6a21\u578b\u6216\u6267\u884c\u7ef4\u62a4\u64cd\u4f5c\u65f6\u518d\u6253\u5f00\u8bbe\u7f6e\u3002",
        "githubConnected": "GitHub \u5df2\u8fde\u63a5",
        "connectGithubPrompt": "\u8fde\u63a5 GitHub \u540e\u5373\u53ef\u5f00\u59cb\u540c\u6b65 Star",
        "failedToLoadSettings": "\u52a0\u8f7d\u672c\u5730\u8bbe\u7f6e\u5931\u8d25",
        "githubDesktopOnly": "GitHub \u767b\u5f55\u4ec5\u5728 Tauri \u684c\u9762\u5e94\u7528\u4e2d\u53ef\u7528\u3002",
        "syncDesktopOnly": "\u8be5\u64cd\u4f5c\u4ec5\u5728 Tauri \u684c\u9762\u5e94\u7528\u4e2d\u53ef\u7528\u3002",
        "waitingForGithubSignIn": "\u7b49\u5f85 GitHub \u767b\u5f55",
        "openingGithubBrowser": "\u5373\u5c06\u6253\u5f00\u6d4f\u89c8\u5668\u8fdb\u884c GitHub \u6388\u6743\u3002",
        "githubStarsSynced": "\u5df2\u5b8c\u6210 {{login}} \u7684 GitHub Star \u540c\u6b65",
        "githubSyncSummary": "\u5df2\u540c\u6b65 {{starredSeen}} \u4e2a Star \u4ed3\u5e93\uff0c\u5171 {{pagesFetched}} \u9875\u3002",
        "githubSignInFailed": "GitHub \u767b\u5f55\u5931\u8d25",
        "syncingGithubStars": "\u6b63\u5728\u540c\u6b65 GitHub Star",
        "githubSyncComplete": "GitHub Star \u540c\u6b65\u5b8c\u6210",
        "githubSyncQueued": "\u5df2\u5199\u5165 {{repositoriesUpserted}} \u4e2a\u4ed3\u5e93\uff0c\u5e76\u6392\u5165 {{analysisTasksEnqueued}} \u4e2a\u5206\u6790\u4f5c\u4e1a\u3002",
        "githubSyncFailed": "GitHub Star \u540c\u6b65\u5931\u8d25",
        "savingAiSettings": "\u6b63\u5728\u4fdd\u5b58 AI \u8bbe\u7f6e",
        "aiSettingsSaved": "AI \u8bbe\u7f6e\u5df2\u4fdd\u5b58",
        "testingChatConnection": "\u6b63\u5728\u6d4b\u8bd5\u5bf9\u8bdd\u8fde\u63a5",
        "chatConnectionSucceeded": "\u5bf9\u8bdd\u8fde\u63a5\u6d4b\u8bd5\u6210\u529f\uff1a{{provider}} / {{model}}",
        "chatConnectionFailed": "\u5bf9\u8bdd\u8fde\u63a5\u6d4b\u8bd5\u5931\u8d25",
        "analyzingRepository": "\u6b63\u5728\u5206\u6790 {{name}}",
        "repositoryAnalysisComplete": "\u5df2\u5b8c\u6210\u5206\u6790\uff1a{{name}}",
        "noRepositoriesToAnalyze": "\u6ca1\u6709\u5f85\u5206\u6790\u7684\u5df2\u52a0\u661f\u4ed3\u5e93\u3002",
        "repositoryAnalysisFailed": "\u4ed3\u5e93\u5206\u6790\u5931\u8d25",
        "githubConnectedReady": "GitHub \u5df2\u8fde\u63a5\u3002\u68c0\u67e5\u8bbe\u7f6e\u540e\u518d\u540c\u6b65\u3002",
        "configureAiBeforeSync": "GitHub \u5df2\u8fde\u63a5\u3002\u8bf7\u5148\u914d\u7f6e AI\uff0c\u518d\u540c\u6b65\u6216\u5206\u6790\u4ed3\u5e93\u3002",
        "githubSyncQueuedNeedsAi": "\u5df2\u5199\u5165 {{repositoriesUpserted}} \u4e2a\u4ed3\u5e93\uff0c\u5e76\u52a0\u5165 {{analysisTasksEnqueued}} \u4e2a\u5f85\u5206\u6790\u4f5c\u4e1a\u3002\u914d\u7f6e AI \u540e\u4f1a\u81ea\u52a8\u6267\u884c\u3002",
        "queueingRepositoryAnalysis": "\u6b63\u5728\u5c06 {{name}} \u52a0\u5165\u5206\u6790\u961f\u5217",
        "repositoryAnalysisQueued": "\u5df2\u5c06 {{name}} \u52a0\u5165\u5206\u6790\u961f\u5217",
        "retryFailedJobsStatus": "\u5df2\u91cd\u65b0\u6392\u961f {{count}} \u4e2a\u5931\u8d25\u4f5c\u4e1a\u3002",
        "retrySelectedJobsStatus": "\u5df2\u91cd\u65b0\u6392\u961f {{count}} \u4e2a\u9009\u4e2d\u4f5c\u4e1a\u3002",
        "signedOut": "\u5df2\u9000\u51fa\u767b\u5f55",
        "purgedAndSignedOut": "\u5df2\u6e05\u7406\u5f53\u524d\u8d26\u53f7\u672c\u5730\u6570\u636e\u5e76\u9000\u51fa\u767b\u5f55\u3002"
      },
      "home": {
        "statusLabel": "\u72b6\u6001",
        "topBar": {
          "githubConnected": "\u5df2\u767b\u5f55 {{login}}",
          "githubConfigured": "GitHub \u5df2\u8fde\u63a5",
          "githubDisconnected": "GitHub \u5c1a\u672a\u8fde\u63a5",
          "lastSynced": "\u4e0a\u6b21\u540c\u6b65 {{date}}",
          "neverSynced": "\u5c1a\u672a\u6267\u884c\u540c\u6b65",
          "settings": "\u8bbe\u7f6e",
          "localeZhCn": "\u7b80\u4f53\u4e2d\u6587",
          "localeEn": "English"
        },
        "workspace": {
          "label": "\u5de5\u4f5c\u533a",
          "github": "GitHub: {{value}}",
          "githubConnected": "\u5df2\u8fde\u63a5",
          "githubDisconnected": "\u672a\u8fde\u63a5",
          "lastSynced": "\u4e0a\u6b21\u540c\u6b65 {{date}}",
          "neverSynced": "\u5c1a\u672a\u540c\u6b65",
          "stars": "\u5df2\u6807\u661f",
          "tokens": "Tokens",
          "cost": "\u9884\u4f30\u8d39\u7528",
          "failures": "\u5931\u8d25\u4f5c\u4e1a"
        },
        "mode": {
          "ai": "AI \u641c\u7d22",
          "browse": "\u6d4f\u89c8"
        },
        "ai": {
          "title": "AI \u641c\u7d22\u529f\u80fd\u5373\u5c06\u63a5\u5165\u3002",
          "description": "\u8fd9\u4e2a\u4e3b\u9875\u6846\u67b6\u5df2\u7ecf\u4e3a\u540e\u7eed\u7684\u5f15\u5bfc\u5f0f\u627e\u9879\u76ee\u6d41\u7a0b\u51c6\u5907\u597d\u4e86\u3002",
          "note": "\u5728\u627e\u9879\u76ee\u9762\u677f\u63a5\u5165\u524d\uff0cGitHub \u540c\u6b65\u3001\u6a21\u578b\u8bbe\u7f6e\u548c\u6d4b\u8bd5\u64cd\u4f5c\u90fd\u4ecd\u7136\u53ef\u7528\u3002"
        },
        "browse": {
          "title": "\u4ed3\u5e93\u6d4f\u89c8\u529f\u80fd\u5373\u5c06\u63a5\u5165\u3002",
          "description": "\u6d4f\u89c8\u6a21\u5f0f\u4f1a\u5728\u540e\u7eed\u4efb\u52a1\u4e2d\u63a5\u5165\u4ed3\u5e93\u5217\u8868\u548c\u8be6\u60c5\u9875\u6d41\u7a0b\u3002",
          "note": "\u8fd9\u4e2a\u58f3\u5c42\u5df2\u7ecf\u5148\u628a\u5171\u4eab\u5951\u7ea6\u3001\u8d26\u6237\u6458\u8981\u548c\u591a\u8bed\u8a00\u5bfc\u822a\u72b6\u6001\u51c6\u5907\u597d\u4e86\u3002"
        }
      },
      "locale": {
        "zhCn": "\u7b80\u4e2d",
        "en": "English"
      },
      "search": {
        "ariaLabel": "\u8bed\u4e49\u641c\u7d22\u5173\u952e\u8bcd",
        "placeholder": "\u6309\u8bed\u4e49\u641c\u7d22\u4f60\u7684 Star \u4ed3\u5e93",
        "submit": "\u641c\u7d22",
        "hint": "\u8bed\u4e49\u641c\u7d22\u6267\u884c\u80fd\u529b\u5c06\u5728\u4efb\u52a1 13 \u4e2d\u63a5\u5165\u3002",
        "panelTitle": "\u8bed\u4e49\u641c\u7d22",
        "panelDescription": "\u5f53\u524d\u67e5\u8be2\u6846\u4ec5\u7528\u4e8e\u754c\u9762\u9884\u89c8\u3002\u641c\u7d22\u6267\u884c\u80fd\u529b\u5c06\u5728\u4efb\u52a1 13 \u4e2d\u63a5\u5165\u3002",
        "empty": "\u6682\u65e0\u8bed\u4e49\u641c\u7d22\u7ed3\u679c\u3002",
        "entityType": {
          "repository": "\u4ed3\u5e93",
          "collection": "\u5408\u96c6"
        },
        "matchSource": {
          "repoAnalysisSummary": "AI \u5206\u6790",
          "repoReadmeSummary": "README \u6458\u8981",
          "collectionSummary": "\u5408\u96c6\u6458\u8981"
        }
      },
      "finder": {
        "runtimeUnavailable": "AI \u627e\u9879\u76ee\u529f\u80fd\u4ec5\u5728 Tauri \u684c\u9762\u5e94\u7528\u4e2d\u53ef\u7528\u3002",
        "query": {
          "label": "\u63cf\u8ff0\u4f60\u5fd8\u8bb0\u7684\u9879\u76ee",
          "placeholder": "\u4f8b\u5982\uff1a\u4e00\u4e2a\u7ef4\u62a4\u826f\u597d\u3001\u6587\u6863\u5b8c\u5584\u7684 Rust \u684c\u9762\u6846\u67b6\u3002",
          "submit": "\u67e5\u627e\u9879\u76ee",
          "loading": "\u6b63\u5728\u67e5\u627e..."
        },
        "clarification": {
          "title": "\u9700\u8981\u8865\u5145\u8bf4\u660e",
          "answerLabel": "\u8865\u5145\u8bf4\u660e",
          "submit": "\u7ee7\u7eed\u67e5\u627e"
        },
        "validation": {
          "queryRequired": "\u8bf7\u5148\u8f93\u5165\u67e5\u8be2\u63cf\u8ff0\u3002"
        },
        "results": {
          "totalLabel": "\u5019\u9009\u9879\u76ee",
          "total": "{{count}} \u4e2a\u5339\u914d",
          "listLabel": "AI \u627e\u9879\u76ee\u5019\u9009\u5217\u8868",
          "loading": "\u6b63\u5728\u67e5\u627e\u5339\u914d\u7684\u9879\u76ee...",
          "emptyTitle": "\u6ca1\u627e\u5230\u5339\u914d\u9879\u76ee",
          "emptyDescription": "\u8bd5\u8bd5\u6362\u4e2a\u7528\u9014\u3001\u6280\u672f\u6808\u6216 README \u5173\u952e\u8bcd\u63cf\u8ff0\u3002",
          "rewriteHintUseCase": "\u63cf\u8ff0\u8fd9\u4e2a\u9879\u76ee\u5e2e\u4f60\u505a\u4ec0\u4e48\u3002",
          "rewriteHintStack": "\u8865\u5145\u4f60\u8bb0\u5f97\u7684\u8bed\u8a00\u3001\u6846\u67b6\u6216\u8fd0\u884c\u65f6\u3002",
          "rewriteHintKeyword": "\u8865\u5145 README \u5173\u952e\u8bcd\u3001topic \u6216\u529f\u80fd\u70b9\u3002"
        },
        "candidate": {
          "score": "\u5f97\u5206 {{score}}",
          "open": "\u6253\u5f00\u4ed3\u5e93\u8be6\u60c5"
        },
        "searchMode": {
          "basic": "\u57fa\u7840\u68c0\u7d22\u6a21\u5f0f",
          "basicDescription": "\u5f53\u524d\u4ec5\u4f7f\u7528\u672c\u5730\u4ed3\u5e93\u5143\u6570\u636e\u68c0\u7d22\u3002",
          "semantic": "\u8bed\u4e49\u68c0\u7d22\u6a21\u5f0f",
          "semanticDescription": "\u5f53\u524d\u540c\u65f6\u4f7f\u7528\u672c\u5730\u5143\u6570\u636e\u4e0e\u8bed\u4e49\u68c0\u7d22\u3002",
          "currentModel": "\u5f53\u524d\u5b9e\u9645\u641c\u7d22\u6a21\u578b\uff1a{{model}}"
        },
        "empty": {
          "noStarsTitle": "\u8bf7\u5148\u540c\u6b65 GitHub Star",
          "noStarsDescription": "AI \u627e\u9879\u76ee\u53ea\u4f1a\u641c\u7d22\u5df2\u540c\u6b65\u5230\u672c\u673a\u7684\u4ed3\u5e93\u3002"
        },
        "evidence": {
          "title": "\u547d\u4e2d\u4f9d\u636e",
          "selectedLabel": "\u5df2\u9009\u4e2d\u5019\u9009",
          "groups": {
            "semantic": "\u8bed\u4e49\u547d\u4e2d",
            "metadata": "\u540d\u79f0\u6216\u63cf\u8ff0\u547d\u4e2d",
            "topic": "Topic \u547d\u4e2d",
            "summary": "\u6458\u8981\u547d\u4e2d",
            "activity": "\u6d3b\u8dc3\u4fe1\u53f7"
          },
          "fields": {
            "language": "\u8bed\u8a00",
            "status": "\u5206\u6790\u72b6\u6001",
            "starredAt": "\u6807\u661f\u65f6\u95f4",
            "lastActive": "\u6700\u8fd1\u6d3b\u8dc3",
            "topics": "Topics",
            "summary": "\u5df2\u4fdd\u5b58\u6458\u8981"
          }
        },
        "fallbackExpansionUsed": "\u82f1\u6587\u67e5\u8be2\u6269\u5c55\u63d0\u5347\u4e86\u8fd9\u6b21\u4e2d\u6587\u641c\u7d22\u7684\u53ec\u56de\u6548\u679c\u3002",
        "localModelRequired": "\u8bf7\u5148\u5728\u8bbe\u7f6e\u4e2d\u5b89\u88c5\u672c\u5730\u5411\u91cf\u6a21\u578b\uff0c\u4ee5\u542f\u7528\u8bed\u4e49\u68c0\u7d22\u3002\u5f53\u524d\u4ecd\u53ef\u4f7f\u7528\u57fa\u7840\u68c0\u7d22\u3002",
        "vectorIndexBlocked": "\u8bed\u4e49\u5411\u91cf\u7d22\u5f15\u72b6\u6001\uff1a{{status}}\uff08{{progress}}\uff09\u3002\u5f53\u524d\u4ecd\u53ef\u4f7f\u7528\u57fa\u7840\u68c0\u7d22\u3002",
        "vectorIndexStatus": {
          "missing": "\u672a\u5efa\u7acb",
          "ready": "\u53ef\u7528",
          "rebuilding": "\u91cd\u5efa\u4e2d",
          "pending": "\u7b49\u5f85\u4e2d",
          "running": "\u6784\u5efa\u4e2d",
          "completed": "\u53ef\u7528",
          "failed": "\u5931\u8d25"
        },
        "aiSearchUnavailable": "AI \u641c\u7d22\u6682\u4e0d\u53ef\u7528\uff1a{{reason}}",
        "embeddingUnavailableReason": {
          "no_active_embedding_model": "\u6ca1\u6709\u5df2\u5c31\u7eea\u7684\u5f53\u524d\u5411\u91cf\u7d22\u5f15",
          "active_model_not_installed": "\u5f53\u524d\u672c\u5730\u5411\u91cf\u6a21\u578b\u5c1a\u672a\u5b89\u88c5",
          "active_index_missing": "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u7f3a\u5931",
          "active_index_building": "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u6b63\u5728\u6784\u5efa",
          "active_index_failed": "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u6784\u5efa\u5931\u8d25",
          "active_index_unavailable": "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u4e0d\u53ef\u7528"
        }
      },
      "detail": {
        "runtimeUnavailable": "\u4ed3\u5e93\u8be6\u60c5\u4ec5\u5728 Tauri \u684c\u9762\u5e94\u7528\u4e2d\u53ef\u7528\u3002",
        "loading": "\u6b63\u5728\u52a0\u8f7d\u4ed3\u5e93\u8be6\u60c5...",
        "emptyTitle": "\u672a\u9009\u62e9\u4ed3\u5e93",
        "emptyDescription": "\u8fd4\u56de\u7ed3\u679c\u5e76\u9009\u62e9\u4e00\u4e2a\u4ed3\u5e93\u3002",
        "actions": {
          "back": "\u8fd4\u56de\u7ed3\u679c",
          "openGithub": "\u6253\u5f00 GitHub",
          "openHomepage": "\u6253\u5f00\u4e3b\u9875",
          "analyze": "\u5206\u6790\u4ed3\u5e93",
          "analyzing": "\u5206\u6790\u4e2d..."
        },
        "basics": {
          "title": "\u4ed3\u5e93\u57fa\u7840\u4fe1\u606f",
          "name": "\u540d\u79f0",
          "owner": "\u6240\u6709\u8005",
          "language": "\u8bed\u8a00",
          "license": "\u8bb8\u53ef\u8bc1",
          "visibility": "\u53ef\u89c1\u6027",
          "defaultBranch": "\u9ed8\u8ba4\u5206\u652f",
          "status": "\u72b6\u6001",
          "active": "\u6d3b\u8dc3",
          "topics": "\u4e3b\u9898"
        },
        "analysis": {
          "title": "AI \u5206\u6790",
          "status": "\u5206\u6790\u72b6\u6001",
          "quality": "\u8d28\u91cf\u5206",
          "activity": "\u6d3b\u8dc3\u5ea6\u5206",
          "risk": "\u98ce\u9669\u7b49\u7ea7",
          "lastAnalyzed": "\u4e0a\u6b21\u5206\u6790\u65f6\u95f4",
          "noSummary": "\u6682\u65e0 AI \u6458\u8981\u3002"
        },
        "github": {
          "title": "GitHub \u5143\u6570\u636e",
          "stars": "Stars",
          "forks": "Forks",
          "openIssues": "Open issues",
          "watchers": "Watchers",
          "githubId": "GitHub ID",
          "size": "\u5927\u5c0f",
          "createdAt": "\u521b\u5efa\u65f6\u95f4",
          "updatedAt": "\u66f4\u65b0\u65f6\u95f4",
          "pushedAt": "\u6700\u8fd1\u63a8\u9001",
          "starredAt": "\u6807\u661f\u65f6\u95f4",
          "issues": "Issues",
          "discussions": "Discussions",
          "wiki": "Wiki",
          "pages": "Pages"
        },
        "boolean": {
          "yes": "\u662f",
          "no": "\u5426"
        }
      },
      "browse": {
        "query": {
          "label": "\u641c\u7d22\u4ed3\u5e93",
          "placeholder": "\u6309\u540d\u79f0\u3001\u63cf\u8ff0\u3001\u4e3b\u9898\u6216\u8bed\u8a00\u7b5b\u9009"
        },
        "filters": {
          "analysisStatus": "\u5206\u6790\u72b6\u6001",
          "languages": "\u8bed\u8a00",
          "topics": "\u4e3b\u9898",
          "archivedOnly": "\u4ec5\u5f52\u6863",
          "noLanguages": "\u6682\u65e0\u53ef\u9009\u8bed\u8a00",
          "noTopics": "\u6682\u65e0\u53ef\u9009\u4e3b\u9898",
          "starredFrom": "\u6807\u661f\u81ea",
          "starredTo": "\u6807\u661f\u81f3",
          "pushedAfter": "\u6d3b\u8dc3\u81ea",
          "topicSearch": "\u641c\u7d22\u4e3b\u9898",
          "topicSearchPlaceholder": "\u8f93\u5165\u82f1\u6587\u6216\u4e2d\u6587\u67e5\u627e topic",
          "topicMatches": "\u5339\u914d\u4e3b\u9898",
          "suggestedTopics": "\u5efa\u8bae\u4e3b\u9898",
          "recommendedFilters": "\u63a8\u8350\u7b5b\u9009",
          "helpfulMatches": "\u8f85\u52a9\u5339\u914d"
        },
        "activeFilters": {
          "label": "\u5df2\u542f\u7528\u7b5b\u9009",
          "query": "\u641c\u7d22\uff1a{{value}}",
          "analysis": "\u5206\u6790\uff1a{{value}}",
          "language": "\u8bed\u8a00\uff1a{{value}}",
          "topic": "\u4e3b\u9898\uff1a{{value}}",
          "archived": "\u5df2\u5f52\u6863",
          "removeQuery": "\u79fb\u9664\u641c\u7d22\u6761\u4ef6",
          "removeAnalysis": "\u79fb\u9664\u5206\u6790\u72b6\u6001",
          "removeLanguage": "\u79fb\u9664\u8bed\u8a00 {{value}}",
          "removeTopic": "\u79fb\u9664\u4e3b\u9898 {{value}}",
          "removeArchived": "\u79fb\u9664\u5f52\u6863\u7b5b\u9009",
          "clearAll": "\u6e05\u9664\u5168\u90e8",
          "starredFrom": "\u6807\u661f\u81ea\uff1a{{value}}",
          "starredTo": "\u6807\u661f\u81f3\uff1a{{value}}",
          "pushedAfter": "\u6d3b\u8dc3\u81ea\uff1a{{value}}",
          "intent": "\u610f\u56fe\uff1a{{value}}",
          "removeStarredFrom": "\u79fb\u9664\u6807\u661f\u81ea\u7b5b\u9009",
          "removeStarredTo": "\u79fb\u9664\u6807\u661f\u81f3\u7b5b\u9009",
          "removePushedAfter": "\u79fb\u9664\u6d3b\u8dc3\u81ea\u7b5b\u9009",
          "removeIntent": "\u79fb\u9664\u610f\u56fe {{value}}"
        },
        "results": {
          "totalLabel": "\u4ed3\u5e93",
          "total": "\u5171 {{count}} \u4e2a",
          "sort": "\u4ed3\u5e93\u6392\u5e8f",
          "tableView": "\u8868\u683c",
          "cardView": "\u5361\u7247",
          "tableLabel": "\u4ed3\u5e93\u7ed3\u679c",
          "cardsLabel": "\u4ed3\u5e93\u5361\u7247",
          "loading": "\u6b63\u5728\u52a0\u8f7d\u4ed3\u5e93...",
          "emptyTitle": "\u6ca1\u6709\u4ed3\u5e93\u5339\u914d\u5f53\u524d\u7b5b\u9009",
          "emptyDescription": "\u8c03\u6574\u641c\u7d22\u6761\u4ef6\u6216\u79fb\u9664\u7b5b\u9009\u540e\u7ee7\u7eed\u6d4f\u89c8\u3002"
        },
        "columns": {
          "repository": "\u4ed3\u5e93",
          "description": "\u63cf\u8ff0",
          "language": "\u8bed\u8a00",
          "topics": "\u4e3b\u9898",
          "starredAt": "\u6807\u661f\u65f6\u95f4",
          "lastActive": "\u6700\u8fd1\u6d3b\u8dc3",
          "analysis": "\u5206\u6790",
          "quality": "\u8d28\u91cf",
          "risk": "\u98ce\u9669"
        },
        "analysisStatus": {
          "all": "\u5168\u90e8",
          "ready": "\u5c31\u7eea",
          "pending": "\u5f85\u5206\u6790"
        },
        "sort": {
          "default": "\u9ed8\u8ba4",
          "recentlyStarred": "\u6700\u8fd1\u6807\u661f",
          "recentlyActive": "\u6700\u8fd1\u6d3b\u8dc3",
          "starCount": "\u661f\u6807\u6570",
          "name": "\u540d\u79f0",
          "aiQuality": "AI \u8d28\u91cf",
          "aiRisk": "AI \u98ce\u9669"
        },
        "repository": {
          "archived": "\u5df2\u5f52\u6863",
          "noDescription": "\u6682\u65e0\u63cf\u8ff0",
          "unknown": "\u672a\u77e5",
          "none": "\u65e0",
          "moreTopics": "\u53e6\u6709 {{count}} \u4e2a"
        },
        "openPending": "\u5df2\u9009\u62e9\u4ed3\u5e93 {{id}}\u3002\u8be6\u60c5\u9875\u5c06\u5728\u4efb\u52a1 7 \u63a5\u5165\u3002",
        "topicIntents": {
          "desktopApps": "\u684c\u9762\u5e94\u7528",
          "uiComponents": "UI \u4e0e\u7ec4\u4ef6"
        }
      },
      "progress": {
        "stage": "\u9636\u6bb5",
        "starredRepos": "\u5df2\u6807\u661f\u4ed3\u5e93",
        "tokens": "Tokens",
        "estimatedCost": "\u9884\u4f30\u8d39\u7528",
        "failures": "\u5931\u8d25\u4f5c\u4e1a"
      },
      "collections": {
        "generatingTitle": "\u6b63\u5728\u751f\u6210 AI \u5408\u96c6",
        "generatingDescription": "StarTools \u6b63\u5728\u540c\u6b65\u4ed3\u5e93\uff0c\u5e76\u51c6\u5907 AI \u751f\u6210\u7684\u77e5\u8bc6\u5206\u7ec4\u3002",
        "emptyTitle": "\u5c1a\u65e0 AI \u5408\u96c6",
        "emptyDescription": "\u76ee\u524d\u8fd8\u6ca1\u6709\u751f\u6210\u5185\u5bb9\u3002\u8fd0\u884c\u4ed3\u5e93\u5206\u6790\u540e\u5373\u53ef\u521b\u5efa\u4f60\u7684\u7b2c\u4e00\u4e2a\u5206\u7ec4\u3002",
        "title": "AI \u5408\u96c6",
        "readyDescription": "\u57fa\u4e8e\u4f60\u7684 Star \u4ed3\u5e93\u751f\u6210\u3002",
        "updatingDescription": "\u5206\u6790\u7ee7\u7eed\u8fdb\u884c\u65f6\uff0c\u5408\u96c6\u4f1a\u6301\u7eed\u66f4\u65b0\u3002",
        "repositoryCount": "{{count}} \u4e2a\u4ed3\u5e93",
        "updatedAt": "\u66f4\u65b0\u4e8e {{date}}",
        "coreTechnologies": "\u6838\u5fc3\u6280\u672f",
        "bestFor": "\u9002\u5408\u573a\u666f",
        "risk": "\u98ce\u9669"
      },
      "settings": {
        "title": "\u8bbe\u7f6e",
        "backToHome": "\u8fd4\u56de\u9996\u9875",
        "language": "\u8bed\u8a00",
        "localCredentialsNotice": "\u51ed\u636e\u4ec5\u4fdd\u5b58\u5728\u5f53\u524d\u8bbe\u5907\u672c\u5730\uff0c\u4e0d\u4f1a\u4e0a\u4f20\u5230\u5e94\u7528\u540e\u7aef\u3002",
        "github": "GitHub",
        "configured": "\u5df2\u8fde\u63a5",
        "notConfigured": "\u672a\u8fde\u63a5",
        "aiSection": "AI",
        "chatProvider": "\u5bf9\u8bdd\u670d\u52a1",
        "chatModel": "\u5bf9\u8bdd\u6a21\u578b",
        "openAiCompatible": "OpenAI \u517c\u5bb9 API",
        "ollama": "Ollama",
        "anthropic": "Anthropic",
        "chatBaseUrl": "\u5bf9\u8bdd Base URL",
        "chatApiKey": "\u5bf9\u8bdd API Key",
        "chatApiKeyConfigured": "\u5bf9\u8bdd API Key \u5df2\u914d\u7f6e",
        "chatApiKeyNotConfigured": "\u5bf9\u8bdd API Key \u672a\u914d\u7f6e",
        "chatModelName": "\u5bf9\u8bdd\u6a21\u578b",
        "embeddingSection": "\u8bed\u4e49\u68c0\u7d22",
        "embeddingProvider": "\u5411\u91cf\u670d\u52a1",
        "localEmbeddingProvider": "\u672c\u5730\u6a21\u578b",
        "embeddingLocalNotice": "\u9996\u6b21\u4f7f\u7528\u4f1a\u4e0b\u8f7d\u6a21\u578b\u5e76\u7f13\u5b58\u5728\u672c\u5730\u3002\u672c\u5730\u68c0\u7d22\u4e0d\u9700\u8981\u4e91\u7aef\u5411\u91cf API\u3001Base URL \u6216\u5411\u91cf API \u5bc6\u94a5\u3002",
        "embeddingBaseUrl": "\u5411\u91cf Base URL",
        "embeddingApiKey": "\u5411\u91cf API Key",
        "embeddingApiKeyConfigured": "\u5411\u91cf API Key \u5df2\u914d\u7f6e",
        "embeddingApiKeyNotConfigured": "\u5411\u91cf API Key \u672a\u914d\u7f6e",
        "embeddingModelName": "\u5411\u91cf\u6a21\u578b",
        "embeddingModel": "\u5411\u91cf\u6a21\u578b",
        "embeddingDeferredNotice": "\u5411\u91cf\u914d\u7f6e\u4f1a\u5148\u4fdd\u5b58\uff0c\u540e\u7eed\u7528\u4e8e\u641c\u7d22\u7d22\u5f15\u3002",
        "inputPrice": "\u8f93\u5165\u4ef7\u683c / \u767e\u4e07 Tokens",
        "outputPrice": "\u8f93\u51fa\u4ef7\u683c / \u767e\u4e07 Tokens",
        "priceValidationError": "\u8bf7\u8f93\u5165\u975e\u8d1f\u6570\u3002",
        "connectGitHub": "\u8fde\u63a5 GitHub",
        "reconnectGitHub": "\u91cd\u65b0\u8fde\u63a5 GitHub",
        "waitingForBrowser": "\u7b49\u5f85\u6d4f\u89c8\u5668\u6388\u6743...",
        "syncStars": "\u540c\u6b65 Star",
        "syncing": "\u540c\u6b65\u4e2d...",
        "saveAiSettings": "\u4fdd\u5b58 AI \u8bbe\u7f6e",
        "savingAiSettings": "\u4fdd\u5b58\u4e2d...",
        "testChatConnection": "\u6d4b\u8bd5\u5bf9\u8bdd\u8fde\u63a5",
        "testingChatConnection": "\u6d4b\u8bd5\u4e2d...",
        "storageSection": "\u672c\u5730\u5b58\u50a8\u5360\u7528",
        "storageSQLite": "SQLite \u6570\u636e\u5e93",
        "storageVector": "\u5411\u91cf\u68c0\u7d22\u7d22\u5f15",
        "storageTotal": "\u672c\u5730\u603b\u5b58\u50a8",
        "storageUpdated": "\u66f4\u65b0\u4e8e {{date}}",
        "accountStorageSection": "\u8d26\u53f7\u4e0e\u5b58\u50a8",
        "accountStorageNotice": "\u9000\u51fa\u767b\u5f55\u4e0d\u4f1a\u5220\u9664\u5f53\u524d\u8d26\u53f7\u7684\u672c\u5730\u5206\u6790\u4e0e\u5411\u91cf\u6570\u636e\uff0c\u540c\u4e00\u8d26\u53f7\u4e0b\u6b21\u767b\u5f55\u65f6\u53ef\u76f4\u63a5\u590d\u7528\u3002",
        "purgeWarning": "\u6e05\u7406\u4f1a\u5220\u9664\u5f53\u524d\u8d26\u53f7\u5728\u672c\u673a\u7684\u672c\u5730\u5206\u6790\u4e0e\u5411\u91cf\u6570\u636e\u3002",
        "signOut": "\u9000\u51fa\u767b\u5f55",
        "purgeAndSignOut": "\u6e05\u7406\u5e76\u9000\u51fa",
        "purgingAndSigningOut": "\u6b63\u5728\u6e05\u7406...",
        "purgeConfirmWord": "\u786e\u8ba4",
        "purgeConfirmLabel": "\u8f93\u5165\u201c{{text}}\u201d\u4ee5\u7ee7\u7eed",
        "purgeConfirmMismatch": "\u786e\u8ba4\u6587\u672c\u4e0d\u5339\u914d\u3002",
        "signOutSuccess": "\u5df2\u9000\u51fa\u767b\u5f55\uff0c\u5f53\u524d\u8d26\u53f7\u7684\u672c\u5730\u6570\u636e\u5df2\u4fdd\u7559\u3002",
        "purgeSuccess": "\u5df2\u6e05\u7406\u5f53\u524d\u8d26\u53f7\u7684\u672c\u5730\u6570\u636e\u5e76\u9000\u51fa\u767b\u5f55\u3002",
        "showChatApiKey": "\u663e\u793a\u5bf9\u8bdd API Key",
        "hideChatApiKey": "\u9690\u85cf\u5bf9\u8bdd API Key",
        "localEmbeddingCacheLocation": "\u7f13\u5b58\u4f4d\u7f6e",
        "localEmbeddingModel": "\u672c\u5730\u5411\u91cf\u6a21\u578b",
        "localEmbeddingOptionLabel": "{{label}}\uff08{{status}}\uff09",
        "localEmbeddingRecommended": "\u63a8\u8350",
        "localEmbeddingInstalled": "\u5df2\u5b89\u88c5",
        "localEmbeddingNotInstalled": "\u672a\u5b89\u88c5",
        "localEmbeddingInstallRequired": "\u8bf7\u5148\u5b89\u88c5\u8be5\u6a21\u578b\uff0c\u518d\u5c06\u5b83\u4fdd\u5b58\u4e3a\u5f53\u524d\u672c\u5730\u5411\u91cf\u6a21\u578b\u3002",
        "localEmbeddingDownloadedBytes": "\u5df2\u4e0b\u8f7d\uff1a{{size}} / {{total}}\uff08{{percent}}%\uff09",
        "localEmbeddingTotalUnknown": "\u672a\u77e5",
        "localEmbeddingPercentUnknown": "--",
        "localEmbeddingDownloadSpeed": "\u901f\u5ea6\uff1a{{speed}}/s",
        "localEmbeddingSpeedPending": "\u8ba1\u7b97\u4e2d",
        "localEmbeddingSelected": "\u5df2\u9009\u62e9",
        "localEmbeddingSelect": "\u9009\u62e9",
        "installLocalEmbeddingModel": "\u5b89\u88c5",
        "installingLocalEmbeddingModel": "\u5b89\u88c5\u4e2d...",
        "deleteLocalEmbeddingModel": "\u5220\u9664",
        "deletingLocalEmbeddingModel": "\u5220\u9664\u4e2d...",
        "activeEmbeddingModel": "\u5f53\u524d\u641c\u7d22\u7d22\u5f15",
        "vectorIndexBuilding": "\u6b63\u5728\u6784\u5efa\u5411\u91cf\u7d22\u5f15\uff1a{{indexed}} / {{total}}",
        "vectorIndexReady": "\u5411\u91cf\u7d22\u5f15\u5df2\u5c31\u7eea\uff1a{{indexed}} / {{total}}",
        "vectorIndexMissing": "\u5f53\u524d\u9009\u62e9\u7684\u6a21\u578b\u5c1a\u672a\u6784\u5efa\u5411\u91cf\u7d22\u5f15\u3002",
        "vectorIndexFailed": "\u5411\u91cf\u7d22\u5f15\u6784\u5efa\u5931\u8d25\u3002{{error}}",
        "embeddingIndexStatusTitle": "\u5411\u91cf\u7d22\u5f15\u72b6\u6001",
        "selectedEmbeddingModel": "\u5f53\u524d\u9009\u62e9\u6a21\u578b",
        "actualSearchModel": "\u5b9e\u9645\u641c\u7d22\u6a21\u578b",
        "selectedModelIndex": "\u5df2\u9009\u6a21\u578b\u7d22\u5f15",
        "currentSearchIndex": "\u5f53\u524d\u641c\u7d22\u7d22\u5f15\uff1a{{model}}",
        "selectedIndexBuilding": "\u6b63\u5728\u6784\u5efa\u5df2\u9009\u6a21\u578b\u7d22\u5f15\uff1a{{indexed}} / {{total}}",
        "selectedIndexReady": "\u5df2\u9009\u6a21\u578b\u7d22\u5f15\u5df2\u5c31\u7eea\uff1a{{indexed}} / {{total}}",
        "selectedIndexMissing": "\u5df2\u9009\u6a21\u578b\u5c1a\u672a\u6784\u5efa\u7d22\u5f15\u3002",
        "openActivityCenter": "\u6253\u5f00\u6d3b\u52a8\u4e2d\u5fc3"
      },
      "tasks": {
        "title": "\u540e\u53f0\u4f5c\u4e1a",
        "openCenter": "\u6253\u5f00\u540e\u53f0\u4f5c\u4e1a",
        "openFailed": "\u6253\u5f00\u5931\u8d25\u4f5c\u4e1a",
        "overview": {
          "running": "\u8fd0\u884c\u4e2d",
          "pending": "\u5f85\u5904\u7406",
          "failed": "\u5931\u8d25",
          "completed": "\u6700\u8fd1\u5b8c\u6210"
        },
        "activeStages": {
          "idle": "\u7a7a\u95f2"
        },
        "activeStage": "\u5f53\u524d\u9636\u6bb5\uff1a{{value}}",
        "filters": {
          "all": "\u5168\u90e8",
          "running": "\u8fd0\u884c\u4e2d",
          "failed": "\u5931\u8d25"
        },
        "loading": "\u6b63\u5728\u52a0\u8f7d\u540e\u53f0\u4f5c\u4e1a...",
        "empty": "\u6682\u65e0\u4f5c\u4e1a\u6570\u636e\u3002",
        "emptyTitle": "\u6682\u65e0\u4f5c\u4e1a",
        "emptyDescription": "\u540c\u6b65 GitHub Star \u6216\u8fd0\u884c\u4ed3\u5e93\u5206\u6790\u540e\uff0c\u540e\u53f0\u4f5c\u4e1a\u4f1a\u663e\u793a\u5728\u8fd9\u91cc\u3002",
        "repositoryFallback": "\u65e0\u4ed3\u5e93",
        "status": "\u72b6\u6001",
        "updatedAt": "\u66f4\u65b0\u65f6\u95f4",
        "lastError": "\u6700\u540e\u9519\u8bef",
        "noError": "\u65e0",
        "statuses": {
          "pending": "\u5f85\u5904\u7406",
          "running": "\u8fd0\u884c\u4e2d",
          "failed": "\u5931\u8d25",
          "succeeded": "\u6210\u529f",
          "paused": "\u5df2\u6682\u505c"
        },
        "runtimeUnavailable": "\u540e\u53f0\u4f5c\u4e1a\u4ec5\u5728 Tauri \u684c\u9762\u5e94\u7528\u4e2d\u53ef\u7528\u3002",
        "task": "\u4f5c\u4e1a",
        "type": "\u4f5c\u4e1a\u7c7b\u578b",
        "details": "\u8be6\u60c5",
        "retryFailed": "\u91cd\u8bd5\u5931\u8d25\u4f5c\u4e1a",
        "clearFailed": "\u6e05\u9664\u5931\u8d25\u8bb0\u5f55"
      },
      "sync": {
        "title": "\u540c\u6b65\u4e2d\u5fc3",
        "description": "\u67e5\u770b\u6700\u8fd1\u4e00\u6b21\u540c\u6b65\u7ed3\u679c\uff0c\u5e76\u5c55\u5f00\u5386\u53f2\u8fd0\u884c\u7ec6\u8282\u3002",
        "requestSync": "\u7acb\u5373\u540c\u6b65",
        "requesting": "\u540c\u6b65\u4e2d...",
        "current": {
          "title": "\u5f53\u524d\u8fd0\u884c",
          "badge": "\u8fd0\u884c\u4e2d"
        },
        "latest": {
          "title": "\u6700\u8fd1\u7ed3\u679c"
        },
        "history": {
          "title": "\u5386\u53f2\u8bb0\u5f55",
          "count": "{{count}} \u6b21\u8fd0\u884c",
          "empty": "\u6682\u65e0\u540c\u6b65\u5386\u53f2\u3002",
          "runLabel": "\u5386\u53f2\u8fd0\u884c {{id}}"
        },
        "run": {
          "empty": "\u672a\u9009\u62e9\u540c\u6b65\u8bb0\u5f55\u3002",
          "stage": "\u9636\u6bb5",
          "startedAt": "\u5f00\u59cb\u65f6\u95f4",
          "finishedAt": "\u7ed3\u675f\u65f6\u95f4",
          "changes": "\u53d8\u66f4",
          "changeCount": "{{count}} \u9879\u53d8\u66f4",
          "repositories": "\u4ed3\u5e93\u53d8\u66f4",
          "repositorySummary": "{{upserted}} \u4e2a\u66f4\u65b0\uff0c{{removed}} \u4e2a\u79fb\u9664",
          "error": "\u9519\u8bef",
          "noError": "\u65e0\u9519\u8bef",
          "open": "\u8fdb\u884c\u4e2d"
        },
        "changes": {
          "title": "\u53d8\u66f4\u660e\u7ec6",
          "empty": "\u6682\u65e0\u4ed3\u5e93\u53d8\u66f4\u8bb0\u5f55\u3002"
        },
        "statuses": {
          "pending": "\u7b49\u5f85\u4e2d",
          "running": "\u8fd0\u884c\u4e2d",
          "succeeded": "\u6210\u529f",
          "failed": "\u5931\u8d25",
          "interrupted": "\u5df2\u4e2d\u65ad"
        },
        "stages": {
          "preparing": "\u51c6\u5907\u4e2d",
          "fetching_user": "\u83b7\u53d6\u7528\u6237",
          "fetching_stars": "\u83b7\u53d6 Star",
          "reconciling": "\u540c\u6b65\u5bf9\u8d26",
          "queueing_analysis": "\u6392\u961f\u5206\u6790",
          "completed": "\u5df2\u5b8c\u6210",
          "failed": "\u5931\u8d25"
        },
        "changeKinds": {
          "starred_added": "\u5df2\u65b0\u589e Star",
          "starred_removed": "\u5df2\u79fb\u9664 Star",
          "metadata_updated": "\u5143\u6570\u636e\u5df2\u66f4\u65b0"
        },
        "navTitle": "\u540c\u6b65\u4f5c\u4e1a"
      },
      "login": {
        "title": "\u4f7f\u7528 GitHub \u767b\u5f55",
        "description": "\u8bf7\u5148\u8fde\u63a5 GitHub \u8d26\u53f7\uff0c\u518d\u8fdb\u5165 StarTools \u5de5\u4f5c\u533a\u3002",
        "continueWithGitHub": "\u4f7f\u7528 GitHub \u7ee7\u7eed",
        "waitingForBrowser": "\u7b49\u5f85\u8bbe\u5907\u6388\u6743",
        "loadingSession": "\u6b63\u5728\u68c0\u67e5\u672c\u5730\u4f1a\u8bdd",
        "device": {
          "title": "\u6388\u6743 GitHub",
          "description": "\u5728 GitHub \u4e2d\u8f93\u5165\u6b64\u4e00\u6b21\u6027\u4ee3\u7801\uff0c\u4ee5\u6388\u6743 StarTools\u3002",
          "reauthorization": "\u672c\u5730\u8d44\u6599\u5e93\u4ecd\u7136\u4fdd\u7559\u3002\u8bf7\u91cd\u65b0\u6388\u6743 GitHub \u4ee5\u6062\u590d\u540c\u6b65\u3002",
          "codeLabel": "\u4e00\u6b21\u6027\u4ee3\u7801",
          "copy": "\u590d\u5236\u4ee3\u7801",
          "copyStatus": {
            "copied": "\u4ee3\u7801\u5df2\u590d\u5236",
            "failed": "\u65e0\u6cd5\u590d\u5236\u4ee3\u7801"
          },
          "openGithub": "\u6253\u5f00 GitHub",
          "browserOpenFailed": "GitHub \u672a\u81ea\u52a8\u6253\u5f00\u3002",
          "expiryLabel": "\u5931\u6548\u65f6\u95f4\uff1a{{time}}",
          "cancel": "\u53d6\u6d88",
          "close": "\u5173\u95ed",
          "status": {
            "waiting": "\u7b49\u5f85\u6388\u6743",
            "cancelled": "\u6388\u6743\u5df2\u53d6\u6d88",
            "success": "GitHub \u8d26\u53f7 {{login}} \u5df2\u8fde\u63a5",
            "expired": "\u6388\u6743\u5df2\u8fc7\u671f",
            "denied": "\u6388\u6743\u5df2\u62d2\u7edd"
          },
          "failure": {
            "device_flow_disabled": "\u6b64 GitHub OAuth \u5e94\u7528\u672a\u542f\u7528\u8bbe\u5907\u6d41\u7a0b",
            "invalid_client": "GitHub OAuth Client ID \u65e0\u6548",
            "network": "\u65e0\u6cd5\u8fde\u63a5 GitHub",
            "storage": "\u65e0\u6cd5\u5b89\u5168\u4fdd\u5b58 GitHub \u6388\u6743",
            "generic": "\u65e0\u6cd5\u5b8c\u6210 GitHub \u6388\u6743"
          }
        }
      },
      "activity": {
        "open": "\u6253\u5f00\u540e\u53f0\u6d3b\u52a8",
        "idle": "\u6682\u65e0\u540e\u53f0\u6d3b\u52a8",
        "none": "\u7a7a\u95f2",
        "activeCount": "{{count}} \u4e2a\u6d3b\u52a8",
        "failedCount": "{{count}} \u4e2a\u5931\u8d25",
        "drawerTitle": "\u540e\u53f0\u6d3b\u52a8",
        "close": "\u5173\u95ed\u540e\u53f0\u6d3b\u52a8",
        "loading": "\u6b63\u5728\u52a0\u8f7d\u6d3b\u52a8",
        "empty": "\u5f53\u524d\u6ca1\u6709\u6b63\u5728\u8fd0\u884c\u7684\u540e\u53f0\u4f5c\u4e1a\u3002",
        "updated": "\u66f4\u65b0\u4e8e {{timestamp}}",
        "status": {
          "idle": "\u7a7a\u95f2",
          "pending": "\u7b49\u5f85",
          "running": "\u8fd0\u884c\u4e2d",
          "waiting": "\u7b49\u5f85\u4f9d\u8d56",
          "succeeded": "\u5b8c\u6210",
          "completed": "\u5b8c\u6210",
          "failed": "\u5931\u8d25"
        },
        "kind": {
          "sync": "\u540c\u6b65",
          "sync_stars": "\u540c\u6b65",
          "analysis": "\u5206\u6790",
          "repository_analysis": "\u5206\u6790",
          "embedding_index": "\u5411\u91cf\u7d22\u5f15",
          "model_download": "\u6a21\u578b\u4e0b\u8f7d"
        },
        "embedding": {
          "title": "\u5411\u91cf\u641c\u7d22",
          "current": "\u5f53\u524d\u641c\u7d22\u7d22\u5f15\uff1a{{model}}",
          "switching": "\u6b63\u5728\u6784\u5efa\u5df2\u9009\u7d22\u5f15\uff1a{{model}}"
        }
      },
      "jobs": {
        "title": "\u540e\u53f0\u4f5c\u4e1a",
        "openCenter": "\u6253\u5f00\u540e\u53f0\u4f5c\u4e1a",
        "openFailed": "\u6253\u5f00\u5931\u8d25\u540e\u53f0\u4f5c\u4e1a",
        "overview": {
          "running": "\u8fd0\u884c\u4e2d",
          "failed": "\u5931\u8d25",
          "completed": "\u6700\u8fd1\u5b8c\u6210"
        },
        "pipeline": {
          "title": "\u4f5c\u4e1a\u6d41\u6c34\u7ebf",
          "analysisWaiting": "\u7b49\u5f85\u5206\u6790",
          "analysisWaitingDescription": "\u6b63\u5728\u6392\u961f\u7b49\u5f85 LLM \u5206\u6790\u7684\u4ed3\u5e93\u3002",
          "analyzing": "\u5206\u6790\u4e2d",
          "analyzingDescription": "\u6b63\u5728\u8c03\u7528 LLM \u7684\u4ed3\u5e93\u3002",
          "vectorWaiting": "\u7b49\u5f85\u5411\u91cf\u5165\u5e93",
          "vectorWaitingDescription": "\u5df2\u5206\u6790\uff0c\u7b49\u5f85\u751f\u6210\u5411\u91cf\u7684\u4ed3\u5e93\u3002",
          "searchable": "\u53ef\u641c\u7d22",
          "searchableDescription": "\u5df2\u53ef\u4ee5\u88ab AI \u641c\u7d22\u547d\u4e2d\u7684\u4ed3\u5e93\u3002",
          "failed": "\u5931\u8d25",
          "failedDescription": "\u9700\u8981\u91cd\u8bd5\u6216\u8c03\u6574\u914d\u7f6e\u7684\u4f5c\u4e1a\u9879\u3002"
        },
        "filters": {
          "all": "\u5168\u90e8",
          "running": "\u8fd0\u884c\u4e2d",
          "waiting": "\u7b49\u5f85\u4e2d",
          "failed": "\u5931\u8d25",
          "completed": "\u5df2\u5b8c\u6210"
        },
        "summary": {
          "analysis": "\u5206\u6790",
          "vector": "\u5411\u91cf",
          "failed": "\u5931\u8d25"
        },
        "drawer": {
          "title": "\u540e\u53f0\u4f5c\u4e1a",
          "recentFailures": "\u6700\u8fd1\u5931\u8d25",
          "noFailures": "\u6682\u65e0\u6700\u8fd1\u5931\u8d25"
        },
        "worker": {
          "noCurrentItem": "\u5f53\u524d\u6ca1\u6709\u8fd0\u884c\u9879",
          "lastUpdate": "\u66f4\u65b0\u4e8e {{value}}"
        },
        "job": "\u4f5c\u4e1a",
        "kind": "\u7c7b\u578b",
        "status": "\u72b6\u6001",
        "stage": "\u9636\u6bb5",
        "message": "\u6d88\u606f",
        "progress": "\u8fdb\u5ea6",
        "updatedAt": "\u66f4\u65b0\u65f6\u95f4",
        "error": "\u9519\u8bef",
        "expand": "\u5c55\u5f00",
        "collapse": "\u6536\u8d77",
        "jobId": "\u4f5c\u4e1a ID",
        "rawStage": "\u539f\u59cb\u9636\u6bb5",
        "payload": "\u8f93\u5165",
        "result": "\u7ed3\u679c",
        "noMessage": "\u65e0\u6d88\u606f",
        "noProgress": "\u65e0\u8fdb\u5ea6",
        "noError": "\u65e0\u9519\u8bef",
        "details": "\u4f5c\u4e1a\u9879\u8be6\u60c5",
        "recentEvents": "\u4e8b\u4ef6\u5386\u53f2",
        "retryFailed": "\u91cd\u8bd5\u5931\u8d25\u4f5c\u4e1a",
        "retryingFailed": "\u6b63\u5728\u91cd\u8bd5...",
        "retryAllFailed": "\u91cd\u8bd5\u5168\u90e8\u5931\u8d25\u4f5c\u4e1a",
        "retrySelected": "\u91cd\u8bd5\u9009\u4e2d\u4f5c\u4e1a",
        "attempts": "\u5c1d\u8bd5 {{count}} \u6b21",
        "attemptsHeader": "\u5c1d\u8bd5",
        "selectAllFailed": "\u9009\u62e9\u5168\u90e8\u5931\u8d25\u4f5c\u4e1a",
        "failurePanel": {
          "title": "\u5931\u8d25\u4f5c\u4e1a\u9879",
          "description": "{{count}} \u4e2a\u5931\u8d25\u9879\u9700\u8981\u5904\u7406\u3002"
        },
        "countLabels": {
          "queued": "\u6392\u961f",
          "running": "\u8fd0\u884c",
          "failed": "\u5931\u8d25",
          "done": "\u5b8c\u6210"
        },
        "counts": {
          "succeeded": "\u6210\u529f {{count}}",
          "failed": "\u5931\u8d25 {{count}}",
          "running": "\u8fd0\u884c\u4e2d {{count}}",
          "pending": "\u5f85\u5904\u7406 {{count}}"
        },
        "stages": {
          "analysis_pending": "\u7b49\u5f85\u5206\u6790",
          "analysis_claimed": "\u5df2\u9886\u53d6\u5206\u6790",
          "analysis_refreshing_metadata": "\u6b63\u5728\u5237\u65b0\u4ed3\u5e93\u5143\u6570\u636e",
          "analysis_running_llm": "\u6b63\u5728\u8fdb\u884c LLM \u5206\u6790",
          "analysis_saving_result": "\u6b63\u5728\u4fdd\u5b58\u5206\u6790\u7ed3\u679c",
          "analysis_ready": "\u5206\u6790\u5b8c\u6210",
          "analysis_failed": "\u5206\u6790\u5931\u8d25",
          "analysis_waiting": "\u5206\u6790\u5df2\u6682\u505c",
          "embedding_pending": "\u7b49\u5f85\u5411\u91cf\u5165\u5e93",
          "embedding_preparing": "\u6b63\u5728\u51c6\u5907\u5411\u91cf\u7d22\u5f15",
          "embedding_generating": "\u6b63\u5728\u751f\u6210\u5411\u91cf",
          "embedding_writing_index": "\u6b63\u5728\u5199\u5165\u5411\u91cf\u5e93",
          "embedding_ready": "\u5411\u91cf\u7d22\u5f15\u5b8c\u6210",
          "embedding_failed": "\u5411\u91cf\u5165\u5e93\u5931\u8d25"
        },
        "loading": "\u6b63\u5728\u52a0\u8f7d\u540e\u53f0\u4f5c\u4e1a...",
        "emptyTitle": "\u6682\u65e0\u540e\u53f0\u4f5c\u4e1a",
        "emptyDescription": "\u540c\u6b65\u3001\u5206\u6790\u3001\u4e0b\u8f7d\u6216\u7d22\u5f15\u5f00\u59cb\u540e\u4f1a\u663e\u793a\u5728\u8fd9\u91cc\u3002",
        "empty": {
          "configureAiTitle": "\u9700\u8981\u5148\u914d\u7f6e AI",
          "configureAiDescription": "GitHub \u5df2\u8fde\u63a5\uff0c\u4f46\u4ed3\u5e93\u5206\u6790\u9700\u8981\u5148\u5b8c\u6210 AI \u8bbe\u7f6e\u3002",
          "syncStarsTitle": "\u9700\u8981\u5148\u540c\u6b65 GitHub Star",
          "syncStarsDescription": "AI \u5df2\u914d\u7f6e\uff0c\u4f46\u5f53\u524d\u8fd8\u6ca1\u6709\u5df2\u540c\u6b65\u7684\u4ed3\u5e93\u3002",
          "noJobsTitle": "\u6682\u65e0\u540e\u53f0\u4f5c\u4e1a",
          "noJobsDescription": "\u540c\u6b65\u3001\u5206\u6790\u3001\u4e0b\u8f7d\u6216\u7d22\u5f15\u5f00\u59cb\u540e\u4f1a\u663e\u793a\u5728\u8fd9\u91cc\u3002"
        }
      }
    }
  }
} as const;
