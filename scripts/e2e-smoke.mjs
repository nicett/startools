import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

const required = [
  ".env.example",
  ".github/workflows/release.yml",
  "docs/release/manual-validation.md",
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
];

const missing = required.filter((file) => !existsSync(join(process.cwd(), file)));

if (missing.length > 0) {
  console.error(`Missing required files:\n${missing.join("\n")}`);
  process.exit(1);
}

function readJson(path) {
  return JSON.parse(readFileSync(join(process.cwd(), path), "utf8"));
}

const rootPackage = readJson("package.json");
const frontendPackage = readJson("frontend/package.json");
const tauriConfig = readJson("src-tauri/tauri.conf.json");
const defaultCapability = readJson("src-tauri/capabilities/default.json");

const failures = [];

const releaseWorkflow = readFileSync(join(process.cwd(), ".github/workflows/release.yml"), "utf8");
for (const phrase of ["windows-latest", "macos-latest", "ubuntu-latest", "npm run smoke"]) {
  if (!releaseWorkflow.includes(phrase)) {
    failures.push(`Release workflow must mention ${phrase}.`);
  }
}

const appSource = readFileSync(join(process.cwd(), "frontend/src/App.tsx"), "utf8");
for (const symbol of ["AppShell", "WorkspaceContent", "WorkspaceDrawers"]) {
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
for (const key of [
  "STARTOOLS_GITHUB_CLIENT_ID",
  "STARTOOLS_GITHUB_CLIENT_SECRET",
  "STARTOOLS_BOOTSTRAP_GITHUB_USER_ID",
  "STARTOOLS_BOOTSTRAP_GITHUB_LOGIN",
]) {
  if (!envExample.includes(key)) {
    failures.push(`.env.example is missing ${key}.`);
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
for (const phrase of [
  "GitHub OAuth",
  "Ollama Without API Key",
  "OS Keyring Persistence",
  "Release Installers",
]) {
  if (!manualValidationDoc.includes(phrase)) {
    failures.push(`Manual validation documentation must mention ${phrase}.`);
  }
}

if (failures.length > 0) {
  console.error(`E2E smoke checks failed:\n${failures.join("\n")}`);
  process.exit(1);
}

console.log("E2E smoke checks passed");
