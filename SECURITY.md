# Security Policy

## Supported Versions

StarTools is currently pre-1.0. Security fixes are made on the `master` branch until a formal release branch policy exists.

## Reporting a Vulnerability

Do not open a public issue for a suspected credential leak, remote code execution issue, OAuth vulnerability, or data deletion bug.

Report security issues through [GitHub private vulnerability reporting](https://github.com/nicett/startools/security/advisories/new).
Include affected versions, reproduction steps, impact, and any suggested mitigation. If private
reporting is temporarily unavailable, contact the repository owner privately instead of opening a
public issue.

The maintainer aims to acknowledge a new report within seven days. Investigation and remediation
timelines depend on severity and reproducibility; updates will be provided through the private
advisory until coordinated disclosure is appropriate.

## Credentials and Local Data

StarTools stores user-provided GitHub OAuth settings, GitHub access tokens, AI API keys, SQLite data, and vector indexes locally in the application data directory. Treat that directory as sensitive local user data.

Never commit:

- `.env` or `.env.*`
- `startools-data/`
- account SQLite databases
- LanceDB vector indexes
- GitHub tokens
- AI provider API keys
- OAuth client secrets

The repository `.gitignore` excludes common local data and credential files, but contributors are still responsible for checking staged changes before committing.

## OAuth Scope

The default GitHub OAuth scope is `read:user user:email`. StarTools does not request the broad `repo` scope by default.
