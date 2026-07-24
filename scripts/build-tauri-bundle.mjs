import { readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

const bundles = process.argv[2];
if (!bundles) {
  console.error("Usage: node scripts/build-tauri-bundle.mjs <bundle-targets>");
  process.exit(2);
}

let configPath = "src-tauri/tauri.conf.json";

if (process.platform === "win32") {
  const thumbprint = process.env.WINDOWS_CERTIFICATE_THUMBPRINT?.trim();
  if (!thumbprint) {
    console.error("WINDOWS_CERTIFICATE_THUMBPRINT is required for signed Windows releases.");
    process.exit(2);
  }
  const signingConfigPath = join(tmpdir(), "startools-windows-signing.json");
  const config = JSON.parse(readFileSync(configPath, "utf8"));
  config.bundle.windows = {
    ...config.bundle.windows,
    certificateThumbprint: thumbprint,
    digestAlgorithm: "sha256",
    timestampUrl: "http://timestamp.digicert.com",
  };
  writeFileSync(
    signingConfigPath,
    JSON.stringify(config),
  );
  configPath = signingConfigPath;
}

const args = [
  "frontend/node_modules/@tauri-apps/cli/tauri.js",
  "build",
  "--config",
  configPath,
  "--bundles",
  bundles,
];

const result = spawnSync(process.execPath, args, {
  cwd: process.cwd(),
  env: process.env,
  stdio: "inherit",
});
process.exit(result.status ?? 1);
