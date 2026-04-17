import { existsSync } from "node:fs";
import { join } from "node:path";

const required = [
  "frontend/src/App.tsx",
  "frontend/src/components/CollectionGallery.tsx",
  "frontend/src/components/ProgressPanel.tsx",
  "frontend/src/components/SettingsPage.tsx",
  "src-tauri/src/commands.rs",
  "src-tauri/src/storage/migrations.rs",
  "src-tauri/src/tasks/runner.rs",
];

const missing = required.filter((file) => !existsSync(join(process.cwd(), file)));

if (missing.length > 0) {
  console.error(`Missing required files:\n${missing.join("\n")}`);
  process.exit(1);
}

console.log("E2E smoke file check passed");
