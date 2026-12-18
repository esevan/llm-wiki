# Desktop releases

**English** | [한국어](desktop-releases.ko.md)

The **Desktop installers** GitHub Actions workflow packages Windows x64
(MSI and NSIS), Debian/Ubuntu x64 (DEB), and macOS (Apple silicon and Intel
DMGs). The `release/desktop-installers` branch produces Actions artifacts
for inspection without publishing a release.

macOS requires a Developer ID Application certificate and Apple
notarization. Configure these GitHub Actions secrets before running it:

| Secret | Value |
| --- | --- |
| `APPLE_CERTIFICATE` | Base64 of a password-protected Developer ID Application PKCS#12 |
| `APPLE_CERTIFICATE_PASSWORD` | Password for that PKCS#12 |
| `APPLE_API_KEY` | App Store Connect API key ID |
| `APPLE_API_ISSUER` | App Store Connect issuer ID |
| `APPLE_API_KEY_BASE64` | Base64 of the notarization API key's `.p8` file |

Use Actions secrets, not code, release notes, or chat. The runner imports the
certificate into a temporary keychain. The app and disk image must pass
notarization validation. The Windows packages are not Authenticode-signed.

For public distribution, tag a reviewed commit with `v<version>`, matching
`src-tauri/tauri.conf.json`. The tagged workflow creates a draft only after
all packages are available and the frontend regression suite passes.
Check the exact files and SHA-256 sums, smoke-test installation, then
publish the draft manually. Do not retag a published version.
