#!/usr/bin/env bash
# Signs the opendocx release APK with the release key (zipalign + apksigner).
#
#   scripts/sign-apk.sh [unsigned.apk] [signed.apk]
#
# Defaults: the APK built by `pnpm tauri android build --apk`, signed into
# target/apk/opendocx_<version>.apk.
#
# The key is created ONCE (README, «Firmar el APK»), lives OUTSIDE the
# repository, is backed up, and signs every release: Android installs an
# update over the previous version only if both carry the same key (and the
# versionCode grows, see scripts/android-version.mjs).
#
# Settings come from a git-ignored keystore.properties at the repository root
# (or the file named in OPENDOCX_KEYSTORE_PROPERTIES), plain key=value lines:
#   storeFile=~/claves/opendocx-release.jks   (required, outside the repo)
#   keyAlias=opendocx                         (required)
#   storePassword=...   (optional: apksigner asks for it when missing)
#   keyPassword=...     (optional: defaults to storePassword)
#   certSha256=...      (optional but recommended: refuses any other key)
# Passwords go to apksigner through the environment: never printed, never on
# a command line. The file is read line by line, never executed.
# OPENDOCX_BUILD_TOOLS=/abs/path/build-tools/<version> pins zipalign and
# apksigner to that folder (CI sets it; see .github/workflows/android.yml).
set +x # never trace: the passwords pass through variables
set -euo pipefail

die() {
  printf 'sign-apk: %s\n' "$*" >&2
  exit 1
}

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
props="${OPENDOCX_KEYSTORE_PROPERTIES:-$root/keystore.properties}"

[[ -f "$props" ]] || die "no keystore.properties at $props. Create the release key first (README, «Firmar el APK»)."

# The settings file must never be committed.
props_real="$(cd "$(dirname "$props")" && pwd -P)/$(basename "$props")"
if [[ "$props_real" == "$root/"* ]] && command -v git >/dev/null 2>&1 && git -C "$root" rev-parse >/dev/null 2>&1; then
  if git -C "$root" ls-files --error-unmatch -- "$props_real" >/dev/null 2>&1 || ! git -C "$root" check-ignore -q -- "$props_real"; then
    die "$props is not git-ignored. It holds passwords: it must never be committed."
  fi
fi

# prop KEY: prints the value of KEY (Java-properties style "key=value" or "key: value").
prop() {
  local line
  while IFS= read -r line || [[ -n "$line" ]]; do
    line="${line%$'\r'}"
    [[ "$line" =~ ^[[:space:]]*([#!]|$) ]] && continue
    if [[ "$line" =~ ^[[:space:]]*"$1"[[:space:]]*[=:][[:space:]]*(.*)$ ]]; then
      printf '%s' "${BASH_REMATCH[1]}"
      return 0
    fi
  done <"$props"
  return 0
}

store_file="$(prop storeFile)"
key_alias="$(prop keyAlias)"
cert_expected="$(prop certSha256)"
[[ -n "$store_file" ]] || die "storeFile is missing in $props."
[[ -n "$key_alias" ]] || die "keyAlias is missing in $props."
store_file="${store_file/#\~/$HOME}"
[[ -f "$store_file" && -r "$store_file" ]] || die "the keystore $store_file does not exist or cannot be read. Without it no update can be signed: restore it from your backup."
store_real="$(cd "$(dirname "$store_file")" && pwd -P)/$(basename "$store_file")"
[[ "$store_real" != "$root/"* ]] || die "the keystore is inside the repository ($store_real). Move it outside (and keep a backup)."

# Android build tools. OPENDOCX_BUILD_TOOLS (CI signing job): the absolute path
# of ONE pinned build-tools folder, used as is, never a PATH lookup. Otherwise:
# from PATH, else the newest build-tools of the SDK.
build_tools="${OPENDOCX_BUILD_TOOLS:-}"
if [[ -n "$build_tools" && "$build_tools" != /* ]]; then
  die "OPENDOCX_BUILD_TOOLS must be an absolute path, not $build_tools."
fi
tool() {
  if [[ -n "$build_tools" ]]; then
    [[ -f "$build_tools/$1" && -x "$build_tools/$1" ]] || return 1
    printf '%s' "$build_tools/$1"
    return 0
  fi
  if command -v "$1" >/dev/null 2>&1; then
    command -v "$1"
    return 0
  fi
  local sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}" newest
  [[ -n "$sdk" && -d "$sdk/build-tools" ]] || return 1
  newest="$(find "$sdk/build-tools" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort -V | tail -n 1)"
  [[ -n "$newest" && -x "$sdk/build-tools/$newest/$1" ]] || return 1
  printf '%s' "$sdk/build-tools/$newest/$1"
}
zipalign="$(tool zipalign)" || die "zipalign not found${build_tools:+ in $build_tools}: install the Android SDK build-tools and set ANDROID_HOME."
apksigner="$(tool apksigner)" || die "apksigner not found${build_tools:+ in $build_tools}: install the Android SDK build-tools and set ANDROID_HOME."

version="$(node -p 'require(process.argv[1]).version' "$root/src-tauri/tauri.conf.json")"
in="${1:-$root/src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk}"
out="${2:-$root/target/apk/opendocx_${version}.apk}"
[[ -f "$in" ]] || die "no APK at $in. Build it first: pnpm tauri android build --apk"
mkdir -p "$(dirname "$out")"

aligned="$(mktemp "${TMPDIR:-/tmp}/opendocx-aligned.XXXXXX")"
trap 'rm -f "$aligned"' EXIT
"$zipalign" -f -p 4 "$in" "$aligned"

sign=(sign --ks "$store_file" --ks-key-alias "$key_alias" --v4-signing-enabled false --out "$out")
store_password="$(prop storePassword)"
key_password="$(prop keyPassword)"
if [[ -n "$store_password" ]]; then
  export OPENDOCX_STORE_PASSWORD="$store_password"
  export OPENDOCX_KEY_PASSWORD="${key_password:-$store_password}"
  sign+=(--ks-pass env:OPENDOCX_STORE_PASSWORD --key-pass env:OPENDOCX_KEY_PASSWORD)
fi
unset store_password key_password
"$apksigner" "${sign[@]}" "$aligned"
unset OPENDOCX_STORE_PASSWORD OPENDOCX_KEY_PASSWORD

"$apksigner" verify "$out"
normalise() { tr -d ': \t' | tr '[:upper:]' '[:lower:]'; }
cert="$("$apksigner" verify --print-certs "$out" | sed -n 's/.*certificate SHA-256 digest: *//p' | head -n 1 | normalise)"
[[ -n "$cert" ]] || die "could not read the certificate of $out."
if [[ -n "$cert_expected" ]]; then
  if [[ "$cert" != "$(printf '%s' "$cert_expected" | normalise)" ]]; then
    rm -f "$out"
    die "this key is NOT the opendocx release key (certificate $cert). Phones would refuse the update. Use the original keystore."
  fi
  printf 'sign-apk: signed with the release key: %s\n' "$out"
else
  printf 'sign-apk: signed: %s\n' "$out"
  printf 'sign-apk: add this line to keystore.properties so another key is never used by mistake:\n'
  printf 'certSha256=%s\n' "$cert"
fi
