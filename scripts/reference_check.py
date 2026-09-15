#!/usr/bin/env python3
"""Independent SciPy optimizer check; optional scientific QA, not a runtime dependency.
Run: uv run --with scipy python scripts/reference_check.py
"""
import json
from pathlib import Path
import numpy as np
from scipy.optimize import minimize
from scipy.special import logsumexp

ROOT = Path(__file__).resolve().parents[1]
data = json.loads((ROOT / "data/travel.json").read_text())
report = json.loads((ROOT / "runs/travel.json").read_text())

# Reproduce only the documented stable split, not the Rust optimizer.
MASK = (1 << 64) - 1
def draws(seed):
    while True:
        seed = (seed + 0x9e3779b97f4a7c15) & MASK
        z = seed
        z = ((z ^ (z >> 30)) * 0xbf58476d1ce4e5b9) & MASK
        z = ((z ^ (z >> 27)) * 0x94d049bb133111eb) & MASK
        yield z ^ (z >> 31)

checks=[]
for trial in report["trials"]:
    groups=sorted({c["group"] for c in data["cases"]})
    rng=draws(trial["seed"])
    for i in range(len(groups)-1,0,-1):
        j=next(rng)%(i+1)
        groups[i],groups[j]=groups[j],groups[i]
    train_ids=set(groups[:len(groups)*6//10])
    train=[c for c in data["cases"] if c["group"] in train_ids]
    x=np.array([[a["features"] for a in c["alternatives"]] for c in train])
    y=np.array([c["chosen"] for c in train])
    scales=np.sqrt(np.mean(x*x,axis=(0,1))).clip(1e-8)
    x=x/scales
    ridge=trial["ridge"]
    def objective(beta):
        utilities=x@beta
        loss=np.mean(logsumexp(utilities,axis=1)-utilities[np.arange(len(y)),y])+ridge*(beta@beta)/2
        return loss
    reference=minimize(objective,np.zeros(x.shape[2]),method="BFGS",options={"gtol":1e-7})
    actual=np.array(trial["model"]["coefficients"])
    coefficient_error=float(np.max(np.abs(actual-reference.x)))
    objective_gap=float(abs(objective(actual)-reference.fun))
    assert objective_gap < 1e-7,(trial["seed"],objective_gap)
    assert coefficient_error < 0.002,(trial["seed"],coefficient_error)
    checks.append({"seed":trial["seed"],"coefficient_max_abs_error":coefficient_error,"objective_abs_gap":objective_gap,"scipy_success":bool(reference.success)})
out={"method":"Independent scipy.optimize.minimize BFGS with finite-difference gradient; no Rust objective reused", "checks":checks}
(ROOT/"runs/reference-check.json").write_text(json.dumps(out,indent=2)+"\n")
print(json.dumps(out,indent=2))

