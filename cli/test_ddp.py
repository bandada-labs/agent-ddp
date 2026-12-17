"""Conformance check for the ddp binary, from the outside: python3 cli/test_ddp.py
Runs cli/target/release/ddp (cargo build --release), or the program in env DDP_BIN."""
import json
import math
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

DDP = [os.environ.get("DDP_BIN") or str(Path(__file__).resolve().parent / "target" / "release" / "ddp")]


def frame(i, border_width, banner):
    nodes = [
        {"z": 0, "kind": "layer", "fill": "#FFFFFFFF", "frame": [0, 0, 400, 800]},
        {"z": 1, "kind": "layer", "fill": "#0000FFFF", "frame": [10, 10, 100, 40]},
        {"z": 2, "kind": "bitmap", "frame": [20, 20, 80, 20]},
    ]
    if border_width:
        nodes.append({"z": 3, "kind": "layer", "border": {"width": border_width, "color": "#FF0000FF"},
                      "frame": [10, 10, 100, 40]})
    if border_width == 4:
        # A Canvas ring that only shows mid-animation.
        nodes.append({"z": 5, "kind": "draw", "op": "circle", "border": {"width": 3, "color": "#FF00FFFF"},
                      "frame": [20, 15, 30, 30]})
    if banner:
        nodes.append({"z": 4, "kind": "layer", "fill": "#888888FF", "frame": [0, 0, 400, 60]})
    return {"type": "frame", "i": i, "t": i * 16, "nodes": nodes,
            "elements": [{"id": "button", "frame": [10, 10, 100, 40]},
                         # Compose reports a button's text as its own element; it must not cover the button.
                         {"label": "Tap", "frame": [20, 20, 80, 20]}]}


def run(*args, recording):
    # Run inside the recording's folder: ddp keeps refs and history in ./.ddp. Checks that find problems
    # exit 1, so the exit code is not checked here; a crash shows as missing output in the asserts.
    result = subprocess.run([*DDP, *args, "--file", str(recording)], cwd=recording.parent,
                            capture_output=True, text=True)
    assert "Traceback" not in result.stderr, result.stderr
    return result.stdout


def ddp_in(directory, *args, stdin=None, env=None):
    return subprocess.run([*DDP, *args], cwd=directory, input=stdin, capture_output=True, text=True,
                          env=None if env is None else {**os.environ, **env})


with tempfile.TemporaryDirectory() as directory:
    recording = Path(directory, "r.jsonl")
    widths = [0, 2, 4, 2, 0]
    lines = [{"type": "header", "platform": "ios", "unit": "pt", "scale": 3, "frames": 5}]
    lines += [frame(i, w, banner=(i == 4)) for i, w in enumerate(widths)]
    lines.append({"type": "end", "frames": 5})
    recording.write_text("\n".join(json.dumps(line) for line in lines))

    # A library newer than the CLI: stop with the fix instead of misreading frames. No field means protocol 0.
    newer = Path(directory, "newer.jsonl")
    newer.write_text("\n".join(json.dumps(line) for line in [{**lines[0], "protocol": 99}, *lines[1:]]))
    refused = ddp_in(directory, "read", "--file", str(newer), "--json")
    assert refused.returncode == 1 and json.loads(refused.stdout)["code"] == "protocol_too_new", refused.stdout
    assert "agent-ddp@latest" in json.loads(refused.stdout)["next"], refused.stdout

    # emulator-5990: no port anyone uses, so these never reach a live emulator (a lease check would ask it).
    # connect --wait takes a time like every other duration, and says so before it touches a device.
    bad_wait = ddp_in(directory, "connect", "emulator-5990", "--app", "dev.agentddp.sample", "--wait", "soon", "--json")
    assert bad_wait.returncode == 1 and json.loads(bad_wait.stdout)["code"] == "bad_time", bad_wait.stdout

    # Launch arguments are iOS only: Android refuses before it touches a device.
    no_args = ddp_in(directory, "launch", "emulator-5990", "--app", "dev.agentddp.sample", "--arg", "-Flag", "--json")
    assert no_args.returncode == 1 and json.loads(no_args.stdout)["code"] == "not_supported", no_args.stdout

    summary = run("read", recording=recording)
    assert "border: 0 -> 0" in summary and "max 4" in summary and "TRANSIENT" in summary, summary
    assert "borderColor: None -> None, 3 values" in summary, summary
    assert "draws: 0 -> 0" in summary and "max 1" in summary, summary

    # Pixel checks judge only what the platform answered at the end of a live take (an inspect line).
    assert "overlap not judged: the take has no screen check" in run("check", "overlap", recording=recording)

    def inspected(texts=(), corners=(), hit=()):
        return {"type": "inspect", "minimum": 44, "hit": list(hit), "texts": list(texts), "corners": list(corners)}

    # Android: a text whose color shows nowhere in its frame; iOS: the same color at its ink and clear points.
    hidden = {"key": "Tap", "rect": [20, 20, 80, 20], "colors": ["#000000FF"], "seen": [120], "screen": "#888888FF"}
    shape = {"key": "Tap", "rect": [20, 20, 80, 20], "ink": "#888888FF", "inkShare": 1, "clear": "#888888FF",
             "clearShare": 1, "inkLikeClear": 1}
    recording.write_text("\n".join(json.dumps(line) for line in lines + [inspected([hidden, shape])]))
    overlap = run("check", "overlap", recording=recording)
    assert "COVERED Tap: its text (#000000FF) shows nowhere in its frame" in overlap and \
        "COVERED Tap: the screen shows #888888FF where its text has ink" in overlap, overlap
    shown = [{**hidden, "seen": [3]}, {**shape, "ink": "#000000FF", "inkLikeClear": 0}]
    recording.write_text("\n".join(json.dumps(line) for line in lines + [inspected(shown)]))
    assert "no covered text" in run("check", "overlap", recording=recording)

# Parity: same button on both platforms; Android in px at scale 2, starts later, and is fainter.
def parity_recording(platform, unit, scale, start, fill, corner):
    lines = [{"type": "header", "platform": platform, "unit": unit, "scale": scale, "frames": 6}]
    for i in range(6):
        width = 2 * scale if 2 <= i <= 4 else 0
        node = {"z": 0, "kind": "layer", "fill": fill, "corner": corner, "frame": [0, 0, 100 * scale, 40 * scale]}
        if width:
            node["border"] = {"width": width, "color": fill}
        lines.append({"type": "frame", "i": i, "t": start + i * 16, "nodes": [node],
                      "elements": [{"id": "button", "frame": [0, 0, 100 * scale, 40 * scale]}]})
    return "\n".join(json.dumps(line) for line in lines)


# `down` in the wrong session or folder must point at where `up` left its device, never at `up` again.
with tempfile.TemporaryDirectory() as directory:
    nothing = ddp_in(directory, "down")
    assert nothing.returncode == 1 and "next: run ddp down in the folder where ddp up ran" in nothing.stderr, nothing.stderr
    Path(directory, ".ddp", "sessions", "run1").mkdir(parents=True)
    Path(directory, ".ddp", "sessions", "run1", "devices.json").write_text('[{"platform": "android", "device": "emulator-5560"}]')
    other = ddp_in(directory, "down")
    assert other.returncode == 1 and "next: ddp down --session run1" in other.stderr, other.stderr

with tempfile.TemporaryDirectory() as directory:
    ios, android = Path(directory, "ios.jsonl"), Path(directory, "android.jsonl")
    ios.write_text(parity_recording("ios", "pt", 3, 0, "#0000FFFF", 12))
    android.write_text(parity_recording("android", "px", 2, 500, "#0000FF80", 24))
    parity = run("check", "parity", "--against", str(android), recording=ios)
    assert "DIFF button" in parity and "peak alpha: ios 1.00, android 0.50" in parity, parity
    assert "timing" not in parity and "corner" not in parity, parity

# Corners: a hatch line at the card's left edge reaches past its rounded corners, unless a rounded clip cuts it.
def corner_recording(clip_round):
    line = {"z": 1, "kind": "draw", "op": "line", "border": {"width": 2, "color": "#888888FF"},
            "frame": [10, 10, 0, 40], "points": [10, 10, 10, 50]}
    if clip_round:
        line["clipRound"] = [10, 10, 100, 40, 12]
    nodes = [{"z": 0, "kind": "layer", "fill": "#EEEEEEFF", "corner": 12, "frame": [10, 10, 100, 40]}, line]
    lines = [{"type": "header", "platform": "android", "unit": "px", "scale": 1, "frames": 1},
             {"type": "frame", "i": 0, "t": 0, "nodes": nodes, "elements": [{"id": "card", "frame": [10, 10, 100, 40]}]}]
    return "\n".join(json.dumps(line) for line in lines)


def corner_place(near, behind):
    return {"type": "inspect", "hit": [], "texts": [], "corners": [
        {"key": "card", "z": 1, "point": [10, 10], "shape": [10, 10, 100, 40], "radius": 12, "color": "#888888FF",
         "near": near, "screen": "#888888FF", "behind": behind}]}


with tempfile.TemporaryDirectory() as directory:
    recording = Path(directory, "corners.jsonl")
    # The geometry points at the place; the pixels decide.
    recording.write_text(corner_recording(clip_round=False) + "\n" + json.dumps(corner_place(0, "#FFFFFFFF")))
    corners = run("check", "corners", recording=recording)
    assert "OUTSIDE CORNERS card: #888888FF shows at (10, 10)" in corners and "the screen is #FFFFFFFF" in corners, corners
    # Clipped after all (the screen shows the background there), or the same color behind: nothing to report.
    for near, behind in ((90, "#FFFFFFFF"), (0, "#8A8A8AFF")):
        recording.write_text(corner_recording(clip_round=False) + "\n" + json.dumps(corner_place(near, behind)))
        assert "nothing outside rounded corners" in run("check", "corners", recording=recording)

# Timeline: a glow shows at 200..300ms after the tap (the first change, at t=100), at half alpha.
def timeline_recording():
    lines = [{"type": "header", "platform": "ios", "unit": "pt", "scale": 3, "frames": 30}]
    for i in range(30):
        t = i * 20
        nodes = [{"z": 0, "kind": "layer", "fill": "#0000FFFF" if t < 100 else "#00FF00FF", "frame": [0, 0, 50, 50]}]
        elements = [{"id": "button", "frame": [0, 0, 50, 50]}]
        if 300 <= t <= 400:
            nodes.append({"z": 1, "kind": "layer", "fill": "#FFFFFF80", "frame": [100, 0, 50, 50]})
            elements.append({"id": "glow", "frame": [100, 0, 50, 50]})
        lines.append({"type": "frame", "i": i, "t": t, "nodes": nodes, "elements": elements})
    return "\n".join(json.dumps(line) for line in lines)


def timeline(cases, recording):
    cases_file = Path(recording.parent, "cases.json")
    cases_file.write_text(json.dumps({"expect": cases}))
    return subprocess.run([*DDP, "check", "timeline", "--expect", str(cases_file),
                           "--file", str(recording)], capture_output=True, text=True)


with tempfile.TemporaryDirectory() as directory:
    recording = Path(directory, "timeline.jsonl")
    recording.write_text(timeline_recording())
    on_time = timeline([{"id": "glow", "at": 200, "until": 300, "minAlpha": 0.4, "frame": [100, 0, 50, 50]}], recording)
    assert on_time.returncode == 0 and "ok glow" in on_time.stdout, on_time.stdout
    late = timeline([{"id": "glow", "at": 100}], recording)
    assert late.returncode == 1 and "LATE glow" in late.stdout and "100ms late" in late.stdout, late.stdout
    # The button is there before the first change (t=100); expected from the action on, it is on time.
    present = timeline([{"id": "button", "at": 0}], recording)
    assert present.returncode == 0 and "ok button" in present.stdout, present.stdout
    # Absent: the glow (label-less, by id) and a text match must not be drawn in a window.
    shown = timeline([{"id": "glow", "absent": True, "at": 0, "until": 400}], recording)
    assert shown.returncode == 1 and "SHOWN glow (absent 0..400ms): 6 frames, 200..300ms" in shown.stdout, shown.stdout
    clear = timeline([{"id": "glow", "absent": True, "at": 350}, {"text": "nothing like this", "absent": True, "at": 0}], recording)
    assert clear.returncode == 0 and "ok glow (absent from 350ms): not drawn" in clear.stdout, clear.stdout
    faint = timeline([{"id": "glow", "at": 200, "minAlpha": 0.9}, {"id": "halo", "at": 0}], recording)
    assert "MISSING glow" in faint.stdout and "MISSING halo" in faint.stdout, faint.stdout

# Queries over the timeline recording above: tree, get, find, diff.
with tempfile.TemporaryDirectory() as directory:
    recording = Path(directory, "timeline.jsonl")
    recording.write_text(timeline_recording())
    tree = run("tree", "--at", "0.35s", recording=recording)
    assert "t=340ms" in tree and "glow [100, 0, 50, 50]" in tree and "fill #FFFFFF80" in tree, tree
    got = run("get", "glow", "--from", "280ms", "--to", "420", recording=recording)
    assert got.count("\n") == 4 and "absent" in got and "0.50" in got, got
    found = run("find", "--where", "fill~ffffff and alpha<0.6", "--between", "0", "1s", recording=recording)
    assert found.startswith("6 matches in 6 frames, t=300..400ms"), found
    other = Path(directory, "other.jsonl")
    other.write_text(timeline_recording().replace("#FFFFFF80", "#FFFFFFFF"))
    diffed = subprocess.run([*DDP, "diff", str(recording), str(other), "--id", "glow",
                             "--ignore", "frame"], cwd=directory, capture_output=True, text=True, check=True).stdout
    assert "alpha 0.5 vs 1.0; fill #FFFFFF80 vs #FFFFFFFF" in diffed, diffed

# Agent ergonomics: refs, filters, find, duplicate names, errors, output budget, batch, check all, gzip, diff, skills.
with tempfile.TemporaryDirectory() as directory:
    recording = Path(directory, "r.jsonl")
    widths = [0, 2, 4, 2, 0]
    lines = [{"type": "header", "platform": "ios", "unit": "pt", "scale": 3, "frames": 5}]
    lines += [frame(i, w, banner=(i == 4)) for i, w in enumerate(widths)]
    for line in lines[1:]:
        # Two rows with the same label, and a zero-width space in one of them.
        line["elements"] += [{"label": "Open", "frame": [0, 100, 50, 20]}, {"label": "Op\u200ben", "frame": [0, 130, 50, 20]}]
    lines.append({"type": "end", "frames": 5})
    lines.append({"type": "inspect", "hit": [], "corners": [], "texts": [
        {"key": "Tap", "rect": [20, 20, 80, 20], "colors": ["#000000FF"], "seen": [120], "screen": "#888888FF"}]})
    recording.write_text("\n".join(json.dumps(line) for line in lines))

    interactive = run("tree", "-i", recording=recording)
    assert "@e1 button [10, 10, 100, 40]" in interactive and "z=" not in interactive, interactive
    assert "  @e2 Tap" in interactive, interactive  # nested under the button that holds it
    assert "Open [2]" in interactive, interactive
    assert ddp_in(directory, "get", "@e1", "--file", "r.jsonl").stdout.startswith("button:")
    assert "@e3 Open" in run("find", "text", "open", recording=recording)
    changed = run("tree", "-c", "-i", recording=recording)
    assert "button" in changed and "Open" not in changed, changed

    missing = ddp_in(directory, "get", "nope", "--file", "r.jsonl")
    assert missing.returncode == 1 and "next: ddp tree" in missing.stderr, missing.stderr
    as_json = json.loads(ddp_in(directory, "get", "nope", "--json", "--file", "r.jsonl").stdout)
    assert as_json["code"] == "unknown_element" and as_json["next"], as_json

    tree_json = json.loads(run("tree", "-i", "--json", recording=recording))
    assert tree_json["elements"][0]["ref"] == "@e1" and tree_json["elements"][1]["parent"] == "button", tree_json
    assert json.loads(run("find", "text", "open", "--json", recording=recording))[0]["key"] == "Open"
    # Android library: parent from the semantics tree, visible from the clips, even when the frame leaves the list's.
    chat = Path(directory, "chat.jsonl")
    chat.write_text("\n".join(json.dumps(line) for line in [
        {"type": "header", "platform": "android", "unit": "px", "scale": 1, "frames": 1},
        {"type": "frame", "i": 0, "t": 0, "nodes": [], "elements": [
            {"id": "chat", "frame": [0, 300, 400, 500], "parent": None},
            {"id": "agent-message", "frame": [0, 214, 400, 150], "parent": 0, "visible": [0, 300, 400, 64]},
            {"id": "old-message", "frame": [0, 50, 400, 100], "parent": 0, "visible": None},
            {"id": "send", "frame": [0, 820, 400, 60], "parent": None}]}]))
    placed = {e["key"]: e for e in json.loads(run("tree", "--json", recording=chat))["elements"]}
    assert placed["agent-message"]["parent"] == "chat" and placed["agent-message"]["visible"] == [0, 300, 400, 64], placed
    assert placed["old-message"]["visible"] is None and "visible" not in placed["send"], placed
    assert placed["send"]["parent"] is None and placed["agent-message"]["depth"] == 1, placed
    rows = [json.loads(line) for line in run("get", "button", "--json", recording=recording).splitlines()]
    assert len(rows) == 5 and rows[2]["border"] == 4, rows
    checked = ddp_in(directory, "check", "overlap", "--json", "--file", "r.jsonl")
    assert checked.returncode == 1 and json.loads(checked.stdout)["ok"] is False, checked.stdout

    cut = run("tree", "--max-output", "40", "--content-boundaries", recording=recording)
    assert "[truncated: showing 40 of" in cut and "DDP_APP_CONTENT_START nonce=" in cut and "CONTENT_END" in cut, cut

    batch = ddp_in(directory, "batch", stdin="tree -i --file r.jsonl\nget nope --file r.jsonl\ncheck all --file r.jsonl\n")
    assert batch.returncode == 1 and batch.stdout.count("$ ddp ") == 3 and "overlap 1" in batch.stdout, batch.stdout
    bail = ddp_in(directory, "batch", "--bail", "get nope --file r.jsonl", "tree --file r.jsonl")
    assert bail.stdout.count("$ ddp ") == 1, bail.stdout

    import gzip
    with gzip.open(Path(directory, "r.jsonl.gz"), "wt") as archive:
        archive.write(recording.read_text())
    assert "TRANSIENT" in ddp_in(directory, "read", "--file", "r.jsonl.gz").stdout

    assert "are the same" in ddp_in(directory, "diff", "r.jsonl", "r.jsonl.gz").stdout
    other = Path(directory, "other.jsonl")
    other.write_text(recording.read_text().replace("#0000FFFF", "#00FF00FF"))
    screen = ddp_in(directory, "diff", "r.jsonl", "other.jsonl").stdout
    assert "-button" in screen and "+button" in screen and "#00FF00FF" in screen, screen

    skills = ddp_in(directory, "skills", "list").stdout
    assert "core" in skills and "reviewer" in skills, skills
    timeline_only = ddp_in(directory, "skills", "get", "core", "--full", "--filter", "timeline").stdout
    assert "check timeline" in timeline_only and "## The loop" not in timeline_only, timeline_only

    # Output budget: a verbosity regression fails here. Tokens are about chars / 4.
    for command, budget in ((["tree", "-i"], 200), (["tree"], 450), (["read"], 1000), (["check", "all"], 450)):
        size = len(ddp_in(directory, *command, "--file", "r.jsonl").stdout)
        assert size <= budget, f"{command} printed {size} chars, budget {budget}"
        if "-v" in sys.argv:
            print(command, size)

# Curves, jank, settle, baselines.
def motion_recording(times, xs, label="box"):
    lines = [{"type": "header", "platform": "ios", "unit": "pt", "scale": 3, "frames": len(times), "missed": True}]
    for i, (t, x) in enumerate(zip(times, xs)):
        lines.append({"type": "frame", "i": i, "t": t, "elements": [{"id": label, "frame": [x, 0, 40, 40]}],
                      "nodes": [{"z": 0, "kind": "layer", "fill": "#FF0000FF", "frame": [x, 0, 40, 40]}]})
    return "\n".join(json.dumps(line) for line in lines)


with tempfile.TemporaryDirectory() as directory:
    take = Path(directory, "move.jsonl")
    times = [i * 16 for i in range(80)]
    # Holds at 0, moves to 100 over 400 ms on the CSS ease-out curve, then holds.
    def ease_out(x):
        """y of the CSS ease-out curve (0, 0, 0.58, 1) at time x, by bisection."""
        def at(a, b, u):
            return 3 * a * u * (1 - u) ** 2 + 3 * b * u * u * (1 - u) + u ** 3
        low, high = 0.0, 1.0
        for _ in range(30):
            middle = (low + high) / 2
            low, high = (middle, high) if at(0, 0.58, middle) < x else (low, middle)
        return at(0, 1, (low + high) / 2)
    xs = [0] * 10 + [round(100 * ease_out(u / 25), 2) for u in range(1, 26)] + [100] * 45
    take.write_text(motion_recording(times, xs))
    curve = run("get", "box", "--curve", recording=take)
    assert "x: 0 -> 100.0 over 400ms from 144ms, matches easeOut (off by" in curve and "no named" not in curve, curve
    assert "no jank" in run("check", "jank", recording=take)
    assert "everything settled" in run("check", "settle", recording=take)

    # The library counts the refreshes the app missed (its own capture left out); the CLI only reads them.
    gaps = Path(directory, "gaps.jsonl")
    late = [json.loads(line) for line in motion_recording([0, 16, 32, 48, 130, 146], [0] * 6).splitlines()]
    late[5]["missed"] = 4
    gaps.write_text("\n".join(json.dumps(line) for line in late))
    jank = ddp_in(directory, "check", "jank", "--file", "gaps.jsonl").stdout
    assert "JANK the app missed 4 refreshes in one place, worst 4 before t=130ms" in jank, jank
    old = Path(directory, "old.jsonl")
    old.write_text(motion_recording([0, 16, 32, 48, 130, 146], [0] * 6).replace(', "missed": true', ""))
    assert "jank not judged" in ddp_in(directory, "check", "jank", "--file", "old.jsonl").stdout

    loop = Path(directory, "loop.jsonl")
    loop.write_text(motion_recording(times, [20 * math.sin(i / 3) for i in range(80)]))
    assert "NOT SETTLED box: x" in ddp_in(directory, "check", "settle", "--file", "loop.jsonl").stdout
    shaky = Path(directory, "shaky.jsonl")
    shaky.write_text(motion_recording(times, [0] * 40 + [0.4 * (i % 2) for i in range(40)]))
    assert "JITTER box: x shakes by 0.40pt" in ddp_in(directory, "check", "settle", "--file", "shaky.jsonl").stdout

    assert "baseline before" in ddp_in(directory, "baseline", "save", "before", "--file", "move.jsonl").stdout
    same = ddp_in(directory, "check", "baseline", "--against", "before", "--file", "move.jsonl")
    assert same.returncode == 0 and "0 of 1 elements changed" in same.stdout, same.stdout
    slower = Path(directory, "slower.jsonl")
    slower.write_text(motion_recording(times, [0] * 10 + [4 * u for u in range(1, 26)] + [100] * 45))
    changed = ddp_in(directory, "check", "baseline", "--against", "before", "--file", "slower.jsonl", "--junit", "j.xml")
    assert changed.returncode == 1 and "CHANGED box" in changed.stdout, changed.stdout
    assert '<testsuite name="ddp baseline before" tests="1" failures="1">' in Path(directory, "j.xml").read_text()

