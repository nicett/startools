import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const allowedHomeNames = new Set([
  "<user>",
  "developer",
  "example",
  "runneradmin",
  "user",
]);
const allowedEmailDomains = new Set([
  "example.com",
  "example.test",
  "users.noreply.github.com",
]);
const assetFileExtensions = new Set([
  "avif",
  "bmp",
  "gif",
  "ico",
  "jpeg",
  "jpg",
  "png",
  "svg",
  "webp",
]);

const githubTokenPattern = /\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})\b/;
const awsAccessIdPattern = /\b(?:AKIA|ASIA|A3T[A-Z]|AGPA|AIDA|AROA|AIPA|ANPA|ANVA|APKA)[A-Z0-9]{16}\b/;
const privateKeyHeaderPattern = new RegExp(
  ["-----BEGIN ", "(?:[A-Z0-9 ]+ )?", "PRIVATE KEY-----"].join(""),
);
const homePathPatterns = [
  /(?:^|(?<=[\s"'`([{=]))[A-Za-z]:[\\/]+Users[\\/]+([\p{L}\p{M}\p{N}._<>-]+)/gimu,
  /(?:^|(?<=[\s"'`([{=]))\/(?:Users|home)\/([\p{L}\p{M}\p{N}._<>-]+)/gimu,
];
const emailPattern = /\b[A-Z0-9._%+-]+@([A-Z][A-Z0-9-]*(?:\.[A-Z0-9-]+)+)\b/gi;

function finding(path, rule) {
  return { path, rule };
}

function hasPrivateHomePath(text) {
  for (const homePathPattern of homePathPatterns) {
    homePathPattern.lastIndex = 0;

    for (const match of text.matchAll(homePathPattern)) {
      if (!allowedHomeNames.has(match[1].toLowerCase())) {
        return true;
      }
    }
  }

  return false;
}

function hasPersonalEmail(text) {
  emailPattern.lastIndex = 0;

  for (const match of text.matchAll(emailPattern)) {
    const domain = match[1].toLowerCase();
    const extension = domain.slice(domain.lastIndexOf(".") + 1);

    if (
      !allowedEmailDomains.has(domain) &&
      !assetFileExtensions.has(extension)
    ) {
      return true;
    }
  }

  return false;
}

export function scanText(path, text) {
  const findings = [];

  if (githubTokenPattern.test(text)) {
    findings.push(finding(path, "github-token"));
  }
  if (awsAccessIdPattern.test(text)) {
    findings.push(finding(path, "aws-access-key-id"));
  }
  if (privateKeyHeaderPattern.test(text)) {
    findings.push(finding(path, "private-key-header"));
  }
  if (hasPrivateHomePath(text)) {
    findings.push(finding(path, "private-home-path"));
  }
  if (hasPersonalEmail(text)) {
    findings.push(finding(path, "personal-email"));
  }

  return findings;
}

export function scanCommitEmails(text) {
  return text.split(/\r?\n/).flatMap((email) => {
    const trimmedEmail = email.trim();

    if (
      !trimmedEmail ||
      trimmedEmail.toLowerCase().endsWith("@users.noreply.github.com")
    ) {
      return [];
    }

    return [finding("git-history", "personal-commit-email")];
  });
}

function trackedFiles() {
  const paths = execFileSync("git", ["ls-files", "-z"]);

  return paths
    .toString("utf8")
    .split("\0")
    .filter(Boolean);
}

function audit() {
  const findings = [];

  for (const path of trackedFiles()) {
    const contents = readFileSync(path);

    if (contents.includes(0)) {
      continue;
    }

    findings.push(...scanText(path, contents.toString("utf8")));
  }

  if (process.argv.includes("--history")) {
    const emails = execFileSync("git", [
      "log",
      "--branches",
      "--format=%ae%n%ce",
    ], { encoding: "utf8" });
    findings.push(...scanCommitEmails(emails));
  }

  return findings;
}

function main() {
  try {
    const findings = audit();

    if (findings.length === 0) {
      console.log("Privacy audit passed.");
      return;
    }

    for (const { path, rule } of findings) {
      console.error(`${path}: ${rule}`);
    }
    process.exitCode = 1;
  } catch {
    console.error("Privacy audit could not complete.");
    process.exitCode = 2;
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  main();
}
