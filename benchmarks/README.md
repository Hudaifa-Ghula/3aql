# Is 3aql faster than Python, and easier than C?

19 small programs, each written the same way in 3aql, Python and C, and 17 beginner's mistakes in the three languages. Full tables: [results/linux-cloud.md](results/linux-cloud.md).

![Time in 3aql, C and Python](results/linux-cloud-speed.svg)

## Speed: what we can say

Measured on a shared cloud machine with Linux, with aql 0.4.0, GCC 13.3 and CPython 3.13. Windows has not been measured with this version.

- **Against Python:** in these 19 programs 3aql ran 1.3 to 73 times faster than the same steps in standard Python (CPython). With loops and arithmetic it was usually 12 to 73 times, with texts 1.3 to 8.
- **Against C:** 3aql took about the same time in 8 programs, less in 2 and more in 9. In the 2 it is the library that differs: `printf` against the printing of 3aql, and `strtoll` against its reading of numbers.

These are results of these programs, not of the languages. Yours can be different.

### Where 3aql loses

![Time of 3aql divided by time of C](results/linux-cloud-against-c.svg)

- **Fibonacci, 36 times slower than C, or 2.4 times.** 3aql needs a GCC flag, `-fno-optimize-sibling-calls`, to notice a function that calls itself for ever. With the same flag, GCC finds a way to leave out most of the calls in the C program. People who write C don't use this flag, and without it C is 2.4 times faster. In the other recursive program, C is 1.12 times faster with the flag and 1.41 without. No other program changed by more than a few percent.
- **Changing every element of a list, 3.4 times slower than C.** GCC changes several elements at once in C. In 3aql each one is checked.
- **Whole-number division, 3.3 times slower than C.** 3aql has no such operation. `عدد(س / 2)` goes through a decimal number.
- **Sorting, 2.2 times slower than C, and changing one element of a copy, 1.8 times.** Each use of an element checks its index, and each change checks whether another variable shares the list.
- **Building Arabic texts, 1.5 times slower than C.**
- **Building the program takes longer:** 60 ms for a greeting and 0.15 to 0.7 seconds for these programs. C took 25 to 50 ms, and Python doesn't build. So the greeting is ready in 10 ms with Python and 60 ms with 3aql.
- **Python's own `sort` wins on long lists.** 3aql has no built-in sort. Insertion sort in 3aql took 23 ms with lists of 1,000 against 35 ms for `sort`, but 82 against 38 with 4,000, and 338 against 42 with 16,000. Going over a list with `sum` and printing with `join` are also much faster than ordinary Python loops, and there 3aql stayed 14 and 6 times faster.

We didn't compare with PyPy, NumPy, Numba or other languages. They can be much faster than CPython.

## Ease: what we can say

No test here shows that people find 3aql easier than C. That needs people: for example, two groups of beginners with the same tasks, and a count of what they finish. We looked at something smaller, what happens after a mistake:

![What happens after a mistake](results/linux-cloud-mistakes.svg)

- **3aql** refused 8 of the 17 programs before they ran, stopped 5 with a message in Arabic that gives the line, and did what was meant in 3. It gave a wrong answer without a word in 1: a function that changes a list it is given changes only its own copy, unless `مرجع` is written.
- **C** gave a wrong answer without a word in 3 and crashed without a word in 1. It gave a warning in 9, refused 3 and did what was meant in 1. The warnings need `-Wall -Wextra`, and two of them also need `-O2`. The program runs all the same.
- **Python** gave a wrong answer without a word in 2 and hid the mistake in 1. It stopped 8 with a message, refused 2 and did what was meant in 4. One of those is a number too large for 3aql, which Python calculates.

We chose the mistakes, so other choices would give other counts, and the counts of the three languages should not be used as a score.

The 19 speed programs are 250 lines in 3aql, 421 in C and 236 in Python. Nine of the 3aql programs have a list of about 1,000 values written out, because 3aql can't make a list of a chosen length. With those, 3aql has 20,051 words against 2,881 in C and 1,607 in Python. Without them it has 1,451.

### What is harder in 3aql

3aql can't do these yet, and Python can: make a list of a chosen length, add an element to a list, join lists or sort them, use a dictionary, take a letter out of a text, read a file, give a random number, or use a library. A program that needs one of them is easier to write in Python, and some are possible only in C or Python.

## How it was measured

- The three versions of a program use the same steps, the same input and 64-bit numbers of the same range. Python uses ordinary loops; the versions with its own functions are the `.builtin.py` files.
- 3aql and C are built by the same GCC with the same flags, the ones `aql build` uses. The tables also have C without the flag that only 3aql needs.
- All outputs are compared before anything is timed and after every run. A program reads its size when it starts, so nothing can be calculated while it is built.
- 12 runs after one that isn't counted, the languages taking turns, on one processor. The tables give the median and the width of the middle half of the runs.
- The time is from start to exit. The tables also have the work alone, which leaves out a run with n = 1, and the time to build.
- Memory is the most that was in use. The number of copied lists comes from a build that counts them.

**The programs don't do the same checks.** 3aql stops at a number that is too large, a wrong index, a division by zero, endless recursion and a decimal that is not finite. The C programs check none of these. Python checks the index, the division and the depth of calls, and its whole numbers have no limit.

**Against aql 0.2.1**, from before classes, run in turns with the others on the 18 programs it understands: the integer loop is 4% slower and whole-number division 3%, Takeuchi is 15% faster and printing 11%, and the rest are within 2%. Fibonacci had become 14% slower with exactly the same instructions, only because they had moved to another place in the program. 3aql now gives its functions a fixed alignment, and the difference is gone.

## Run it yourself

You need Python 3.9 or later and GCC or Clang.

```powershell
cargo build --release
python benchmarks\run.py
python benchmarks\ease.py
python benchmarks\report.py benchmarks\results\local.json
```

It takes about 12 minutes. Close other programs first. `--quick` tries everything in a minute, `--only list,sort` runs some of the programs, and `AQL_CC` chooses the compiler, and `--before` takes an older `aql` to compare with. On Windows the scripts have not been run yet.