# Accessibility, owners from the recorder, the PNG codec behind annotate, view, mcp.
with tempfile.TemporaryDirectory() as directory:
    take = Path(directory, "a11y.jsonl")
    elements = [{"id": "tiny", "label": "Tiny", "tap": True, "frame": [0, 0, 20, 20]},
                {"id": "chip", "label": "Chip", "tap": True, "frame": [0, 40, 60, 32], "touch": [0, 32, 60, 48]},
                {"id": "icon", "tap": True, "frame": [100, 0, 48, 48]},
                {"id": "faint", "label": "Faint", "frame": [0, 100, 100, 20]},
                {"id": "dark", "label": "Dark", "frame": [0, 140, 100, 20]},
                {"id": "onGradient", "label": "Over a gradient", "frame": [200, 0, 100, 20]}]
    nodes = [{"z": 0, "kind": "layer", "fill": "#FFFFFFFF", "frame": [0, 0, 400, 400], "own": -1},
             {"z": 1, "kind": "bitmap", "frame": [0, 100, 100, 20], "text": {"size": 14, "color": "#CCCCCCFF"}, "own": 3},
             {"z": 2, "kind": "bitmap", "frame": [0, 140, 100, 20], "text": {"size": 14, "color": "#222222FF"}, "own": 4},
             {"z": 4, "kind": "gradient", "gradient": ["#FFFFFFFF", "#000000FF"], "frame": [200, 0, 100, 20], "own": -1},
             {"z": 5, "kind": "bitmap", "frame": [200, 0, 100, 20], "text": {"size": 14, "color": "#777777FF"}, "own": 5},
             # Owned by nobody although it sits inside "dark": the recorder said so.
             {"z": 3, "kind": "layer", "fill": "#888888FF", "frame": [0, 140, 100, 20], "own": -1}]
    frame_line = {"type": "frame", "i": 0, "t": 0, "elements": elements, "nodes": nodes}
    header = {"type": "header", "platform": "ios", "unit": "pt", "scale": 3, "frames": 1}
    take.write_text("\n".join(json.dumps(line) for line in [header, frame_line]))
    a11y = ddp_in(directory, "check", "a11y", "--file", "a11y.jsonl").stdout
    # Labels come from the accessibility tree; touch size and contrast only from what the platform answered.
    assert "NO LABEL icon" in a11y and "touch targets and contrast not judged" in a11y and "SMALL" not in a11y, a11y
    inspect = {"type": "inspect", "minimum": 44, "corners": [],
               # How far a touch reaches, from the app's hit test; tappable reports a control no touch reaches.
               "hit": [{**elements[0], "points": 9, "reach": [20, 20]}, {**elements[1], "points": 9},
                       {"id": "hidden", "label": "Hidden", "tap": True, "points": 0, "reason": "covered", "reach": [0, 0]},
                       {"id": "edge", "label": "Edge", "tap": True, "points": 9, "reach": [43.5, 44]}],
               "texts": [
                   {"key": "faint", "rect": [0, 100, 100, 20], "size": 14, "colors": ["#CCCCCCFF"], "seen": [0],
                    "screen": "#FFFFFFFF", "background": "#FFFFFFFF", "uniform": 1},
                   {"key": "dark", "rect": [0, 140, 100, 20], "size": 14, "colors": ["#222222FF"], "seen": [0],
                    "screen": "#FFFFFFFF", "background": "#FFFFFFFF", "uniform": 1},
                   {"key": "onGradient", "rect": [200, 0, 100, 20], "size": 14, "colors": ["#777777FF"], "seen": [0],
                    "screen": "#FFFFFFFF", "background": "#000000FF", "uniform": 0.6},
                   # iOS: the screen's colors at the text's own ink and clear points; its size is an estimate.
                   {"key": "Tiny", "rect": [0, 0, 20, 20], "size": 17, "estimated": True, "ink": "#AAAAAAFF",
                    "inkShare": 1, "clear": "#FFFFFFFF", "clearShare": 1, "inkLikeClear": 0}]}
    take.write_text("\n".join(json.dumps(line) for line in [header, frame_line, inspect]))
    a11y = ddp_in(directory, "check", "a11y", "--file", "a11y.jsonl").stdout
    assert "SMALL TARGET tiny: a touch reaches it over 20x20" in a11y and "chip" not in a11y, a11y
    assert "hidden" not in a11y and "Edge" not in a11y, a11y
    assert "contrast not judged (covered, more than one color, or over an image or a gradient): onGradient" in a11y, a11y
    assert "LOW CONTRAST faint: 1.6:1, #CCCCCCFF on #FFFFFFFF, needs 4.5:1" in a11y and "dark:" not in a11y, a11y
    assert "LOW CONTRAST Tiny: 2.3:1, #AAAAAAFF on #FFFFFFFF, needs 3:1 at least (its size is estimated)" in a11y, a11y
    # A hook that failed in the app run is said with every check, and is not a problem: the exit code stays.
    inspect["hooks"] = [{"name": "swiftui.responders", "kind": "internal", "status": "failing", "error": "no responders",
                         "feeds": "whose gesture takes a touch"}]
    take.write_text("\n".join(json.dumps(line) for line in [header, frame_line, inspect]))
    corners = ddp_in(directory, "check", "corners", "--file", "a11y.jsonl")
    assert corners.returncode == 0, corners.stdout
    assert ("hook swiftui.responders (internal) failing: no responders; not judged: whose gesture takes a touch "
            "(ddp doctor)") in corners.stdout, corners.stdout

    page = ddp_in(directory, "view", "page.html", "--file", "a11y.jsonl")
    assert page.returncode == 0 and '"tiny"' in Path(directory, "page.html").read_text(), page.stderr

    calls = "\n".join(json.dumps(m) for m in [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
        {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "ddp_tree", "arguments": {"args": "-i --file a11y.jsonl"}}},
    ]) + "\n"
    answers = [json.loads(line) for line in ddp_in(directory, "mcp", stdin=calls).stdout.splitlines()]
    assert any(tool["name"] == "ddp_tree" for tool in answers[1]["result"]["tools"])
    # The guide and the first two tools stay loaded in a client that defers the rest; no other tool asks for it.
    loaded = {tool["name"] for tool in answers[1]["result"]["tools"] if tool.get("_meta", {}).get("anthropic/alwaysLoad")}
    assert loaded == {"ddp_skills", "ddp_tree", "ddp_tap"}, loaded
    every = [json.loads(line) for line in ddp_in(directory, "mcp", "--tools", "all", stdin=calls).stdout.splitlines()]
    names = {tool["name"] for tool in every[1]["result"]["tools"]}
    assert {"ddp_launch", "ddp_state", "ddp_events", "ddp_storage", "ddp_perf", "ddp_crash", "ddp_swipe", "ddp_compare"} <= names, names
    assert "@e1 tiny" in answers[2]["result"]["content"][0]["text"] and not answers[2]["result"]["isError"]

# Live commands against a fake app: a WebSocket server that speaks the control endpoint's JSON-RPC.
import base64
import hashlib
import socket
import struct
import threading
import time as clock


