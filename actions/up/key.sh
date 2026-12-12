#!/bin/bash
# The cache key and the SDK folder, as step outputs. The key holds what changes the cached files: the runner image,
# ddp's version (a new ddp may make its base differently), the API level and the CPU (x86_64 and arm64 images differ).
set -euo pipefail
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [ -z "$sdk" ]; then
  echo "ANDROID_HOME is not set: ddp needs the Android SDK" >&2
  exit 2
fi
version=$("$DDP_BIN" --version | awk '{print $2}')
echo "sdk=$sdk" >> "$GITHUB_OUTPUT"
echo "key=ddp-up-${ImageOS:-os}-${ImageVersion:-0}-${version}-api${API}-$(uname -m)-${EXTRA:-}" >> "$GITHUB_OUTPUT"
