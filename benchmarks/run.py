"""Compares 3aql with CPython and hand-written C on the programs in programs/.

    cargo build --release
    python benchmarks/run.py                     every program, about 10 minutes
    python benchmarks/run.py --only list,sort    some of them
    python benchmarks/run.py --quick             small and few runs, to try it out

It needs Python 3.9 or later and GCC or Clang: AQL_CC, or `gcc`. The outputs of
all languages are compared before anything is timed, and again after every run.
`python benchmarks/report.py FILE.json` turns the results into tables and
charts.
"""

import argparse
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROGRAMS = HERE / "programs"
WINDOWS = os.name == "nt"

# What each program is given as `n`: its number of rounds, or its size.
SIZES = {
    "integers": 12_000_000,
    "halving": 250_000,
    "decimals": 1000,
    "recursion": 35,
    "calls": 9,
    "list": 80_000,
    "sort": 120,
    "table": 40,
    "words": 4_000_000,
    "texts": 6_000_000,
    "objects": 8_000_000,
    "parse_once": 40_000,
    "parse_always": 20_000,
    "parameter": 8_000_000,
    "assign": 12_000_000,
    "assign_one": 1_500_000,
    "assign_many": 30_000,
    "output": 800_000,
    "startup": 0,
}
# These read 1000 numbers after `n`.
WITH_NUMBERS = {"parse_once", "parse_always"}
# The flags `aql build` uses, so both C programs are built the same way.
FLAGS = ["-std=c11", "-O2", "-fno-optimize-sibling-calls"]
LINK = ["-lm"] + (["-Wl,--stack,67108864"] if WINDOWS else [])


def main():
    options = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    options.add_argument("--only", help="programs, with commas between them")
    options.add_argument("--rounds", type=int, default=12, help="measured runs of each program (12)")
    options.add_argument("--languages", default="aql,c,python,builtin")
    options.add_argument("--quick", action="store_true", help="a tenth of the work, 3 runs")
    options.add_argument("--note", help="something to know about this computer")
    options.add_argument("--aql", default=os.environ.get("AQL"), help="another aql program")
    options.add_argument("--out", type=Path, default=HERE / "results" / "local.json")
    options = options.parse_args()
    chosen = options.only.split(",") if options.only else list(SIZES)
    languages = options.languages.split(",")
    rounds = 3 if options.quick else options.rounds

    name = "aql.exe" if WINDOWS else "aql"
    aql = options.aql or HERE.parent / "target" / "release" / name
    aql = shutil.which(str(aql)) or sys.exit(f"{aql} is missing. Run: cargo build --release")
    compiler = shutil.which(os.environ.get("AQL_CC", "gcc")) or sys.exit("No C compiler. Set AQL_CC.")
    os.environ["AQL_CC"] = compiler
    if hasattr(os, "sched_setaffinity"):
        # One processor for all, so no run moves between two.
        os.sched_setaffinity(0, {max(os.sched_getaffinity(0))})

    results = {"environment": environment(aql, compiler, rounds), "programs": {}}
    if options.note:
        results["environment"]["note"] = options.note
    with tempfile.TemporaryDirectory(prefix="aql-benchmark-") as folder:
        work = Path(folder)
        launch = None
        if not WINDOWS:
            launch = work / "launch"
            subprocess.run([compiler, "-O2", "-o", launch, HERE / "launch.c"], check=True)
        for program in chosen:
            size = SIZES[program] // (10 if options.quick and program not in ("recursion", "calls") else 1)
            print(f"{program}: ", end="", flush=True)
            result = measure(program, size, languages, rounds, work, launch, aql, compiler)
            results["programs"][program] = result
            medians = ((key, statistics.median(runs["full_ms"])) for key, runs in result["runs"].items())
            print(", ".join(f"{key} {median:.1f} ms" for key, median in medians), flush=True)
    options.out.parent.mkdir(parents=True, exist_ok=True)
    options.out.write_text(json.dumps(results, indent=1) + "\n", encoding="utf-8")
    print(f"Written to {options.out}")


