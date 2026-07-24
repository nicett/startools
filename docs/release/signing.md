# Release Signing

Release jobs intentionally fail when platform signing credentials are absent. This prevents an
unsigned Windows or macOS installer from being published by mistake.

## Windows

Configure these GitHub Actions secrets:

- `WINDOWS_CERTIFICATE`: base64-encoded PFX certificate.
- `WINDOWS_CERTIFICATE_PASSWORD`: PFX export password.

The release job imports the certificate into the current-user certificate store, passes its
thumbprint to Tauri, signs with SHA-256, and uses DigiCert's timestamp service.

## macOS

Configure these GitHub Actions secrets:

- `APPLE_CERTIFICATE`: base64-encoded Developer ID Application P12 certificate.
- `APPLE_CERTIFICATE_PASSWORD`: P12 export password.
- `APPLE_API_ISSUER`: App Store Connect API issuer ID.
- `APPLE_API_KEY`: App Store Connect API key ID.
- `APPLE_API_KEY_P8`: complete contents of the matching private `.p8` key.

The release job creates a temporary keychain, imports the certificate, exports
`APPLE_SIGNING_IDENTITY`, writes the API key to a temporary file, and lets the Tauri bundler sign,
notarize, and staple the DMG.

## Rotation

Rotate certificates before expiry, update all related secrets together, and run a tagged release.
Validate the Windows Authenticode chain and macOS Gatekeeper/notarization status before publishing
release notes.
