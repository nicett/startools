# Public Privacy Cleanup Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove developer-private identity and workstation data from every publishable Git ref, add a privacy regression check, and publish only `master` to the existing GitHub repository.

**Architecture:** Create a verified local Git bundle before any destructive operation, then use `git-filter-repo` with local-only generated mailmap and replacement files to rewrite every local branch while preserving public `nicett` attribution. Add an isolated Node.js privacy scanner for tracked files and an opt-in history mode, verify the complete application, and configure/push `origin` only after all local gates pass.

**Tech Stack:** Git 2.49+, Python 3.13 and `git-filter-repo`, Node.js 22, npm, Rust/Cargo, GitHub Actions

---

## File Map

- Create `scripts/privacy-audit.mjs`: scan tracked text files for credential signatures, personal email domains, and non-placeholder home paths; optionally audit branch commit metadata.
- Create `scripts/privacy-audit.test.mjs`: unit-test clean and unsafe scanner inputs without containing real developer data.
- Modify `package.json`: expose `privacy:audit` and `privacy:test` commands.
- Modify `.github/workflows/ci.yml`: run the tracked-file privacy audit before builds and tests.
- Rewrite Git object and ref metadata: author/committer emails, workstation username text, and the real numeric account fixture across all local branch history.
- Do not modify or stage the existing untracked files.

### Task 1: Establish Recovery And Publication Boundaries

**Files:**
- Create locally only: `.git/privacy-prewrite.bundle`
- Create locally only: `.git/privacy-local-backup/`
- Create locally only: `refs/privacy-backup/*`
- Inspect: `.gitignore`
- Inspect: all refs and working-tree status

- [ ] **Step 1: Verify the working tree has only the known untracked files**

Run:

```powershell
git status --short --branch
git diff --check
git diff --cached --check
```

Expected: branch is `master`; no tracked or staged changes; only the four previously audited untracked files are listed.

- [ ] **Step 2: Verify `.env` is ignored and unreachable**

Run:

```powershell
git check-ignore -v .env
git log --all --format='%h' -- .env
git rev-list --objects --all | Select-String -Pattern ' \.env$'
```

Expected: `.gitignore` ignores `.env`; both history commands produce no commit or object.

- [ ] **Step 3: Protect stash, detached-worktree, and untracked state**

Run:

```powershell
if (@(git for-each-ref --format='%(refname)' refs/privacy-backup).Count -ne 0) {
  throw 'Privacy backup refs already exist.'
}
$stashEntries = @(git stash list --format='%gd')
if ($stashEntries.Count -ne 3) { throw 'Unexpected stash count.' }
for ($index = 0; $index -lt $stashEntries.Count; $index++) {
  $oid = git rev-parse "stash@{$index}"
  git update-ref "refs/privacy-backup/stash-$index" $oid
}
$detached = (Resolve-Path '.worktrees/review-temp-fastembed-parent').Path
$detachedHead = git -C $detached rev-parse HEAD
git update-ref refs/privacy-backup/detached-head $detachedHead
$dirtySnapshot = git -C $detached stash create 'privacy rewrite safety snapshot'
if (-not $dirtySnapshot) { throw 'Dirty detached snapshot was not created.' }
git update-ref refs/privacy-backup/detached-dirty $dirtySnapshot

$backupRoot = Join-Path (Resolve-Path .git) 'privacy-local-backup'
$untrackedRoot = Join-Path $backupRoot 'untracked'
New-Item -ItemType Directory -Path $untrackedRoot -Force | Out-Null
$untracked = @(git ls-files --others --exclude-standard)
if ($untracked.Count -ne 4) { throw 'Unexpected untracked-file count.' }
foreach ($relative in $untracked) {
  $destination = Join-Path $untrackedRoot $relative
  New-Item -ItemType Directory -Path (Split-Path $destination -Parent) -Force |
    Out-Null
  Copy-Item -LiteralPath $relative -Destination $destination
  $sourceHash = (Get-FileHash -LiteralPath $relative -Algorithm SHA256).Hash
  $backupHash = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash
  if ($sourceHash -ne $backupHash) { throw "Backup hash mismatch for $relative" }
}
```

Expected: every stash entry, the detached HEAD, and the detached dirty state has a dedicated backup ref. All four untracked files have hash-identical copies under `.git/privacy-local-backup/`.