def measure(program, size, languages, rounds, work, launch, aql, compiler):
    commands, builds = {}, {}
    if "aql" in languages:
        exe = work / f"{program}-aql.exe"
        builds["aql"] = [aql, "build", PROGRAMS / f"{program}.aql", "-o", exe]
        commands["aql"] = [exe]
    if "c" in languages:
        exe = work / f"{program}-c.exe"
        builds["c"] = [compiler, *FLAGS, "-o", exe, PROGRAMS / f"{program}.c", *LINK]
        commands["c"] = [exe]
    if "python" in languages:
        commands["python"] = [sys.executable, PROGRAMS / f"{program}.py"]
    builtin = PROGRAMS / f"{program}.builtin.py"
    if "builtin" in languages and builtin.exists():
        commands["builtin"] = [sys.executable, builtin]

    build_ms = {key: [] for key in builds}
    for attempt in range(rounds + 1):
        for key, command in builds.items():
            start = time.perf_counter()
            built = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            if built.returncode != 0:
                sys.exit(built.stdout.decode("utf-8"))
            if attempt > 0:
                build_ms[key].append((time.perf_counter() - start) * 1000)

    inputs = {}
    for label, n in (("full", size), ("least", min(size, 1))):
        inputs[label] = work / f"{program}-{label}.txt"
        numbers = random_numbers() if program in WITH_NUMBERS else []
        inputs[label].write_text("\n".join(map(str, [n, *numbers])) + "\n", encoding="ascii")

    runs = {key: {"full_ms": [], "least_ms": [], "memory_kb": 0} for key in commands}
    expected = {}
    # The first round checks the outputs and warms up. It is not counted.
    for attempt in range(rounds + 1):
        order = list(commands)
        order = order[attempt % len(order):] + order[: attempt % len(order)]
        for label, given in inputs.items():
            for key in order:
                took, memory, output = run(commands[key], given, work, launch)
                if output != expected.setdefault(label, output):
                    sys.exit(f"{program}: the output of {key} is different")
                if attempt > 0:
                    runs[key][f"{label}_ms"].append(took)
                    if label == "full":
                        runs[key]["memory_kb"] = max(runs[key]["memory_kb"], memory)
    result = {"n": size, "build_ms": build_ms, "runs": runs}
    if "aql" in languages:
        result["copies"] = copies(program, inputs["full"], work, aql, compiler)
    return result


def run(command, given, work, launch):
    """Wall time in ms from start to exit, peak memory in KB, and the output."""
    output, report = work / "output", work / "report"
    environment = {**os.environ, "PYTHONUTF8": "1", "PYTHONDONTWRITEBYTECODE": "1"}
    with open(given, "rb") as stdin, open(output, "wb") as stdout:
        if launch is None:
            start = time.perf_counter()
            child = subprocess.Popen(command, stdin=stdin, stdout=stdout, env=environment)
            status = child.wait()
            took = (time.perf_counter() - start) * 1000
            memory = windows_memory(child)
        else:
            subprocess.run([launch, report, *command], stdin=stdin, stdout=stdout, env=environment, check=True)
            nanoseconds, memory, status = map(int, report.read_text().split())
            took = nanoseconds / 1e6
    if status != 0:
        sys.exit(f"{command} ended with {status}")
    # Python writes the line ends of the system.
    return took, memory, output.read_bytes().replace(b"\r\n", b"\n")


def windows_memory(child):
    import ctypes
    from ctypes import wintypes

    class Counters(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
            (name, ctypes.c_size_t)
            for name in ("peak", "now", "a", "b", "c", "d", "pages", "peak_pages")
        ]

    counters = Counters(size=ctypes.sizeof(Counters))
    query = ctypes.WinDLL("kernel32").K32GetProcessMemoryInfo
    query.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD]
    found = query(int(child._handle), ctypes.byref(counters), counters.size)
    return counters.peak // 1024 if found else 0


def copies(program, given, work, aql, compiler):
    """Lists and elements copied by 3aql, from a build that counts them."""
    source, exe = work / "counted.c", work / "counted.exe"
    command = [aql, "build", PROGRAMS / f"{program}.aql", "--emit-c"]
    source.write_bytes(subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout)
    subprocess.run([compiler, *FLAGS, "-DAQL_COUNT_MEMORY", "-o", exe, source, *LINK], check=True)
    with open(given, "rb") as stdin:
        ended = subprocess.run([exe], stdin=stdin, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    found = re.search(rb"copied lists: (\d+), elements: (\d+)", ended.stderr)
    return {"lists": int(found[1]), "elements": int(found[2])} if found else None


def random_numbers():
    x, numbers = 1, []
    for _ in range(1000):
        x = (x * 1103515245 + 12345) % 2147483648
        numbers.append(x % 100000)
    return numbers


def environment(aql, compiler, rounds):
    def first_line(*command):
        return subprocess.run(command, capture_output=True, text=True, encoding="utf-8").stdout.split("\n")[0]

    processor = platform.processor()
    memory = None
    if Path("/proc/cpuinfo").exists():
        names = re.findall(r"model name\s*: (.*)", Path("/proc/cpuinfo").read_text())
        processor = names[0] if names else processor
        memory = int(re.search(r"MemTotal:\s*(\d+)", Path("/proc/meminfo").read_text())[1]) // 1024
    return {
        "date": time.strftime("%Y-%m-%d"),
        "system": platform.platform(),
        "processor": processor,
        "processors": os.cpu_count(),
        "memory_mb": memory,
        "aql": first_line(aql, "--version"),
        "compiler": first_line(compiler, "--version"),
        "flags": " ".join(FLAGS + LINK),
        "python": f"{platform.python_implementation()} {platform.python_version()}",
        "rounds": rounds,
        "warmups": 1,
    }


main()