class FakeApp:
    """Serves frames like the in-app library: a button; after a tap a toast fades in over 5 frames;
    a spinner that never stops. Frames are 16 ms apart in app time and sent in real time."""

    def __init__(self):
        self.tapped_at = None
        self.typed, self.prefs, self.interceptor, self.answers = "", {}, None, {}
        # App values: total grows by 10 on every read; mode is writable.
        self.total, self.mode = 0, "idle"
        self.toggles, self.wifi, self.scrolled = False, False, False
        self.touches, self.runner, self.saved, self.hide_save, self.rows = [], [], False, False, False
        self.locked, self.menu, self.windows, self.modal = False, False, False, False
        self.scrolls, self.save_late, self.late_id, self.status = False, 0, False, False
        self.canvas = False
        self.panned = False
        # A settings row with its switch inside (None: not on screen), a checkbox neither on nor off, and a switch
        # whose touch the app ignores.
        self.notify, self.notify_stuck = None, False
        # A list of 50 messages that a finger moves by as far as it went, as a list that does not fling.
        self.feed, self.feed_offset = False, 0
        # ddp's clock library in the app (ddp launch --clock): the state file it reads, as ios/clock/ddp_clock.c does.
        self.clock_file, self.clock_taken, self.clock_skew = None, (0, "real"), 0.0
        self.frozen = False  # the main thread blocked: the header, then no frames
        self.server = socket.socket()
        self.server.bind(("127.0.0.1", 0))
        self.server.listen()
        self.port = self.server.getsockname()[1]
        threading.Thread(target=self.serve, daemon=True).start()

    # A tap sets both: the frame index in a stream, and the time, for `screen.frame` (what `ddp tap` polls).
    @property
    def tapped_at(self):
        return self._tapped_at

    @tapped_at.setter
    def tapped_at(self, index):
        self._tapped_at = index
        self.tapped_clock = None if index is None else clock.monotonic()

    def frame(self, i):
        elements = [{"id": "button", "label": "Go", "tap": True, "frame": [0, 0, 100, 50]},
                    {"id": "spinner", "frame": [0, 100, 20, 20]},
                    # Shows but a clear view on top takes its touches.
                    {"id": "locked", "label": "Locked", "tap": True, "frame": [0, 60, 100, 30]},
                    # Reached, but a parent takes the touch on its way.
                    {"id": "row", "label": "Row", "tap": True, "frame": [0, 130, 100, 30]}]
        if self.notify is not None:
            elements += [{"id": "notify-row", "label": "Notifications", "tap": True, "frame": [0, 300, 300, 60]},
                         {"id": "notify", "role": "switch", "tap": True, "frame": [240, 310, 50, 40], "checked": self.notify},
                         {"id": "agree", "role": "checkbox", "tap": True, "frame": [0, 400, 40, 40], "checked": "mixed"}]
        if self.panned:
            # The keyboard panned the window: this one is above its top edge. The fake's hit test still gives it a
            # point, as the Android library up to 0.5.0 did.
            elements.append({"id": "above", "label": "Above", "tap": True, "frame": [0, -200, 100, 50]})
        nodes = [{"z": 0, "kind": "layer", "fill": "#0000FFFF", "frame": [0, 0, 100, 50]},
                 {"z": 1, "kind": "layer", "fill": "#000000FF", "frame": [0, 100, 20 + i % 3, 20]}]
        if self.feed:
            # The list ends at y 700: a row past it is laid out but cut away, `visible: null` as the Android library says.
            rows = [{"label": f"Message {n}", "frame": [0, 100 + 60 * n - self.feed_offset, 390, 50]} for n in range(50)]
            elements += [{**row, "visible": None} if row["frame"][1] >= 700 else row for row in rows]
            nodes += [{"z": 3, "kind": "layer", "fill": "#000000FF", "frame": row["frame"]} for row in rows]
        if self.status:
            # A text known only by its label, which a tap changes in place.
            elements.append({"label": "Status: saved" if self.tapped_at is not None else "Status: idle", "frame": [0, 300, 100, 20]})
        if self.tapped_at is not None:
            alpha = min(1, (i - self.tapped_at) / 5)
            if alpha > 0:
                elements.append({"id": "toast", "label": "Saved", "frame": [0, 200, 100, 30]})
                nodes.append({"z": 2, "kind": "layer", "fill": f"#00FF00{round(alpha * 255):02X}", "frame": [0, 200, 100, 30]})
        return {"type": "frame", "i": i, "t": i * 16, "elements": elements, "nodes": nodes}

    def serve(self):
        while True:
            connection, _ = self.server.accept()
            threading.Thread(target=self.session, args=(connection,), daemon=True).start()

    def session(self, connection):
        reader = connection.makefile("rb")
        headers = {}
        for line in iter(reader.readline, b"\r\n"):
            name, _, value = line.decode().partition(":")
            headers[name.strip().lower()] = value.strip()
        accept = base64.b64encode(hashlib.sha1(
            (headers["sec-websocket-key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
        connection.sendall(f"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                           f"Sec-WebSocket-Accept: {accept}\r\n\r\n".encode())
        lock = threading.Lock()

        def send(message):
            payload = json.dumps(message).encode()
            size = bytes([len(payload)]) if len(payload) < 126 else b"\x7e" + struct.pack(">H", len(payload))
            with lock:
                connection.sendall(b"\x81" + size + payload)

        def watch():
            send({"method": "screen.stream", "params": {"type": "header", "platform": "ios", "unit": "pt", "scale": 3, "frames": 0}})
            self.stream_index = 0
            try:
                while self.frozen:
                    clock.sleep(0.05)
                while True:
                    send({"method": "screen.stream", "params": self.frame(self.stream_index)})
                    self.stream_index += 1
                    clock.sleep(0.016)
            except OSError:
                pass

        try:
            while True:
                head = reader.read(2)
                if len(head) < 2 or head[0] & 0x0f == 8:
                    return
                size = head[1] & 0x7f
                if size == 126:
                    size = struct.unpack(">H", reader.read(2))[0]
                mask = reader.read(4)
                message = json.loads(bytes(b ^ mask[i % 4] for i, b in enumerate(reader.read(size))))
                method, params = message["method"], message.get("params", {})
                result = {}
                if method == "app.info":
                    result = {"protocol": 2, "platform": "ios", "app": "fake", "name": "Fake", "unit": "pt", "scale": 3, "screen": [390, 844],
                              "runner": 5}
                elif method == "screen.frame":
                    result = self.frame(0)
                    if self.tapped_clock is not None and clock.monotonic() - self.tapped_clock > 0.05:
                        result["elements"].append({"id": "toast", "label": "Saved", "frame": [0, 200, 100, 30]})
                elif method == "screen.hit":
                    misses = {"locked": ("covered", "scrim"), "row": ("intercepted", "BlockingLayout (onInterceptTouchEvent)")}
                    hits = [{**e, "points": 0, "reason": misses[e["id"]][0], "by": misses[e["id"]][1]} if e["id"] in misses else
                            {**e, "points": 9, "point": [265, 330] if e["id"] == "notify" else [50, 25]}
                            for e in self.frame(0)["elements"] if e.get("tap")]
                    result = {"elements": [h for h in hits if params.get("id") in (None, h["id"], h.get("label"))]}
                elif method == "screen.pixels":
                    # 4x2 pixels per rectangle: blue on top, white below. Answered like screen.pixels in both libraries.
                    pixels = base64.b64encode(bytes([0, 0, 255, 255] * 4 + [255, 255, 255, 255] * 4)).decode()
                    result = {"scale": 3, "regions": [{"x": 0, "y": 0, "width": 4, "height": 2, "rgba": pixels}
                                                      for _ in params["rects"]]}
                elif method == "input.ready" and self.locked:
                    send({"id": message["id"], "error": {"code": -32000, "message": "the screen is locked: unlock the device"}})
                    continue
                elif method in ("input.tap", "input.doubleTap", "input.longPress", "input.drag", "input.pinch", "input.clear"):
                    # The Android runner, for an app without the library: a tap on Save shows "Saved", on Wi-Fi turns
                    # it on; a scroll shows what is below the fold.
                    self.runner.append((method, params))
                    if method == "input.tap" and params.get("x") == 110:
                        self.saved = True
                    if method == "input.tap" and params.get("y") == 520:
                        self.wifi = True
                    if method == "input.drag" and params.get("still"):
                        self.scrolled = True
                    # A long press opens a menu, a window that takes every touch; its item closes it and saves.
                    if method == "input.longPress" and self.windows:
                        self.modal = True
                    elif method == "input.tap" and self.modal and params.get("y") == 60:
                        self.modal, self.saved = False, True
                    result = {"ms": 30.4}
                elif method == "input.activate":
                    # The click action of the element the runner finds at that frame: Save has one, Off has none.
                    self.runner.append((method, params))
                    # Save also has an app's own action, Rename, and a long press.
                    actions = ["activate", "long-press", "Rename"] if params.get("label") in ("Save", "Delete") else []
                    has_action = params.get("action", "activate") in actions
                    self.saved = self.saved or has_action
                    result = {"action": has_action, "done": has_action, "actions": actions}
                elif method == "screen.elements":
                    shown = [{"type": "TextView", "label": "Off", "frame": [0, 0, 50, 10], "enabled": False}]
                    if self.late_id and self.saved:
                        # The app names it a moment later: the key changes, what a person sees does not.
                        shown[0]["id"] = "off"
                    if self.canvas:
                        shown.append({"type": "View", "label": "Canvas", "frame": [0, 0, 1080, 2000]})
                    if self.scrolls:
                        # Below the fold: the app holds it, the user can't see it. After Save the screen scrolls: Off
                        # goes out of view the same way, which is a move, not "gone".
                        shown.append({"type": "TextView", "label": "Below", "frame": [0, 600, 50, 10]} if self.scrolled else
                                     {"type": "TextView", "label": "Below", "frame": [0, 900, 50, 10], "shown": False})
                        if self.saved:
                            shown[0] = {**shown[0], "frame": [0, -40, 50, 10], "shown": False}
                    # Missing for a few looks, as in a context menu still opening.
                    late, self.save_late = self.save_late > 0, max(0, self.save_late - 1)
                    if not self.hide_save and not late:
                        shown.insert(0, {"type": "Button", "label": "Save", "id": "save", "frame": [10, 20, 200, 80], "tap": True})
                    if self.saved:
                        shown.append({"type": "TextView", "label": "Saved", "frame": [10, 120, 100, 30]})
                    if self.status:
                        # A text known only by its label, which Save changes in place.
                        shown.append({"type": "TextView", "label": "Status: saved" if self.saved else "Status: idle", "frame": [0, 700, 100, 20]})
                    if self.toggles:
                        shown.append({"type": "Switch", "label": "Wi-Fi", "frame": [0, 500, 100, 40], "tap": True, "checked": self.wifi})
                    if self.rows:
                        shown += [{"type": "Button", "label": "Delete", "frame": [0, 300 + 100 * i, 100, 50], "parent": 0} for i in range(2)]
                    if self.menu:
                        # A menu: a window of the app over the activity's, which still shows under it.
                        shown = [{**e, "under": [0, 0, 300, 300]} if e["label"] == "Save" else e for e in shown]
                        shown.append({"type": "TextView", "label": "Rename", "frame": [0, 10, 300, 120], "tap": True})
                    if self.windows:
                        # While the menu is open Android lists its window alone.
                        menu, main = {"id": 2, "title": "Pop-Up Window", "frame": [0, 0, 300, 300]}, {"id": 1, "title": "Fake", "frame": [0, 0, 1080, 2000]}
                        shown = [{"type": "TextView", "label": "Rename", "frame": [0, 10, 300, 100], "tap": True, "window": menu}] if self.modal \
                            else [{**e, "window": main} for e in shown]
                    result = {"elements": shown}
                elif method == "input.touch":
                    self.touches.append((params["phase"], round(params["x"]), round(params["y"]), clock.monotonic()))
                    if params["phase"] == "down" and params["x"] < 100 and params["y"] < 50:
                        self.tapped_at = self.stream_index
                    if params["phase"] == "up" and self.notify is not None and not self.notify_stuck and \
                            240 <= params["x"] <= 290 and 310 <= params["y"] <= 350:
                        self.notify = not self.notify
                    if params["phase"] == "up" and self.feed:
                        down = next(t for t in reversed(self.touches) if t[0] == "down")
                        self.feed_offset = max(0, min(100 + 60 * 50 - 844, self.feed_offset + down[2] - round(params["y"])))
                elif method == "screen.watch":
                    threading.Thread(target=watch, daemon=True).start()
                elif method == "clock.read":
                    real = clock.time()
                    if self.clock_file is None:
                        result = {"now": real}
                    else:
                        if self.clock_file.exists() and not self.clock_skew:
                            self.clock_taken = tuple(self.clock_file.read_text().split())
                        revision, mode, *numbers = self.clock_taken
                        numbers = [float(n) for n in numbers]
                        now = numbers[0] if mode == "frozen" else \
                            numbers[1] + (real - numbers[0]) * numbers[2] if mode == "running" else real
                        result = {"now": now, "revision": int(revision)}
                    if self.clock_skew:
                        # A library that takes the new state but reads another time: ddp must not say it moved.
                        self.clock_taken = tuple(self.clock_file.read_text().split())
                        result = {"now": real + self.clock_skew, "revision": int(self.clock_taken[0])}
                elif method == "input.type":
                    self.typed += params["text"]
                elif method == "input.key":
                    self.typed += f"<{params['key']}>"
                elif method == "prefs.read":
                    result = {"values": dict(self.prefs)}
                elif method == "prefs.write":
                    self.prefs[params["key"]] = params["value"]
                elif method == "prefs.remove":
                    self.prefs.pop(params["key"], None)
                elif method == "state.list":
                    result = {"values": [{"name": "mode", "writable": True}, {"name": "total", "writable": False}, {"name": "budget", "writable": False}]}
                elif method == "state.get":
                    self.total += 10
                    values = {"budget": 150, "mode": self.mode, "total": self.total}
                    result = {"values": {name: values[name] for name in params.get("names", values)}}
                elif method == "state.set":
                    if params["name"] != "mode":
                        send({"id": message["id"], "error": {"code": -32000, "message": f"'{params['name']}' is read-only: the app gave no setter"}})
                        continue
                    self.mode = params["value"]
                    result = {"value": self.mode}
                elif method == "storage.files":
                    result = {"path": params.get("path", ""), "entries": [{"name": "Documents", "folder": True},
                                                                         {"name": "note.txt", "folder": False, "bytes": 22}]}
                elif method == "storage.read":
                    result = {"bytes": 22, "truncated": False, "text": "hello from the sample"}
                elif method == "storage.query":
                    result = {"columns": ["name", "token"], "rows": [["first", "[redacted]"]], "more": True}
                elif method == "storage.keys":
                    result = {"keys": [], "unread": "the Keychain refused: the app has no Keychain entitlement (an unsigned build)"}
                elif method == "screen.highlight":
                    self.highlighted = params
                elif method == "screen.animations":
                    result = {"animations": [{"key": "spin", "type": "CABasicAnimation", "keyPath": "transform.rotation.z",
                                              "duration": 1, "repeat": "forever", "frame": [10, 10, 40, 40], "id": "spinner"}]}
                elif method == "compose.recompositions.start":
                    self.measuring = params
                    result = {"compositions": 1}
                elif method == "compose.recompositions.stop":
                    result = {"ms": 300, "composables": [
                        {"name": "dev.example.Cart (Cart.kt:40)", "runs": 48,
                         "invalidatedBy": [{"state": "MutableState<Integer>", "times": 46}]},
                        {"name": "dev.example.Row (Cart.kt:80)", "runs": 2},
                        {"name": "androidx.compose.runtime.SideEffect (Effects.kt:48)", "runs": 515}]}
                elif method == "screen.source":
                    if params["id"] == "gone":
                        result = {"status": "error", "error": "No element 'gone'"}  # iOS's answer
                    elif params["id"] == "vanished":
                        send({"id": message["id"], "error": {"code": -32000, "message": "No element 'vanished'"}})  # Android's
                        continue
                    elif params["id"] == "spinner":
                        result = {"status": "none", "why": "the app was built without Compose source information"}
                    elif params["id"] == "toast":
                        result = {"status": "ok", "element": "Text", "views": [{"type": "Fake.Row<Text>", "role": "writes"}],
                                  "modifiers": ["_PaddingLayout", "_BackgroundStyleModifier<Color>"]}
                    else:
                        result = {"status": "ok", "calls": [
                            {"name": "Surface", "file": "Button.kt", "line": 120, "library": "androidx.compose.material3"},
                            {"name": "Button", "file": "Cart.kt", "line": 57, "offset": 1834, "length": 120},
                            {"name": "CartRow", "file": "Cart.kt", "line": 42}],
                            "modifiers": [{"name": "padding", "all": 8}, {"name": "GlowElement", "inspector": False}]}
                elif method == "screen.setValue":
                    self.set_value = params
                    result = {"path": params["path"], "value": params["value"]}
                elif method == "net.cookies":
                    result = {"cookies": [{"name": "session", "domain": "api.example.com", "path": "/", "secure": True, "expires": None}]}
                elif method == "media.list":
                    result = {"players": [{"source": "AVPlayerLayer", "state": "playing", "rate": 1, "position": 12.5,
                                           "duration": 60, "frame": [0, 0, 390, 220]}],
                              # Out of order, as an NSDictionary hands it over: ddp prints it in a fixed order.
                              "nowPlaying": {"position": 12.5, "title": "Song"}}
                elif method == "perf.metrics":
                    result = {"ms": params["ms"], "refreshMs": 16.67, "refreshes": 59, "missed": 3, "worstGapMs": 66.7, "fps": 57.1,
                              "drawn": 20, "drawMeanMs": 6.1, "drawP95Ms": 12.4, "drawnOverRefresh": 1}
                elif method == "log.watch":
                    for index, level in enumerate(("debug", "info", "warn", "error")):
                        send({"method": "log.entry", "params": {"t": 1729700000000 + index, "level": level, "tag": "Fake",
                                                                "text": f"a {level} line"}})
                elif method in ("events.list", "events.watch"):
                    events = [{"t": 1729700000000, "name": "rule", "fields": {"event": "save:expenses", "spent": 120}},
                              {"t": 1729700000500, "name": "sync", "fields": {"ok": True}}]
                    if method == "events.list":
                        result = {"events": events}
                    else:
                        for entry in events:
                            send({"method": "events.entry", "params": entry})
                elif method == "app.commands":
                    result = {"commands": ["load"]}
                elif method == "app.run":
                    # Waits, off the reading loop, for whoever intercepts: like the library's waiting methods.
                    threading.Thread(target=self.load, args=(message["id"], send), daemon=True).start()
                    continue
                elif method == "net.intercept":
                    self.interceptor = send
                elif method in ("net.respond", "net.fail"):
                    self.answers[params["id"]].set_result(params)
                elif method == "net.release":
                    self.interceptor = None
                send({"id": message["id"], "result": result})
        except OSError:
            pass  # the client hung up, as it does when it has enough
        finally:
            connection.close()

    stream_index = 0

    def load(self, id, send):
        status = 200
        if self.interceptor:
            import concurrent.futures
            answer = self.answers["f1"] = concurrent.futures.Future()
            self.interceptor({"method": "net.paused", "params": {"id": "f1", "request": {"method": "GET", "url": "http://x/items"}}})
            params = answer.result(timeout=5)
            status = params.get("status", params.get("error"))
        send({"id": id, "result": {"value": f"loaded {status}"}})


with tempfile.TemporaryDirectory() as directory:
    app = FakeApp()
    Path(directory, ".ddp").mkdir()
    Path(directory, ".ddp", "session.json").write_text(json.dumps(
        {"platform": "ios", "app": "fake", "device": "fake", "port": app.port}))
    live = ddp_in(directory, "tree", "-i")
    assert "@e1 button" in live.stdout and "@e2 spinner" in live.stdout, live.stdout + live.stderr
    tapped = ddp_in(directory, "tap", "@e1").stdout
    assert "tapped button at (50, 25)" in tapped and re.search(r"new: @e\d+ toast", tapped), tapped
    app.tapped_at, app.status = None, True
    relabeled = ddp_in(directory, "tap", "button").stdout
    assert re.search(r'; changed: @e\d+ "Status: idle" -> "Status: saved"; new: @e\d+ toast', relabeled) and "gone" not in relabeled, relabeled
    app.tapped_at, app.status = None, False
    # The app's hit test says a touch misses it: tap refuses, check tappable reports it, --force touches anyway.
    refused = ddp_in(directory, "tap", "locked")
    assert refused.returncode == 1 and "locked is covered by scrim" in refused.stderr, refused.stderr
    assert "tapped locked at (50, 75)" in ddp_in(directory, "tap", "locked", "--force").stdout
    # An element with an id is named by its label too, when no other element has that label.
    assert "tapped Locked at (50, 75)" in ddp_in(directory, "tap", "Locked", "--force").stdout
    # A name no element has: the failure lists the close names on screen now, and taps nothing.
    app.tapped_at = None
    typo = ddp_in(directory, "tap", "butto")
    assert typo.returncode == 1 and "no element 'butto' on screen; on screen now: 'button'" in typo.stderr and \
        "ddp tree -i" in typo.stderr and app.tapped_at is None, typo.stderr
    intercepted = ddp_in(directory, "tap", "row")
    assert intercepted.returncode == 1 and \
        "row is taken first by a parent's BlockingLayout (onInterceptTouchEvent)" in intercepted.stderr, intercepted.stderr
    tappable = ddp_in(directory, "check", "tappable")
    assert tappable.returncode == 1 and "COVERED locked: covered by scrim" in tappable.stdout and \
        "INTERCEPTED row: taken first by a parent's BlockingLayout (onInterceptTouchEvent)" in tappable.stdout and \
        "1 of 3 controls take a touch" in tappable.stdout, tappable.stdout + tappable.stderr
    # toggle: one touch on the control, then the state the app reports; a row's one switch is the control.
    app.notify, touches_before = False, len(app.touches)
    turned = ddp_in(directory, "toggle", "notify", "on")
    assert turned.returncode == 0 and "turned notify on at (265, 330); the app reports it on" in turned.stdout and app.notify, \
        turned.stdout + turned.stderr
    touches_before = len(app.touches)
    already = ddp_in(directory, "toggle", "notify", "on")
    assert "notify is already on" in already.stdout and len(app.touches) == touches_before, already.stdout + already.stderr
    marked = ddp_in(directory, "tree", "-i").stdout
    assert re.search(r"@e\d+ notify \[240, 310, 50, 40\] checked\n", marked) and \
        re.search(r"@e\d+ agree \[0, 400, 40, 40\] mixed\n", marked) and "Notifications\" [0, 300, 300, 60]\n" in marked, marked
    by_row = ddp_in(directory, "toggle", "Notifications", "off")
    assert by_row.returncode == 0 and "turned Notifications (notify) off" in by_row.stdout and app.notify is False, \
        by_row.stdout + by_row.stderr
    # A plain tap that turns it says so the way tree marks it.
    tapped_switch = ddp_in(directory, "tap", "notify")
    assert re.search(r"changed: @e\d+ notify checked", tapped_switch.stdout) and app.notify, tapped_switch.stdout + tapped_switch.stderr
    app.notify = False
    # No state the app reports, or a state that is neither: refused before any touch.
    touches_before = len(app.touches)
    stateless = ddp_in(directory, "toggle", "button", "on")
    assert stateless.returncode == 1 and "button has no on or off the app reports" in stateless.stderr, stateless.stderr
    mixed = ddp_in(directory, "toggle", "agree", "on")
    assert mixed.returncode == 1 and "agree is mixed: neither on nor off" in mixed.stderr and len(app.touches) == touches_before, \
        mixed.stderr
    # The touch lands but the app keeps it off: a failure, never "turned on".
    app.notify_stuck = True
    stuck = ddp_in(directory, "toggle", "notify", "on")
    assert stuck.returncode == 1 and "the app still reports it off after 2000ms" in stuck.stderr and "turned" not in stuck.stdout, \
        stuck.stdout + stuck.stderr
    app.notify, app.notify_stuck = False, False
    # A toggle is a step of an open walk, and its replay sets the switch again by name.
    assert ddp_in(directory, "walk", "start", "Switch it on").returncode == 0
    assert ddp_in(directory, "toggle", "Notifications", "on").returncode == 0
    switched = ddp_in(directory, "walk", "end", "pass")
    assert "walk switch-it-on: PASS, 1 steps" in switched.stdout, switched.stdout + switched.stderr
    app.notify = False
    switched_again = ddp_in(directory, "walk", "replay", "switch-it-on")
    assert switched_again.returncode == 0 and app.notify is True, switched_again.stdout + switched_again.stderr
    app.notify = None
    # clock: refused until the app runs ddp's clock library, then each change is what the app itself reads back.
    clock_home = {"HOME": str(Path(directory, "clock-home"))}
    unloaded = ddp_in(directory, "clock", "freeze", env=clock_home)
    assert unloaded.returncode == 1 and "fake was not started with ddp's clock" in unloaded.stderr and \
        "ddp launch fake --app fake --clock" in unloaded.stderr, unloaded.stderr
    app.clock_file = Path(directory, "clock-home", ".ddp", "clock", "fake-fake.state")
    app.clock_file.parent.mkdir(parents=True)
    frozen = ddp_in(directory, "clock", "freeze", "2027-01-01T09:00:00Z", env=clock_home)
    assert frozen.returncode == 0 and frozen.stdout == \
        "clock frozen at 2027-01-01T09:00:00.000Z; the app reads 2027-01-01T09:00:00.000Z\n", frozen.stdout + frozen.stderr
    moved = ddp_in(directory, "clock", "travel", "+1d", env=clock_home)
    assert moved.returncode == 0 and moved.stdout.startswith("clock at 2027-01-02T09:00:0") and ", running; the app reads 2027-01-02T09:00:0" \
        in moved.stdout, moved.stdout + moved.stderr
    fast = ddp_in(directory, "clock", "scale", "60", env=clock_home)
    assert fast.returncode == 0 and ", running 60.0x; the app reads 2027-01-02T09:" in fast.stdout, fast.stdout + fast.stderr
    status = ddp_in(directory, "clock", "status", env=clock_home)
    assert "running 60.0x" in status.stdout, status.stdout + status.stderr
    for bad, said in (("tomorrow", "can't read time 'tomorrow'"), ("+1w", "can't read time '+1w'")):
        refused = ddp_in(directory, "clock", "travel", bad, env=clock_home)
        assert refused.returncode == 1 and said in refused.stderr, refused.stderr
    app.clock_skew = 3600.0
    skewed = ddp_in(directory, "clock", "freeze", "2027-06-01T00:00:00Z", env=clock_home)
    assert skewed.returncode == 1 and "follows the new clock but reads" in skewed.stderr and not skewed.stdout, skewed.stdout + skewed.stderr
    app.clock_skew = 0.0
    real = ddp_in(directory, "clock", "reset", env=clock_home)
    assert real.returncode == 0 and real.stdout.startswith("clock real; the app reads "), real.stdout + real.stderr
    app.clock_file = None
    # No part of the element is inside the window: no finger gets there, so tap refuses whatever the hit test says,
    # says which way to bring it in, and check tappable does not count it (content scrolled out is no problem).
    app.panned = True
    touches_before = len(app.touches)
    off_screen = ddp_in(directory, "tap", "above")
    assert off_screen.returncode == 1 and "above is off screen at [0,-200 100x50]: bring it into view first" in off_screen.stderr \
        and "next: ddp swipe 195,253 195,591, then ddp tap above" in off_screen.stderr, off_screen.stderr
    assert len(app.touches) == touches_before, app.touches
    assert "1 of 3 controls take a touch" in ddp_in(directory, "check", "tappable").stdout
    long_press = ddp_in(directory, "long-press", "above")
    assert long_press.returncode == 1 and "above is off screen" in long_press.stderr, long_press.stderr
    app.panned = False
    then_tap = f"{DDP[0]} tap button"
    waited = ddp_in(directory, "wait", "text", "saved", "--timeout", "2s")
    assert waited.returncode == 1 and "next:" in waited.stderr, waited.stderr  # nothing tapped yet: times out
    assert ddp_in(directory, "wait", "--settled", "100ms", "--timeout", "1s").returncode == 1  # the spinner never stops
    # --timeout is the whole command: a caller giving ddp the same time gets ddp's answer, frames or not.
    for frozen in (False, True):
        app.frozen = frozen
        started = clock.monotonic()
        late = ddp_in(directory, "wait", "id", "nope", "--timeout", "1s")
        took = clock.monotonic() - started
        assert late.returncode == 1 and "timed out after 1s" in late.stderr and took < 1.3, (frozen, took, late.stderr)
    app.frozen = False
    settled = ddp_in(directory, "wait", "--settled", "100ms", "--ignore", "spinner", "--timeout", "1s")
    assert settled.returncode == 0 and "settled" in settled.stdout, settled.stdout + settled.stderr
    watched = ddp_in(directory, "watch", "toast", "--until", "alpha>0.9", "--then", then_tap, "--for", "2s")
    assert "until met" in watched.stdout and "present False -> True" in watched.stdout, watched.stdout + watched.stderr
    app.tapped_at = None
    recorded = ddp_in(directory, "read", "--for", "1s", "--then", then_tap)
    assert "toast" in recorded.stdout and recorded.returncode == 0, recorded.stdout + recorded.stderr
    # An action slower than the take (a tap while the keyboard opens) still lands in it: the take waits for it.
    app.tapped_at = None
    slow_tap = f'{sys.executable} -c "import subprocess, sys, time; time.sleep(1); subprocess.run(sys.argv[1:])" {then_tap}'
    slow = ddp_in(directory, "record", "--for", "300ms", "--then", slow_tap)
    frames = int(re.search(r"recorded (\d+) frames live", slow.stdout).group(1))
    assert slow.returncode == 0 and frames > 40 and app.tapped_at is not None, slow.stdout + slow.stderr
    # A live `record` keeps the platform's answers, so a check on the file later judges instead of saying not judged.
    assert ddp_in(directory, "record", "--for", "300ms", "--name", "kept").returncode == 0
    from_file = ddp_in(directory, "check", "overlap", "--file", ".ddp/last.jsonl").stdout
    assert "not judged" not in from_file and ("no covered text" in from_file or "COVERED" in from_file), from_file
    app.tapped_at = None
    explored = ddp_in(directory, "explore", "--per", "1s")
    assert "locked: not tapped, covered by scrim" in explored.stdout and \
        "exploring 1 controls: button" in explored.stdout and "button: changed" in explored.stdout and \
        "toast" in explored.stdout, explored.stdout + explored.stderr
    # Two sessions at once, a placeholder and a JSON-looking argument in --then.
    for name in ("ios", "android"):
        Path(directory, ".ddp", "sessions", name).mkdir(parents=True)
        Path(directory, ".ddp", "sessions", name, "session.json").write_text(json.dumps(
            {"platform": name, "app": "fake", "device": "fake", "port": app.port}))
    both = ddp_in(directory, "record", "--on", "ios,android", "--for", "300ms",
                  "--then", f'{sys.executable} -c "import sys; print(sys.argv[1:])" {{platform}} {{"k": 1}}')
    assert both.returncode == 0 and "['ios', '{k:', '1}']" in both.stdout and "parity" in both.stdout, both.stdout + both.stderr
    # compare: the same element on two sessions differs by nothing; a reference all blue differs in the bottom half.
    across = ddp_in(directory, "compare", "button", "--on", "ios,android", "--out", str(Path(directory, "across.png")))
    assert across.returncode == 0 and "button on ios 4x2 px against android 4x2 px" in across.stdout and \
        "difference 0.0% (pixels that differ: 0.0%)" in across.stdout, across.stdout + across.stderr
    assert Path(directory, "across.png").read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"
    import zlib
    def png(width, height, rgb):
        raw = b"".join(b"\x00" + bytes(rgb) * width for _ in range(height))
        chunk = lambda kind, body: struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
        return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)) + \
            chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
    Path(directory, "blue.png").write_bytes(png(8, 4, [0, 0, 255]))
    against = ddp_in(directory, "compare", "button", "--reference", str(Path(directory, "blue.png")),
                     "--out", str(Path(directory, "against.png")))
    assert against.returncode == 0 and "difference 50.0% (pixels that differ: 50.0%)" in against.stdout and \
        "0-1       0.0%  differ 0.0%" in against.stdout and "1-2     100.0%  differ 100.0%" in against.stdout, against.stdout + against.stderr
    # What is left out counts in no score: the whole element here.
    ignored = ddp_in(directory, "compare", "button", "--reference", str(Path(directory, "blue.png")), "--ignore", "button",
                     "--out", str(Path(directory, "ignored.png")))
    assert "difference 0.0% (pixels that differ: 0.0%)" in ignored.stdout and \
        "left out: 100.0% of the pixels" in ignored.stdout, ignored.stdout + ignored.stderr
    same = ddp_in(directory, "compare", "--on", "ios,android", "--structure")
    assert same.returncode == 0 and "structure: ios 5 labeled elements, android 5; 5 on both" in same.stdout and \
        "the same labels on both" in same.stdout, same.stdout + same.stderr
    masked = ddp_in(directory, "compare", "button", "--on", "ios,android", "--mask", "0,0,10,10")
    assert masked.returncode == 1 and "--mask is for the whole screen" in masked.stderr, masked.stderr
    missing = ddp_in(directory, "compare", "button")
    assert missing.returncode == 1 and "compare needs --reference" in missing.stderr, missing.stderr
    # A bar only when the caller sets one: 50% differ passes --max 60 and fails --max 10 and --max-band 90.
    reference = str(Path(directory, "blue.png"))
    within = ddp_in(directory, "compare", "button", "--reference", reference, "--max", "60%")
    assert within.returncode == 0 and "within the bar" in within.stdout, within.stdout + within.stderr
    over = ddp_in(directory, "compare", "button", "--reference", reference, "--max", "10", "--max-band", "90")
    assert over.returncode == 1 and "over --max: 50.0% of the pixels differ, the bar is 10.0%" in over.stdout and \
        "over --max-band: band 1-2 differs 100.0%, the bar is 90.0%" in over.stdout, over.stdout + over.stderr
    wrong = ddp_in(directory, "compare", "button", "--reference", reference, "--max", "lots")
    assert wrong.returncode == 1 and "--max takes a percentage" in wrong.stderr, wrong.stderr
    # Two saved screenshots, devices off, from a folder that has no .ddp yet.
    with tempfile.TemporaryDirectory() as fresh:
        Path(fresh, "a.png").write_bytes(png(8, 4, [0, 0, 255]))
        Path(fresh, "b.png").write_bytes(png(16, 8, [0, 0, 255]))
        Path(fresh, "red.png").write_bytes(png(8, 4, [255, 0, 0]))
        saved = ddp_in(fresh, "compare", "--reference", "a.png", "--screen", "b.png", "--max", "1")
        assert saved.returncode == 0 and "b.png 16x8 against a.png 8x4 (scaled 2.0)" in saved.stdout and \
            "difference 0.0%" in saved.stdout and "within the bar" in saved.stdout, saved.stdout + saved.stderr
        assert Path(fresh, "ddp-compare.png").exists()
        red = ddp_in(fresh, "compare", "--reference", "a.png", "--screen", "red.png", "--max", "1")
        assert red.returncode == 1 and "over --max: 100.0%" in red.stdout, red.stdout + red.stderr
        live_only = ddp_in(fresh, "compare", "--reference", "a.png", "--screen", "b.png", "--ignore", "clock")
        assert live_only.returncode == 1 and "--ignore needs the live screen" in live_only.stderr, live_only.stderr
    # --then runs without a shell, so "; touch" is an argument to echo, not a second command.
    marker = Path(directory, "injected")
    safe = ddp_in(directory, "read", "--for", "200ms", "--then", f"echo safe ; touch {marker}")
    assert safe.returncode == 0 and not marker.exists(), safe.stdout + safe.stderr
    # Typing, preferences, app commands, and a mock that answers the request its own --then is waiting on.
    assert "typed 3 characters into button" in ddp_in(directory, "type", "Ana", "--into", "@e1").stdout
    assert "pressed Enter" in ddp_in(directory, "press", "Enter").stdout and app.typed == "Ana<Enter>", app.typed
    # The libraries press three keys and do not empty a field: refused, never sent to do nothing.
    escape = ddp_in(directory, "press", "Escape")
    assert escape.returncode == 1 and "the library presses Enter, Tab and Backspace" in escape.stderr and app.typed == "Ana<Enter>", escape.stderr
    assert ddp_in(directory, "type", "x", "--clear").returncode == 1 and app.typed == "Ana<Enter>", app.typed
    ddp_in(directory, "prefs", "set", "flag", "on")
    assert ddp_in(directory, "prefs").stdout == "flag = on\n"
    ddp_in(directory, "prefs", "rm", "flag")
    assert ddp_in(directory, "prefs").stdout == "no values\n"
    # Gestures: one finger on input.touch, with the timing each needs.
    app.touches, app.tapped_at = [], None
    point = ddp_in(directory, "tap", "50,25")
    assert re.search(r"tapped \(50, 25\); new: @e\d+ toast", point.stdout) and [t[0] for t in app.touches] == ["down", "up"], point.stdout + point.stderr
    app.touches = []
    swiped = ddp_in(directory, "swipe", "10,10", "90,40", "--for", "120ms")
    phases = [t[0] for t in app.touches]
    assert swiped.returncode == 0 and phases[0] == "down" and phases[-1] == "up" and phases.count("move") == 12, swiped.stdout + str(phases)
    assert app.touches[-2][1:3] == (90, 40) and "swipe 10,10 (10, 10) -> (90, 40)" in swiped.stdout, swiped.stdout
    app.touches = []
    ddp_in(directory, "tree", "-i")
    refs = ddp_in(directory, "swipe", "@e1", "@e2", "--for", "60ms")
    assert refs.returncode == 0 and "-> (10, 110)" in refs.stdout, refs.stdout + refs.stderr
    app.touches = []
    ddp_in(directory, "double-tap", "button")
    assert [t[0] for t in app.touches] == ["down", "up", "down", "up"] and app.touches[0][1:3] == (50, 25), app.touches
    app.touches = []
    ddp_in(directory, "long-press", "button", "--for", "300ms")
    assert [t[0] for t in app.touches] == ["down", "up"] and app.touches[1][3] - app.touches[0][3] >= 0.3, app.touches
    app.touches = []
    ddp_in(directory, "drag", "button", "0,200", "--for", "120ms")
    assert app.touches[1][3] - app.touches[0][3] >= 0.5 and app.touches[-1][0:3] == ("up", 0, 200), app.touches
    # Without the library: Android through the runner, reached by a fake adb whose forward points at the fake app.
    # iOS goes to the simulator from the Mac: a UDID no simulator has is refused before anything is sent.
    ios_host = ddp_in(directory, "tap", "10,10", "--device", "00000000-0000-4000-8000-000000000000")
    assert ios_host.returncode == 1 and ("no simulator 00000000" in ios_host.stderr or "Mac only" in ios_host.stderr), ios_host.stderr
    fake_adb = Path(directory, "bin", "adb")
    fake_adb.parent.mkdir()
    adb_log = Path(directory, "adb.log")
    fake_adb.write_text(f"#!/bin/sh\necho \"$*\" >> {adb_log}\n"
                        "if [ \"$1\" = devices ]; then printf 'List of devices attached\\nrunner-fake\\tdevice\\n'; exit 0; fi\n"
                        "if [ \"$3\" = pull ]; then printf 'a video' > \"$5\"; exit 0; fi\n"
                        f"if [ \"$3\" = exec-out ]; then cat {Path(directory, 'screen.png')} 2>/dev/null || printf 'PNG bytes'; exit 0; fi\n"
                        "if [ \"$7\" = android.permission.NOPE ]; then printf \"Exception occurred while executing 'grant':\\njava.lang.SecurityException: Package other has not requested permission android.permission.NOPE\\n\\tat com.android.server.pm\\n\" >&2; exit 255; fi\n"
                        "if [ \"$4\" = cmd ]; then echo 'other/.Main'; exit 0; fi\n"
                        "if [ \"$5\" = activity ]; then echo '  topResumedActivity=ActivityRecord{9 u0 com.android.permissioncontroller/.GrantPermissionsActivity t4}'; exit 0; fi\n"
                        "if [ \"$5\" = SurfaceFlinger ]; then echo 'GLES: Google (Google Inc.), Android Emulator OpenGL ES Translator (Google SwiftShader), OpenGL ES 3.0 (OpenGL ES 3.0 SwiftShader 4.0.0.1)'; exit 0; fi\n"
                        "if [ \"$4\" = dumpsys ]; then echo '        android.permission.CAMERA: granted=true, flags=[ ]'; exit 0; fi\n"
                        f"echo 'runner-fake tcp:{app.port} localabstract:agentddp.runner.control'\n")
    fake_adb.chmod(0o755)
    host = {"PATH": f"{fake_adb.parent}:{os.environ['PATH']}"}
    # A MIUI phone: it turns the runner's install down by itself (it asks on its screen), and doctor reads its
    # "USB debugging (Security settings)" switch.
    miui_adb = Path(directory, "miui", "adb")
    miui_adb.parent.mkdir()
    miui_adb.write_text("#!/bin/sh\n"
                        "if [ \"$1\" = devices ]; then printf 'List of devices attached\\nmiui-fake\\tdevice\\n'; exit 0; fi\n"
                        "if [ \"$3\" = get-state ]; then echo device; exit 0; fi\n"
                        "if [ \"$3\" = forward ]; then echo 'miui-fake tcp:1 localabstract:agentddp.runner.control'; exit 0; fi\n"
                        "case \"$4\" in cmp*) [ -n \"$SAME_RUNNER\" ]; exit $?;; nohup*) echo 'no runner here' >&2; exit 1;; esac\n"
                        "if [ \"$3\" = install ]; then echo 'adb: failed to install r.apk: Failure [INSTALL_FAILED_USER_RESTRICTED: Install canceled by user]' >&2; exit 1; fi\n"
                        "if [ \"$5\" = ro.miui.ui.version.name ]; then echo V125; exit 0; fi\n"
                        "if [ \"$5\" = persist.security.adbinput ]; then echo 0; exit 0; fi\n")
    miui_adb.chmod(0o755)
    miui = {"PATH": f"{miui_adb.parent}:{os.environ['PATH']}"}
    refused = ddp_in(directory, "tap", "10,10", "--device", "miui-fake", env=miui)
    assert refused.returncode == 1 and "the phone turned down the install of ddp's runner (INSTALL_FAILED_USER_RESTRICTED)" in refused.stderr \
        and "next: tap Install on the phone when it asks" in refused.stderr, refused.stderr
    # The runner it has already, byte for byte, is started without an install, so the phone does not ask again.
    kept = ddp_in(directory, "tap", "10,10", "--device", "miui-fake", env={**miui, "SAME_RUNNER": "1"})
    assert kept.returncode == 1 and "starting the runner failed: no runner here" in kept.stderr, kept.stderr
    miui_doctor = ddp_in(directory, "doctor", "miui-fake", "--app", "dev.example", "--platform", "android", env=miui)
    assert "FAIL hook miui.adbInput (private): MIUI's USB debugging (Security settings) off\n     fix: on the phone: Developer options" in miui_doctor.stdout, miui_doctor.stdout + miui_doctor.stderr
    # logs --since-launch --level reads the level logcat printed; a line without one is left out and counted.
    logs_adb = Path(directory, "logs", "adb")
    logs_adb.parent.mkdir()
    logs_adb.write_text("#!/bin/sh\n"
                        "if [ \"$4\" = pidof ]; then echo 4242; exit 0; fi\n"
                        "if [ \"$3\" = logcat ]; then cat <<'LINES'\n"
                        "--------- beginning of main\n"
                        "1729700000.100  4242  4242 D Sample: started\n"
                        "1729700000.200  4242  4250 I Sample: loaded 3 items\n"
                        "1729700000.300  4242  4250 W Sample: slow frame\n"
                        "1729700000.400  4242  4242 E AndroidRuntime: boom\n"
                        "1729700000.500 a line with no level\n"
                        "LINES\nfi\n")
    logs_adb.chmod(0o755)
    logs_host = {"PATH": f"{logs_adb.parent}:{os.environ['PATH']}"}
    since = ("logs", "--since-launch", "--device", "logs-fake", "--app", "dev.example")
    every_line = ddp_in(directory, *since, env=logs_host)
    assert every_line.returncode == 0 and len(every_line.stdout.splitlines()) == 5 and "left out" not in every_line.stdout, \
        every_line.stdout + every_line.stderr
    from_warn = ddp_in(directory, *since, "--level", "warn", env=logs_host)
    assert re.fullmatch(r"\d\d:\d\d:\d\d\.300 4242  4250 W Sample: slow frame\n"
                        r"\d\d:\d\d:\d\d\.400 4242  4242 E AndroidRuntime: boom\n"
                        r"\.\.\. 1 line left out: no level ddp could read \(run without --level to see it\)\n", from_warn.stdout), \
        from_warn.stdout + from_warn.stderr
    from_debug = ddp_in(directory, *since, "--level", "debug", "--grep", "sample", env=logs_host)
    assert len(from_debug.stdout.splitlines()) == 4 and "started" in from_debug.stdout, from_debug.stdout + from_debug.stderr
    # adb joins a shell command's arguments into one line for the device's shell, so a link's & would end the command
    # there and the app would get the link cut short (every chaos link with & failed, 2026-12-08): ddp quotes it.
    open_adb = Path(directory, "links", "adb")
    open_adb.parent.mkdir()
    open_log = Path(directory, "links.log")
    open_adb.write_text(f"#!/bin/sh\necho \"$*\" >> {open_log}\necho 'Starting: Intent {{ act=android.intent.action.VIEW }}'\n")
    open_adb.chmod(0o755)
    link = "myapp://open?app=bills&screen=it's"
    opened = ddp_in(directory, "open", link, "--device", "links-fake", "--app", "dev.example",
                    env={"PATH": f"{open_adb.parent}:{os.environ['PATH']}"})
    assert opened.returncode == 0 and f"opened {link} on android links-fake" in opened.stdout, opened.stdout + opened.stderr
    assert "-d 'myapp://open?app=bills&screen=it'\\''s' -p 'dev.example'" in open_log.read_text(), open_log.read_text()
    # am start -W that ends after "Starting:" without a word (chaos night, 2026-12-09): Android's answer on what is in
    # front decides, and a launch that did fail says am's exit code.
    cut_adb = Path(directory, "cut", "adb")
    cut_adb.parent.mkdir()
    in_front = Path(directory, "cut-in-front")
    cut_adb.write_text("#!/bin/sh\ncase \"$*\" in\n"
                       "  *resolve-activity*) echo 'com.cut/.Main';;\n"
                       "  *'am start'*) echo 'Stopping: com.cut'; echo 'Starting: Intent { cmp=com.cut/.Main }'; exit 255;;\n"
                       f"  *'dumpsys activity activities'*) [ -f {in_front} ] && echo '  topResumedActivity=ActivityRecord{{9b2 u0 com.cut/.Main t12}}';;\n"
                       "esac\nexit 0\n")
    cut_adb.chmod(0o755)
    cut_env = {"PATH": f"{cut_adb.parent}:{os.environ['PATH']}"}
    not_there = ddp_in(directory, "launch", "cut-fake", "--app", "com.cut", "--platform", "android", "--session", "cut", env=cut_env)
    assert not_there.returncode == 1 and "could not launch com.cut: Stopping: com.cut\nStarting: Intent { cmp=com.cut/.Main } (exit 255)" in not_there.stderr, \
        not_there.stdout + not_there.stderr
    in_front.write_text("")
    there = ddp_in(directory, "launch", "cut-fake", "--app", "com.cut", "--platform", "android", "--session", "cut", env=cut_env)
    assert there.returncode == 0 and there.stdout.startswith(
        "launched com.cut on android cut-fake; am ended (exit 255) before it said how the start went, and Android has com.cut in front\n"), \
        there.stdout + there.stderr
    double = ddp_in(directory, "double-tap", "10,10", "--device", "runner-fake", env=host)
    assert double.returncode == 0 and re.fullmatch(r"double-tap 10,10 on runner-fake in \d+ms; nothing changed within 1000ms; no checks \(no SDK\)\n", double.stdout), double.stdout + double.stderr
    ddp_in(directory, "swipe", "Save", "0,0", "--for", "200ms", "--device", "runner-fake", env=host)
    ddp_in(directory, "drag", "save", "5,5", "--device", "runner-fake", env=host)
    ddp_in(directory, "long-press", "save", "--device", "runner-fake", env=host)
    ddp_in(directory, "drag", "0,0", "100,0", "--through", "50,0", "--through", "Save", "--device", "runner-fake", env=host)
    pinched = ddp_in(directory, "pinch", "Save", "--scale", "2", "--device", "runner-fake", env=host)
    assert pinched.returncode == 0 and pinched.stdout.startswith("pinch Save x2 on runner-fake in "), pinched.stdout + pinched.stderr
    # Places resolve on the Mac, from the accessibility tree: the runner always gets points.
    assert app.runner == [("input.doubleTap", {"x": 10, "y": 10}),
                          ("input.drag", {"from": {"x": 110, "y": 60}, "to": {"x": 0, "y": 0}, "ms": 200, "hold": 0}),
                          ("input.drag", {"from": {"x": 110, "y": 60}, "to": {"x": 5, "y": 5}, "ms": 600, "hold": 500}),
                          ("input.longPress", {"x": 110, "y": 60, "ms": 800}),
                          ("input.drag", {"from": {"x": 0, "y": 0}, "to": {"x": 100, "y": 0}, "ms": 600, "hold": 500,
                                          "through": [{"x": 50, "y": 0}, {"x": 110, "y": 60}]}),
                          # Save is 200x80: a spread starts 20% of its smaller side apart and ends twice that.
                          ("input.pinch", {"x": 110, "y": 60, "from": 16, "to": 32, "ms": 400})], app.runner
    not_recording = ddp_in(directory, "video", "stop", env=host)
    assert not_recording.returncode == 1 and "no video is recording" in not_recording.stderr and "next: ddp video start" in not_recording.stderr, not_recording.stderr
    ios_video = ddp_in(directory, "video", "start", "--device", "11111111-2222-3333-4444-555555555555", env=host)
    assert ios_video.returncode == 1 and "ddp video is not checked on an iOS simulator yet" in ios_video.stderr, ios_video.stderr
    no_scale = ddp_in(directory, "pinch", "Save", "--scale", "1", "--device", "runner-fake", env=host)
    assert no_scale.returncode == 1 and "pinch needs --scale between 0.1 and 10, not 1 (got 1)" in no_scale.stderr, no_scale.stderr
    listed = ddp_in(directory, "tree", "--device", "runner-fake", env=host)
    assert re.fullmatch(r'@e\d+ Button "Save" #save \[10,20 200x80\] tap\n@e\d+ TextView "Off" \[0,0 50x10\] disabled\n2 elements on runner-fake; no checks \(no SDK\)\n', listed.stdout), listed.stdout + listed.stderr
    # An action says what changed, with the ref to act on next, once the screen settles.
    saved = ddp_in(directory, "tap", "Save", "--device", "runner-fake", env=host)
    assert re.search(r'tap Save on runner-fake in \d+ms; new: @e\d+ "Saved"; no checks', saved.stdout), saved.stdout + saved.stderr
    # activate: the element's own click action, found again by its frame, label and id; no touch.
    app.saved, sent = False, len(app.runner)
    activated = ddp_in(directory, "activate", "Save", "--device", "runner-fake", env=host)
    assert re.fullmatch(r'activate Save on runner-fake in \d+ms; new: @e\d+ "Saved"; no checks \(no SDK\)\n', activated.stdout) and \
        app.runner[sent:] == [("input.activate", {"frame": [10, 20, 200, 80], "label": "Save", "id": "save"})], activated.stdout + activated.stderr + str(app.runner)
    no_action = ddp_in(directory, "activate", "Off", "--device", "runner-fake", env=host)
    assert no_action.returncode == 1 and "'Off' has no click action in the accessibility tree: nothing was pressed" in no_action.stderr and \
        "next: ddp tree: it is disabled, wait until the app enables it" in no_action.stderr, no_action.stderr
    at_point = ddp_in(directory, "activate", "10,10", "--device", "runner-fake", env=host)
    assert at_point.returncode == 1 and "activate presses an element, not a point" in at_point.stderr, at_point.stderr
    # --action: another of the element's accessibility actions, by its standard name or the app's own label.
    app.saved, sent = False, len(app.runner)
    renamed = ddp_in(directory, "activate", "Save", "--action", "Rename", "--device", "runner-fake", env=host)
    assert renamed.returncode == 0 and renamed.stdout.startswith("activate Save (Rename) on runner-fake") and \
        app.runner[sent:] == [("input.activate", {"frame": [10, 20, 200, 80], "label": "Save", "id": "save", "action": "Rename"})], renamed.stdout + renamed.stderr + str(app.runner)
    missing_action = ddp_in(directory, "activate", "Save", "--action", "Delete", "--device", "runner-fake", env=host)
    assert missing_action.returncode == 1 and \
        "'Save' has no accessibility action 'Delete': it has activate, long-press, Rename; nothing was pressed" in missing_action.stderr and \
        "next: ddp activate 'save' --action 'activate'" in missing_action.stderr, missing_action.stderr
    # --action activate is the click, sent without a name as before.
    sent = len(app.runner)
    ddp_in(directory, "activate", "Save", "--action", "activate", "--device", "runner-fake", env=host)
    assert "action" not in app.runner[sent][1], app.runner[sent:]
    app.saved = False
    # A text that says something else at the same place is one change, "A" -> "B", not one gone and one new. The
    # device came from --device, so the line names it.
    app.saved, app.status = False, True
    relabeled = ddp_in(directory, "tap", "Save", "--device", "runner-fake", env=host)
    assert re.fullmatch(r'tap Save on runner-fake in \d+ms; new: @e\d+ "Saved"; changed: @e\d+ "Status: idle" -> "Status: saved"; no checks \(no SDK\)\n', relabeled.stdout), relabeled.stdout + relabeled.stderr
    app.saved, app.status = False, False
    # A locked screen is said before the target is looked for: its tree would read as "no element".
    app.locked, sent = True, len(app.runner)
    locked = ddp_in(directory, "tap", "Nope", "--device", "runner-fake", env=host)
    assert locked.returncode == 1 and "the screen is locked: unlock the device" in locked.stderr and len(app.runner) == sent, locked.stderr
    app.locked = False
    gone = ddp_in(directory, "tap", "Nope", "--device", "runner-fake", env=host)
    assert gone.returncode == 1 and "no element 'Nope'" in gone.stderr and "next: ddp scroll down --to 'Nope' --device runner-fake (or up), or ddp tree --device runner-fake" in gone.stderr, gone.stderr
    # An element missing from the tree for a few looks is waited for, as `tap` with the library waits.
    app.saved, app.save_late = False, 3
    late_save = ddp_in(directory, "tap", "Save", "--device", "runner-fake", env=host)
    assert re.search(r'tap Save on runner-fake in \d+ms; new: @e\d+ "Saved"', late_save.stdout) and app.save_late == 0, \
        late_save.stdout + late_save.stderr
    # A walk: every action a step, an expectation, a report; then a replay with no model, by label, never by pixels.
    app.saved = False
    started = ddp_in(directory, "walk", "start", "Save the form", "--device", "runner-fake", env=host)
    assert started.returncode == 0 and "walk save-the-form started on android runner-fake (no SDK: no checks)" in started.stdout, started.stdout + started.stderr
    assert ddp_in(directory, "tap", "Save", "--device", "runner-fake", env=host).returncode == 0
    expected = ddp_in(directory, "walk", "expect", "Saved", env=host)
    assert expected.returncode == 0 and 'expect "Saved": on screen' in expected.stdout, expected.stdout + expected.stderr
    ended = ddp_in(directory, "walk", "end", "pass", "--note", "saved once", env=host)
    assert ended.returncode == 0 and "walk save-the-form: PASS, 2 steps on android runner-fake, no checks (no SDK)" in ended.stdout and \
        re.search(r'1\. tap Save in \d+ms; new: @e\d+ "Saved"\n2\. expect "Saved": on screen\nnote: saved once\n', ended.stdout) and \
        "next: ddp walk replay save-the-form" in ended.stdout, ended.stdout + ended.stderr
    app.saved, app.runner = False, []
    replayed = ddp_in(directory, "walk", "replay", "save-the-form", "--device", "runner-fake", env=host)
    assert replayed.returncode == 0 and re.fullmatch(r"replay save-the-form on android runner-fake: 2 steps passed in [\d.]+s\n", replayed.stdout), replayed.stdout + replayed.stderr
    assert app.runner == [("input.tap", {"x": 110, "y": 60})], app.runner
    app.saved, app.hide_save = False, True
    broken = ddp_in(directory, "walk", "replay", "save-the-form", "--device", "runner-fake", "--junit", "replay.xml", env=host)
    assert broken.returncode == 1 and 'FAIL at step 1, tap "Save": not on screen' in broken.stdout and 'on screen: "Off"' in broken.stdout, broken.stdout + broken.stderr
    # A failed replay keeps what the device showed then: the screen and the tree, taken as ddp screenshot and ddp tree.
    evidence = Path(directory, ".ddp", "walks", "save-the-form", "replay-android")
    assert f"evidence: {Path('.ddp', 'walks', 'save-the-form', 'replay-android')}\n" in broken.stdout, broken.stdout
    assert Path(evidence, "step-01.png").exists() and '"Off"' in Path(evidence, "step-01-tree.txt").read_text(), sorted(os.listdir(evidence))
    replay_xml = Path(directory, "replay.xml").read_text()
    assert replay_xml.startswith('<testsuite name="ddp walk replay save-the-form on android" tests="2" failures="1" skipped="1" time="') \
        and '<failure message=\'step 1, tap "Save": not on screen after 5s\'/><system-out>evidence: ' in replay_xml \
        and '<testcase name=\'step 02 expect "Saved"\'><skipped message="not run: an earlier step failed"/></testcase>' in replay_xml, replay_xml
    app.hide_save = False
    assert "save-the-form pass 2 steps android: Save the form" in ddp_in(directory, "walk", "list").stdout
    # A drag with --through and a pinch replay with their places found again and their own options.
    app.saved = False
    assert ddp_in(directory, "walk", "start", "Gestures", "--device", "runner-fake", env=host).returncode == 0
    ddp_in(directory, "drag", "0,0", "100,0", "--through", "Save", "--device", "runner-fake", env=host)
    ddp_in(directory, "pinch", "Save", "--scale", "0.5", "--for", "300ms", "--device", "runner-fake", env=host)
    assert ddp_in(directory, "walk", "end", "pass", env=host).returncode == 0
    app.saved, app.runner = False, []
    gestures = ddp_in(directory, "walk", "replay", "gestures", "--device", "runner-fake", env=host)
    assert gestures.returncode == 0, gestures.stdout + gestures.stderr
    assert app.runner == [("input.drag", {"from": {"x": 0, "y": 0}, "to": {"x": 100, "y": 0}, "ms": 600, "hold": 500, "through": [{"x": 110, "y": 60}]}),
                          ("input.pinch", {"x": 110, "y": 60, "from": 64, "to": 32, "ms": 300})], app.runner
    # A pinch on an element replays on that element, whatever larger one lies under the same point.
    app.canvas = True
    assert ddp_in(directory, "walk", "start", "Zoom", "--device", "runner-fake", env=host).returncode == 0
    ddp_in(directory, "pinch", "Save", "--scale", "0.5", "--device", "runner-fake", env=host)
    assert ddp_in(directory, "walk", "end", "pass", env=host).returncode == 0
    walked, app.saved, app.runner = app.runner[-1], False, []
    zoomed = ddp_in(directory, "walk", "replay", "zoom", "--device", "runner-fake", env=host)
    assert zoomed.returncode == 0 and app.runner == [walked] and walked[1]["from"] == 64, str(app.runner) + str(walked)
    app.canvas = False
    # Touches are drawn on the video of the device they were made on, also when one process makes them all; a stop
    # that cannot write its file leaves the video for the next one.
    filmed = ddp_in(directory, "batch", "tree --device runner-fake", "video start --device runner-fake",
                    "tap 10,10 --device runner-fake", "video stop /proc/nowhere/a.mp4", "video stop kept/b.mp4", env=host)
    assert filmed.stdout.count("video: ") + filmed.stderr.count("video: ") == 1 and "no touches by ddp" not in filmed.stdout, \
        filmed.stdout + filmed.stderr
    assert Path(directory, "kept", "b.mp4").read_text() == "a video" and not Path(directory, ".ddp", "video.json").exists(), \
        filmed.stdout + filmed.stderr
    # An activate step replays as an activate of the same element, with its --action: never a point, which activate
    # refuses.
    app.saved = False
    assert ddp_in(directory, "walk", "start", "Rename", "--device", "runner-fake", env=host).returncode == 0
    assert ddp_in(directory, "activate", "Save", "--action", "Rename", "--device", "runner-fake", env=host).returncode == 0
    assert ddp_in(directory, "walk", "end", "pass", env=host).returncode == 0
    app.saved, app.runner = False, []
    renamed_again = ddp_in(directory, "walk", "replay", "rename", "--device", "runner-fake", env=host)
    assert renamed_again.returncode == 0, renamed_again.stdout + renamed_again.stderr
    assert app.runner == [("input.activate", {"frame": [10, 20, 200, 80], "label": "Save", "id": "save", "action": "Rename"})], app.runner
    # Two elements with one label are two names and two refs: the second ref touches the second element.
    app.rows, app.runner = True, []
    rows = ddp_in(directory, "tree", "--device", "runner-fake", env=host).stdout
    second = re.search(r'(@e\d+) Button "Delete" \[0,400 100x50\]', rows)
    assert second and re.search(r'@e\d+ Button "Delete" \[0,300 100x50\]', rows), rows
    ddp_in(directory, "tap", second.group(1), "--device", "runner-fake", env=host)
    ddp_in(directory, "tap", "Delete [2]", "--device", "runner-fake", env=host)
    assert app.runner == [("input.tap", {"x": 50, "y": 425})] * 2, app.runner
    # An activate of the second one replays on the second one.
    assert ddp_in(directory, "walk", "start", "Press the second", "--device", "runner-fake", env=host).returncode == 0
    ddp_in(directory, "activate", "Delete [2]", "--device", "runner-fake", env=host)
    assert ddp_in(directory, "walk", "end", "pass", env=host).returncode == 0
    app.runner = []
    ddp_in(directory, "walk", "replay", "press-the-second", "--device", "runner-fake", env=host)
    assert [(method, params["frame"]) for method, params in app.runner] == [("input.activate", [0, 400, 100, 50])], app.runner
    # Walked on the other platform: the same name is the same element; a name nothing here has is not guessed at.
    second_walk = Path(directory, ".ddp", "walks", "press-the-second.jsonl")
    header, step, *rest = [json.loads(line) for line in second_walk.read_text().splitlines()]
    header["platform"] = "ios"
    # A plain name is the first of several only when the walk saw several too.
    for walked_key, saw_several, pressed, code in (
            ("Delete [2]", False, [[0, 400, 100, 50]], 0), ("Delete", True, [[0, 300, 100, 50]], 0),
            ("Delete", False, [], 1), ("Delete [7]", False, [], 1)):
        step["places"][0].pop("inside_first", None)
        step["places"][0]["seen"]["key"] = walked_key
        step["places"][0]["first_of_several"] = saw_several
        second_walk.write_text("".join(json.dumps(line) + "\n" for line in (header, step, *rest)))
        app.runner = []
        elsewhere = ddp_in(directory, "walk", "replay", "press-the-second", "--device", "runner-fake", env=host)
        assert elsewhere.returncode == code and [params["frame"] for _, params in app.runner] == pressed, \
            elsewhere.stdout + elsewhere.stderr + str(app.runner)
        assert code == 0 or "nothing says which one here is the walked one" in elsewhere.stdout, elsewhere.stdout
    # A tap there is no guess either.
    step["command"], step["argv"] = "tap", ["tap", "Delete"]
    second_walk.write_text("".join(json.dumps(line) + "\n" for line in (header, step)))
    tapped = ddp_in(directory, "walk", "replay", "press-the-second", "--device", "runner-fake", env=host)
    assert tapped.returncode == 1 and "nothing says which one" in tapped.stdout and app.runner == [], tapped.stdout
    # Walked on a third one that stood apart, with one here: not the same. Inside the first (a button's text), it is.
    # A swipe from a point never meant the element under it, and a name that ends in a number of its own is plain.
    save = {"key": "save [3]", "id": "save", "label": "Save", "frame": [10, 20, 200, 80]}
    own_number = {"key": "Delete", "id": None, "label": "Delete", "frame": [0, 300, 100, 50]}
    for command, place, code in (
            ("tap", {"given": "save [3]", "at": [110, 60], "seen": save, "inside_first": False}, 1),
            ("tap", {"given": "save [3]", "at": [110, 60], "seen": save, "inside_first": True}, 0),
            ("swipe", {"given": "50,325", "at": [50, 325], "seen": own_number}, 0)):
        ends = [place, {"given": "50,100", "at": [50, 100], "seen": own_number}] if command == "swipe" else [place]
        second_walk.write_text("".join(json.dumps(line) + "\n" for line in (header, {**step, "command": command, "places": ends})))
        there = ddp_in(directory, "walk", "replay", "press-the-second", "--device", "runner-fake", env=host)
        assert there.returncode == code, str(place) + there.stdout + there.stderr
    app.runner = []
    # A scroll in the first of two with one name, given by its ref, replays in the same one. The walk notes that the
    # name was shared.
    first_ref = re.search(r'(@e\d+) Button "Delete" \[0,300 100x50\]', rows).group(1)
    assert ddp_in(directory, "walk", "start", "Scroll in one", "--device", "runner-fake", env=host).returncode == 0
    ddp_in(directory, "scroll", "down", "--in", first_ref, "--device", "runner-fake", env=host)
    ddp_in(directory, "tap", first_ref, "--device", "runner-fake", env=host)
    ddp_in(directory, "walk", "expect", "Delete [2]", "--device", "runner-fake", env=host)
    assert ddp_in(directory, "walk", "end", "pass", env=host).returncode == 0
    walked, app.runner = app.runner, []
    scrolled = ddp_in(directory, "walk", "replay", "scroll-in-one", "--device", "runner-fake", env=host)
    assert scrolled.returncode == 0 and app.runner == walked and len(walked) == 2, scrolled.stdout + scrolled.stderr + str(app.runner)
    noted = [json.loads(line) for line in Path(directory, ".ddp", "walks", "scroll-in-one.jsonl").read_text().splitlines()]
    assert noted[2]["places"][0]["first_of_several"] is True, noted[2]
    # One of the two gone: the expected second one is not on screen.
    only_expect = Path(directory, ".ddp", "walks", "scroll-in-one.jsonl")
    only_expect.write_text("".join(json.dumps(line) + "\n" for line in (noted[0], {**noted[3], "given": "Delete [3]", "seen": {**noted[3]["seen"], "key": "Delete [3]"}})))
    too_few = ddp_in(directory, "walk", "replay", "scroll-in-one", "--device", "runner-fake", env=host)
    assert too_few.returncode == 1 and "fewer than 3 on screen" in too_few.stdout, too_few.stdout + too_few.stderr
    app.runner, app.scrolled = [], False
    # Only the library says whether a switch is on: a walk with a toggle is refused without it, before any step.
    no_switch = ddp_in(directory, "walk", "replay", "switch-it-on", "--device", "runner-fake", env=host)
    assert no_switch.returncode == 1 and "switch-it-on has a toggle" in no_switch.stderr and app.runner == [], no_switch.stdout + no_switch.stderr
    app.runner = [("input.tap", {"x": 50, "y": 425})] * 2
    # A label two elements share names neither: no guess, the refs to pick from.
    either = ddp_in(directory, "tap", "Delete", "--device", "runner-fake", env=host)
    assert either.returncode == 1 and re.search(r"'Delete' names 2 elements: @e\d+ Button \"Delete\" \[0,300 100x50\], "
                                                r"@e\d+ Button \"Delete\" \[0,400 100x50\]", either.stderr) and \
        "next: act on one by its ref" in either.stderr and len(app.runner) == 2, either.stderr
    rows_json = json.loads(ddp_in(directory, "tree", "--device", "runner-fake", "--json", env=host).stdout)["elements"]
    assert [e.get("parent") for e in rows_json if e.get("label") == "Delete"] == ["save", "save"], rows_json
    app.rows = False
    # Under a menu of the app: listed, marked, and a touch on it refused, since it would land on the menu.
    app.menu, sent = True, len(app.runner)
    covered = ddp_in(directory, "tree", "--device", "runner-fake", env=host)
    assert re.search(r'@e\d+ Button "Save" #save \[10,20 200x80\] tap covered\n', covered.stdout), covered.stdout + covered.stderr
    under = ddp_in(directory, "tap", "Save", "--device", "runner-fake", env=host)
    assert under.returncode == 1 and "'Save' is under another window of the app at [0,0 300x300] (a menu, a dialog or a sheet)" in under.stderr \
        and "close it: ddp back --device runner-fake" in under.stderr and not [m for m, _ in app.runner[sent:] if m.startswith("input.tap")], under.stderr
    app.menu = False
    # A menu that takes every touch: Android lists it alone, the app's window under it still shows.
    app.windows, app.saved = True, False
    opened = ddp_in(directory, "long-press", "Save", "--device", "runner-fake", env=host)
    assert re.search(r'; window "Pop-Up Window" opened over "Fake", which takes no touches while it is open; new: @e\d+ "Rename"; no checks', opened.stdout), opened.stdout + opened.stderr
    menu_tree = ddp_in(directory, "tree", "--device", "runner-fake", env=host)
    assert menu_tree.stdout.endswith('1 elements on runner-fake; "Pop-Up Window" is open over "Fake" (its 2 elements take no touches); no checks (no SDK)\n'), menu_tree.stdout + menu_tree.stderr
    under_menu = ddp_in(directory, "tap", "Save", "--device", "runner-fake", env=host)
    assert under_menu.returncode == 1 and "'Save' is in \"Fake\" under \"Pop-Up Window\", which takes every touch while it is open" in under_menu.stderr, under_menu.stderr
    closed = ddp_in(directory, "tap", "Rename", "--device", "runner-fake", env=host)
    assert re.search(r'; window "Pop-Up Window" closed; new: @e\d+ "Saved"; no checks', closed.stdout), closed.stdout + closed.stderr
    app.windows, app.saved = False, False
    # An id that shows up later is the same element, not one gone and one new.
    app.saved, app.late_id = False, True
    renamed = ddp_in(directory, "tap", "Save", "--device", "runner-fake", env=host)
    assert re.search(r'in \d+ms; new: @e\d+ "Saved"; no checks', renamed.stdout), renamed.stdout + renamed.stderr
    app.saved, app.late_id = False, False
    # wait and find on the accessibility tree.
    app.saved = True
    waited = ddp_in(directory, "wait", "text", "saved", "--device", "runner-fake", env=host)
    assert waited.returncode == 0 and re.fullmatch(r'@e\d+ TextView "Saved" \[10,120 100x30\] on screen after \d+ms; no checks \(no SDK\)\n',
                                                   waited.stdout), waited.stdout + waited.stderr
    found = ddp_in(directory, "find", "id", "save", "--device", "runner-fake", env=host)
    assert re.fullmatch(r'@e\d+ Button "Save" #save \[10,20 200x80\] tap\n1 of 3 elements on runner-fake; no checks \(no SDK\)\n',
                        found.stdout), found.stdout + found.stderr
    by_role = ddp_in(directory, "find", "role", "button", "--device", "runner-fake", env=host)
    assert by_role.stdout == found.stdout, by_role.stdout + by_role.stderr
    shot = ddp_in(directory, "screenshot", Path(directory, "s.png"), "--device", "runner-fake", env=host)
    assert shot.stdout.endswith("s.png: the screen of runner-fake\n") and Path(directory, "s.png").read_bytes() == b"PNG bytes", \
        shot.stdout + shot.stderr
    # One element cut from the screen: pixel x,y of this screen is (x, y, 7), so the cut shows where it came from.
    raw = b"".join(b"\x00" + b"".join(bytes([x, y, 7]) for x in range(240)) for y in range(160))
    chunk = lambda kind, body: struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    Path(directory, "screen.png").write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 240, 160, 8, 2, 0, 0, 0))
                                             + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))
    cut = ddp_in(directory, "screenshot", Path(directory, "save.png"), "--of", "Save", "--device", "runner-fake", env=host)
    assert cut.stdout.endswith("save.png: Save on runner-fake, 200x80 pixels at 10,20\n"), cut.stdout + cut.stderr
    written = Path(directory, "save.png").read_bytes()
    assert struct.unpack(">II", written[16:24]) == (200, 80), written[:32]
    first = zlib.decompress(written[written.index(b"IDAT") + 4:written.index(b"IEND") - 8])
    assert first[1:4] == bytes([10, 20, 7]) and first[1 + 199 * 4:1 + 199 * 4 + 3] == bytes([209, 20, 7]), first[:8]
    Path(directory, "screen.png").unlink()
    late = ddp_in(directory, "wait", "id", "nope", "--timeout", "300ms", "--device", "runner-fake", env=host)
    assert late.returncode == 1 and "timed out after 300ms waiting for id nope" in late.stderr, late.stderr
    # Off screen: not in tree, and an element that scrolls out of view moved, it did not go.
    app.saved, app.scrolls = False, True
    listed = ddp_in(directory, "tree", "--device", "runner-fake", env=host).stdout
    assert "Below" not in listed and "2 elements on runner-fake" in listed, listed
    below = ddp_in(directory, "tap", "Below", "--device", "runner-fake", env=host)
    assert below.returncode == 1 and "'Below' is off screen at [0,900 50x10]: scroll it into view first" in below.stderr and \
        "next: ddp scroll down --to 'Below' --device runner-fake" in below.stderr, below.stderr
    scrolled = ddp_in(directory, "tap", "Save", "--device", "runner-fake", env=host)
    assert re.search(r'new: @e\d+ "Saved"; 1 moved; no checks', scrolled.stdout), scrolled.stdout + scrolled.stderr
    # scroll: slow, held still before letting go; --to scrolls until the element is on screen, and stops at the end.
    app.runner = []
    down = ddp_in(directory, "scroll", "down", "--device", "runner-fake", env=host)
    assert re.fullmatch(r'scroll down on runner-fake in \d+ms; 1 moved; no checks \(no SDK\)\n', down.stdout), down.stdout + down.stderr
    assert app.runner == [("input.drag", {"from": {"x": 195, "y": 590.8}, "to": {"x": 195, "y": 253.2}, "ms": 500, "hold": 0, "still": 100})], app.runner
    app.scrolled = False
    to = ddp_in(directory, "scroll", "down", "--to", "below", "--device", "runner-fake", env=host)
    assert re.fullmatch(r'scroll down --to below on runner-fake: @e\d+ TextView "Below" \[0,600 50x10\] on screen after 1 scroll in \d+ms; '
                        r'no checks \(no SDK\)\n', to.stdout), to.stdout + to.stderr
    end = ddp_in(directory, "scroll", "down", "--to", "Nowhere", "--device", "runner-fake", env=host)
    assert end.returncode == 1 and "no 'Nowhere' after 1 scroll down: the last one moved nothing" in end.stderr and \
        "next: ddp scroll up --to 'Nowhere'" in end.stderr, end.stderr
    app.scrolls, app.saved, app.scrolled = False, False, False
    # The state the platform gives: checked, and a tap that turns it on is a change.
    app.toggles = True
    assert re.search(r'@e\d+ Switch "Wi-Fi" \[0,500 100x40\] tap unchecked\n', ddp_in(directory, "tree", "--device", "runner-fake", env=host).stdout)
    toggled = ddp_in(directory, "tap", "Wi-Fi", "--device", "runner-fake", env=host)
    assert re.search(r'changed: @e\d+ "Wi-Fi" checked; no checks', toggled.stdout), toggled.stdout + toggled.stderr
    app.toggles = app.wifi = False
    # wait --gone; type --clear empties the field the platform's way; keys only the runner presses.
    gone = ddp_in(directory, "wait", "text", "Saved", "--gone", "--device", "runner-fake", env=host)
    assert re.fullmatch(r'no text "Saved" on screen after \d+ms; no checks \(no SDK\)\n', gone.stdout), gone.stdout + gone.stderr
    app.saved = True
    stays = ddp_in(directory, "wait", "text", "Saved", "--gone", "--timeout", "300ms", "--device", "runner-fake", env=host)
    assert stays.returncode == 1 and "waiting for text Saved to go" in stays.stderr, stays.stderr
    app.saved, app.runner = False, []
    cleared = ddp_in(directory, "type", "Ana", "--into", "Save", "--clear", "--device", "runner-fake", env=host)
    assert re.search(r"typed 3 characters into Save after emptying it on runner-fake", cleared.stdout) and \
        [m for m, _ in app.runner][-2:] == ["input.tap", "input.clear"], cleared.stdout + cleared.stderr + str(app.runner)
    assert "pressed Home on runner-fake" in ddp_in(directory, "press", "Home", "--device", "runner-fake", env=host).stdout
    # Another app over the session's app (a permission dialog, the launcher) is named.
    front = Path(directory, ".ddp", "sessions", "front")
    front.mkdir(parents=True)
    (front / "session.json").write_text(json.dumps({"mode": "device", "platform": "android", "device": "runner-fake", "app": "other"}))
    over = ddp_in(directory, "tree", "--session", "front", env=host)
    # The device came from the session: the line does not name it.
    assert over.stdout.endswith("3 elements; in front: fake, not other; no checks (no SDK)\n"), over.stdout + over.stderr
    # A key has no target: with another app in front (a USB install dialog) it would go to that app, so it is refused.
    app.typed = ""
    keyed = ddp_in(directory, "back", "--session", "front", env=host)
    assert keyed.returncode == 1 and "fake is in front, not other: Back would go to it" in keyed.stderr and app.typed == "", keyed.stdout + keyed.stderr + app.typed
    backed = ddp_in(directory, "back", "--device", "runner-fake", env=host)
    assert re.match(r"back on runner-fake in \d+ms; ", backed.stdout) and app.typed == "<Back>", backed.stdout + backed.stderr + app.typed
    # launch says when another app's activity is resumed over the app it started.
    launched = ddp_in(directory, "launch", "runner-fake", "--app", "other", "--platform", "android", "--session", "launched", env=host)
    assert launched.stdout.startswith("launched other on android runner-fake; in front: com.android.permissioncontroller, not other\n"), launched.stdout + launched.stderr
    # background without --app takes the session's app: with another in front it would leave the wrong one there.
    homes = adb_log.read_text().count("KEYCODE_HOME")
    away = ddp_in(directory, "background", "--session", "front", "--for", "10ms", env=host)
    assert away.returncode == 1 and "com.android.permissioncontroller is in front, not other (this folder's session)" in away.stderr \
        and "--app com.android.permissioncontroller, or --app other" in away.stderr \
        and adb_log.read_text().count("KEYCODE_HOME") == homes, away.stdout + away.stderr
    named = ddp_in(directory, "background", "--session", "front", "--app", "other", "--for", "10ms", env=host)
    assert named.stdout.startswith("other was in the background for 10ms and is back"), named.stdout + named.stderr
    listed = ddp_in(directory, "devices", env=host)
    # A device a session names also says what it draws with, so an emulator that fell back to software shows.
    assert "android runner-fake: device; draws with Google SwiftShader (software, not the graphics card); session " in listed.stdout \
        and "session front: other (without the library)" in listed.stdout, listed.stdout + listed.stderr
    assert '"renderer": "Google SwiftShader"' in ddp_in(directory, "devices", "--json", env=host).stdout
    # An emulator ddp up made whose process is gone: the command that fails on it says the emulator died and how to
    # bring it back, devices lists it as died, doctor stops at it, and down clears it.
    dead = Path(directory, ".ddp", "sessions", "dead")
    dead.mkdir(parents=True)
    (dead / "emulator-5998.log").write_text("INFO | boot completed\nX Error of failed request:  GLXBadContextTag\nERROR | the last thing it said\n")
    (dead / "devices.json").write_text(json.dumps([{"platform": "android", "device": "emulator-5998", "name": "ddp_base",
                                                    "pid": 4194000, "log": str(dead / "emulator-5998.log"), "gpu": "host"}]))
    (dead / "session.json").write_text(json.dumps({"platform": "android", "app": "fake", "device": "emulator-5998", "port": 1}))
    died = ddp_in(directory, "tap", "button", "--session", "dead", env=host)
    assert died.returncode == 1 and "emulator-5998 died: the emulator's process (pid 4194000) is gone. Its OpenGL" in died.stderr \
        and "draw through it. The emulator's last lines:" in died.stderr \
        and "ERROR | the last thing it said" in died.stderr \
        and "is gone. Its OpenGL context on the graphics card was lost (--gpu host); --gpu vulkan does not draw through it." in died.stderr \
        and "next: ddp down emulator-5998, then ddp up --platform android --gpu vulkan" in died.stderr, died.stderr
    assert '"code": "emulator_died"' in ddp_in(directory, "tap", "button", "--session", "dead", "--json", env=host).stdout
    # One whose watchdog said a thread hung (a host short of memory, 2026-12-08): the host's memory as /proc gives it.
    starved = Path(directory, ".ddp", "sessions", "starved")
    starved.mkdir(parents=True)
    (starved / "emulator-5996.log").write_text("ERROR | detected a hanging thread 'QEMU2 CPU0 thread'. No response for 15506 ms\n")
    (starved / "devices.json").write_text(json.dumps([{"platform": "android", "device": "emulator-5996", "name": "ddp_base",
                                                       "pid": 4194001, "log": str(starved / "emulator-5996.log"), "gpu": "vulkan"}]))
    (starved / "session.json").write_text(json.dumps({"platform": "android", "app": "fake", "device": "emulator-5996", "port": 1}))
    starved_tap = ddp_in(directory, "tap", "button", "--session", "starved", env=host)
    if Path("/proc/meminfo").exists():
        assert re.search(r"is gone\. Its log says 'detected a hanging thread'; this host now: \d+\.\d GB of memory available", starved_tap.stderr), starved_tap.stderr
    assert "OpenGL" not in starved_tap.stderr and "next: ddp down emulator-5996" in starved_tap.stderr, starved_tap.stderr
    assert ddp_in(directory, "down", "--session", "starved", env=host).returncode == 0
    assert "android emulator-5998: died, its process is gone (ddp down emulator-5998 clears it); ddp up made it" in \
        ddp_in(directory, "devices", "--session", "dead", env=host).stdout
    dead_doctor = ddp_in(directory, "doctor", "emulator-5998", "--app", "fake", "--platform", "android", "--session", "dead", env=host)
    assert "FAIL emulator-5998 died" in dead_doctor.stdout, dead_doctor.stdout + dead_doctor.stderr
    assert ddp_in(directory, "down", "--session", "dead", env=host).stdout == "down android emulator-5998\n"
    assert json.loads((dead / "devices.json").read_text()) == []
    # The emulators up made are also kept in the home folder, so devices says the same from any folder: one that died
    # names the folder to run down in; an entry on a port adb lists whose process is gone is not taken for ddp's.
    anywhere_home = Path(directory, "anywhere-home")
    made = anywhere_home / ".ddp" / "emulators"
    made.mkdir(parents=True)
    (made / "emulator-5996.json").write_text(json.dumps({"platform": "android", "device": "emulator-5996", "pid": 4194001,
                                                         "folder": "/work/app", "session": "gate"}))
    (made / "runner-fake.json").write_text(json.dumps({"platform": "android", "device": "runner-fake", "pid": 4194002}))
    other_folder = Path(directory, "other-folder")
    other_folder.mkdir()
    anywhere = ddp_in(other_folder, "devices", env={**host, "HOME": str(anywhere_home)})
    assert "android emulator-5996: died, its process is gone (ddp down emulator-5996 --session gate in /work/app clears it); ddp up made it" \
        in anywhere.stdout and "android runner-fake: device" in anywhere.stdout \
        and "runner-fake: device; ddp up made it" not in anywhere.stdout, anywhere.stdout + anywhere.stderr
    # One test run split over two devices: ddp lists the tests on the first, splits them by the time each took last
    # (by count, whole classes, when it knows none), names each device its share in a file, and joins the counts; a
    # failing test says which device ran it. Each test's time is kept in the home folder for the next split.
    shard_adb = Path(directory, "shards", "adb")
    shard_adb.parent.mkdir()
    shard_log = Path(directory, "shards.log")
    shard_home = Path(directory, "shard-home")
    shard_home.mkdir()
    block = lambda test, code, extra="": (f"echo 'INSTRUMENTATION_STATUS: class=fake.Suite'; echo 'INSTRUMENTATION_STATUS: test={test}'; "
                                          f"echo 'INSTRUMENTATION_STATUS_CODE: 1'; echo 'INSTRUMENTATION_STATUS: class=fake.Suite'; "
                                          f"echo 'INSTRUMENTATION_STATUS: test={test}'; {extra}echo 'INSTRUMENTATION_STATUS_CODE: {code}'; ")
    shard_adb.write_text("#!/bin/sh\n"
                         f"echo \"$*\" >> {shard_log}\n"
                         "run() { while read -r t; do c=${t%%#*}; n=${t#*#}; for code in 1 end; do\n"
                         "  echo \"INSTRUMENTATION_STATUS: class=$c\"; echo \"INSTRUMENTATION_STATUS: test=$n\"\n"
                         "  if [ $code = 1 ]; then echo 'INSTRUMENTATION_STATUS_CODE: 1'\n"
                         "  elif [ $n = four ]; then echo 'INSTRUMENTATION_STATUS: stack=java.lang.AssertionError: boom'; echo 'INSTRUMENTATION_STATUS_CODE: -2'\n"
                         "  else echo 'INSTRUMENTATION_STATUS_CODE: 0'; fi; done; done; echo 'INSTRUMENTATION_CODE: -1'; }\n"
                         "case \"$*\" in\n"
                         "*'-s shard-none'*) ;;\n"
                         "*'pm list instrumentation'*) echo 'instrumentation:fake.test/androidx.test.runner.AndroidJUnitRunner (target=fake)';;\n"
                         "*' push '*) cp \"$4\" " + str(Path(directory, "pushed-")) + "$2;;\n"
                         "*'-e log true'*) printf 'fake.A#one\\nfake.A#two\\nfake.B#three\\nfake.B#four\\n' | run;;\n"
                         "*'-s shard-mute shell am instrument'*) echo 'INSTRUMENTATION_CODE: -1';;\n"
                         "*'am instrument'*) run < " + str(Path(directory, "pushed-")) + "$2;;\n"
                         "*' get-state'*) echo device;;\n"
                         "esac\n")
    shard_adb.chmod(0o755)
    shards = {"PATH": f"{shard_adb.parent}:{os.environ['PATH']}", "HOME": str(shard_home)}
    split = ddp_in(directory, "test", "--on", "shard-a,shard-b", "--app", "fake", "--no-focus-check", env=shards)
    assert split.returncode == 1 and "FAIL fake.B#four on shard-b: java.lang.AssertionError: boom\n" in split.stdout and re.search(
        r"fake\.test/androidx\.test\.runner\.AndroidJUnitRunner on 2 devices in [\d.]+s: 3 passed, 1 failed, 0 skipped "
        r"\(shard-a: 2 passed, 0 failed, 0 skipped in [\d.]+s; shard-b: 1 passed, 1 failed, 0 skipped in [\d.]+s\)\n", split.stdout) \
        and re.search(r"phases: listing [\d.]+s, runner start", split.stdout), split.stdout + split.stderr
    assert Path(directory, "pushed-shard-a").read_text() == "fake.A#one\nfake.A#two\n" \
        and Path(directory, "pushed-shard-b").read_text() == "fake.B#three\nfake.B#four\n", shard_log.read_text()
    asked = shard_log.read_text()
    assert "numShards" not in asked and "-s shard-a shell am instrument -w -r -e testFile /data/local/tmp/ddp-tests.txt fake.test/" in asked \
        and "-s shard-b shell am instrument -w -r -e testFile /data/local/tmp/ddp-tests.txt fake.test/" in asked, asked
    times_file = Path(shard_home, ".ddp", "test-times", "fake.json")
    assert set(json.loads(times_file.read_text())) == {"fake.A#one", "fake.A#two", "fake.B#three", "fake.B#four"}, times_file.read_text()
    # Each run leaves one line next to the times: per device its seconds, counts and chunks from the queue, and the gap.
    runs_line = json.loads(Path(shard_home, ".ddp", "test-times", "fake.runs.jsonl").read_text().splitlines()[-1])
    assert [(d["device"], d["passed"], d["failed"], d["restarts"]) for d in runs_line["devices"]] == [("shard-a", 2, 0, 0), ("shard-b", 1, 1, 0)] \
        and runs_line["gap"] >= 0 and runs_line["ddp"] and "from_tail" in runs_line["devices"][0] and runs_line["listing"] is not None, runs_line
    # With times known, the longest class goes first, to the first device.
    times_file.write_text(json.dumps({"fake.A#one": 1, "fake.A#two": 1, "fake.B#three": 100, "fake.B#four": 1}))
    shard_log.write_text("")
    split_json = json.loads(ddp_in(directory, "test", "--on", "shard-a,shard-b", "--app", "fake", "--no-focus-check", "--json",
                                   "--env", "listener=fake.Reset", "--env", "notClass=fake.C", env=shards).stdout)
    listing = next(line for line in shard_log.read_text().splitlines() if "-e log true" in line)
    assert "listener" not in listing and "-e 'notClass' 'fake.C'" in listing, listing
    assert split_json["passed"] == 3 and split_json["failed"] == [{"test": "fake.B#four", "message": "java.lang.AssertionError: boom",
                                                                    "evidence": str(Path(".ddp", "test-failures", "shard-a", "fake.B#four.txt")), "device": "shard-a"}] \
        and [d["device"] for d in split_json["devices"]] == ["shard-a", "shard-b"] and "listing" in split_json["phases"], split_json
    assert Path(directory, "pushed-shard-a").read_text() == "fake.B#three\nfake.B#four\n", Path(directory, "pushed-shard-a").read_text()
    # One device that ran none of its share is no pass, though the other's passed.
    times_file.write_text(json.dumps({"fake.A#one": 1, "fake.A#two": 1, "fake.B#three": 1, "fake.B#four": 1}))
    mute = ddp_in(directory, "test", "--on", "shard-a,shard-mute", "--app", "fake", "--no-focus-check", env=shards)
    assert mute.returncode == 1 and "STOPPED on shard-mute: 2 of the tests named to the runner did not run" in mute.stdout \
        and "shard-mute: 0 passed, 0 failed, 0 skipped" in mute.stdout, mute.stdout + mute.stderr
    # A device without the tests stops the run before any test starts on the others.
    shard_log.write_text("")
    missing = ddp_in(directory, "test", "--on", "shard-a,shard-none", "--app", "fake", env=shards)
    assert missing.returncode == 1 and "fake has no instrumentation on shard-none" in missing.stderr and "am instrument" not in shard_log.read_text(), \
        missing.stderr + shard_log.read_text()
    one_device = ddp_in(directory, "test", "--on", "shard-a", "--app", "fake", env=shards)
    assert one_device.returncode == 1 and "--on takes two or more devices" in one_device.stderr, one_device.stderr
    # The version as a subcommand, for a runner that passes subcommands only.
    said = ddp_in(directory, "version").stdout
    assert re.fullmatch(r"ddp \d+\.\d+\.\d+(-[\w.]+)? \(protocol 2, Android runner \d+\)\n", said) and \
        said.split()[1] == ddp_in(directory, "--version").stdout.split()[1], said
    assert set(json.loads(ddp_in(directory, "version", "--json").stdout)) == {"version", "protocol", "runner"}
    # Every refused up writes ~/.ddp/up-refused.log: a home of its own keeps the machine's log for real refusals.
    up_home = {"HOME": str(Path(directory, "up-home"))}
    # --port: an even emulator console port, refused before anything boots when it is odd, out of range or taken.
    assert json.loads(ddp_in(directory, "up", "--platform", "android", "--port", "5555", "--json", env=up_home).stdout)["code"] == "bad_value"
    assert json.loads(ddp_in(directory, "up", "--platform", "android", "--port", "5700", "--json", env=up_home).stdout)["code"] == "bad_value"
    import socket
    with socket.socket() as taken:
        taken.bind(("127.0.0.1", 5681))
        taken_up = ddp_in(directory, "up", "--platform", "android", "--port", "5680", "--json", env=up_home)
        refused = json.loads(taken_up.stdout)
        # A refusal is never success-shaped: an error, no device, and a non-zero exit (mb-c8asp).
        assert taken_up.returncode == 1 and "device" not in refused, taken_up.stdout
        assert refused["code"] == "port_taken" and "5681" in refused["error"], refused
    # mb-c8asp, mb-9jo1z: a kept port and an unknown --base are refused before anything boots or an AVD is made,
    # and every refusal leaves a dated line in ~/.ddp/up-refused.log. Fakes only: an emulator or avdmanager that
    # would boot or make something leaves a mark instead.
    refuse_home = Path(directory, "refuse-home")
    (refuse_home / ".ddp").mkdir(parents=True)
    (refuse_home / ".ddp" / "kept-ports").write_text("# the owner's own\n5556\n")
    refuse_sdk = Path(directory, "refuse-sdk")
    marks = Path(directory, "refuse-marks")
    for tool, listed in (("emulator/emulator", "Pixel_Real"), ("cmdline-tools/latest/bin/avdmanager", "")):
        script = refuse_sdk / tool
        script.parent.mkdir(parents=True, exist_ok=True)
        script.write_text(f'#!/bin/sh\nif [ "$1" = "-list-avds" ]; then echo {listed}; exit 0; fi\necho "$0 $*" >> {marks}\n')
        script.chmod(0o755)
    refuse_adb = Path(directory, "refuse-bin", "adb")
    refuse_adb.parent.mkdir()
    refuse_adb.write_text("#!/bin/sh\necho 'List of devices attached'\n")
    refuse_adb.chmod(0o755)
    refusing = {"HOME": str(refuse_home), "ANDROID_HOME": str(refuse_sdk), "ANDROID_SDK_ROOT": str(refuse_sdk),
                "PATH": f"{refuse_adb.parent}:{os.environ['PATH']}", "DDP_OWNER": "nightly"}
    kept = ddp_in(directory, "up", "--platform", "android", "--port", "5556", "--json", env=refusing)
    assert kept.returncode == 1 and json.loads(kept.stdout)["code"] == "port_kept", kept.stdout + kept.stderr
    unknown = ddp_in(directory, "up", "--platform", "android", "--base", "nosuchavd", "--json", env=refusing)
    assert unknown.returncode == 1 and json.loads(unknown.stdout)["code"] == "unknown_base", unknown.stdout + unknown.stderr
    assert "no AVD named nosuchavd" in unknown.stdout and not marks.exists(), marks.read_text() if marks.exists() else ""
    refusals = (refuse_home / ".ddp" / "up-refused.log").read_text().splitlines()
    assert len(refusals) == 2 and all(re.match(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ owner=nightly platform=android ", line)
                                      for line in refusals), refusals
    assert "port=5556 base=- code=port_kept port 5556 is kept" in refusals[0], refusals
    assert "port=- base=nosuchavd code=unknown_base no AVD named nosuchavd" in refusals[1], refusals
    # --background answers with the serial at once; --join gives the up's own answer and code when it ends.
    started = ddp_in(directory, "up", "--platform", "android", "--base", "nosuchavd", "--background", "--json", env=refusing)
    assert started.returncode == 0 and json.loads(started.stdout) == {"platform": "android", "device": "emulator-5560", "background": True,
                                                                       "join": "ddp up --join emulator-5560"}, started.stdout + started.stderr
    joined = ddp_in(directory, "up", "--join", "emulator-5560", env=refusing)
    assert joined.returncode == 1 and json.loads(joined.stdout)["code"] == "unknown_base", joined.stdout + joined.stderr
    assert not (refuse_home / ".ddp" / "up-background" / "emulator-5560.json").exists()
    assert "port=5560 base=nosuchavd code=unknown_base" in (refuse_home / ".ddp" / "up-refused.log").read_text()
    never = ddp_in(directory, "up", "--join", "emulator-5562", env=refusing)
    assert never.returncode == 1 and "no background up of emulator-5562" in never.stderr, never.stderr
    ios_background = ddp_in(directory, "up", "--platform", "ios", "--background", env=up_home)
    assert ios_background.returncode == 1 and "--background is for the Android emulator" in ios_background.stderr, ios_background.stderr
    # --image: a base on another level is refused, and ddp_base is made only from an image of the level asked for.
    real_avd = refuse_home / ".android" / "avd" / "Pixel_Real.avd"
    real_avd.mkdir(parents=True)
    (real_avd / "config.ini").write_text("image.sysdir.1=system-images/android-36/google_apis/x86_64/\n")
    other_level = ddp_in(directory, "up", "--platform", "android", "--base", "Pixel_Real", "--image", "35", "--json", env=refusing)
    assert other_level.returncode == 1 and json.loads(other_level.stdout)["code"] == "base_image", other_level.stdout + other_level.stderr
    assert "Pixel_Real is on android-36, not android-35" in other_level.stdout and not marks.exists(), other_level.stdout
    (refuse_sdk / "system-images" / "android-36" / "google_apis" / "x86_64").mkdir(parents=True)
    no_level = ddp_in(directory, "up", "--platform", "android", "--image", "35", "--json", env=refusing)
    assert no_level.returncode == 1 and json.loads(no_level.stdout)["code"] == "no_image", no_level.stdout + no_level.stderr
    assert "system image of android-35 installed" in no_level.stdout and not marks.exists(), no_level.stdout
    # mb-g0ub3: an emulator that crashed (ended by a signal) before the boot is started once more, said on stderr;
    # one that exited with a code is not. And no snapshot is made while an emulator of the base runs: the emulator
    # refuses the writable boot that saves one. Fakes only: the emulator is a script, adb answers from a pid file.
    crash = Path(directory, "crash")
    crash_sdk = crash / "sdk"
    for folder in ("emulator", "platform-tools", "home/.ddp", "run", "tmp/android-me"):
        (crash / folder if folder in ("home/.ddp", "run", "tmp/android-me") else crash_sdk / folder).mkdir(parents=True, exist_ok=True)
    fake_emulator = crash_sdk / "emulator" / "emulator"
    fake_emulator.write_text(f"""#!/bin/bash
if [ "$1" = "-list-avds" ]; then echo ddp_base; exit 0; fi
echo "$*" >> {crash}/starts
if [ -e {crash}/die-with ]; then how=$(cat {crash}/die-with); rm {crash}/die-with
  exec 3> {crash}/tmp/android-me/overlay-$$.qcow2; sleep 1.5
  if [ "$how" = signal ]; then kill -SEGV $$; else exit 3; fi
fi
echo $$ > {crash}/alive
while true; do sleep 1; done
""")
    fake_emulator.chmod(0o755)
    crash_adb = crash_sdk / "platform-tools" / "adb"
    crash_adb.write_text(f"""#!/bin/bash
alive() {{ [ -s {crash}/alive ] && kill -0 "$(cat {crash}/alive)" 2>/dev/null; }}
case "$*" in
  *"getprop sys.boot_completed"*) alive && echo 1 ;;
  *"emu kill"*) alive && kill "$(cat {crash}/alive)" ;;
  devices*) echo "List of devices attached" ;;
esac
exit 0
""")
    crash_adb.chmod(0o755)
    crashing = {"HOME": str(crash / "home"), "ANDROID_HOME": str(crash_sdk), "ANDROID_SDK_ROOT": str(crash_sdk),
                "PATH": f"{crash_adb.parent}:{os.environ['PATH']}", "TMPDIR": str(crash / "tmp"), "USER": "me"}
    crash_run = str(crash / "run")

    def stop_fake_emulator():
        alive = crash / "alive"
        if alive.exists() and alive.read_text().strip():
            try:
                os.kill(int(alive.read_text()), signal.SIGTERM)
            except ProcessLookupError:
                pass
            alive.write_text("")

    (crash / "die-with").write_text("signal")
    retried = ddp_in(crash_run, "up", "--platform", "android", "--min-free", "0", "--full", "--json", env=crashing)
    stop_fake_emulator()
    assert retried.returncode == 0 and json.loads(retried.stdout).get("boot_retried") is True, retried.stdout + retried.stderr
    assert "ended by a signal before emulator-5560 booted, so it is started once more" in retried.stderr, retried.stderr
    assert (crash / "run" / ".ddp" / "emulator-5560.died.log").exists() and len((crash / "starts").read_text().splitlines()) == 2
    # mb-6zgn3: the overlay the crashed one held in the temp folder goes with it.
    assert not list((crash / "tmp" / "android-me").iterdir()), list((crash / "tmp" / "android-me").iterdir())
    # Up again with no down in between: the dead emulator's entry goes, so nothing says the new one died.
    again = ddp_in(crash_run, "up", "--platform", "android", "--min-free", "0", "--full", "--json", env=crashing)
    mine = json.loads((crash / "run" / ".ddp" / "devices.json").read_text())
    assert again.returncode == 0 and [device["device"] for device in mine] == ["emulator-5560"] and "boot_retried" not in mine[0], \
        again.stdout + again.stderr + str(mine)
    stop_fake_emulator()
    down = ddp_in(crash_run, "down", "emulator-5560", env=crashing)
    assert down.returncode == 0 and json.loads((crash / "run" / ".ddp" / "devices.json").read_text()) == [], down.stdout + down.stderr
    # --background from a batch (as from ddp mcp) runs that up again, not the whole batch.
    (crash / "starts").write_text("")
    batched = ddp_in(crash_run, "batch", "up --platform android --min-free 0 --full --background --json", env=crashing)
    assert batched.returncode == 0 and '"background": true' in batched.stdout, batched.stdout + batched.stderr
    answer = ddp_in(crash_run, "up", "--join", "emulator-5560", env=crashing)
    stop_fake_emulator()
    assert answer.returncode == 0 and json.loads(answer.stdout)["device"] == "emulator-5560", answer.stdout + answer.stderr
    assert len((crash / "starts").read_text().splitlines()) == 1, (crash / "starts").read_text()
    ddp_in(crash_run, "down", "emulator-5560", env=crashing)
    # One that was killed before it could answer is said at once, not after 20 minutes.
    held = crash / "home" / ".ddp" / "up-background"
    (held / "emulator-5570.json").write_text(json.dumps({"port": 5570, "started": 0, "pid": 2 ** 22 + 1}))
    killed = ddp_in(crash_run, "up", "--join", "emulator-5570", env=crashing)
    assert killed.returncode == 1 and "ended without an answer" in killed.stderr and not list(held.iterdir()), killed.stdout + killed.stderr
    (crash / "starts").write_text("")
    (crash / "die-with").write_text("exit")
    exited = ddp_in(crash_run, "up", "--platform", "android", "--min-free", "0", "--full", "--json", env=crashing)
    assert exited.returncode == 1 and json.loads(exited.stdout)["code"] == "emulator_died", exited.stdout + exited.stderr
    assert "exit 3" in exited.stdout and "started once more" not in exited.stderr, exited.stdout + exited.stderr
    assert len((crash / "starts").read_text().splitlines()) == 1
    assert not list((crash / "tmp" / "android-me").iterdir()), list((crash / "tmp" / "android-me").iterdir())
    # Another emulator of ddp_base runs (read-only, as a gate's first one): --gpu vulkan has no snapshot to load,
    # and ddp boots cold at once instead of a writable boot the emulator would turn down.
    other = subprocess.Popen([str(fake_emulator), "-avd", "ddp_base", "-port", "5554", "-read-only"],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        (crash / "starts").write_text("")
        time.sleep(0.5)
        (crash / "alive").write_text("")
        cold = ddp_in(crash_run, "up", "--platform", "android", "--gpu", "vulkan", "--min-free", "0", "--full", "--json", env=crashing)
        stop_fake_emulator()
    finally:
        other.terminate()
        other.wait()
    assert cold.returncode == 0 and json.loads(cold.stdout)["boot"] == "cold", cold.stdout + cold.stderr
    assert "another emulator of ddp_base is running, and only a boot with ddp_base to itself saves one" in cold.stderr, cold.stderr
    started = (crash / "starts").read_text().splitlines()
    assert started and not any("-no-snapshot-load" in line for line in started), started
    ios_port = ddp_in(directory, "up", "--platform", "ios", "--port", "5554", env=up_home)
    assert ios_port.returncode == 1 and "--port is for the Android emulator" in ios_port.stderr, ios_port.stderr
    # --gpu is the Android emulator's: a simulator has no such choice.
    ios_gpu = ddp_in(directory, "up", "--platform", "ios", "--gpu", "host", env=up_home)
    assert ios_gpu.returncode == 1 and "--gpu is for the Android emulator" in ios_gpu.stderr, ios_gpu.stderr
    # --file-backed replaces a renderer's snapshot: without the card there is none, so it is refused before any boot.
    for gpu in ([], ["--gpu", "software"]):
        unbacked = json.loads(ddp_in(directory, "up", "--platform", "android", *gpu, "--file-backed", "--json", env=up_home).stdout)
        assert unbacked["code"] == "bad_option" and "--file-backed needs --gpu host or vulkan" in unbacked["error"], unbacked
    # Slim is the default on both; --full opts out. On iOS --keep names categories or launchd labels of the table,
    # checked before anything else, so an unknown one is refused anywhere with the table to choose from.
    ios_keep = ddp_in(directory, "up", "--platform", "ios", "--keep", "store,nothing", env=up_home)
    assert ios_keep.returncode == 1 and "--keep: nothing is neither a category nor a service" in ios_keep.stderr, ios_keep.stderr
    assert "store (App Store, Push & Media, about 80 MB): Remote push notifications" in ios_keep.stderr, ios_keep.stderr
    # Android --keep takes categories or packages of its table the same way, refused before the memory guard and the boot.
    android_keep = ddp_in(directory, "up", "--platform", "android", "--keep", "phone,com.example.app", env=up_home)
    assert android_keep.returncode == 1 and "--keep: com.example.app is neither a category nor an app" in android_keep.stderr, android_keep.stderr
    assert "browser (Chrome): a link the app opens outside itself finds no browser; com.android.chrome" in android_keep.stderr, android_keep.stderr
    ios_full = ddp_in(directory, "up", "--platform", "ios", "--full", env=up_home)
    assert ios_full.returncode == 1 and "iOS simulators run on a Mac only" in ios_full.stderr, ios_full.stderr
    both = ddp_in(directory, "up", "--platform", "android", "--full", "--slim", env=up_home)
    assert both.returncode != 0 and "cannot be used with" in both.stderr, both.stderr
    # A lease: one owner per device. It names the device's boot, so another owner's command for the device is refused
    # only while that boot runs; a new boot on the same serial is another device, free to take.
    lease_adb = Path(directory, "leases", "adb")
    lease_adb.parent.mkdir()
    boot_id = Path(directory, "boot_id")
    boot_id.write_text("11111111-1111-1111-1111-111111111111\n")
    lease_log = Path(directory, "leases.log")
    lease_adb.write_text("#!/bin/sh\n"
                         f"echo \"$*\" >> {lease_log}\n"
                         "case \"$*\" in\n"
                         f"*random/boot_id*) cat {boot_id};;\n"
                         "devices) printf 'List of devices attached\\nleased-fake\\tdevice\\n';;\n"
                         "esac\n")
    lease_adb.chmod(0o755)
    home = Path(directory, "home")
    home.mkdir()
    one = {"PATH": f"{lease_adb.parent}:{os.environ['PATH']}", "HOME": str(home), "DDP_OWNER": "one"}
    two = {**one, "DDP_OWNER": "two"}
    took = ddp_in(directory, "lease", "leased-fake", env=one)
    assert took.stdout == "leased leased-fake to one; ddp release leased-fake frees it\n", took.stdout + took.stderr
    lease_log.write_text("")
    refused = ddp_in(directory, "stop", "--device", "leased-fake", "--app", "fake", env=two)
    assert refused.returncode == 1 and re.search(r"leased-fake is leased to one since \d\d:\d\d: one owner per device", refused.stderr) \
        and "force-stop" not in lease_log.read_text(), refused.stderr + lease_log.read_text()
    assert json.loads(ddp_in(directory, "stop", "--device", "leased-fake", "--app", "fake", "--json", env=two).stdout)["code"] == "leased"
    assert "android leased-fake: device; leased to one\n" in ddp_in(directory, "devices", env=two).stdout
    assert "leased to one (you)" in ddp_in(directory, "devices", env=one).stdout
    not_theirs = ddp_in(directory, "release", "leased-fake", env=two)
    assert not_theirs.returncode == 1 and "next: ddp release leased-fake --force" in not_theirs.stderr, not_theirs.stderr
    assert ddp_in(directory, "stop", "--device", "leased-fake", "--app", "fake", env=one).returncode == 0
    boot_id.write_text("22222222-2222-2222-2222-222222222222\n")
    assert "leased to" not in ddp_in(directory, "devices", env=two).stdout
    assert ddp_in(directory, "lease", "leased-fake", env=two).returncode == 0
    forced = ddp_in(directory, "release", "leased-fake", "--force", env=one)
    assert forced.stdout == "released leased-fake, it was leased to two\n", forced.stdout + forced.stderr
    assert ddp_in(directory, "release", "leased-fake", env=one).stdout == "leased-fake has no lease\n"
    # ddp test --install: an APK the device already holds byte for byte is not sent again, and the run says where its
    # time went.
    apk = Path(directory, "app.apk")
    apk.write_bytes(b"an apk")
    apk_hash = hashlib.sha256(b"an apk").hexdigest()
    installed_apks = Path(directory, "installed")
    installed_apks.write_text("")
    install_adb = Path(directory, "installs", "adb")
    install_adb.parent.mkdir()
    install_log = Path(directory, "installs.log")
    install_adb.write_text("#!/bin/sh\n"
                           f"echo \"$*\" >> {install_log}\n"
                           "case \"$*\" in\n"
                           f"*'pm list packages -f -3'*) cat {installed_apks};;\n"
                           "*' install '*) echo Success;;\n"
                           "*'pm list instrumentation'*) echo 'instrumentation:fake.test/androidx.test.runner.AndroidJUnitRunner (target=fake)';;\n"
                           "*'am instrument'*) " + block("one", 0) + "echo 'INSTRUMENTATION_CODE: -1';;\n"
                           "esac\n")
    install_adb.chmod(0o755)
    installs = {"PATH": f"{install_adb.parent}:{os.environ['PATH']}", "HOME": str(home)}
    fresh = ddp_in(directory, "test", "--device", "install-fake", "--app", "fake", "--install", str(apk), env=installs)
    assert fresh.returncode == 0 and re.search(
        rf"installed {re.escape(str(apk))} in [\d.]+s\n(.*\n)*phases: install [\d.]+s \(0 of 1 unchanged\), focus [\d.]+s, runner start [\d.]+s, tests [\d.]+s\n"
        r"fake\.test/androidx\.test\.runner\.AndroidJUnitRunner in [\d.]+s: 1 passed, 0 failed, 0 skipped\n", fresh.stdout), fresh.stdout + fresh.stderr
    assert f"-s install-fake install -r -t {apk}\n" in install_log.read_text(), install_log.read_text()
    if any(Path(folder, tool).exists() for folder in os.environ["PATH"].split(os.pathsep) for tool in ("sha256sum", "shasum")):
        installed_apks.write_text(f"package:/data/app/~~a==/fake-b==/base.apk=fake\n{apk_hash}  /data/app/~~a==/fake-b==/base.apk\n")
        install_log.write_text("")
        same = ddp_in(directory, "test", "--device", "install-fake", "--app", "fake", "--install", str(apk), "--json", env=installs)
        assert json.loads(same.stdout)["phases"]["unchanged"] == 1 and "(fake, the same bytes): not installed again" in same.stderr \
            and " install -r" not in install_log.read_text(), same.stdout + same.stderr + install_log.read_text()
    # An app on the device signed with another key: on an emulator ddp started (its data is disposable) it is
    # uninstalled and the install runs once more; on any other device the install is refused, nothing uninstalled.
    resign_adb = Path(directory, "resign", "adb")
    resign_adb.parent.mkdir()
    resign_log = Path(directory, "resign.log")
    resign_mark = Path(directory, "resign-uninstalled")
    resign_adb.write_text("#!/bin/sh\n"
                          f"echo \"$*\" >> {resign_log}\n"
                          "case \"$*\" in\n"
                          f"*' uninstall '*) touch {resign_mark}; echo Success;;\n"
                          f"*' install '*) if [ -f {resign_mark} ]; then echo Success; else echo 'Performing Streamed Install'; "
                          "echo 'adb: failed to install app.apk: Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE: Existing package fake signatures do not match newer version; ignoring!]' >&2; exit 1; fi;;\n"
                          "*'pm list instrumentation'*) echo 'instrumentation:fake.test/androidx.test.runner.AndroidJUnitRunner (target=fake)';;\n"
                          "*'am instrument'*) " + block("one", 0) + "echo 'INSTRUMENTATION_CODE: -1';;\n"
                          "esac\n")
    resign_adb.chmod(0o755)
    resigns = {"PATH": f"{resign_adb.parent}:{os.environ['PATH']}", "HOME": str(home)}
    owned_dir = Path(directory, ".ddp", "sessions", "resign")
    owned_dir.mkdir(parents=True)
    (owned_dir / "devices.json").write_text(json.dumps([{"platform": "android", "device": "own-fake"}]))
    foreign = ddp_in(directory, "test", "--device", "other-fake", "--app", "fake", "--install", str(apk), "--no-focus-check",
                     "--session", "resign", "--json", env=resigns)
    assert json.loads(foreign.stdout)["code"] == "signing_key_differs" and " uninstall " not in resign_log.read_text(), \
        foreign.stdout + resign_log.read_text()
    own = ddp_in(directory, "test", "--device", "own-fake", "--app", "fake", "--install", str(apk), "--no-focus-check",
                 "--session", "resign", env=resigns)
    assert own.returncode == 0 and "the fake on own-fake was signed with another key, and the emulator is ddp's own, so it was uninstalled first" \
        in own.stdout and "-s own-fake uninstall fake\n" in resign_log.read_text(), own.stdout + own.stderr + resign_log.read_text()
    # A run that ends early goes on with the tests that are left. The app's process crashing in a test fails that test;
    # the runner then names the rest (`-e log true`) and ddp hands it those in a file.
    crash_adb = Path(directory, "crashes", "adb")
    crash_adb.parent.mkdir()
    crash_log = Path(directory, "crashes.log")
    started = lambda test: ("echo 'INSTRUMENTATION_STATUS: class=fake.Suite'; "
                            f"echo 'INSTRUMENTATION_STATUS: test={test}'; echo 'INSTRUMENTATION_STATUS_CODE: 1'; ")
    crash_adb.write_text("#!/bin/sh\n"
                         f"echo \"$*\" >> {crash_log}\n"
                         "case \"$*\" in\n"
                         "*'pm list instrumentation'*) echo 'instrumentation:fake.test/androidx.test.runner.AndroidJUnitRunner (target=fake)';;\n"
                         "*'-s focus-fake'*'am start -W -a android.settings.SETTINGS'*) echo 'Activity: com.android.settings/.Settings';;\n"
                         "*'-s focus-fake'*mCurrentFocus*) echo '  mCurrentFocus=Window{1 u0 com.launcher/com.launcher.Home}';;\n"
                         "*'-e log true'*) " + block("one", 0) + block("two", 0) + block("three", 0) + "echo 'INSTRUMENTATION_CODE: -1';;\n"
                         "*'-e testFile'*) " + block("three", 0) + "echo 'INSTRUMENTATION_CODE: -1';;\n"
                         "*'am instrument'*) " + block("one", 0) + started("two")
                         + "echo 'INSTRUMENTATION_RESULT: shortMsg=Process crashed.'; echo 'INSTRUMENTATION_CODE: 0';;\n"
                         "*' push '*) cp \"$4\" " + str(Path(directory, "pushed-tests.txt")) + ";;\n"
                         "*' get-state'*) echo device;;\n"
                         "esac\n")
    crash_adb.chmod(0o755)
    crashes = {"PATH": f"{crash_adb.parent}:{os.environ['PATH']}", "HOME": str(home), "DDP_FOCUS_PATIENCE_MS": "200"}
    went_on = ddp_in(directory, "test", "--device", "crash-fake", "--app", "fake", env=crashes)
    assert went_on.returncode == 1 and "FAIL fake.Suite#two: Process crashed.\n" in went_on.stdout and "STOPPED" not in went_on.stdout \
        and re.search(r"AndroidJUnitRunner in [\d.]+s: 2 passed, 1 failed, 0 skipped\n", went_on.stdout), went_on.stdout + went_on.stderr
    assert Path(directory, "pushed-tests.txt").read_text() == "fake.Suite#three\n" \
        and "-s crash-fake shell am instrument -w -r -e testFile /data/local/tmp/ddp-tests.txt fake.test/" in crash_log.read_text(), crash_log.read_text()
    # Before the tests ddp opens Settings: an app window has to take the focus. Where it stays on the launcher, no
    # test would get its touches, so none starts.
    crash_log.write_text("")
    stuck = ddp_in(directory, "test", "--device", "focus-fake", "--app", "fake", "--json", env=crashes)
    assert json.loads(stuck.stdout)["code"] == "no_focus" and "com.launcher/com.launcher.Home" in stuck.stdout \
        and "am instrument" not in crash_log.read_text(), stuck.stdout + crash_log.read_text()
    assert ddp_in(directory, "test", "--device", "focus-fake", "--app", "fake", "--no-focus-check", env=crashes).returncode == 1
    # --rerun-failed: a failed test runs once more; passing then makes it flaky, not failed. One that fails again stays
    # failed. A run with no test in it is no pass.
    rerun_adb = Path(directory, "reruns", "adb")
    rerun_adb.parent.mkdir()
    rerun_log = Path(directory, "reruns.log")
    rerun_adb.write_text("#!/bin/sh\n"
                         f"echo \"$*\" >> {rerun_log}\n"
                         "case \"$*\" in\n"
                         "*'pm list instrumentation'*) echo 'instrumentation:fake.test/androidx.test.runner.AndroidJUnitRunner (target=fake)';;\n"
                         "*'-s none-fake'*'am instrument'*) echo 'INSTRUMENTATION_CODE: -1';;\n"
                         "*'logcat -d'*) printf '%s\\n' '12-11 10:00:00.000  77  77 I TestRunner: started: three(fake.Suite)' "
                         "'12-11 10:00:00.100  88  88 W Other: not the app' '12-11 10:00:00.200  77  78 E Fake: broke here' "
                         "'12-11 10:00:00.300  77  77 I TestRunner: finished: three(fake.Suite)';;\n"
                         "*'-e testFile'*) " + block("two", 0) + block("three", -2, "echo 'INSTRUMENTATION_STATUS: stack=again'; ")
                         + "echo 'INSTRUMENTATION_CODE: -1';;\n"
                         "*'am instrument'*) " + block("one", 0) + block("two", -2, "echo 'INSTRUMENTATION_STATUS: stack=first'; ")
                         + block("three", -2, "echo 'INSTRUMENTATION_STATUS: stack=always'; ") + block("four", -3)
                         + "echo 'INSTRUMENTATION_CODE: -1';;\n"
                         "*' get-state'*) echo device;;\n"
                         "esac\n")
    rerun_adb.chmod(0o755)
    reruns = {"PATH": f"{rerun_adb.parent}:{os.environ['PATH']}", "HOME": str(home)}
    plain = ddp_in(directory, "test", "--device", "rerun-fake", "--app", "fake", "--no-focus-check", "--junit", "tests.xml", env=reruns)
    assert plain.returncode == 1 and "FLAKY" not in plain.stdout and "testFile" not in rerun_log.read_text() and \
        "SKIPPED fake.Suite#four\n" in plain.stdout and \
        re.search(r"in [\d.]+s: 1 passed, 2 failed, 1 skipped\n", plain.stdout), plain.stdout + plain.stderr
    # Each failure keeps what the runner said and its process's log lines between the runner's start and finish of
    # the test; a test the log holds no start for says so, nothing guessed.
    failures = Path(".ddp", "test-failures")
    assert f"FAIL fake.Suite#three: always\n  evidence: {failures / 'fake.Suite#three.txt'}\n" in plain.stdout, plain.stdout
    three = Path(directory, failures, "fake.Suite#three.txt").read_text()
    assert three.startswith("FAIL fake.Suite#three on rerun-fake: always\n\nwhat the runner said:\nalways\n\nlog (3 lines") \
        and "E Fake: broke here" in three and "not the app" not in three, three
    assert "log: none read" in Path(directory, failures, "fake.Suite#two.txt").read_text()
    tests_xml = Path(directory, "tests.xml").read_text()
    assert tests_xml.startswith('<testsuite name="ddp test fake" tests="4" failures="2" skipped="1" time="') \
        and '<testcase name="one" classname="fake.Suite"' in tests_xml \
        and '<failure message="always">always</failure><system-out>evidence: ' in tests_xml \
        and re.search(r'<testcase name="four" classname="fake.Suite"( time="[\d.]+")?><skipped/></testcase>', tests_xml), tests_xml
    again = ddp_in(directory, "test", "--device", "rerun-fake", "--app", "fake", "--no-focus-check", "--rerun-failed", env=reruns)
    assert again.returncode == 1 and "FLAKY fake.Suite#two: failed first (first), passed when run again\n" in again.stdout \
        and "FAIL fake.Suite#three: always\n" in again.stdout and "FAIL fake.Suite#two" not in again.stdout \
        and re.search(r"in [\d.]+s: 2 passed, 1 failed, 1 skipped, 1 of the passed flaky\n", again.stdout), again.stdout + again.stderr
    again_json = json.loads(ddp_in(directory, "test", "--device", "rerun-fake", "--app", "fake", "--no-focus-check", "--rerun-failed",
                                   "--json", env=reruns).stdout)
    assert again_json["flaky"] == [{"test": "fake.Suite#two", "message": "first"}] and again_json["passed"] == 2 \
        and again_json["skipped_tests"] == [{"test": "fake.Suite#four"}], again_json
    none = ddp_in(directory, "test", "--device", "none-fake", "--app", "fake", "--no-focus-check", "--class", "fake.Nothing", env=reruns)
    assert none.returncode == 1 and "STOPPED no test ran: the runner found none to run" in none.stdout, none.stdout + none.stderr
    no_apk = ddp_in(directory, "test", "--device", "install-fake", "--app", "fake", "--install", str(Path(directory, "none.apk")), env=installs)
    assert no_apk.returncode == 1 and "no APK at" in no_apk.stderr, no_apk.stderr
    # The memory bar is read before anything starts; where the memory cannot be read (off Linux) nothing is refused.
    bar = ddp_in(directory, "up", "--platform", "android", "--min-free", "lots", env=up_home)
    assert bar.returncode == 1 and "--min-free takes gigabytes" in bar.stderr, bar.stderr
    if sys.platform == "linux":
        low = ddp_in(directory, "up", "--platform", "android", "--min-free", "100000", "--json", env=up_home)
        assert low.returncode == 1 and "device" not in json.loads(low.stdout), low.stdout
        assert json.loads(low.stdout)["code"] == "low_memory" and "100000.0 GB needed (--min-free)" in low.stdout, low.stdout
    # pm exits 0 for a permission the app does not declare: what the package says afterwards decides.
    granted = ddp_in(directory, "permission", "grant", "camera", "--session", "front", env=host)
    assert granted.stdout == "granted android.permission.CAMERA for other on runner-fake\n", granted.stdout + granted.stderr
    silent = ddp_in(directory, "permission", "grant", "post_notifications", "--session", "front", env=host)
    assert silent.returncode == 1 and "did nothing: other does not ask for android.permission.POST_NOTIFICATIONS" in silent.stderr, silent.stderr
    # Older Android refuses with an exception: its reason is said, not pm's "Exception occurred" line.
    refused = ddp_in(directory, "permission", "grant", "nope", "--session", "front", env=host)
    assert refused.returncode == 1 and "grant android.permission.NOPE for other on runner-fake failed: Package other has not requested permission android.permission.NOPE\n" in refused.stderr, refused.stderr
    # Parity compares the labels that appeared after each step, not elements: iOS keys a button by id, Android by label.
    walks = Path(directory, ".ddp", "walks")
    (walks / "save-the-form.ios.replay.json").write_text(json.dumps({"ok": True, "steps": [
        {"n": 1, "ok": True, "appeared": ["Selected"]}, {"n": 2, "ok": True, "appeared": ["Saved"]}]}))
    (walks / "save-the-form.android.replay.json").write_text(json.dumps({"ok": True, "steps": [
        {"n": 1, "ok": True, "appeared": ["Selected"]}, {"n": 2, "ok": True, "appeared": ["Saved", "Undo"]}]}))
    compared = ddp_in(directory, "walk", "parity", "save-the-form")
    assert compared.returncode == 1 and compared.stdout == ("step 2: ios passed, android passed; new on Android only: Undo\n"
        "parity save-the-form: ios passed, android passed; 1 step differs\n"), compared.stdout + compared.stderr
    # Host commands refuse what a platform has no public way to do, before running anything.
    sim, emu = "5A9A96DD-128D-475C-B007-46F50ED266A7", "emulator-5990"
    for args, said in [(("set", "orientation", "landscape", "--device", sim), "no public way to rotate"),
                       (("set", "location", "200,10", "--device", sim), "location is LAT,LON"),
                       (("set", "fold", "half", "--device", sim), "has no foldable device"),
                       (("set", "fold", "sideways", "--device", emu), "fold is closed, half, open"),
                       (("push", "p.json", "--device", emu, "--app", "x"), "no local way to deliver a push"),
                       (("job", "7", "--device", sim, "--app", "x"), "only from the debugger"),
                       (("test", "--device", sim, "--app", "x"), "run from Xcode's build"),
                       (("biometric", "enroll", "--device", emu), "only through Settings")]:
        refused = ddp_in(directory, *args)
        assert refused.returncode == 1 and said in refused.stderr, (args, refused.stderr)
    # Back on iOS is UIKit's edge swipe: from the very edge, across the middle of the screen.
    app.touches = []
    back = ddp_in(directory, "back")
    assert back.returncode == 0 and app.touches[0][0:3] == ("down", 1, 422) and app.touches[-1][0:3] == ("up", 273, 422), back.stdout + str(app.touches[:2])
    missing = ddp_in(directory, "swipe", "button")
    assert missing.returncode != 0, missing.stdout
    app.tapped_at = None
    # App values: list, set the writable one, refuse the read-only one, watch until a bar.
    listed = ddp_in(directory, "state").stdout
    assert "mode = idle (writable)" in listed and "total = " in listed and "total = 10 (writable)" not in listed, listed
    assert ddp_in(directory, "state", "set", "mode", "demo").stdout == "mode = demo\n"
    assert ddp_in(directory, "state", "get", "mode").stdout == "mode = demo\n"
    refused = ddp_in(directory, "state", "set", "total", "5")
    assert refused.returncode == 1 and "read-only" in refused.stderr, refused.stderr
    met = ddp_in(directory, "state", "watch", "total", "--until", ">100")
    assert met.returncode == 0 and "until met at" in met.stdout and "->" in met.stdout, met.stdout + met.stderr
    many = ddp_in(directory, "state", "watch", "total", "--until", ">600")
    printed = [line for line in many.stdout.splitlines() if "->" in line]
    assert len(printed) == 20 and "more changes, now" in many.stdout and "until met" in many.stdout, many.stdout
    unmet = ddp_in(directory, "state", "watch", "mode", "--until", "=never", "--for", "300ms")
    assert unmet.returncode == 1 and "until not met in 300ms: mode=never" in unmet.stdout, unmet.stdout + unmet.stderr
    # Against another app value: total is far over budget now, so '<budget' must not hold ('...' < 'budget' as text did).
    over = ddp_in(directory, "state", "watch", "total", "--until", "<budget", "--for", "300ms")
    assert over.returncode == 1 and "until not met" in over.stdout, over.stdout + over.stderr
    assert ddp_in(directory, "state", "watch", "total", "--until", ">budget").returncode == 0
    both = ddp_in(directory, "state", "watch", "total", "--until", "total>100 and mode=demo")
    assert both.returncode == 0 and "until met" in both.stdout, both.stdout + both.stderr
    word = ddp_in(directory, "state", "watch", "total", "--until", "<nothing", "--for", "300ms")
    assert word.returncode == 1 and "'nothing' is not a number" in word.stderr, word.stdout + word.stderr
    assert ddp_in(directory, "storage").stdout == "Documents/\nnote.txt  22 bytes\n"
    assert ddp_in(directory, "storage", "read", "note.txt").stdout == "hello from the sample\n"
    assert "... 1 lines in all, 22 bytes" in ddp_in(directory, "storage", "read", "note.txt", "--limit", "0").stdout
    queried = ddp_in(directory, "storage", "query", "a.sqlite", "SELECT * FROM items").stdout
    assert queried == "name | token\nfirst | [redacted]\n... more rows: add LIMIT/OFFSET to see them\n", queried
    keys = ddp_in(directory, "storage", "keys").stdout
    assert keys.startswith("not all read: the Keychain refused") and "no keys" not in keys, keys
    assert ddp_in(directory, "storage", "read").returncode == 1
    shown = ddp_in(directory, "highlight", "button", "--for", "500ms")
    assert shown.stdout == "highlighted button [0, 0, 100, 50] for 500ms\n" and app.highlighted == {"rect": [0, 0, 100, 50], "ms": 500}, shown.stdout
    # recompositions: Android only; counts and the state that invalidated, most runs first.
    refused = ddp_in(directory, "recompositions", "--for", "200ms")
    assert refused.returncode == 1 and "SwiftUI keeps no runtime record" in refused.stderr, refused.stderr
    android_dir = Path(directory, "android-session")
    Path(android_dir, ".ddp").mkdir(parents=True)
    Path(android_dir, ".ddp", "session.json").write_text(json.dumps(
        {"platform": "android", "app": "fake", "device": "fake", "port": app.port}))
    ran = ddp_in(android_dir, "recompositions", "--for", "200ms").stdout
    assert ran == ("0.3s: 2 composables of the app ran (1 more inside androidx libraries: --full)\n"
                   "  dev.example.Cart (Cart.kt:40)  48 runs, invalidated by MutableState<Integer> x46\n"
                   "  dev.example.Row (Cart.kt:80)  2 runs\n"), ran
    full = ddp_in(android_dir, "recompositions", "--for", "200ms", "--full").stdout
    assert full.startswith("0.3s: 3 composables ran\n") and "androidx.compose.runtime.SideEffect" in full, full
    assert app.measuring == {"ms": 200}, app.measuring
    # scroll with the Android library: the same slow finger as without it, held still before it lets go, and the app's
    # frames say when the label is on screen. iOS is refused until it is checked on a simulator.
    app.feed, app.touches = True, []
    to = ddp_in(android_dir, "scroll", "down", "--to", "message 45")
    assert re.fullmatch(r'scroll down --to message 45: @e\d+ Message 45 \[0, \d+, 390, 50\] on screen after 7 scrolls in \d+ms\n', to.stdout), to.stdout + to.stderr
    phases = [t[0] for t in app.touches]
    assert phases.count("down") == 7 and phases.count("up") == 7 and app.touches[-1][1:3] == (195, 253), app.touches[-8:]
    # The last moves stay on the end point: the list reads no speed when the finger lets go.
    assert all(t[1:3] == (195, 253) for t in app.touches[-7:]), app.touches[-8:]
    one = ddp_in(android_dir, "scroll", "up")
    assert re.fullmatch(r"scroll up; .+\n", one.stdout) and "nothing changed" not in one.stdout, one.stdout + one.stderr
    end = ddp_in(android_dir, "scroll", "down", "--to", "Nowhere")
    assert end.returncode == 1 and re.search(r"no 'Nowhere' after \d+ scrolls down: the last one moved nothing", end.stderr) and \
        "next: ddp scroll up --to 'Nowhere', or ddp tree -i" in end.stderr, end.stderr
    app.feed, app.feed_offset = False, 0
    ios_scroll = ddp_in(directory, "scroll", "down")
    assert ios_scroll.returncode == 1 and "scroll with the iOS library is not checked yet" in ios_scroll.stderr, ios_scroll.stderr
    # source: the app's own calls innermost first, library calls counted; no source information is said, not guessed.
    assert ddp_in(android_dir, "source", "button").stdout == ("button: called from\n  Button  Cart.kt:57\n  CartRow  Cart.kt:42\n"
        "  (1 call inside androidx libraries: --full)\nmodifiers: padding(all=8) > GlowElement\n")
    assert "Surface  Button.kt:120  (androidx.compose.material3)" in ddp_in(android_dir, "source", "button", "--full").stdout
    assert ddp_in(directory, "source", "spinner").stdout == \
        "spinner: no source information: the app was built without Compose source information\n"
    # An element gone from the screen is refused the same way on both platforms, with the next step.
    for name in ("gone", "vanished"):
        gone = ddp_in(directory, "source", name)
        assert gone.returncode == 1 and f"no element '{name}' on screen" in gone.stderr and "ddp tree -i" in gone.stderr, gone.stderr
    # iOS: the app's views come with their body lines from the app's Debug image; without the image nothing is made up.
    ios_source = ddp_in(directory, "source", "toast").stdout
    assert ios_source.startswith("toast: a Text\n") and "no view of the app's own around it" in ios_source, ios_source
    assert "modifiers around it (SwiftUI's types, innermost first): _PaddingLayout > _BackgroundStyleModifier<Color>" in ios_source
    assert ddp_in(directory, "animations").stdout == "spinner transform.rotation.z CABasicAnimation 1s repeat forever [10, 10, 40, 40]\n"
    # --set sends a number as JSON and a color as text, and prints what the app reads back.
    assert ddp_in(directory, "eval", "button", "layer.cornerRadius", "--set", "12").stdout == "12\n"
    assert app.set_value == {"id": "button", "path": "layer.cornerRadius", "value": 12}, app.set_value
    ddp_in(directory, "eval", "button", "layer.backgroundColor", "--set", "#FF0000")
    assert app.set_value["value"] == "#FF0000", app.set_value
    assert ddp_in(directory, "net", "cookies").stdout == "api.example.com session/ (expires session secure)\n"
    media = ddp_in(directory, "media").stdout
    assert media == "AVPlayerLayer playing at 12.5s of 60s rate 1 [0, 0, 390, 220]\nnow playing: title=Song position=12.5\n", media
    # The same answers as JSON, for a script or an MCP client.
    perf_json = json.loads(ddp_in(directory, "perf", "--for", "200ms", "--json").stdout)
    assert perf_json["missed"] == 3 and perf_json["fps"] == 57.1, perf_json
    assert json.loads(ddp_in(directory, "state", "--json").stdout)[0] == {"name": "mode", "writable": True, "value": "demo"}
    assert json.loads(ddp_in(directory, "events", "--json").stdout)[1]["name"] == "sync"
    assert json.loads(ddp_in(directory, "storage", "--json").stdout)["entries"][1]["bytes"] == 22
    assert json.loads(ddp_in(directory, "media", "--json").stdout)["players"][0]["state"] == "playing"
    perf = ddp_in(directory, "perf", "--for", "1s")
    assert perf.returncode == 0 and perf.stdout == "1.0s: 57.1 fps, the main thread missed 3 of 62 refreshes (16.67 ms each), worst gap 66.7 ms; " \
        "20 frames drawn, the app's work per frame mean 6.1 ms, p95 12.4 ms, 1 over a refresh\n", perf.stdout + perf.stderr
    # App events: the kept ones, a filter, and a follow that ends with --for.
    events = ddp_in(directory, "events").stdout
    assert "rule event=save:expenses spent=120" in events and "sync ok=true" in events, events
    assert "sync" not in ddp_in(directory, "events", "--grep", "expenses").stdout
    # Log lines as they come, and --level: that level or a more severe one.
    all_logs = ddp_in(directory, "logs", "--follow", "--for", "300ms")
    assert all_logs.returncode == 0 and [line.split(" ", 1)[1] for line in all_logs.stdout.splitlines()] == [
        "debug Fake a debug line", "info Fake a info line", "warn Fake a warn line", "error Fake a error line"], \
        all_logs.stdout + all_logs.stderr
    warn_logs = ddp_in(directory, "logs", "--follow", "--for", "300ms", "--level", "warn")
    assert [line.split(" ", 1)[1] for line in warn_logs.stdout.splitlines()] == ["warn Fake a warn line", "error Fake a error line"], \
        warn_logs.stdout + warn_logs.stderr
    bad_level = ddp_in(directory, "logs", "--follow", "--level", "loud")
    assert bad_level.returncode == 2 and "possible values: debug, info, warn, error" in bad_level.stderr, bad_level.stderr
    followed = ddp_in(directory, "events", "--follow", "--for", "300ms")
    assert followed.returncode == 0 and "rule event=save:expenses" in followed.stdout, followed.stdout + followed.stderr
    assert ddp_in(directory, "run").stdout == "load\n" and ddp_in(directory, "run", "load").stdout == '"loaded 200"\n'
    mocked = ddp_in(directory, "net", "mock", "*items*", "--status", "503", "--for", "5s", "--limit", "1",
                    "--then", f"{DDP[0]} run load")
    assert mocked.returncode == 0 and '"loaded 503"' in mocked.stdout and "GET http://x/items -> 503" in mocked.stdout, \
        mocked.stdout + mocked.stderr
    failed = ddp_in(directory, "net", "fail", "*items*", "--error", "timeout", "--for", "5s", "--limit", "1",
                    "--then", f"{DDP[0]} run load")
    assert '"loaded timeout"' in failed.stdout and "1 request answered" in failed.stdout, failed.stdout + failed.stderr
    # Last, as it ends the session: disconnect stops the runner: it holds UiAutomation, which the app's own UI tests need.
    stopped = ddp_in(directory, "disconnect", "--device", "runner-fake", env=host)
    assert "ddp's runner stopped on runner-fake: UiAutomation is free" in stopped.stdout and \
        "-s runner-fake shell am force-stop dev.agentddp.runner" in adb_log.read_text(), stopped.stdout + stopped.stderr

# History: a closed (gzipped) minute and the open one, cut mid-line as when the app dies.
import gzip
import time as clock
with tempfile.TemporaryDirectory() as directory:
    history_dir = Path(directory, "history")
    history_dir.mkdir()
    start = int(clock.time() * 1000) - 70_000

    def screen(t, label, spinner_w):
        return {"type": "frame", "t": t, "nodes": [], "elements": [
            {"id": "pay", "label": "Pay", "frame": [0, 0, 100, 50]},
            {"label": label, "frame": [0, 100, 200, 30]},
            {"id": "spinner", "frame": [0, 200, spinner_w, 10]}]}

    first = [{"type": "header", "platform": "android", "unit": "px", "scale": 1, "frames": 0, "startedAt": start,
              "history": True}]
    first += [screen(t, "Total 10", 10 + t % 7) for t in range(0, 60_000, 2_000)]
    first.append({"type": "end", "frames": 30})
    Path(history_dir, f"{start}.jsonl.gz").write_bytes(gzip.compress("\n".join(map(json.dumps, first)).encode()))
    second = [{"type": "header", "platform": "android", "unit": "px", "scale": 1, "frames": 0,
               "startedAt": start + 60_000, "history": True},
              screen(1_100, "Total 12", 3),
              # Written when the finger lifts, stamped when it went down: before the frame it caused.
              {"type": "event", "kind": "tap", "t": 1_000, "x": 50, "y": 25}]
    Path(history_dir, f"{start + 60_000}.jsonl").write_text("\n".join(map(json.dumps, second)) + '\n{"type": "fr')
    listed = ddp_in(directory, "history", "--dir", str(history_dir))
    assert listed.returncode == 0, listed.stdout + listed.stderr
    assert "tap pay (50,25)" in listed.stdout and '"Total 10" -> "Total 12"' in listed.stdout, listed.stdout
    assert "left out: spinner" in listed.stdout, listed.stdout
    tap_time = next(line.split()[0] for line in listed.stdout.splitlines() if "tap pay" in line)
    taken = ddp_in(directory, "history", "at", tap_time, "--for", "1s", "--dir", str(history_dir))
    assert taken.returncode == 0 and "3 frames" in taken.stdout, taken.stdout + taken.stderr
    summary = ddp_in(directory, "read", "--file", ".ddp/last.jsonl").stdout
    assert "Total 12" in summary, summary
    assert "jank not judged" in ddp_in(directory, "check", "jank", "--file", ".ddp/last.jsonl").stdout
    # Inspect mode: the next tap a person makes, and the element under it in the frame before.
    waiting = subprocess.Popen([*DDP, "inspect", "--for", "5s", "--dir", str(history_dir)], cwd=directory,
                               stdout=subprocess.PIPE, text=True)
    clock.sleep(1)
    now = int(clock.time() * 1000)
    third = [{"type": "header", "platform": "android", "unit": "px", "scale": 1, "frames": 0, "startedAt": now, "history": True},
             screen(0, "Total 12", 3), {"type": "event", "kind": "tap", "t": 10, "x": 40, "y": 110}]
    Path(history_dir, f"{now}.jsonl").write_text("\n".join(map(json.dumps, third)) + "\n")
    inspected = waiting.communicate(timeout=10)[0]
    assert waiting.returncode == 0 and 'tapped Total 12 [0, 100, 200, 30] at (40, 110)' in inspected, inspected

# Under a filter or a material (Liquid Glass) a layer's own fill is from before the effect, not what shows:
# it is named that way and no state or check reads it as the drawn color.
with tempfile.TemporaryDirectory() as directory:
    recording = Path(directory, "effects.jsonl")
    nodes = [{"z": 0, "kind": "layer", "fill": "#FFFFFFFF", "effects": True, "frame": [10, 10, 14, 14],
              "border": {"width": 1, "color": "#FFFFFFFF"}},
             {"z": 1, "kind": "layer", "fill": "#00FF00FF", "frame": [40, 10, 14, 14]}]
    lines = [{"type": "header", "platform": "ios", "unit": "pt", "scale": 3, "frames": 1},
             {"type": "frame", "i": 0, "t": 0, "nodes": nodes,
              "elements": [{"id": "dot", "frame": [10, 10, 14, 14]}, {"id": "plain", "frame": [40, 10, 14, 14]}]}]
    recording.write_text("\n".join(json.dumps(line) for line in lines))
    tree = run("tree", recording=recording)
    assert "fill before effects #FFFFFFFF" in tree and "(color before effects #FFFFFFFF)" in tree, tree
    assert "fill #00FF00FF" in tree and "fill #FFFFFFFF" not in tree, tree
    dot = json.loads(run("get", "dot", "--json", recording=recording))
    assert "#FFFFFFFF" not in json.dumps(dot), dot

# tree --within: a dot drawn inside a button's frame but owned by another element (an unlabeled overlay beside the
# icon) still shows under the button, with its real owner. What lies outside the frame stays out.
with tempfile.TemporaryDirectory() as directory:
    recording = Path(directory, "within.jsonl")
    nodes = [{"z": 0, "kind": "layer", "fill": "#EEEEEEFF", "frame": [40, 180, 120, 40], "own": 0},
             {"z": 1, "kind": "layer", "fill": "#FFC107FF", "frame": [54, 194, 14, 14], "own": 1},
             {"z": 2, "kind": "layer", "fill": "#123456FF", "frame": [300, 194, 14, 14], "own": 1}]
    lines = [{"type": "header", "platform": "android", "unit": "px", "scale": 1, "frames": 1},
             {"type": "frame", "i": 0, "t": 0, "nodes": nodes,
              "elements": [{"id": "card", "frame": [40, 180, 120, 40]}, {"id": "badge", "frame": [0, 0, 400, 300]}]}]
    recording.write_text("\n".join(json.dumps(line) for line in lines))
    within = run("tree", "--within", "card", recording=recording)
    assert "(inside its frame, owned by another element)" in within and "fill #FFC107FF" in within, within
    assert "owner badge" in within and "#123456FF" not in within, within
    inside = json.loads(run("tree", "--within", "card", "--json", recording=recording))["inside"]
    assert [n["fill"] for n in inside] == ["#FFC107FF"] and inside[0]["owner"] == "badge", inside
    assert "inside its frame" not in run("tree", recording=recording)

print("ok")