- [ ] **Step 4: Create the local recovery bundle**

Run:

```powershell
$bundle = Join-Path (Resolve-Path .git) 'privacy-prewrite.bundle'
git bundle create $bundle --all
git bundle verify $bundle
```

Expected: bundle verification reports every local branch, stash backup, detached backup, and dirty snapshot as complete. The bundle is under `.git` and cannot be staged.

- [ ] **Step 5: Record pre-rewrite invariants without printing private values**

Run:

```powershell
$branchCount = @(git for-each-ref --format='%(refname)' refs/heads).Count
$stashCount = @(git stash list).Count
$masterCount = git rev-list --count master
$backupRefCount = @(git for-each-ref --format='%(refname)' refs/privacy-backup).Count
"branches=$branchCount stashes=$stashCount backup_refs=$backupRefCount master_commits=$masterCount"
```

Expected: three branches, three stash entries, five backup refs, and the current `master` commit count. Save the counts in the task log, not in a tracked file.

### Task 2: Rewrite Publishable Git History

**Files:**
- Create locally only: `.git/privacy-mailmap`
- Create locally only: `.git/privacy-replacements.txt`
- Create temporarily: `.worktrees/privacy-rewrite-staging.git`
- Rewrite: `refs/heads/master`
- Rewrite: all other refs under `refs/heads/`
- Preserve locally: `refs/stash`
- Preserve unchanged: dirty detached linked worktrees

- [ ] **Step 1: Install and identify `git-filter-repo`**

Run:

```powershell
py -m pip install --user git-filter-repo==2.47.0
py -m git_filter_repo --version
```

Expected: installation succeeds and the installed package version is exactly `2.47.0`.

- [ ] **Step 2: Generate a local-only mailmap from historical commit emails**

Run:

```powershell
$noreply = 'nicett@users.noreply.github.com'
$emails = @(git log --all --format='%ae%n%ce' | Where-Object {
  $_ -and $_ -ne $noreply
} | Sort-Object -Unique)
if ($emails.Count -eq 0) { throw 'Expected private historical commit emails.' }
$mailmap = Join-Path (Resolve-Path .git) 'privacy-mailmap'
$mailmapLines = @($emails | ForEach-Object { "nicett <$noreply> <$_>" })
[IO.File]::WriteAllLines(
  $mailmap,
  $mailmapLines,
  [Text.UTF8Encoding]::new($false)
)
"mailmap_entries=$($emails.Count)"
```

Expected: one or more mappings are generated; no email value is printed.

- [ ] **Step 3: Generate local-only blob replacement rules without recording private literals in tracked files**

Run:

```powershell
$noreply = 'nicett@users.noreply.github.com'
$emails = @(git log --all --format='%ae%n%ce' | Where-Object {
  $_ -and $_ -ne $noreply
} | Sort-Object -Unique)
$identityLine = git grep -h -E 'github_user_id = [0-9]{7,}' HEAD -- docs |
  Select-Object -First 1
$match = [regex]::Match($identityLine, 'github_user_id = ([0-9]{7,})')
if (-not $match.Success) { throw 'Could not derive the audited numeric fixture.' }
$digitPattern = (($match.Groups[1].Value.ToCharArray() | ForEach-Object {
  [regex]::Escape([string]$_)
}) -join '_?')
$userPattern = [regex]::Escape($env:USERNAME)
$rules = @(
  "regex:(?i)\\b$userPattern\\b==>developer"
  "regex:$digitPattern==>1000001"
)
$rules += $emails | ForEach-Object { "literal:$($_)==>$noreply" }
$replacementFile = Join-Path (Resolve-Path .git) 'privacy-replacements.txt'
[IO.File]::WriteAllLines(
  $replacementFile,
  $rules,
  [Text.UTF8Encoding]::new($false)
)
"replacement_rules=$($rules.Count)"
```

Expected: rules cover the workstation username, compact or underscored numeric fixture, and every historical email. The command prints only the rule count.

- [ ] **Step 4: Rewrite every branch in an isolated bare mirror**

Run:

