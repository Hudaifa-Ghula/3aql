"""Tables and charts from the results of run.py and ease.py.

    python benchmarks/report.py benchmarks/results/local.json
"""

import json
import math
import statistics
import sys
from html import escape
from pathlib import Path

HERE = Path(__file__).resolve().parent
TITLES = {
    "integers": "Integer loop with conditions",
    "halving": "Whole-number division (Collatz)",
    "decimals": "Decimal arithmetic (Mandelbrot)",
    "recursion": "Recursion with repeated calls (Fibonacci)",
    "calls": "Recursion (Takeuchi)",
    "list": "Going over a list",
    "sort": "Insertion sort",
    "table": "Table of 300,000 numbers",
    "words": "Comparing and measuring Arabic words",
    "texts": "Building Arabic texts",
    "objects": "Object with a checked property",
    "parse_once": "Texts to numbers, once",
    "parse_always": "Texts to numbers, every round",
    "parameter": "Large list as a parameter",
    "assign": "Copy a list, only read it",
    "assign_one": "Copy a list, change one element",
    "assign_many": "Copy a list, change every element",
    "output": "Printing 800,000 lines",
    "startup": "Greeting (start and stop)",
}
INK, SOFT, GRID = "#191919", "#666666", "#e4e4e4"
BLUE, ORANGE, AQUA, RED = "#257de0", "#f47230", "#00b894", "#dc3c3d"
FONT = "system-ui, 'Segoe UI', Arial, sans-serif"


def main():
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "results" / "local.json"
    results = json.loads(path.read_text(encoding="utf-8"))
    ease_path = HERE / "results" / "ease.json"
    ease = json.loads(ease_path.read_text(encoding="utf-8")) if ease_path.exists() else None
    rows = [row(key, value) for key, value in results["programs"].items()]
    charts = {"speed": speed(rows, results["environment"]), "against-c": against_c(rows, results["environment"])}
    if ease:
        charts["mistakes"] = mistakes(ease["mistakes"])
    for name, chart in charts.items():
        path.with_name(f"{path.stem}-{name}.svg").write_text(chart, encoding="utf-8")
    text = tables(path.stem, results, rows, ease)
    path.with_suffix(".md").write_text(text, encoding="utf-8")
    print(f"Written: {path.with_suffix('.md')} and {len(charts)} charts")


def row(key, value):
    runs = value["runs"]
    middle = lambda language, part="full_ms": statistics.median(runs[language][part])
    # What is left without starting, stopping and the smallest amount of work.
    work = lambda language: middle(language) - middle(language, "least_ms")
    found = {
        "key": key,
        "title": TITLES.get(key, key),
        "n": value["n"],
        "full": {language: middle(language) for language in runs},
        "spread": {language: spread(runs[language]["full_ms"]) for language in runs},
        "memory": {language: runs[language]["memory_kb"] / 1024 for language in runs},
        "build": {language: statistics.median(times) for language, times in value["build_ms"].items()},
        "copies": value.get("copies"),
        "work": {language: work(language) for language in runs} if value["n"] > 1 else None,
    }
    found["speedup"] = found["full"]["python"] / found["full"]["aql"]
    found["to_c"] = found["full"]["aql"] / found["full"]["c"]
    return found


def spread(times):
    """The middle half of the runs, as a part of the median."""
    low, _, high = statistics.quantiles(times, n=4, method="inclusive")
    return (high - low) / statistics.median(times)


def svg(width, height, title, about, body):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" role="img" '
        f'aria-label="{escape(title)}" font-family="{FONT}" font-size="13">\n'
        f'<rect width="{width}" height="{height}" fill="#ffffff"/>\n'
        + text(20, 30, title, INK, size=18, weight=600)
        + text(20, 52, about, SOFT)
        + body
        + "</svg>\n"
    )


def text(x, y, words, color=INK, anchor="start", size=13, weight=400):
    return (
        f'<text x="{x:.1f}" y="{y:.1f}" fill="{color}" text-anchor="{anchor}" '
        f'font-size="{size}" font-weight="{weight}">{escape(str(words))}</text>\n'
    )


def dot(x, y, color, about):
    return (
        f'<circle cx="{x:.1f}" cy="{y:.1f}" r="6" fill="{color}" stroke="#ffffff" stroke-width="2">'
        f"<title>{escape(about)}</title></circle>\n"
    )


def line(x1, y1, x2, y2, color=GRID, width=1):
    return f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{color}" stroke-width="{width}"/>\n'


