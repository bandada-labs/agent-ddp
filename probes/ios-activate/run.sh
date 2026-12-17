#!/bin/bash
# What the Mac runner's ddp-dev job runs from the bundle's clone: probes/ios-activate/run.sh MODE RUN_FOLDER.
#   probe   prints the requests AccessibilityPlatformTranslation makes for the actions beyond a press, each done for
#           real on the sample in a simulator of its own (deleted at the end): the numbers `--action` needs on iOS
#   check   builds ddp and the sample, then checks `ddp activate` on a simulator of its own (deleted at the end)
# Each check prints PASS or FAIL with what it expected and got; the last line is RESULT PASS or RESULT FAIL.
set -euo pipefail
mode=${1:?probe or check}
run=${2:?run folder}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)

# The newest iPhone on the newest iOS runtime, as "devicetype runtime".
newest_iphone() {
    xcrun simctl list -j devicetypes runtimes | python3 -c '
import json, sys
data = json.load(sys.stdin)
runtime = [r for r in data["runtimes"] if r["platform"] == "iOS" and r["isAvailable"]][-1]
phones = [t["identifier"] for t in runtime.get("supportedDeviceTypes", []) if t.get("productFamily") == "iPhone"]
print(phones[-1], runtime["identifier"])'
}

# The sample, built and installed on a booted simulator of this run's own, never the runner's: deleted whatever happens.
sample_simulator() {
    (cd "$repo/samples/ios" && xcodegen -q)
    xcodebuild -quiet -project "$repo/samples/ios/DDPSample.xcodeproj" -scheme DDPSample \
        -destination 'generic/platform=iOS Simulator' -derivedDataPath "$run/derived" build
    local app="$run/derived/Build/Products/Debug-iphonesimulator/DDPSample.app"
    read -r device_type runtime < <(newest_iphone)
    udid=$(xcrun simctl create ddp-dev-activate "$device_type" "$runtime")
    trap 'xcrun simctl shutdown "$udid" 2>/dev/null; xcrun simctl delete "$udid"' EXIT
    echo "simulator $udid ($device_type, $runtime)"
    xcrun simctl boot "$udid"
    xcrun simctl bootstatus "$udid" -b > /dev/null
    xcrun simctl install "$udid" "$app"
}

probe() {
    # Compiled first: a probe that does not compile costs no simulator.
    swiftc -O -o "$run/actions_live" "$here/actions_live.swift"
    sample_simulator
    # clock: checked on 2026-12-17
    xcrun simctl launch --terminate-running-process "$udid" dev.agentddp.sample
    sleep 5
    "$run/actions_live" "$udid"
}

# ddp's clock library, built by this ddp (ddp_clock.c changed after its last check here), and what the app reads.
clock() {
    local ddp="$repo/cli/target/release/ddp"
    [[ -x $ddp ]] || cargo build -q --release --offline --manifest-path "$repo/cli/Cargo.toml"
    (cd "$run"
        "$ddp" launch "$udid" --app dev.agentddp.sample --clock
        "$ddp" clock travel +1d; "$ddp" clock freeze; "$ddp" clock scale 2; "$ddp" clock status; "$ddp" clock reset
        "$ddp" disconnect) 2>&1 | sed 's/^/CLOCK /'
}

check() {
    local ddp="$repo/cli/target/release/ddp"
    [[ -x $ddp ]] || cargo build --release --offline --manifest-path "$repo/cli/Cargo.toml"
    sample_simulator
    "$ddp" version
    python3 "$here/check.py" "$ddp" "$udid"
}

case $mode in
    probe) probe ;;
    check) check ;;
    *) echo "FAIL no mode $mode yet"; echo "RESULT FAIL"; exit 1 ;;
esac