```powershell
$staging = Join-Path (Resolve-Path .worktrees) 'privacy-rewrite-staging.git'
if (Test-Path -LiteralPath $staging) {
  throw 'Privacy rewrite staging repository already exists.'
}
git clone --mirror .git/privacy-prewrite.bundle $staging
$refs = @(git -C $staging for-each-ref --format='%(refname)' refs/heads)
if ($refs.Count -ne 3) { throw "Unexpected staged branch count: $($refs.Count)" }
$repoRoot = (Resolve-Path '.').Path
Push-Location $staging
py -m git_filter_repo --force --dry-run `
  --refs $refs `
  --mailmap (Join-Path $repoRoot '.git/privacy-mailmap') `
  --replace-text (Join-Path $repoRoot '.git/privacy-replacements.txt')
$refMap = Join-Path $staging 'filter-repo/ref-map'
if (-not (Test-Path -LiteralPath $refMap)) { throw 'Dry-run ref map is missing.' }
$mappedHeads = @(Get-Content -LiteralPath $refMap | Select-String ' refs/heads/')
if ($mappedHeads.Count -ne 3) { throw 'Dry-run did not map exactly three heads.' }
py -m git_filter_repo --force `
  --refs $refs `
  --mailmap (Join-Path $repoRoot '.git/privacy-mailmap') `
  --replace-text (Join-Path $repoRoot '.git/privacy-replacements.txt')
Pop-Location
```

Expected: all three branch refs are rewritten inside the isolated mirror. The main repository, its linked worktrees, `refs/stash`, and the dirty detached worktree have not changed yet.

- [ ] **Step 5: Import and activate the rewritten branch heads**

Run:

```powershell
$staging = Join-Path (Resolve-Path .worktrees) 'privacy-rewrite-staging.git'
$branchMap = [ordered]@{
  'master' = (Resolve-Path '.').Path
  'feature/embedding-index-jobs' = (Resolve-Path '.worktrees/embedding-index-jobs').Path
  'job-runtime-migration' = (Resolve-Path '.worktrees/job-runtime-migration').Path
}
$oldOids = @{}
foreach ($entry in $branchMap.GetEnumerator()) {
  $oldOids[$entry.Key] = git rev-parse "refs/heads/$($entry.Key)"
}
foreach ($entry in $branchMap.GetEnumerator()) {
  $safeName = $entry.Key -replace '/', '-'
  git -c maintenance.auto=false fetch `
    --no-tags `
    --no-write-fetch-head `
    --no-recurse-submodules `
    --no-auto-maintenance `
    $staging `
    "+refs/heads/$($entry.Key):refs/privacy-stage/heads/$safeName"
  if ($LASTEXITCODE -ne 0) { throw "Failed to import $($entry.Key)." }
}
foreach ($entry in $branchMap.GetEnumerator()) {
  $safeName = $entry.Key -replace '/', '-'
  $status = @(git -C $entry.Value status --short --untracked-files=no)
  if ($status.Count -ne 0) { throw "Worktree $($entry.Key) has tracked changes." }
  $currentBranch = git -C $entry.Value branch --show-current
  $currentOid = git -C $entry.Value rev-parse HEAD
  if ($currentBranch -ne $entry.Key -or $currentOid -ne $oldOids[$entry.Key]) {
    throw "Worktree $($entry.Key) moved after preflight."
  }
  git -C $entry.Value reset --keep "refs/privacy-stage/heads/$safeName"
  if ($LASTEXITCODE -ne 0) { throw "Failed to activate $($entry.Key)." }
}
```

Expected: `master` and both clean linked branch worktrees point to their rewritten commits. The detached dirty worktree remains on its original detached commit with its modification intact.

- [ ] **Step 6: Set future repository-local commit identity**

Run:

```powershell
git config --local user.name nicett
git config --local user.email nicett@users.noreply.github.com
git config --local push.default simple
```

Expected: local email ends in `@users.noreply.github.com` and `push.default` is `simple`.

- [ ] **Step 7: Verify rewritten refs and remove temporary rewrite data**

Run:

```powershell
$badEmails = @(git log --branches --format='%ae%n%ce' | Where-Object {
  $_ -and $_ -notlike '*@users.noreply.github.com'
} | Sort-Object -Unique)
if ($badEmails.Count -ne 0) { throw 'Non-no-reply commit metadata remains.' }
$branchCount = @(git for-each-ref --format='%(refname)' refs/heads).Count
if ($branchCount -ne 3) { throw 'A local branch was lost during rewrite.' }
$dirtyDetached = (Resolve-Path '.worktrees/review-temp-fastembed-parent').Path
if (@(git -C $dirtyDetached status --short).Count -eq 0) {
  throw 'Expected the detached worktree modification to remain untouched.'
}
git for-each-ref --format='%(refname)' refs/privacy-stage |
  ForEach-Object { git update-ref -d $_ }
$gitDir = Resolve-Path .git
$mailmap = Join-Path $gitDir 'privacy-mailmap'
$replacements = Join-Path $gitDir 'privacy-replacements.txt'
Remove-Item -LiteralPath $mailmap, $replacements
git status --short --branch
```

