#!/bin/bash
# Installs the system image when the cache had none, then `ddp up --background`: the serial goes to the step's
# output and to DDP_DEVICE, which every later ddp command takes as its device. What join needs goes to the environment.
set -euo pipefail
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
abi=x86_64
[ "$(uname -m)" = aarch64 ] && abi=arm64-v8a
# Only what is missing: sdkmanager also upgrades a package named that is already there, and a newer emulator
# refuses the snapshots an older one saved.
missing=()
[ -d "$sdk/system-images/android-$API/google_apis/$abi" ] || missing+=("system-images;android-$API;google_apis;$abi")
[ -x "$sdk/emulator/emulator" ] || missing+=("emulator")
[ -x "$sdk/platform-tools/adb" ] || missing+=("platform-tools")
if [ ${#missing[@]} -gt 0 ]; then
  sdkmanager="$sdk/cmdline-tools/latest/bin/sdkmanager"
  yes | "$sdkmanager" --licenses > /dev/null || true
  "$sdkmanager" "${missing[@]}" > /dev/null
fi
# UP_ARGS is split on spaces on purpose: it holds several arguments.
# shellcheck disable=SC2086
answer=$("$DDP_BIN" up --platform android --background --json --image "$API" $UP_ARGS) || {
  # With --json a refusal is on stdout, so it would end here unseen.
  echo "$answer" >&2
  exit 1
}
device=$(printf '%s' "$answer" | python3 -c 'import json, sys; print(json.load(sys.stdin)["device"])')
{
  echo "DDP_DEVICE=$device"
  echo "DDP_SDK=$sdk"
  echo "DDP_API=$API"
  echo "DDP_CACHE_KEY=$CACHE_KEY"
  echo "DDP_CACHE_HIT=${CACHE_HIT:-false}"
} >> "$GITHUB_ENV"
echo "device=$device" >> "$GITHUB_OUTPUT"
echo "$device boots in the background (ddp up --join $device)"
