#!/usr/bin/env python3
"""Time a warm release executable, including process startup, intake and JSON output."""
import json
import platform
import statistics
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target" / "release" / "murmur"
MODES = ("static", "dynamic", "hyperdynamic")


def run(mode):
    start = time.perf_counter_ns()
    result = subprocess.check_output([
        str(BINARY), "study", "--file", str(ROOT / "examples" / "pocket-press.md"),
        "--mode", mode, "--seed", "42", "--json",
    ])
    elapsed = (time.perf_counter_ns() - start) / 1e6
    assert json.loads(result)["mode"] == mode
    return elapsed


if __name__ == "__main__":
    for mode in MODES:
        run(mode)
    times = {mode: [] for mode in MODES}
    for _ in range(31):
        for mode in MODES:
            times[mode].append(run(mode))
    print(platform.platform(), "·", BINARY.stat().st_size, "binary bytes")
    for mode, samples in times.items():
        print(f"{mode:13} median {statistics.median(samples):.3f} ms · 31 processes")