Expected: all branch history uses no-reply metadata; temporary replacement inputs and imported refs are removed. Keep the isolated mirror and recovery data until the remote push has been verified.

### Task 3: Add A Privacy Regression Scanner

**Files:**
- Create temporarily: `.worktrees/public-privacy-cleanup`
- Create: `scripts/privacy-audit.mjs`
- Create: `scripts/privacy-audit.test.mjs`
- Modify: `package.json`
- Modify: `.github/workflows/ci.yml`

- [ ] **Step 1: Create and verify the isolated implementation worktree**

Run from the main repository:

```powershell
git check-ignore -q .worktrees
if ($LASTEXITCODE -ne 0) { throw '.worktrees must be ignored.' }
$implementation = '.worktrees/public-privacy-cleanup'
if (Test-Path -LiteralPath $implementation) {
  throw 'Implementation worktree already exists.'
}
git worktree add $implementation -b codex/public-privacy-cleanup master
npm --prefix "$implementation/frontend" ci
npm --prefix $implementation run smoke
npm --prefix $implementation run frontend:test
```

Expected: the worktree is created on `codex/public-privacy-cleanup`; dependencies install; smoke and frontend baseline tests pass.

- [ ] **Step 2: Write failing scanner unit tests**

Create `scripts/privacy-audit.test.mjs` with Node's built-in test runner. Test these exact contracts:

```javascript
import assert from "node:assert/strict";
import test from "node:test";

import { scanCommitEmails, scanText } from "./privacy-audit.mjs";

test("accepts public and synthetic content", () => {
  const exampleHome = String.raw`C:\Users` + String.raw`\example\AppData\Local`;
  assert.deepEqual(
    scanText("fixture.txt", exampleHome),
    [],
  );
  assert.deepEqual(scanText("fixture.txt", "dev@example.com"), []);
});

test("rejects credentials and private home paths", () => {
  const token = `ghp_${"a".repeat(36)}`;
  const privateHome = String.raw`C:\Users` + String.raw`\alice\project`;
  const findings = scanText(
    "fixture.txt",
    `${token}\n${privateHome}`,
  );
  assert.deepEqual(
    findings.map(({ rule }) => rule),
    ["github-token", "private-home-path"],
  );
});

test("rejects personal email domains", () => {
  const email = ["owner", "personalmail.test"].join("@");
  const findings = scanText("fixture.txt", email);
  assert.deepEqual(findings.map(({ rule }) => rule), ["personal-email"]);
});

test("history mode accepts only GitHub no-reply metadata", () => {
  assert.deepEqual(
    scanCommitEmails("nicett@users.noreply.github.com\n"),
    [],
  );
  const email = ["owner", "personalmail.test"].join("@");
  assert.equal(scanCommitEmails(`${email}\n`).length, 1);
});
```

- [ ] **Step 3: Run the tests and verify they fail**

Run:

```powershell
node --test scripts/privacy-audit.test.mjs
```

Expected: FAIL because `scripts/privacy-audit.mjs` does not exist.

- [ ] **Step 4: Implement the scanner**

Create `scripts/privacy-audit.mjs` with these interfaces and behavior:

