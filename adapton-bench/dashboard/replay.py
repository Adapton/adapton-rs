#!/usr/bin/env python3
"""Repeat the port's native Fresh/repair cases and compare the shape of the lead."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
import time


def curve(rows):
    return [median(column) for column in zip(*rows)]


def compare(fresh, repair):
    if not fresh or len(fresh) != len(repair):
        raise ValueError("Unmatched traces")
    wins = [r < f for f, r in zip(fresh, repair)]
    first = next((i for i, win in enumerate(wins) if win), None)
    lasting = next((i for i in range(len(wins)) if all(wins[i:])), None)
    return dict(first=first, sustained=lasting, startup=repair[0] / fresh[0],
                speedup=fresh[-1] / repair[-1], fresh_ns=fresh[-1], repair_ns=repair[-1])


def band(stats):
    edit = stats["sustained"]
    return "no sustained lead" if edit is None else "early" if edit < 10 else "later"


def run(case, folder):
    clients = [case["fresh"], case["repair"]]
    exe = folder / case["command"].split()[0]
    seeds = []
    for seed in case["seeds"]:
        trials = {c: [] for c in clients}
        checked = []
        for rep in range(-1, 3):
            for client in clients[::1 if (rep + seed) % 2 else -1]:
                cmd = case["command"].format(seed=seed, n=case["size"], client=client,
                                             mode="check" if rep < 0 else "time").split()
                text = subprocess.check_output([str(exe), *cmd[1:]], text=True,
                                               stderr=subprocess.PIPE).strip()
                if text.startswith("ERROR"):
                    raise ValueError(text)
                if rep < 0:
                    if cmd[0].endswith(("-reach", "-forest", "-hull")):
                        if cmd[0].endswith("-hull"):
                            answer = list(map(int, text.split()))
                            if len(answer) != 3 or answer[0] != 33 or answer[-1] != 0:
                                raise ValueError("Hull oracle failed")
                        else:
                            answer = json.loads(text)
                            if cmd[0].endswith("-forest"):
                                answer = answer[0]
                        checked.append(answer)
                    continue
                fmt = case["format"]
                values = json.loads(text) if fmt == "json" else list(map(int,
                    text.split(",")[7:] if fmt == "csv" else text.split()))
                values = [round(v * case["ns"]) for v in values]
                if len(values) != case["steps"] + 1 or values[0] <= 0 or values != sorted(values):
                    raise ValueError(f"Invalid timing trace for {cmd}")
                trials[client].append(values)
            if rep == -1 and checked and checked[0] != checked[1]:
                raise ValueError("Fresh and repair checks disagree")
        seeds.append(dict(seed=seed, trials=trials))
    lines = [curve([curve(s["trials"][c]) for s in seeds]) for c in clients]
    measured = compare(*lines)
    reference = case["reference"]
    checks = dict(crossover=band(measured) == band(reference),
                  final_gain=(measured["speedup"] > 1) == (reference["speedup"] > 1))
    return dict(case=case, measured=measured, checks=checks, reference_band=band(reference),
                observed_band=band(measured), result="consistent" if all(checks.values()) else "review",
                binary_sha256=hashlib.sha256(exe.read_bytes()).hexdigest(), seeds=seeds)


CASES = '{\n  "port": "rust",\n  "reference": "https://adapton.github.io/adapton-reports/022/#refresh",\n  "cases": [\n    {\n      "id": "single-name-scope-bespoke",\n      "size": 10000,\n      "grade": "Evidence",\n      "steps": 128,\n      "seeds": [\n        12345,\n        12346,\n        12347\n      ],\n      "command": "scope 1 {n} 9 {seed} {client} {mode}",\n      "fresh": "fresh",\n      "repair": "bespoke",\n      "format": "json",\n      "ns": 1,\n      "reference": {\n        "first": 10,\n        "sustained": 10,\n        "startup": 4.8,\n        "speedup": 3.32\n      }\n    },\n    {\n      "id": "single-name-scope-bespoke",\n      "size": 50000,\n      "grade": "Evidence",\n      "steps": 128,\n      "seeds": [\n        12345,\n        12346,\n        12347\n      ],\n      "command": "scope 1 {n} 9 {seed} {client} {mode}",\n      "fresh": "fresh",\n      "repair": "bespoke",\n      "format": "json",\n      "ns": 1,\n      "reference": {\n        "first": 3,\n        "sustained": 3,\n        "startup": 3.05,\n        "speedup": 11.48\n      }\n    },\n    {\n      "id": "eight-name-scope-bespoke",\n      "size": 10000,\n      "grade": "Evidence",\n      "steps": 128,\n      "seeds": [\n        12345,\n        12346,\n        12347\n      ],\n      "command": "scope 8 {n} 9 {seed} {client} {mode}",\n      "fresh": "fresh",\n      "repair": "bespoke",\n      "format": "json",\n      "ns": 1,\n      "reference": {\n        "first": 12,\n        "sustained": 12,\n        "startup": 4.39,\n        "speedup": 2.49\n      }\n    },\n    {\n      "id": "eight-name-scope-bespoke",\n      "size": 50000,\n      "grade": "Evidence",\n      "steps": 128,\n      "seeds": [\n        12345,\n        12346,\n        12347\n      ],\n      "command": "scope 8 {n} 9 {seed} {client} {mode}",\n      "fresh": "fresh",\n      "repair": "bespoke",\n      "format": "json",\n      "ns": 1,\n      "reference": {\n        "first": 5,\n        "sustained": 5,\n        "startup": 4.19,\n        "speedup": 9.81\n      }\n    },\n    {\n      "id": "single-name-scope-general",\n      "size": 10000,\n      "grade": "Evidence",\n      "steps": 128,\n      "seeds": [\n        12345,\n        12346,\n        12347\n      ],\n      "command": "scope 1 {n} 9 {seed} {client} {mode}",\n      "fresh": "fresh",\n      "repair": "general",\n      "format": "json",\n      "ns": 1,\n      "reference": {\n        "first": 21,\n        "sustained": 21,\n        "startup": 5.51,\n        "speedup": 2.35\n      }\n    },\n    {\n      "id": "single-name-scope-general",\n      "size": 50000,\n      "grade": "Evidence",\n      "steps": 128,\n      "seeds": [\n        12345,\n        12346,\n        12347\n      ],\n      "command": "scope 1 {n} 9 {seed} {client} {mode}",\n      "fresh": "fresh",\n      "repair": "general",\n      "format": "json",\n      "ns": 1,\n      "reference": {\n        "first": 5,\n        "sustained": 5,\n        "startup": 3.91,\n        "speedup": 8.76\n      }\n    },\n    {\n      "id": "eight-name-scope-general",\n      "size": 10000,\n      "grade": "Evidence",\n      "steps": 128,\n      "seeds": [\n        12345,\n        12346,\n        12347\n      ],\n      "command": "scope 8 {n} 9 {seed} {client} {mode}",\n      "fresh": "fresh",\n      "repair": "general",\n      "format": "json",\n      "ns": 1,\n      "reference": {\n        "first": 18,\n        "sustained": 18,\n        "startup": 6.51,\n        "speedup": 2.06\n      }\n    },\n    {\n      "id": "eight-name-scope-general",\n      "size": 50000,\n      "grade": "Evidence",\n      "steps": 128,\n      "seeds": [\n        12345,\n        12346,\n        12347\n      ],\n      "command": "scope 8 {n} 9 {seed} {client} {mode}",\n      "fresh": "fresh",\n      "repair": "general",\n      "format": "json",\n      "ns": 1,\n      "reference": {\n        "first": 9,\n        "sustained": 9,\n        "startup": 5.22,\n        "speedup": 5.72\n      }\n    },\n    {\n      "id": "mergesort-tree-10",\n      "size": 100000,\n      "grade": "Polished",\n      "steps": 128,\n      "seeds": [\n        12345,\n        12346,\n        12347\n      ],\n      "command": "mergesort45 {seed} 10 {client} {mode}",\n      "fresh": "fresh",\n      "repair": "adapton",\n      "format": "json",\n      "ns": 1,\n      "reference": {\n        "first": 19,\n        "sustained": 19,\n        "startup": 9.44,\n        "speedup": 3.04\n      }\n    },\n    {\n      "id": "mergesort-tree-first-chunk",\n      "size": 100000,\n      "grade": "Polished",\n      "steps": 128,\n      "seeds": [\n        12345,\n        12346,\n        12347\n      ],\n      "command": "mergesort45 {seed} first {client} {mode}",\n      "fresh": "fresh",\n      "repair": "adapton",\n      "format": "json",\n      "ns": 1,\n      "reference": {\n        "first": 7,\n        "sustained": 7,\n        "startup": 3.61,\n        "speedup": 7.6\n      }\n    }\n  ]\n}\n'


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--bin-dir", type=Path)
    cli.add_argument("--list", action="store_true")
    cli.add_argument("--case", help="Stable dashboard row ID")
    cli.add_argument("--size", type=int)
    cli.add_argument("--output", type=Path, help="New JSON Lines file for raw timings")
    cli.add_argument("--note", default="", help="Record revision, compiler, power profile and load")
    args = cli.parse_args()
    manifest = json.loads(CASES)
    folder = args.bin_dir or Path(sys.argv[0]).resolve().parent
    selected = [c for c in manifest["cases"] if (not args.case or c["id"] == args.case)
                and (not args.size or c["size"] == args.size)]
    if not selected:
        cli.error("No matching recipe. See --list.")
    if args.list:
        for c in selected:
            print(c["id"], c["size"], c["grade"], band(c["reference"]))
        return
    if not args.output:
        cli.error("Use --output FILE to retain the raw samples or --list to inspect coverage.")
    failed = 0
    meta = dict(port=manifest["port"], platform=platform.system(), arch=platform.machine(),
                started=time.time(), note=args.note, reference=manifest["reference"],
                affinity=sorted(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else None)
    with args.output.open("x") as out:
        for case in selected:
            try:
                record = run(case, folder)
                result = record["measured"]
                print(case["id"], case["size"], record["result"], "first", result["first"],
                      "sustained", result["sustained"], "gain", round(result["speedup"], 3), flush=True)
            except (OSError, ValueError, subprocess.CalledProcessError) as err:
                failed += 1
                record = dict(case=case, result="invalid", error=str(err))
                print(case["id"], case["size"], err, file=sys.stderr, flush=True)
            print(json.dumps(dict(host=meta, **record), separators=(",", ":")), file=out, flush=True)
    if failed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
