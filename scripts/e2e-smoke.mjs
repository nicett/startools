import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const required = [
  ".env.example",
  ".github/ISSUE_TEMPLATE/bug_report.yml",
  ".github/ISSUE_TEMPLATE/config.yml",
  ".github/ISSUE_TEMPLATE/feature_request.yml",
  ".github/PULL_REQUEST_TEMPLATE.md",
  ".github/dependabot.yml",
  ".github/workflows/release.yml",
  "CHANGELOG.md",
  "CODE_OF_CONDUCT.md",
  "THIRD_PARTY_NOTICES.md",
  "deny.toml",
  "docs/release/manual-validation.md",
  "docs/release/signing.md",
  "docs/security/secret-storage.md",
  "frontend/src/App.tsx",
  "frontend/src/components/AppShell.tsx",
  "frontend/src/components/ErrorBoundary.tsx",
  "frontend/src/components/RepositoryBrowser.tsx",
  "frontend/src/components/SettingsPage.tsx",
  "frontend/src/components/WorkspaceContent.tsx",
  "frontend/src/components/WorkspaceDrawers.tsx",
  "frontend/src/hooks/useAppSessionState.ts",
  "src-tauri/src/commands.rs",
  "src-tauri/src/commands/oauth_callback.rs",
  "src-tauri/src/commands/oauth_config.rs",
  "src-tauri/src/commands/settings_merge.rs",
  "src-tauri/capabilities/default.json",
  "src-tauri/tauri.conf.json",
  "src-tauri/src/storage/migrations.rs",
  "src-tauri/src/tasks/runner.rs",
  "src-tauri/src/github/web_oauth.rs",
  "src-tauri/build_support/github_oauth_env.rs",
];

const missing = required.filter((file) => !existsSync(join(process.cwd(), file)));

if (missing.length > 0) {
  console.error(`Missing required files:\n${missing.join("\n")}`);
  process.exit(1);
}

const forbiddenPaths = [
  "src-tauri/src/github/device_login.rs",
  "src-tauri/src/github/oauth.rs",
  "src-tauri/tests/github_oauth_tests.rs",
  "frontend/src/components/GitHubDeviceLoginDialog.tsx",
  "frontend/src/components/GitHubDeviceLoginDialog.test.tsx",
];

function readJson(path) {
  return JSON.parse(readFileSync(join(process.cwd(), path), "utf8"));
}

function workflowJobBlock(source, jobName) {
  const lines = source.split(/\r?\n/);
  const start = lines.findIndex((line) => line === `  ${jobName}:`);
  if (start === -1) {
    return "";
  }

  const nextJob = lines.findIndex(
    (line, index) => index > start && /^  [a-zA-Z0-9_-]+:$/.test(line),
  );
  const end = nextJob === -1 ? lines.length : nextJob;
  return lines.slice(start, end).join("\n");
}

const rootPackage = readJson("package.json");
const frontendPackage = readJson("frontend/package.json");
const tauriConfig = readJson("src-tauri/tauri.conf.json");
const defaultCapability = readJson("src-tauri/capabilities/default.json");

const failures = [];