```javascript
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const allowedHomeNames = new Set(["<user>", "developer", "example", "runneradmin", "user"]);
const allowedEmailDomains = new Set(["example.com", "users.noreply.github.com"]);

const credentialRules = [
  ["github-token", /\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})\b/g],
  ["aws-access-key", /\bAKIA[A-Z0-9]{16}\b/g],
  ["private-key", /-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----/g],
];

export function scanText(path, text) {
  const findings = [];
  for (const [rule, pattern] of credentialRules) {
    pattern.lastIndex = 0;
    if (pattern.test(text)) findings.push({ path, rule });
  }

  const homePattern = /(?:[A-Za-z]:\\Users\\|\/(?:Users|home)\/)([^\\/\s"'|]+)/gi;
  for (const match of text.matchAll(homePattern)) {
    if (!allowedHomeNames.has(match[1].toLowerCase())) {
      findings.push({ path, rule: "private-home-path" });
      break;
    }
  }

  const emailPattern = /\b[A-Z][A-Z0-9._%+-]*@([A-Z][A-Z0-9.-]*\.[A-Z]{2,})\b/gi;
  for (const match of text.matchAll(emailPattern)) {
    const domain = match[1].toLowerCase();
    if (!allowedEmailDomains.has(domain)) {
      findings.push({ path, rule: "personal-email" });
      break;
    }
  }
  return findings;
}

export function scanCommitEmails(text) {
  return text.split(/\r?\n/).filter(Boolean).flatMap((email) =>
    email.endsWith("@users.noreply.github.com")
      ? []
      : [{ path: "git-history", rule: "personal-email" }],
  );
}

function trackedFiles() {
  return execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" })
    .split("\0")
    .filter(Boolean);
}

function main() {
  const findings = [];
  for (const path of trackedFiles()) {
    const bytes = readFileSync(path);
    if (bytes.includes(0)) continue;
    findings.push(...scanText(path, bytes.toString("utf8")));
  }
  if (process.argv.includes("--history")) {
    const emails = execFileSync(
      "git",
      ["log", "--branches", "--format=%ae%n%ce"],
      { encoding: "utf8" },
    );
    findings.push(...scanCommitEmails(emails));
  }
  if (findings.length > 0) {
    for (const finding of findings) {
      console.error(`${finding.path}: ${finding.rule}`);
    }
    process.exitCode = 1;
  } else {
    console.log("Privacy audit passed.");
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main();
}
```

- [ ] **Step 5: Run scanner tests and confirm they pass**

Run:

```powershell
node --test scripts/privacy-audit.test.mjs
```

Expected: four tests pass.

- [ ] **Step 6: Wire scripts into npm and CI**

Add to the root `package.json` scripts:

```json
"privacy:audit": "node scripts/privacy-audit.mjs",
"privacy:test": "node --test scripts/privacy-audit.test.mjs"
```

Add this step after checkout and before Gitleaks in `.github/workflows/ci.yml`:

```yaml
      - name: Audit tracked files for developer privacy
        run: npm run privacy:audit
```

- [ ] **Step 7: Run both tracked-tree and history audits**

Run:

```powershell
npm run privacy:test
npm run privacy:audit
node scripts/privacy-audit.mjs --history
```

Expected: all commands pass without printing private values.

- [ ] **Step 8: Commit the regression guard**

Run:

```powershell
git add -- scripts/privacy-audit.mjs scripts/privacy-audit.test.mjs package.json .github/workflows/ci.yml
git diff --cached --check
git commit -m "chore: guard public repository privacy"
```

Expected: exactly four files are committed with the repository-local no-reply identity.

- [ ] **Step 9: Fast-forward master and remove the implementation worktree**

After specification and code-quality reviews approve the implementation, run from the main repository:

```powershell
git merge --ff-only codex/public-privacy-cleanup
git worktree remove .worktrees/public-privacy-cleanup
git branch -d codex/public-privacy-cleanup
```

Expected: `master` contains the privacy guard commit; the temporary worktree and feature branch are removed; the three pre-existing branch refs remain.

### Task 4: Verify Current Tree And Rewritten History

**Files:**
- Inspect: all tracked files and all branch history
- Do not inspect or print: `.env` contents

- [ ] **Step 1: Run strict secret-signature history scans**

Run one `git log --branches -G <pattern> --name-only --pretty=format:` scan for each of:

```text
gh[pousr]_[A-Za-z0-9]{20,}
github_pat_[A-Za-z0-9_]{20,}
AKIA[A-Z0-9]{16}
BEGIN (RSA |EC |OPENSSH )*PRIVATE KEY
(CLIENT_SECRET|client_secret|clientSecret)[^\n]{0,40}[0-9a-fA-F]{32,}
```

Expected: every scan returns no path. Do not print matched source lines if a scan fails; report only category and path.

- [ ] **Step 2: Verify branch and stash boundaries**

Run:

```powershell
git for-each-ref --format='%(refname)' refs/heads
git stash list --format='%gd %h %s'
git tag --list
git remote -v
```

