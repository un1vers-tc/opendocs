#!/usr/bin/env bash
# Checks a built opendocx APK before it is shared (CI runs it on every build):
#   - application id es.opendocx.app (fixed forever: it names the app's data)
#   - versionCode as derived from the version (scripts/android-version.mjs)
#   - Auto Backup off and data-extraction rules present (nothing to Google Drive)
#   - no permission beyond INTERNET (LAN sync) and CAMERA (pairing QR)
#   - not debuggable (`adb run-as` would read the database and the keys)
# and prints targetSdkVersion.
#
#   scripts/check-apk.sh <app.apk> [expected-versionCode]
#
# OPENDOCX_BUILD_TOOLS=/abs/path/build-tools/<version>: use that aapt2 only.
set -euo pipefail

die() {
  printf 'check-apk: %s\n' "$*" >&2
  exit 1
}

apk="${1:-}"
expected_code="${2:-}"
[[ -f "$apk" ]] || die "usage: scripts/check-apk.sh <app.apk> [expected-versionCode]"

build_tools="${OPENDOCX_BUILD_TOOLS:-}"
if [[ -n "$build_tools" ]]; then
  [[ "$build_tools" == /* ]] || die "OPENDOCX_BUILD_TOOLS must be an absolute path, not $build_tools."
  aapt2="$build_tools/aapt2"
  [[ -f "$aapt2" && -x "$aapt2" ]] || die "aapt2 not found in $build_tools."
else
  aapt2="$(command -v aapt2 || true)"
fi
if [[ -z "$aapt2" ]]; then
  sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
  [[ -n "$sdk" && -d "$sdk/build-tools" ]] || die "aapt2 not found: install the Android SDK build-tools and set ANDROID_HOME."
  newest="$(find "$sdk/build-tools" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort -V | tail -n 1)"
  aapt2="$sdk/build-tools/$newest/aapt2"
  [[ -x "$aapt2" ]] || die "aapt2 not found in $sdk/build-tools/$newest."
fi

badging="$("$aapt2" dump badging "$apk")"
package_line="$(printf '%s\n' "$badging" | grep -m1 '^package:')"
[[ "$package_line" == *"name='es.opendocx.app'"* ]] || die "wrong application id: $package_line"
if [[ -n "$expected_code" && "$package_line" != *"versionCode='$expected_code'"* ]]; then
  die "versionCode is not $expected_code: $package_line"
fi

manifest="$("$aapt2" dump xmltree --file AndroidManifest.xml "$apk")"
printf '%s\n' "$manifest" | grep -Eq 'allowBackup\([^)]*\)=(\(type 0x12\))?(false|0x0+)\b' || die "android:allowBackup is not false."
printf '%s\n' "$manifest" | grep -q 'dataExtractionRules' || die "android:dataExtractionRules is missing."
# A release build has no debuggable attribute; anything but false fails.
if grep -qx 'application-debuggable' <<<"$badging" ||
  grep -E 'debuggable\(' <<<"$manifest" | grep -Eqv 'debuggable\([^)]*\)=(\(type 0x12\))?(false|0x0+)\b'; then
  die "the APK is debuggable (android:debuggable=true): never share it, build a release APK (pnpm tauri android build --apk)."
fi

allowed=(
  "android.permission.INTERNET"
  "android.permission.CAMERA"
  # Declared by androidx.core for the app's own receivers (signature level).
  "es.opendocx.app.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION"
)
extra=()
while IFS= read -r permission; do
  [[ -z "$permission" ]] && continue
  ok=false
  for allowed_permission in "${allowed[@]}"; do
    [[ "$permission" == "$allowed_permission" ]] && ok=true
  done
  $ok || extra+=("$permission")
done < <(printf '%s\n' "$badging" | sed -n "s/^uses-permission\(-sdk-23\)\{0,1\}: name='\([^']*\)'.*/\2/p" | sort -u)
((${#extra[@]} == 0)) || die "unexpected permissions (review them, then update scripts/check-apk.sh): ${extra[*]}"

target_sdk="$(sed -n "s/^targetSdkVersion:'\([0-9]*\)'.*/\1/p" <<<"$badging" | head -n 1)"
printf 'check-apk: targetSdkVersion %s\n' "${target_sdk:-unknown}"
printf 'check-apk: OK %s\n' "$package_line"