const releaseWorkflow = readFileSync(join(process.cwd(), ".github/workflows/release.yml"), "utf8");
const ciWorkflow = readFileSync(join(process.cwd(), ".github/workflows/ci.yml"), "utf8");
for (const phrase of [
  "EmbarkStudios/cargo-deny-action",
  "npm run smoke",
  "cargo fmt --manifest-path src-tauri/Cargo.toml --check",
]) {
  if (!ciWorkflow.includes(phrase)) {
    failures.push(`CI workflow must include ${phrase}.`);
  }
}
const gitleaksActionUses = ciWorkflow.match(
  /^\s*uses:\s*gitleaks\/gitleaks-action@\S+\s*$/gm,
) ?? [];
if (
  gitleaksActionUses.length !== 1 ||
  gitleaksActionUses[0].trim() !== "uses: gitleaks/gitleaks-action@v3"
) {
  failures.push("CI workflow must use gitleaks/gitleaks-action@v3 exactly once.");
}
if (!/^  secret_scan:\r?\n    name: Secret scan\r?\n    runs-on: ubuntu-latest$/m.test(ciWorkflow)) {
  failures.push("CI workflow must run the secret scan in a dedicated Ubuntu job.");
}
if (!/^    permissions:\r?\n      contents: read\r?\n      pull-requests: read$/m.test(ciWorkflow)) {
  failures.push("CI secret scan must use read-only repository and pull request permissions.");
}
if (
  !/^  dependency_policy:\r?\n    name: Rust dependency policy\r?\n    runs-on: ubuntu-latest\r?\n    permissions:\r?\n      contents: read$/m.test(
    ciWorkflow,
  )
) {
  failures.push("CI workflow must run Cargo Deny in a dedicated read-only Ubuntu job.");
}
const dependencyPolicyJob = workflowJobBlock(ciWorkflow, "dependency_policy");
for (const phrase of [
  "uses: EmbarkStudios/cargo-deny-action@v2",
  "command: check licenses sources",
  "manifest-path: src-tauri/Cargo.toml",
]) {
  if (!dependencyPolicyJob.includes(phrase)) {
    failures.push(`CI dependency policy job must include ${phrase}.`);
  }
}
if (workflowJobBlock(ciWorkflow, "verify").includes("EmbarkStudios/cargo-deny-action")) {
  failures.push("CI Windows verify job must not run the Cargo Deny container action.");
}
for (const setting of [
  'GITLEAKS_ENABLE_COMMENTS: "false"',
  'GITLEAKS_ENABLE_SUMMARY: "false"',
  'GITLEAKS_ENABLE_UPLOAD_ARTIFACT: "false"',
]) {
  if (!ciWorkflow.includes(setting)) {
    failures.push(`CI secret scan must include ${setting}.`);
  }
}
const gitleaksVersionLines = ciWorkflow.match(/^\s*GITLEAKS_VERSION:\s*\S+\s*$/gm) ?? [];
if (
  gitleaksVersionLines.length !== 1 ||
  gitleaksVersionLines[0].trim() !== 'GITLEAKS_VERSION: "8.30.1"'
) {
  failures.push('CI workflow must pin GITLEAKS_VERSION to "8.30.1" exactly once.');
}
for (const phrase of ["windows-latest", "macos-latest", "ubuntu-latest", "npm run smoke"]) {
  if (!releaseWorkflow.includes(phrase)) {
    failures.push(`Release workflow must mention ${phrase}.`);
  }
}

for (const phrase of [
  "verify:",
  "needs: verify",
  "publish:",
  "needs: bundle",
  "Audit frontend dependencies",
  "Audit Rust dependencies",
  "WINDOWS_CERTIFICATE_THUMBPRINT",
  "APPLE_SIGNING_IDENTITY",
]) {
  if (!releaseWorkflow.includes(phrase)) {
    failures.push(`Release workflow must include the verification gate phrase ${phrase}.`);
  }
}

const releasePublisherCount = releaseWorkflow.split("softprops/action-gh-release@v2").length - 1;
if (releasePublisherCount !== 1) {
  failures.push("Release workflow must publish GitHub Release assets from exactly one job.");
}

const publishJobIndex = releaseWorkflow.indexOf("\n  publish:");
const releasePublisherIndex = releaseWorkflow.indexOf("softprops/action-gh-release@v2");
if (publishJobIndex === -1 || releasePublisherIndex < publishJobIndex) {
  failures.push("GitHub Release publishing must run in the dedicated publish job.");
}

const appSource = readFileSync(join(process.cwd(), "frontend/src/App.tsx"), "utf8");
for (const symbol of [
  "AppShell",
  "WorkspaceContent",
  "WorkspaceDrawers",
]) {
  if (!appSource.includes(symbol)) {
    failures.push(`frontend/src/App.tsx must use ${symbol}.`);
  }
}

if (rootPackage.version !== frontendPackage.version) {
  failures.push(
    `Version mismatch: package.json=${rootPackage.version}, frontend/package.json=${frontendPackage.version}`,
  );
}

if (rootPackage.version !== tauriConfig.version) {
  failures.push(
    `Version mismatch: package.json=${rootPackage.version}, src-tauri/tauri.conf.json=${tauriConfig.version}`,
  );
}