def number(value):
    return f"{value:,.0f}" if value >= 100 else f"{value:.1f}" if value >= 9.95 else f"{value:.2g}"


def made_on(used):
    """The line under a chart, which has to be true wherever the chart goes."""
    compiler = used["compiler"].split("(")[0].strip() + " " + used["compiler"].split()[-1]
    parts = [used["aql"], compiler, used["python"], used["processor"], used.get("note"), used["date"]]
    return "  ·  ".join(part for part in parts if part)


def speed(rows, used):
    rows = sorted(rows, key=lambda row: -row["speedup"])
    left, right, top, step = 300, 800, 112, 28
    bottom = top + step * len(rows)
    times = [time for row in rows for key, time in row["full"].items() if key in ("aql", "c", "python")]
    low, high = math.floor(math.log10(min(times))), math.ceil(math.log10(max(times)))
    at = lambda time: left + (math.log10(time) - low) / (high - low) * (right - left)
    body = ""
    for power in range(low, high + 1):
        x = at(10**power)
        body += line(x, top - 14, x, bottom - 8) + text(x, bottom + 12, f"{10**power:,g} ms", SOFT, "middle")
    for index, (name, color) in enumerate((("C", AQUA), ("3aql", BLUE), ("Python", ORANGE))):
        x = left + index * 80
        body += dot(x, 76, color, name) + text(x + 12, 80.5, name)
    body += text(20, bottom + 40, made_on(used), SOFT, size=12)
    body += text(right + 108, 88, "Python ÷ 3aql", SOFT, "end")
    for index, row in enumerate(rows):
        y = top + index * step
        body += text(left - 20, y + 4.5, row["title"], anchor="end")
        body += line(at(min(row["full"]["aql"], row["full"]["c"])), y, at(row["full"]["python"]), y, "#d0d0d0", 2)
        for key, color, name in (("python", ORANGE, "Python"), ("c", AQUA, "C"), ("aql", BLUE, "3aql")):
            time = row["full"][key]
            body += dot(at(time), y, color, f"{row['title']}, {name}: {time:.1f} ms")
        body += text(right + 108, y + 4.5, f"{number(row['speedup'])}×", anchor="end", weight=600)
    return svg(
        930, bottom + 58, f"Time of {len(rows)} programs in C, 3aql and Python",
        "The whole program, median. Further left is faster. Each line of the scale is 10 times the one before.", body,
    )


def against_c(rows, used):
    rows = sorted(rows, key=lambda row: -row["to_c"])
    left, right, top, step = 300, 830, 96, 28
    bottom = top + step * len(rows)
    marks = [value for value in (0.03125, 0.0625, 0.125, 0.25, 0.5, 1, 2, 4, 8, 16, 32, 64, 128, 256, 512)]
    low = max(value for value in marks if value <= min(row["to_c"] for row in rows) * 0.7)
    high = min(value for value in marks if value >= max(row["to_c"] for row in rows))
    at = lambda ratio: left + math.log(ratio / low) / math.log(high / low) * (right - left)
    body = ""
    for value in marks:
        if low <= value <= high:
            body += line(at(value), top - 14, at(value), bottom - 8)
            body += text(at(value), bottom + 12, "same" if value == 1 else f"{value:g}×", SOFT, "middle")
    for index, row in enumerate(rows):
        y, ratio = top + index * step, row["to_c"]
        color = RED if ratio > 1.05 else BLUE if ratio < 0.95 else "#8a8a8a"
        body += text(left - 20, y + 4.5, row["title"], anchor="end")
        body += line(at(1), y, at(ratio), y, color, 3)
        body += dot(at(ratio), y, color, f"{row['title']}: {ratio:.2f} times the time of C")
        place = (at(ratio) + 12, "start") if ratio >= 0.95 else (at(ratio) - 12, "end")
        body += text(place[0], y + 4.5, f"{ratio:.2f}×" if ratio < 10 else f"{ratio:.0f}×", anchor=place[1])
    body += line(at(1), top - 14, at(1), bottom - 8, SOFT)
    body += text(20, bottom + 40, made_on(used), SOFT, size=12)
    return svg(
        930, bottom + 58, "Where 3aql is slower than C, and where it is not",
        "Time of 3aql ÷ time of C, whole program. Red: C is faster. Blue: 3aql is faster. Gray: within 5%.", body,
    )


