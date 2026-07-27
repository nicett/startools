import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";

import { scanCommitEmails, scanText } from "./privacy-audit.mjs";

test("privacy audit module imports without process.argv[1]", () => {
  const moduleUrl = new URL("./privacy-audit.mjs", import.meta.url).href;
  const result = spawnSync(
    process.execPath,
    [
      "--input-type=module",
      "--eval",
      `process.argv[1] = undefined; await import(${JSON.stringify(moduleUrl)});`,
    ],
    { encoding: "utf8" },
  );

  assert.equal(result.status, 0, result.stderr);
});

test("scanText accepts allowed example home paths and email domains", () => {
  assert.deepEqual(
    scanText("README.md", "C:\\Users\\developer\\project\ndev@example.com"),
    [],
  );
});

test("scanText detects GitHub tokens with 20-character suffixes", () => {
  const classicToken = ["gh", "p_"].join("") + "a".repeat(20);
  const fineGrainedToken = ["github", "_pat_"].join("") + "b".repeat(20);

  assert.deepEqual(scanText("tokens.txt", `${classicToken}\n${fineGrainedToken}`), [
    { path: "tokens.txt", rule: "github-token" },
  ]);
});

test("scanText ignores GitHub token prefixes with 19-character suffixes", () => {
  const classicPrefix = ["gh", "p_"].join("") + "a".repeat(19);
  const fineGrainedPrefix = ["github", "_pat_"].join("") + "b".repeat(19);

  assert.deepEqual(scanText("tokens.txt", `${classicPrefix}\n${fineGrainedPrefix}`), []);
});

test("scanText accepts double-escaped developer home paths in commands", () => {
  const command = String.raw`rg "C:\\Users\\developer\\project"`;

  assert.deepEqual(scanText("script.ps1", command), []);
});

test("scanText ignores home path fragments separated by source syntax", () => {
  const sourceFragment = 'const home = "C:\\\\Users\\\\${"\\\\alice"}";';

  assert.deepEqual(scanText("example.mjs", sourceFragment), []);
});

test("scanText detects rooted Windows and Unix paths with Unicode usernames", () => {
  const username = String.fromCodePoint(0x5F20, 0x4E09);
  const windowsPath = ["C:", "Users", username].join("\\");
  const unixPath = ["", "home", username].join("/");

  assert.deepEqual(scanText("windows.txt", windowsPath), [
    { path: "windows.txt", rule: "private-home-path" },
  ]);
  assert.deepEqual(scanText("unix.txt", unixPath), [
    { path: "unix.txt", rule: "private-home-path" },
  ]);
});

test("scanText ignores unrooted Windows and Unix home path fragments", () => {
  assert.deepEqual(
    scanText("notes.txt", "project/Users/alice\ntmp/home/alice"),
    [],
  );
});

test("scanText detects GitHub tokens and private Windows home paths", () => {
  const token = ["gh", "p_"].join("") + "a".repeat(36);
  const privateHome = ["C:", "Users", "alice"].join("\\");

  assert.deepEqual(scanText("notes.txt", `${token}\n${privateHome}`), [
    { path: "notes.txt", rule: "github-token" },
    { path: "notes.txt", rule: "private-home-path" },
  ]);
});

test("scanText detects AWS access IDs and private key headers", () => {
  const accessId = ["AK", "IA"].join("") + "A".repeat(16);
  const privateKeyHeader = ["-----BEGIN ", "PRIVATE KEY-----"].join("");

  assert.deepEqual(scanText("credentials.txt", `${accessId}\n${privateKeyHeader}`), [
    { path: "credentials.txt", rule: "aws-access-key-id" },
    { path: "credentials.txt", rule: "private-key-header" },
  ]);
});

test("scanText detects personal email addresses", () => {
  const personalAddress = ["owner", "personalmail.test"].join("@");

  assert.deepEqual(scanText("notes.txt", personalAddress), [
    { path: "notes.txt", rule: "personal-email" },
  ]);
});

test("scanText ignores asset names that resemble email addresses", () => {
  assert.deepEqual(scanText("assets.css", "background: url(icon@2x.png)"), []);
});

test("scanText ignores alphabetic asset variants that resemble email addresses", () => {
  assert.deepEqual(scanText("assets.css", "background: url(icon@dark.png)"), []);
});

test("scanText accepts synthetic example.test addresses", () => {
  assert.deepEqual(scanText("tests.rs", "tester@example.test"), []);
});

test("scanCommitEmails accepts no-reply addresses and rejects personal addresses", () => {
  const personalAddress = ["owner", "personalmail.test"].join("@");

  assert.deepEqual(scanCommitEmails("123+dev@users.noreply.github.com\r\n"), []);
  assert.deepEqual(scanCommitEmails(`${personalAddress}\r\n`), [
    { path: "git-history", rule: "personal-commit-email" },
  ]);
});