const csp = tauriConfig.app?.security?.csp;
if (typeof csp !== "string" || !csp.includes("object-src 'none'")) {
  failures.push("Tauri production CSP must be configured and deny object-src.");
}

const devCsp = tauriConfig.app?.security?.devCsp;
if (typeof devCsp !== "string" || !devCsp.includes("connect-src")) {
  failures.push("Tauri dev CSP must be configured with an explicit connect-src.");
}

if (!Array.isArray(defaultCapability.permissions) || defaultCapability.permissions.length === 0) {
  failures.push("Default Tauri capability must declare at least one permission.");
}

const envExample = readFileSync(join(process.cwd(), ".env.example"), "utf8");
for (const key of ["STARTOOLS_GITHUB_CLIENT_ID", "STARTOOLS_GITHUB_CLIENT_SECRET"]) {
  const assignment = `${key}=`;
  const exportedAssignment = `export ${key}=`;
  const matches = envExample.split(/\r?\n/).filter((line) => {
    const trimmed = line.trimStart();
    return trimmed.startsWith(assignment) || trimmed.startsWith(exportedAssignment);
  });
  if (matches.length !== 1 || matches[0] !== assignment) {
    failures.push(`.env.example ${key} must appear once as an empty placeholder; value redacted.`);
  }
}

const gitignoreLines = readFileSync(join(process.cwd(), ".gitignore"), "utf8").split(/\r?\n/);
const envWildcardIndex = gitignoreLines.indexOf(".env.*");
const envExampleExceptionIndex = gitignoreLines.indexOf("!.env.example");
if (envWildcardIndex < 0 || envExampleExceptionIndex <= envWildcardIndex) {
  failures.push(".gitignore must explicitly allow !.env.example after .env.*.");
}

const releaseWorkflowLines = releaseWorkflow.split(/\r?\n/);
const buildStepStart = releaseWorkflowLines.indexOf("      - name: Build Tauri bundle");
const buildStepEnd = releaseWorkflowLines.findIndex(
  (line, index) => index > buildStepStart && line.startsWith("      - name:"),
);
const buildStep = releaseWorkflowLines.slice(
  buildStepStart,
  buildStepEnd < 0 ? releaseWorkflowLines.length : buildStepEnd,
);
const buildEnvStart = buildStep.findIndex((line) => line.trim() === "env:");
const buildEnvLines = [];
for (const line of buildStep.slice(buildEnvStart + 1)) {
  if (!line.startsWith("          ")) break;
  buildEnvLines.push(line.trim());
}
for (const [key, mapping] of [
  [
    "STARTOOLS_GITHUB_CLIENT_ID",
    "STARTOOLS_GITHUB_CLIENT_ID: ${{ secrets.STARTOOLS_GITHUB_CLIENT_ID }}",
  ],
  [
    "STARTOOLS_GITHUB_CLIENT_SECRET",
    "STARTOOLS_GITHUB_CLIENT_SECRET: ${{ secrets.STARTOOLS_GITHUB_CLIENT_SECRET }}",
  ],
]) {
  const repositorySecretReferenceCount = releaseWorkflow.split(`secrets.${key}`).length - 1;
  const mappingCount = buildEnvLines.filter((line) => line === mapping).length;
  if (repositorySecretReferenceCount !== 1) {
    failures.push(`Release workflow must reference the ${key} repository Secret exactly once.`);
  }
  if (buildStepStart < 0 || buildEnvStart < 0 || mappingCount !== 1) {
    failures.push(`Build Tauri bundle must map the ${key} repository Secret exactly once.`);
  }
}

for (const path of forbiddenPaths) {
  if (existsSync(join(process.cwd(), path))) {
    failures.push(`Obsolete Device Flow path must be absent: ${path}.`);
  }
}

const buildSource = readFileSync(join(process.cwd(), "src-tauri/build.rs"), "utf8");
for (const requiredBuildSymbol of [
  "build_support/github_oauth_env.rs",
  "OUT_DIR",
  ".env",
  "PROFILE",
]) {
  if (!buildSource.includes(requiredBuildSymbol)) {
    failures.push(`src-tauri/build.rs must contain ${requiredBuildSymbol}.`);
  }
}

