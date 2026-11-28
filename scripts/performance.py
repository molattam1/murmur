#!/usr/bin/env python3
"""Repeated offline engine measurements, including process startup and JSON output."""
import json
from pathlib import Path
import platform
import statistics
import subprocess
import time

ROOT=Path(__file__).resolve().parents[1]
BIN=ROOT/"target/release/counterfactual"
RUNS=ROOT/"runs"
RUNS.mkdir(exist_ok=True)
measurements=[]
for draws in [1000,10000,100000,1000000,10000000]:
    times=[]
    memory=[]
    for i in range(5):
        command=[str(BIN),"simulate",str(ROOT/"examples/retail.json"),str(RUNS/"performance-simulation.json"),str(draws),"42"]
        # Linux optional measurement; /usr/bin/time is not required by the engine.
        measure_rss = platform.system() == "Linux" and Path("/usr/bin/time").exists()
        if measure_rss:
            command=["/usr/bin/time","-f","%M","-o",str(RUNS/"peak-rss.txt")]+command
        started=time.perf_counter()
        subprocess.run(command,check=True,capture_output=True)
        times.append((time.perf_counter()-started)*1000)
        if measure_rss and (RUNS/"peak-rss.txt").exists():
            memory.append(int((RUNS/"peak-rss.txt").read_text().strip()))
    measurements.append({"draws_per_scenario":draws,"scenarios":2,"wall_ms":times,"median_wall_ms":statistics.median(times),"peak_rss_kib":max(memory) if memory else None})
cpu=next((line.split(":",1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines() if line.startswith("model name")),"unknown") if Path("/proc/cpuinfo").exists() else platform.processor()
report={"platform":platform.platform(),"cpu":cpu,"rustc":subprocess.check_output(["rustc","--version"],text=True).strip(),"binary_bytes":BIN.stat().st_size,"notes":"Release binary; two scenarios with three segments and four alternatives. Model probabilities precomputed per segment; timed loop samples categorical choices. Includes process startup and output. No LLM inference in these measurements.","measurements":measurements}
if Path("/proc").exists():
    # Separate memory probe, not included in wall-clock performance measurements.
    process=subprocess.Popen([str(BIN),"simulate",str(ROOT/"examples/retail.json"),str(RUNS/"memory-simulation.json"),"10000000","42"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    high_water=0
    while process.poll() is None:
        try:
            status=Path(f"/proc/{process.pid}/status").read_text()
            if "Name:\tcounterfactual\n" in status:
                for line in status.splitlines():
                    if line.startswith("VmHWM:"): high_water=max(high_water,int(line.split()[1]))
        except FileNotFoundError:
            pass
        time.sleep(0.005)
    if process.returncode: raise RuntimeError("Memory probe failed")
    report["memory_probe"]={"draws_per_scenario":10000000,"scenarios":2,"observed_peak_rss_kib":high_water or None,"method":"Sampled Linux /proc VmHWM after exec; approximate process high-water mark"}
(RUNS/"performance.json").write_text(json.dumps(report,indent=2)+"\n")
print(json.dumps(report,indent=2))
