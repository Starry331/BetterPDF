"""Run identical bridge or loopback operations in the candidate and dev.9 releases."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess as sp

ROOT = Path(__file__).resolve().parents[1]
DEV9 = "ddd0f171ebc06131858e48937ead97657fdf250a"
BASELINES = {"dev9": DEV9, "1.0.2":"cf0119ac90cb6856f630cce0b0677f2d895169ac"}
BASELINE = "dev9"
WORK = ROOT / "work/v1"
MUPDF = ROOT / "work/mobile-build/mupdf-1.28.6-source"


def fixture_for(pages):
    pdf = WORK / f"pages-{pages}.pdf"
    script = pdf.with_suffix(".js")
    source = (ROOT / "tests/fixtures.js").read_text().replace("p<3;", f"p<{pages};")
    if not pdf.exists() or not script.exists() or script.read_text() != source:
        script.write_text(source)
        sp.run([ROOT / "src-tauri/resources/runtime/bin/mutool", "run", script, pdf], check=True)
    return pdf


def build_tree(name, test):
    if name == "candidate":
        return ROOT
    tree = WORK / BASELINE
    tree.mkdir(exist_ok=True)
    # Original production code and lockfile. Only copy the test harness from this checkout.
    archive = sp.check_output(
        ["git", "archive", BASELINES[BASELINE], "mobile", "src-tauri/src", "src-tauri/crates", "native"],
        cwd=ROOT,
    )
    sp.run(["tar", "xf", "-", "-C", tree], input=archive, check=True)
    harness = Path(f"mobile/tests/{test}.rs")
    shutil.copyfile(ROOT / harness, tree / harness)
    if test == "lan_benchmark":
        helper = Path("mobile/tests/common/mod.rs")
        (tree / helper).parent.mkdir(exist_ok=True)
        shutil.copyfile(ROOT / helper, tree / helper)
    return tree


def measure(name, pdf, pages, lan):
    test = "lan_benchmark" if lan else "v1_benchmark"
    tree = build_tree(name, test)
    env = dict(
        os.environ,
        BPDF_MUPDF_ROOT=str(MUPDF),
        BPDF_MUPDF_LIB=str(MUPDF / "build/host-ocr"),
        BPDF_PERF_PAGES=str(pages),
        BPDF_PERF_INPUT=str(pdf),
        TESSDATA_PREFIX=str(ROOT / "src-tauri/resources/runtime/tessdata"),
    )
    command = [
        "cargo", "test", "--release", "--locked", "--manifest-path", "mobile/Cargo.toml",
        "--test", test, "--", "--ignored", "--nocapture",
    ]
    if lan:
        command.append("repeat_and_roundtrip")
    log = sp.check_output(command, env=env, cwd=tree, text=True)
    if lan:
        metrics = {
            key: dict(samples=int(n), median_ns=int(median), p95_ns=int(p95))
            for key, n, median, p95 in re.findall(
                r"([\w-]+) n=(\d+) median_ns=(\d+) p95_ns=(\d+)", log
            )
        }
    else:
        metrics = {
            key: dict(samples=11, median_ns=int(median), max_ns=int(maximum))
            for key, median, maximum in re.findall(r"METRIC (\w+) (\d+) (\d+)", log)
        }
    if len(metrics) != (6 if lan else 8):
        raise RuntimeError(f"Incomplete {name} measurements")
    return metrics


def main():
    global BASELINE, WORK
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("baseline", "candidate"))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--pages", type=int, choices=(100, 1000), default=100)
    mode.add_argument("--lan", action="store_true", help="Three-page local TLS exchange")
    parser.add_argument("--baseline",choices=BASELINES,default="dev9")
    options = parser.parse_args()
    BASELINE=options.baseline
    if BASELINE!="dev9":
        WORK=WORK/BASELINE
    WORK.mkdir(parents=True, exist_ok=True)
    pages = 3 if options.lan else options.pages
    pdf = fixture_for(pages)
    digest = hashlib.sha256(pdf.read_bytes()).hexdigest()
    runs = {}
    for name in ("baseline", "candidate"):
        if options.only and options.only != name:
            continue
        metrics = measure(name, pdf, pages, options.lan)
        if hashlib.sha256(pdf.read_bytes()).hexdigest() != digest:
            raise RuntimeError("Benchmark changed the original PDF")
        result = dict(input_sha256=digest, pages=pages, metrics=metrics)
        suffix = "lan" if options.lan else str(pages)
        (WORK / f"{name}-{suffix}.json").write_text(json.dumps(result, indent=2))
        runs[name] = metrics
        print(name, metrics)
    if not options.only:
        for key, old in runs["baseline"].items():
            ratio = old["median_ns"] / runs["candidate"][key]["median_ns"]
            print(key, round(ratio, 2))


if __name__ == "__main__":
    main()
