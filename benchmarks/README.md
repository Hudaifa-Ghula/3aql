# Is 3aql faster than Python, and easier than C?

19 small programs, each written the same way in 3aql, Python and C, and 16 beginner's mistakes in the three languages. Full tables: [results/linux-cloud.md](results/linux-cloud.md).

![Time in 3aql, C and Python](results/linux-cloud-speed.svg)

## Speed: what we can say

Measured on a shared cloud machine with Linux, with aql 0.4.0, GCC 13.3 and CPython 3.13. Windows has not been measured with this version.

- **Against Python:** 3aql was faster in all 19 programs, from 1.3 times (building Arabic texts) to 75 times (insertion sort). With loops and arithmetic it was usually 12 to 75 times, with texts 1.3 to 7.
- **Against C:** 3aql took about the same time in 8 programs, less in 3 and more in 8.

These are results of these programs, not of the languages. Yours can be different.

### Where 3aql loses

![Time of 3aql divided by time of C](results/linux-cloud-against-c.svg)

- **Fibonacci, 39 times slower than C.** GCC sees that the C function asks for the same numbers again and leaves most of the calls out. 3aql checks every addition and the depth of the calls, so GCC can't. In a recursion where calls don't repeat, 3aql was 1.12 times slower.
- **Changing every element of a list, 3.5 times slower than C.** GCC changes several elements at once in C. In 3aql each one is checked.
- **Whole-number division, 3.3 times slower than C.** 3aql has no such operation. `عدد(س / 2)` goes through a decimal number.
- **Sorting, 2.1 times slower than C, and changing one element of a copy, 1.8 times.** Each use of an element checks its index, and each change checks whether another variable shares the list.
- **Building takes longer:** 60 ms for a greeting and 0.15 to 0.7 seconds for these programs. C took 30 to 45 ms, and Python doesn't build. So the greeting is ready in 10 ms with Python and 60 ms with 3aql.
- **Python's own functions are much faster than Python's loops.** `sort` took 1.6 times as long as our insertion sort in 3aql, on lists of 1000. The time of insertion sort grows with the square of the length, so we expect `sort` to win on much longer lists; we didn't measure that. 3aql has no built-in sort.

We didn't compare with PyPy, NumPy, Numba or other languages. They can be much faster than CPython.

## Ease: what we can say

No test here shows that people find 3aql easier than C. That needs people: for example, two groups of beginners with the same tasks, and a count of what they finish. We looked at something smaller, what happens after a mistake:

![What happens after a mistake](results/linux-cloud-mistakes.svg)

- **3aql** refused 8 of the 16 programs before they ran, stopped 5 with a message in Arabic that gives the line, and did what was meant in 3.
- **C** gave a wrong answer without a word in 5 and crashed without a word in 1. It gave a warning in 7, only because `-Wall -Wextra` was on, and refused 3.
- **Python** gave a wrong answer without a word in 2 and hid the mistake in 1. It stopped 8 with a message, refused 2 and did what was meant in 3. One of those is a number too large for 3aql, which Python calculates.

We chose the mistakes, so other choices would give other counts. The 19 speed programs are 250 lines in 3aql, 427 in C and 236 in Python.

### What is harder in 3aql

3aql can't do these yet, and Python can: add an element to a list, join lists or sort them, use a dictionary, take a letter out of a text, read a file, give a random number, or use a library. A program that needs one of them is easier to write in Python, and some are possible only in C or Python.

## How it was measured

- The three programs use the same steps, the same input and 64-bit numbers of the same range. Python uses ordinary loops; the versions with its own functions are the `.builtin.py` files.
- 3aql and C are built by the same GCC with the same flags, the ones `aql build` uses.
- All outputs are compared before anything is timed and after every run. A program reads its size when it starts, so nothing can be calculated while it is built.
- 12 runs after one that isn't counted, the languages taking turns, on one processor. The tables give the median and the width of the middle half of the runs.
- The time is from start to exit. The tables also have the work alone, which leaves out a run with n = 1, and the time to build.
- Memory is the most that was in use. The number of copied lists comes from a build that counts them.

**The programs don't do the same checks.** 3aql stops at a number that is too large, a wrong index, a division by zero, endless recursion and a decimal that is not finite. The C programs check none of these. Python checks the index, the division and the depth of calls, and its whole numbers have no limit.

aql 0.2.1, from before classes, was run on the same machine with the 18 programs it understands. We saw no program get slower in a way that repeated.

## Run it yourself

You need Python 3.9 or later and GCC or Clang.

```powershell
cargo build --release
python benchmarks\run.py
python benchmarks\ease.py
python benchmarks\report.py benchmarks\results\local.json
```

It takes about 10 minutes. Close other programs first. `--quick` tries everything in a minute, `--only list,sort` runs some of the programs, and `AQL_CC` chooses the compiler. On Windows the scripts have not been run yet.
