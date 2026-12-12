#!/bin/bash
# start.sh on a fake SDK in a temp folder: sdkmanager is asked only for what is missing, so a package already there
# is never upgraded, and ddp gets --image with the API level. Nothing here touches a real SDK or boots anything.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

sdk="$work/sdk"
mkdir -p "$sdk/cmdline-tools/latest/bin" "$sdk/emulator" "$sdk/platform-tools" "$sdk/system-images/android-35/google_apis"
cat > "$sdk/cmdline-tools/latest/bin/sdkmanager" <<EOF
#!/bin/sh
echo "\$*" >> "$work/sdkmanager.calls"
EOF
cat > "$work/ddp" <<EOF
#!/bin/sh
echo "\$*" >> "$work/ddp.calls"
echo '{"platform":"android","device":"emulator-5560","background":true,"join":"ddp up --join emulator-5560"}'
EOF
printf '#!/bin/sh\n' > "$sdk/emulator/emulator"
printf '#!/bin/sh\n' > "$sdk/platform-tools/adb"
chmod +x "$sdk/cmdline-tools/latest/bin/sdkmanager" "$work/ddp" "$sdk/emulator/emulator" "$sdk/platform-tools/adb"

abi=x86_64
[ "$(uname -m)" = aarch64 ] && abi=arm64-v8a

start() {
  : > "$work/env"
  : > "$work/output"
  rm -f "$work/sdkmanager.calls" "$work/ddp.calls"
  ANDROID_HOME="$sdk" DDP_BIN="$work/ddp" API=35 UP_ARGS="--gpu software" CACHE_KEY=key CACHE_HIT=true \
    GITHUB_ENV="$work/env" GITHUB_OUTPUT="$work/output" "$here/start.sh" > /dev/null
}

fail() { echo "FAIL: $*" >&2; exit 1; }

# The image is missing, the emulator and adb are there: only the image is installed.
start
grep -qx -- "--licenses" "$work/sdkmanager.calls" || fail "no licenses call: $(cat "$work/sdkmanager.calls")"
grep -qx "system-images;android-35;google_apis;$abi" "$work/sdkmanager.calls" \
  || fail "the image alone was not asked for: $(cat "$work/sdkmanager.calls")"
grep -q "emulator\|platform-tools" "$work/sdkmanager.calls" && fail "an installed package was asked for: $(cat "$work/sdkmanager.calls")"
grep -qx -- "up --platform android --background --json --image 35 --gpu software" "$work/ddp.calls" \
  || fail "ddp was called as: $(cat "$work/ddp.calls")"
grep -qx "DDP_DEVICE=emulator-5560" "$work/env" || fail "no DDP_DEVICE: $(cat "$work/env")"
grep -qx "device=emulator-5560" "$work/output" || fail "no device output: $(cat "$work/output")"

# Everything is there: sdkmanager is not run at all.
mkdir -p "$sdk/system-images/android-35/google_apis/$abi"
start
[ ! -e "$work/sdkmanager.calls" ] || fail "sdkmanager ran with all installed: $(cat "$work/sdkmanager.calls")"

# A fresh runner without the emulator: it is installed, adb is not asked for again.
mv "$sdk/emulator" "$work/emulator-aside"
start
grep -qx "emulator" "$work/sdkmanager.calls" || fail "the missing emulator was not asked for: $(cat "$work/sdkmanager.calls")"
grep -q "platform-tools\|system-images" "$work/sdkmanager.calls" && fail "an installed package was asked for: $(cat "$work/sdkmanager.calls")"

echo ok