Expected: three local branches remain; three stash entries remain local; there are no tags and no remote yet.

- [ ] **Step 3: Verify publication diff and untracked ownership**

Run:

```powershell
git status --short --branch
git show --stat --oneline HEAD
git diff HEAD^ -- scripts/privacy-audit.mjs scripts/privacy-audit.test.mjs package.json .github/workflows/ci.yml
```

Expected: only the privacy guard commit is new in the current tree; the four audited untracked files remain unstaged.

### Task 5: Run Full Project Verification

**Files:**
- Verify only; no source changes unless a failure reveals an implementation defect

- [ ] **Step 1: Run repository privacy and smoke checks**

Run:

```powershell
npm run privacy:test
npm run privacy:audit
node scripts/privacy-audit.mjs --history
npm run smoke
```

Expected: all checks pass.

- [ ] **Step 2: Run frontend tests and production build**

Run:

```powershell
npm run frontend:test
npm run frontend:build
```

Expected: all Vitest tests pass and Vite creates the production bundle.

- [ ] **Step 3: Run Rust formatting and static analysis**

Run:

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Expected: both commands exit successfully with no formatting diff or Clippy warning.

- [ ] **Step 4: Run the complete Rust test suite**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: all unit, integration, and documentation tests pass.

- [ ] **Step 5: Reconfirm final publication invariants**

Run:

```powershell
git status --short --branch
git tag --list
git log -1 --format='%an <%ae> / %cn <%ce>'
git bundle verify .git/privacy-prewrite.bundle
```

Expected: no tracked changes, no tags, current commit uses the no-reply identity, and the recovery bundle remains valid.

### Task 6: Configure GitHub And Push Only Master

**Files:**
- Modify locally only: `.git/config`
- Remote: `https://github.com/nicett/startools.git`

- [ ] **Step 1: Inspect the online repository without modifying it**

Run:

```powershell
$remoteRefs = @(git ls-remote --heads --tags https://github.com/nicett/startools.git)
if ($remoteRefs.Count -ne 0) {
  throw 'Remote repository is not empty; stop before configuring origin.'
}
```

Expected: no conflicting `master` history. If the repository contains any unexpected branch or tag, stop before adding the remote.

- [ ] **Step 2: Add and verify `origin`**

Run:

```powershell
git remote add origin https://github.com/nicett/startools.git
git remote get-url origin
git config --get push.default
```

Expected: URL is exact and push mode is `simple`.

- [ ] **Step 3: Preview the exact push refspec**

Run:

```powershell
git push --dry-run --no-follow-tags origin refs/heads/master:refs/heads/master
```

Expected: only `master -> master` is listed. No branch, tag, stash, or release ref appears.

- [ ] **Step 4: Push `master` and set upstream**

Run:

```powershell
git push --set-upstream --no-follow-tags origin refs/heads/master:refs/heads/master
```

Expected: the rewritten `master` is published successfully.

- [ ] **Step 5: Verify the remote after publication**

Run:

```powershell
git ls-remote --heads origin
git ls-remote --tags origin
git status --short --branch
```

Expected: remote has `refs/heads/master`, no tag is present, local `master` tracks `origin/master`, and the four local untracked files remain unpushed.

- [ ] **Step 6: Remove temporary rewrite refs and mirror after remote verification**

Run:

```powershell
git bundle verify .git/privacy-prewrite.bundle
git for-each-ref --format='%(refname)' refs/privacy-backup |
  ForEach-Object { git update-ref -d $_ }
$worktreeRoot = (Resolve-Path .worktrees).Path
$staging = Join-Path $worktreeRoot 'privacy-rewrite-staging.git'
$resolvedStaging = (Resolve-Path $staging).Path
if (-not $resolvedStaging.StartsWith(
  $worktreeRoot + [IO.Path]::DirectorySeparatorChar,
  [StringComparison]::OrdinalIgnoreCase
)) {
  throw 'Refusing to remove staging repository outside .worktrees.'
}
Remove-Item -LiteralPath $resolvedStaging -Recurse -Force
```

Expected: the temporary mirror and backup refs are removed only after successful publication. The verified recovery bundle and hash-identical untracked-file backup remain local under `.git` until the user confirms they can be deleted.

No `git tag`, GitHub Release, version bump, release workflow dispatch, `git push --all`, `git push --tags`, or `git push --mirror` command is permitted in this plan.
