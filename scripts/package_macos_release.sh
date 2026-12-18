#!/usr/bin/env bash
set -euo pipefail

: "${APPLE_CERTIFICATE:?}" "${APPLE_CERTIFICATE_PASSWORD:?}" \
  "${APPLE_API_KEY:?}" "${APPLE_API_ISSUER:?}" "${APPLE_API_KEY_BASE64:?}" "${ARCH:?}"
case "$ARCH:$(uname -m)" in arm64:arm64|x64:x86_64) ;; *) exit 1 ;; esac
umask 077
scratch="$(mktemp -d "${RUNNER_TEMP:?}/llm-wiki-sign.XXXXXX")"
keychain="$scratch/signing.keychain-db"
original_keychains=()
while IFS= read -r item; do
  item="${item#*\"}"
  original_keychains+=("${item%\"*}")
done < <(security list-keychains -d user)
cleanup() {
  security list-keychains -d user -s "${original_keychains[@]}" || true
  security delete-keychain "$keychain" 2>/dev/null || true
  rm -rf "$scratch"
}
trap cleanup EXIT
printf '%s' "$APPLE_CERTIFICATE" | base64 -D > "$scratch/identity.p12"
printf '%s' "$APPLE_API_KEY_BASE64" | base64 -D > "$scratch/notary.p8"
unset APPLE_CERTIFICATE APPLE_API_KEY_BASE64
password="$(openssl rand -hex 24)"
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 10800 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security list-keychains -d user -s "$keychain" "${original_keychains[@]}"
security import "$scratch/identity.p12" -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
unset APPLE_CERTIFICATE_PASSWORD
security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" >/dev/null
identity="$(security find-identity -v -p codesigning "$keychain" | awk '/"Developer ID Application:/ { print $2 }')"
[[ "$identity" =~ ^[A-Fa-f0-9]{40}$ ]] || { echo "::error::Expected exactly one Developer ID Application identity"; exit 1; }
export LLM_WIKI_CODESIGN_IDENTITY="$identity"
export APPLE_API_KEY_PATH="$scratch/notary.p8"

npm run tauri:build -- --ci --bundles app
app="src-tauri/target/release/bundle/macos/LLM Wiki.app"
xcrun stapler validate "$app"
lipo -verify_arch "$(uname -m)" "$app/Contents/MacOS/llm-wiki-desktop"
version="$(node -p "require('./src-tauri/tauri.conf.json').version")"
mkdir -p release-installers
dmg="release-installers/LLM-Wiki-${version}-macos-${ARCH}.dmg"
mkdir "$scratch/staging"
ditto "$app" "$scratch/staging/LLM Wiki.app"
ln -s /Applications "$scratch/staging/Applications"
hdiutil create -ov -format UDZO -volname "LLM Wiki" -srcfolder "$scratch/staging" "$dmg"
codesign --force --sign "$identity" "$dmg"
xcrun notarytool submit "$dmg" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER" --wait
xcrun stapler staple "$dmg"
xcrun stapler validate "$dmg"
hdiutil verify "$dmg"
