# Public Privacy Cleanup Design

## Goal

Prepare the repository for its first public push without exposing developer-private
identity or machine information. Preserve the public project identity `nicett` where
it is required for repository URLs, package metadata, licensing, publishing, and
security contact links.

No version number, Git tag, GitHub Release, or release artifact will be created.

## Confirmed Findings

- The local `.env` file is ignored and has never been tracked by Git.
- No long-form GitHub token, fine-grained GitHub token, AWS access key, private key,
  or assigned OAuth client secret was found in the tracked tree or reachable diffs.
- All commits on `master` expose personal email addresses in author and committer
  metadata.
- Historical documentation and fixtures contain a developer machine username,
  absolute user paths, and a real GitHub numeric account identifier.
- The OAuth client ID is public application configuration and is not treated as a
  secret. The OAuth client secret remains local-only and must never be committed.
- The untracked PNG has no textual or EXIF metadata. Untracked documents and lock
  files are not part of the publication set and will not be staged implicitly.

## Identity Policy

The following public identity is intentionally retained:

- GitHub owner and repository links using `nicett`
- application publisher and copyright attribution
- license and security contact links
- package repository and homepage metadata

The following information must not be present in the published branch or its
history:

- personal email addresses
- developer workstation usernames or machine-specific home paths
- real numeric account identifiers used as fixtures or examples
- credentials, authorization codes, OAuth state values, tokens, or secrets

Commit author and committer email addresses will use
`nicett@users.noreply.github.com`. Repository-local Git configuration will use the
same address for future commits.

## Cleanup Strategy

Before rewriting anything, create a recovery bundle under `.git/`. The bundle is
local-only and cannot be included by a normal Git commit or push.

Rewrite reachable local history while preserving commit messages, timestamps,
parent relationships, and public attribution. The rewrite will:

1. replace personal author and committer emails with the no-reply address;
2. replace exact developer-private usernames and numeric identifiers in historical
   blobs with neutral fixture values;
3. retain public uses of `nicett` and the public OAuth client ID;
4. update every local branch that shares the project history so a later accidental
   `git push --all` cannot publish the old identities;
5. leave stash data local and unpushed unless the rewrite tool can update it without
   dropping entries.

After the rewrite, sanitize any remaining current-tree fixtures and documentation.
Add a repository privacy audit that detects credential signatures, non-placeholder
user-home paths, and disallowed commit email domains without embedding the removed
private values in source code.

## Untracked And Local Data

The existing untracked files will not be deleted, modified, staged, or pushed as
part of this work. The local `.env`, application data, build output, logs,
worktrees, and recovery bundle remain excluded from Git.

Only explicitly reviewed files will be staged. The final push will name `master`
explicitly; it will not use `--all`, `--mirror`, or `--tags`.

## Verification

The cleanup is accepted only when all of the following pass:

- current tracked-file privacy scan;
- full rewritten-history privacy and secret-pattern scan;
- author and committer metadata audit;
- `.env` reachability and ignore checks;
- repository privacy audit test;
- frontend tests and production build;
- Rust formatting, tests, Clippy, and project smoke checks;
- clean review of the exact commits and refs selected for publication;
- remote inspection confirming that only `master` will be pushed.

The online repository will be configured as `origin` only after local verification.
The final operation is a normal push of `master`, with no tag or release operation.

## Recovery And Failure Handling

If the rewrite changes unintended public branding, breaks tests, loses a branch, or
fails a privacy check, stop before configuring or pushing `origin`. Restore refs
from the local recovery bundle, correct the rewrite rules, and repeat verification.
The recovery bundle can be removed locally after the user confirms the published
history is correct.
