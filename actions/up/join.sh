#!/bin/bash
# Waits for the background up and gives its answer; the step fails with the up's own code and reason.
set -euo pipefail
if [ -z "${DDP_DEVICE:-}" ]; then
  echo "no DDP_DEVICE: run this action with mode: start first" >&2
  exit 2
fi
"$DDP_BIN" up --join "$DDP_DEVICE"