OUTCOMES = {
    # Shown as: sign, words, color.
    "refused before it runs": ("✓", "Refused before it runs", "#0aac23"),
    "does what was meant": ("✓", "Does what was meant", "#0aac23"),
    "stops with a message": ("■", "Stops with a message", "#257de0"),
    "works, and the mistake stays hidden": ("!", "Mistake stays hidden", "#fbb315"),
    "warning, and it still runs": ("!", "Warning, still runs", "#fbb315"),
    "never ends, no word about it": ("✕", "Never ends, says nothing", "#dc3c3d"),
    "crashes without an explanation": ("✕", "Crashes, no explanation", "#dc3c3d"),
    "wrong or missing answer, no word about it": ("✕", "Wrong, says nothing", "#dc3c3d"),
}


def mistakes(found):
    columns, top, step = (330, 530, 730), 104, 30
    body = ""
    for x, name in zip(columns, ("3aql", "C with -O2 -Wall -Wextra", "Python")):
        body += text(x, 80, name, weight=600)
    for index, entry in enumerate(found.values()):
        y = top + index * step
        body += line(20, y + 11, 910, y + 11) + text(20, y + 4, entry["title"])
        for x, language in zip(columns, ("aql", "c", "python")):
            sign, words, color = OUTCOMES[entry[language]["outcome"]]
            body += f'<circle cx="{x + 7}" cy="{y - 0.5}" r="8" fill="{color}"/>\n'
            body += text(x + 7, y + 4, sign, INK if sign == "!" else "#ffffff", "middle", 11, 700)
            body += text(x + 22, y + 4, words)
    return svg(
        930, top + step * len(found) + 4, "What happens after a beginner's mistake",
        f"{len(found)} mistakes that we chose, written the natural way in each language, and run.", body,
    )


