# Security Policy

## Supported Versions

StarTools is currently pre-1.0. Security fixes are made on the `master` branch until a formal release branch policy exists.

## Reporting a Vulnerability

Do not open a public issue for a suspected credential leak, remote code execution issue, OAuth vulnerability, or data deletion bug.

Report security issues privately to the repository owner. If GitHub private vulnerability reporting is enabled for the repository, use that channel first.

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