const webOAuthSource = readFileSync(join(process.cwd(), "src-tauri/src/github/web_oauth.rs"), "utf8");
for (const requiredWebOAuthSymbol of [
  "client_secret",
  "redirect_uri",
  "code_verifier",
  "code_challenge",
]) {
  if (!webOAuthSource.includes(requiredWebOAuthSymbol)) {
    failures.push(`src-tauri/src/github/web_oauth.rs must contain ${requiredWebOAuthSymbol}.`);
  }
}

const oauthConfigSource = readFileSync(join(process.cwd(), "src-tauri/src/commands/oauth_config.rs"), "utf8");
if (!oauthConfigSource.includes("GITHUB_CLIENT_SECRET")) {
  failures.push("src-tauri/src/commands/oauth_config.rs must contain GITHUB_CLIENT_SECRET.");
}

const commandsSource = readFileSync(join(process.cwd(), "src-tauri/src/commands.rs"), "utf8");
if (!commandsSource.includes("mod oauth_callback")) {
  failures.push("src-tauri/src/commands.rs must contain mod oauth_callback.");
}
for (const forbiddenCommand of ["complete_github_login", "cancel_github_login"]) {
  if (commandsSource.includes(forbiddenCommand)) {
    failures.push(`src-tauri/src/commands.rs must not contain ${forbiddenCommand}.`);
  }
}

function sourceFiles(root) {
  let entries;
  try {
    entries = readdirSync(root, { withFileTypes: true });
  } catch {
    failures.push(`Unable to recursively scan source directory: ${root}.`);
    return [];
  }
  return entries.flatMap((entry) => {
    const path = join(root, entry.name);
    return entry.isDirectory() ? sourceFiles(path) : [path];
  });
}

function readSourceFile(path) {
  try {
    return { path, source: readFileSync(path, "utf8") };
  } catch {
    failures.push(`Unable to read recursively scanned source: ${path}.`);
    return null;
  }
}

const frontendTextExtensions = new Set([
  ".ts",
  ".tsx",
  ".js",
  ".jsx",
  ".mjs",
  ".cjs",
  ".mts",
  ".cts",
  ".json",
  ".css",
  ".html",
  ".svg",
]);
const deviceFlowMarkers = [
  "device_code",
  "device_login",
  "device_flow_disabled",
  "GitHubDevice",
  "complete_github_login",
  "cancel_github_login",
  "login.device",
  "GitHubDeviceLoginStore",
  "PendingGitHubLogin",
  "GitHubPollWaitOutcome",
  "GitHubDeviceCode",
  "GitHubDeviceTokenPoll",
  "GitHubDeviceFlowError",
  "GitHubDeviceFlowErrorKind",
  "GitHubOAuthClient",
];
const frontendSources = sourceFiles(join(process.cwd(), "frontend/src"))
  .filter((path) => frontendTextExtensions.has(path.slice(path.lastIndexOf(".")).toLowerCase()))
  .map(readSourceFile)
  .filter(Boolean);
for (const forbiddenFrontendSymbol of [
  "client_secret",
  "code_verifier",
  "access_token",
  "github_token",
  "GitHubDeviceLoginDialog",
  ...deviceFlowMarkers,
]) {
  const sourceWithSymbol = frontendSources.find(({ source }) => source.includes(forbiddenFrontendSymbol));
  if (sourceWithSymbol) {
    failures.push(
      `Frontend source must not contain ${forbiddenFrontendSymbol}: ${sourceWithSymbol.path}.`,
    );
  }
}

const activeRustSources = sourceFiles(join(process.cwd(), "src-tauri/src"))
  .filter((path) => path.endsWith(".rs"))
  .map(readSourceFile)
  .filter(Boolean);
for (const forbiddenDeviceFlowSymbol of deviceFlowMarkers) {
  const sourceWithSymbol = activeRustSources.find(({ source }) => source.includes(forbiddenDeviceFlowSymbol));
  if (sourceWithSymbol) {
    failures.push(
      `Active Rust source must not contain ${forbiddenDeviceFlowSymbol}: ${sourceWithSymbol.path}.`,
    );
  }
}

