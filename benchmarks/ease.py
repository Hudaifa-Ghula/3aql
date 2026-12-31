"""What happens after a beginner's mistake in 3aql, C and Python, and how much
there is to write. Nothing here measures how easy people find a language.

    python benchmarks/ease.py

Every program in mistakes/ holds one mistake, written the natural way in each
language. It is built and run, and what happens is written down by the rules in
`outcome`. C is built with
-O2 as for the speed test, and with -Wall -Wextra, which a beginner has to know
about.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
MISTAKES = HERE / "mistakes"

# What the author meant, for programs that can end without an error.
MEANT = {
    "index": ("Reads one element too many", None),
    "overflow": ("A product too large for 64 bits", "15511210043330985984000000"),
    "division": ("The average of 7 over 2", "3.5"),
    "no_value": ("Prints a variable that never got a value", None),
    "typo": ("A misspelled name", None),
    "text_plus_number": ("Joins a text and a number with +", None),
    "wrong_input": ("The user types a word instead of a number", None),
    "zero": ("The remainder of a division by zero", None),
    "no_result": ("A function that forgets a result on one path", None),
    "one_equals": ("= instead of == in a condition", None),
    "not_closed": ("A bracket or block that is not closed", None),
    "same_text": ("Compares two texts with ==", "متفقان"),
    "copied_list": ("Changes a copy of a list", "1"),
    "changed_parameter": ("A function changes the list it is given", "0"),
    "hidden_branch": ("A type mistake in a branch that does not run", None),
    "endless_calls": ("A function that calls itself for ever", None),
    "missing_argument": ("A call with an argument missing", None),
}
INPUT = {"wrong_input": "عشرون\n", "same_text": "نعم\n"}

PARSE = "import sys; compile(open(sys.argv[1], encoding='utf-8').read(), sys.argv[1], 'exec')"

TIMEOUT = "timeout"
BEFORE = "refused before it runs"
WARNED = "warning, and it still runs"
STOPPED = "stops with a message"
ENDLESS = "never ends, no word about it"
CRASHED = "crashes without an explanation"
WRONG = "wrong or missing answer, no word about it"
HIDDEN = "works, and the mistake stays hidden"
RIGHT = "does what was meant"


def outcome(name, built, ran):
    if built.returncode != 0:
        return BEFORE
    if built.stderr.strip():
        return WARNED
    if ran.returncode == TIMEOUT:
        return ENDLESS
    if ran.returncode != 0:
        return STOPPED if ran.stderr.strip() else CRASHED
    if name == "hidden_branch":
        return HIDDEN
    meant = MEANT[name][1]
    return RIGHT if meant is not None and ran.stdout.strip() == meant else WRONG


def main():
    exe = "aql.exe" if os.name == "nt" else "aql"
    aql = shutil.which(os.environ.get("AQL", HERE.parent / "target" / "release" / exe))
    compiler = shutil.which(os.environ.get("AQL_CC", "gcc"))
    if aql is None or compiler is None:
        sys.exit("Run `cargo build --release`, and set AQL_CC to a C compiler.")
    os.environ.update(AQL_CC=compiler, PYTHONUTF8="1", PYTHONDONTWRITEBYTECODE="1")
    results = {"mistakes": {}, "size": sizes()}
    with tempfile.TemporaryDirectory(prefix="aql-ease-") as folder:
        program = Path(folder) / "program.exe"
        for name, (title, _) in MEANT.items():
            row = {}
            for language, build, start in (
                ("aql", [aql, "build", "-o", program], [program]),
                ("c", [compiler, "-std=c11", "-O2", "-Wall", "-Wextra", "-o", program], [program]),
                ("python", [sys.executable, "-c", PARSE], None),
            ):
                source = MISTAKES / f"{name}.{'py' if language == 'python' else language}"
                program.unlink(missing_ok=True)
                built = call([*build, source])
                if language == "aql" and built.returncode == 0:
                    built.stderr = ""  # It says where the program is.
                ran = None
                if built.returncode == 0:
                    ran = call(start or [sys.executable, source], INPUT.get(name, ""))
                said = built.stderr if ran is None or built.stderr.strip() else ran.stderr
                row[language] = {
                    "outcome": outcome(name, built, ran),
                    "status": None if ran is None else ran.returncode,
                    "output": None if ran is None else ran.stdout.strip()[:80],
                    "said": said.strip().replace(str(MISTAKES) + os.sep, "")[:400],
                }
            results["mistakes"][name] = {"title": title, **row}
            print(f"{title}:", *(f"{key}: {value['outcome']}" for key, value in row.items()), sep="\n    ")
    (HERE / "results").mkdir(exist_ok=True)
    text = json.dumps(results, indent=1, ensure_ascii=False)
    (HERE / "results" / "ease.json").write_text(text + "\n", encoding="utf-8")


def call(command, given=""):
    try:
        return subprocess.run(command, input=given, capture_output=True, encoding="utf-8", errors="replace", timeout=10)
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess(command, TIMEOUT, "", "")


def sizes():
    """Lines and words of the speed programs, which do the same in each
    language. A word is a name, a number, a text or one symbol."""
    word = re.compile(r'"(?:[^"\\]|\\.)*"|\w+|->|[-+*/=!<>&|]=|&&|\|\||\+\+|[^\w\s]')
    found = {}
    for source in sorted((HERE / "programs").glob("*.aql")):
        row = {}
        for language, suffix in (("aql", ".aql"), ("c", ".c"), ("python", ".py")):
            text = source.with_suffix(suffix).read_text(encoding="utf-8")
            text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
            # A list of a thousand equal values also counts as one word.
            short = re.sub(r"\[(\w+|\"\")(، \1){99,}\]", "zeros", text)
            lines = [line for line in text.splitlines() if line.strip()]
            row[language] = {"lines": len(lines), "words": len(word.findall(short)), "all_words": len(word.findall(text))}
        found[source.stem] = row
    return found


main()