def tables(stem, results, rows, ease):
    used = results["environment"]
    out = [
        f"# Results: {stem}",
        "",
        "Made by `benchmarks/report.py`. What the numbers mean, and what they don't: [benchmarks/README.md](../README.md).",
        "",
        f"![Time in 3aql, C and Python]({stem}-speed.svg)",
        "",
        f"![Time of 3aql divided by time of C]({stem}-against-c.svg)",
        "",
        "## Computer and tools",
        "",
        "| | |",
        "|---|---|",
    ]
    names = {
        "date": "Date", "system": "System", "processor": "Processor", "processors": "Processors seen",
        "memory_mb": "Memory (MB)", "aql": "3aql", "before": "Older 3aql", "compiler": "C compiler, for 3aql and C",
        "flags": "Flags, for 3aql and C", "python": "Python", "rounds": "Measured runs of each program",
        "warmups": "Runs before them that are not counted", "note": "Note", "remeasured": "Measured again",
    }
    out += [f"| {name} | {used[key]} |" for key, name in names.items() if used.get(key) is not None]
    out += [
        "",
        "## Whole program",
        "",
        "From start to exit, median in ms. ± is the width of the middle half of the runs.",
        "",
        "| Program | n | 3aql | C | Python | Python ÷ 3aql | 3aql ÷ C |",
        "|---|--:|--:|--:|--:|--:|--:|",
    ]
    cell = lambda row, key: f"{row['full'][key]:.1f} ±{row['spread'][key]:.0%}"
    for row in rows:
        out.append(
            f"| {row['title']} (`{row['key']}`) | {row['n']:,} | {cell(row, 'aql')} | {cell(row, 'c')} "
            f"| {cell(row, 'python')} | {number(row['speedup'])} | {row['to_c']:.2f} |"
        )
    out += [
        "",
        "After every change a 3aql program is built again. Building and running it once, against Python:",
        "",
        "| Program | 3aql, build and run | Python | Faster |",
        "|---|--:|--:|---|",
    ]
    for row in rows:
        both = row["build"]["aql"] + row["full"]["aql"]
        python = row["full"]["python"]
        out.append(f"| {row['title']} | {both:.0f} | {python:.0f} | {'3aql' if both < python else 'Python'} |")
    builtin = [row for row in rows if "builtin" in row["full"]]
    if builtin:
        out += [
            "",
            "Python programmers would use a built-in function for some of these. The same work with it:",
            "",
            "| Program | Python with the built-in | ÷ 3aql |",
            "|---|--:|--:|",
        ]
        for row in builtin:
            out.append(f"| {row['title']} | {cell(row, 'builtin')} | {number(row['full']['builtin'] / row['full']['aql'])} |")
    lengths = results.get("sort_lengths")
    if lengths:
        out += [
            "",
            "Insertion sort gets slower with the square of the length, and Python's `sort` doesn't. About as many elements in all:",
            "",
            "| Elements in a list | Insertion sort in 3aql | Insertion sort in C | `sort` in Python |",
            "|--:|--:|--:|--:|",
        ]
        for length, found in lengths.items():
            times = [statistics.median(found["runs"][key]["full_ms"]) for key in ("aql", "c", "builtin")]
            out.append(f"| {int(length):,} | " + " | ".join(f"{time:.1f}" for time in times) + " |")
    if all("c_plain" in row["full"] for row in rows):
        out += [
            "",
            "## C without the flag that 3aql needs",
            "",
            "`-fno-optimize-sibling-calls` lets 3aql notice a function that calls itself for ever. People who write C don't use it. "
            "The C programs with `-O2` alone:",
            "",
            "| Program | C | C, `-O2` alone | 3aql ÷ C | 3aql ÷ C, `-O2` alone |",
            "|---|--:|--:|--:|--:|",
        ]
        for row in rows:
            plain = row["full"]["c_plain"]
            out.append(
                f"| {row['title']} | {cell(row, 'c')} | {cell(row, 'c_plain')} | {row['to_c']:.2f} "
                f"| {row['full']['aql'] / plain:.2f} |"
            )
    if used.get("before"):
        out += [
            "",
            f"## Against {used['before']}",
            "",
            "The same programs, built by the older version and run in turns with the others.",
            "",
            f"| Program | {used['before']} | {used['aql']} | Change |",
            "|---|--:|--:|--:|",
        ]
        for row in rows:
            if "before" in row["full"]:
                change = row["full"]["aql"] / row["full"]["before"] - 1
                out.append(f"| {row['title']} | {cell(row, 'before')} | {cell(row, 'aql')} | {change:+.0%} |")
            else:
                out.append(f"| {row['title']} | can't build it | {cell(row, 'aql')} | |")
    out += [
        "",
        "## Work alone",
        "",
        "The same, minus a run with n = 1. This leaves out starting, stopping and what is done once.",
        "",
        "| Program | 3aql | C | Python | Python ÷ 3aql | 3aql ÷ C |",
        "|---|--:|--:|--:|--:|--:|",
    ]
    for row in rows:
        if row["work"]:
            aql, c, python = (row["work"][key] for key in ("aql", "c", "python"))
            to_c = f"{aql / c:.2f}" if c > 0.2 else "C too short to tell"
            out.append(f"| {row['title']} | {aql:.1f} | {c:.1f} | {python:.1f} | {number(python / aql)} | {to_c} |")
    out += [
        "",
        "## Building, memory and copies",
        "",
        "Building is the median in ms from source to program; for 3aql it includes the C compiler. Python has no such step. "
        "Memory is the most that was in use, in MB. Copies are lists that 3aql copied, from a build that counts them.",
        "",
        "| Program | Build 3aql | Build C | Memory 3aql | Memory C | Memory Python | Lists copied | Elements copied |",
        "|---|--:|--:|--:|--:|--:|--:|--:|",
    ]
    for row in rows:
        copies = row["copies"] or {"lists": "", "elements": ""}
        shown = [f"{value:,}" if value != "" else "" for value in (copies["lists"], copies["elements"])]
        memory = " | ".join(f"{row['memory'][key]:.1f}" for key in ("aql", "c", "python"))
        out.append(f"| {row['title']} | {row['build']['aql']:.0f} | {row['build']['c']:.0f} | {memory} | {shown[0]} | {shown[1]} |")
    if ease:
        out += ["", "## Mistakes", "", f"![What happens after a mistake]({stem}-mistakes.svg)", ""]
        out += ["| Mistake | 3aql | C | Python |", "|---|---|---|---|"]
        for name, entry in ease["mistakes"].items():
            cells = " | ".join(entry[key]["outcome"] for key in ("aql", "c", "python"))
            out.append(f"| {entry['title']} (`{name}`) | {cells} |")
        total = lambda key, what: sum(size[key][what] for size in ease["size"].values())
        out += [
            "",
            "## Length",
            "",
            f"All {len(ease['size'])} speed programs together. A word is a name, a number, a text or one symbol. "
            "3aql can't make a list of a chosen length, so nine of its programs have about 1,000 values written out.",
            "",
            "| | 3aql | C | Python |",
            "|---|--:|--:|--:|",
        ]
        names = {
            "lines": "Lines",
            "words": "Words, where a list of equal values counts as one",
            "all_words": "Words, all of them",
        }
        for what, name in names.items():
            out.append(f"| {name} | {total('aql', what):,} | {total('c', what):,} | {total('python', what):,} |")
    return "\n".join(out) + "\n"


main()