const secretStorageDoc = readFileSync(
  join(process.cwd(), "docs/security/secret-storage.md"),
  "utf8",
);
for (const phrase of ["OS keyring", "migration compatibility", "Manual release validation"]) {
  if (!secretStorageDoc.includes(phrase)) {
    failures.push(`Secret storage documentation must mention ${phrase}.`);
  }
}

const manualValidationDoc = readFileSync(
  join(process.cwd(), "docs/release/manual-validation.md"),
  "utf8",
);
const normalizeDocumentation = (source) => source.replace(/[*`]/g, "").replace(/\s+/g, " ").trim();

const oauthSetupDocs = [
  [
    "README.md",
    readFileSync(join(process.cwd(), "README.md"), "utf8"),
    [
      "Copy-Item .env.example .env",
      "STARTOOLS_GITHUB_CLIENT_ID",
      "STARTOOLS_GITHUB_CLIENT_SECRET",
      "http://127.0.0.1/github/oauth/callback",
      "Process environment variables override",
      "release build must receive both OAuth variables",
      "must each use their own OAuth App",
      "Revoke and replace any Client Secret",
    ],
  ],
  [
    "README.zh-CN.md",
    readFileSync(join(process.cwd(), "README.zh-CN.md"), "utf8"),
    [
      "Copy-Item .env.example .env",
      "STARTOOLS_GITHUB_CLIENT_ID",
      "STARTOOLS_GITHUB_CLIENT_SECRET",
      "http://127.0.0.1/github/oauth/callback",
      "进程环境变量会覆盖",
      "release 构建都必须",
      "同时提供两个 OAuth 变量",
      "必须各自使用自己的 OAuth App",
      "都必须撤销并替换",
    ],
  ],
  [
    "CONTRIBUTING.md",
    readFileSync(join(process.cwd(), "CONTRIBUTING.md"), "utf8"),
    [
      "Copy-Item .env.example .env",
      "STARTOOLS_GITHUB_CLIENT_ID",
      "STARTOOLS_GITHUB_CLIENT_SECRET",
      "http://127.0.0.1/github/oauth/callback",
      "Process environment variables override",
      "release build must receive both OAuth variables",
      "Official releases use the official project's OAuth App",
      "fork maintainers must create and configure their own OAuth App",
      "Revoke and replace any Client Secret",
    ],
  ],
  [
    "docs/release/manual-validation.md",
    manualValidationDoc,
    [
      "GitHub Web OAuth",
      "http://127.0.0.1/github/oauth/callback",
      "Deny authorization",
      "at least five minutes",
      "Click GitHub sign-in repeatedly",
      "Restart the app",
      "Run a real Star sync",
      "reauthorization is requested",
      "local library remain present",
      "legacy plaintext columns are empty or NULL",
      "both values match",
      "WebView payloads, logs",
      "Client Secret",
      "Credential Boundaries",
      "Ollama Without API Key",
      "Release Installers",
    ],
  ],
];
for (const [path, source, contractMarkers] of oauthSetupDocs) {
  const normalized = normalizeDocumentation(source);
  for (const [contractIndex, contract] of contractMarkers.entries()) {
    if (!normalized.includes(contract)) {
      failures.push(`${path} is missing documentation contract ${contractIndex + 1}.`);
    }
  }
}

for (const [path, source] of oauthSetupDocs) {
  if (source.includes("GitHub Device Flow")) {
    failures.push(`${path} must not document GitHub Device Flow.`);
  }
}

const securityPolicy = readFileSync(join(process.cwd(), "SECURITY.md"), "utf8");
for (const phrase of [
  "https://github.com/nicett/startools/security/advisories/new",
  "seven days",
]) {
  if (!securityPolicy.includes(phrase)) {
    failures.push(`Security policy must mention ${phrase}.`);
  }
}

const signingDoc = readFileSync(join(process.cwd(), "docs/release/signing.md"), "utf8");
for (const phrase of ["WINDOWS_CERTIFICATE", "APPLE_CERTIFICATE", "APPLE_API_KEY_P8"]) {
  if (!signingDoc.includes(phrase)) {
    failures.push(`Release signing documentation must mention ${phrase}.`);
  }
}

if (failures.length > 0) {
  console.error(`Repository smoke checks failed:\n${failures.join("\n")}`);
  process.exit(1);
}

console.log("Repository smoke checks passed");
