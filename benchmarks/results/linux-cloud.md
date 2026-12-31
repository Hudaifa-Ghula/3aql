# Results: linux-cloud

Made by `benchmarks/report.py`. What the numbers mean, and what they don't: [benchmarks/README.md](../README.md).

![Time in 3aql, C and Python](linux-cloud-speed.svg)

![Time of 3aql divided by time of C](linux-cloud-against-c.svg)

## Computer and tools

| | |
|---|---|
| Date | 2026-12-31 |
| System | Linux-6.18.44-fc-v5796-x86_64-with-glibc2.39 |
| Processor | Intel(R) Xeon(R) Processor @ 2.30GHz |
| Processors seen | 4 |
| Memory (MB) | 16087 |
| 3aql | aql 0.4.0 |
| Older 3aql | aql 0.2.1 |
| C compiler, for 3aql and C | gcc (Ubuntu 13.3.0-6ubuntu2~24.04.2) 13.3.0 |
| Flags, for 3aql and C | -std=c11 -O2 -fno-optimize-sibling-calls -lm |
| Python | CPython 3.13.18 |
| Measured runs of each program | 12 |
| Runs before them that are not counted | 1 |
| Note | shared cloud machine |
| Measured again | `parse_always` and `assign`, the same day. In the full run their Python times were far apart, probably because of other work on the shared machine. They were repeated until the middle half of every language stayed within 10% |

## Whole program

From start to exit, median in ms. ± is the width of the middle half of the runs.

| Program | n | 3aql | C | Python | Python ÷ 3aql | 3aql ÷ C |
|---|--:|--:|--:|--:|--:|--:|
| Integer loop with conditions (`integers`) | 12,000,000 | 64.4 ±0% | 60.1 ±0% | 1555.7 ±2% | 24.1 | 1.07 |
| Whole-number division (Collatz) (`halving`) | 250,000 | 145.0 ±2% | 43.8 ±0% | 1779.3 ±4% | 12.3 | 3.31 |
| Decimal arithmetic (Mandelbrot) (`decimals`) | 1,000 | 49.7 ±3% | 37.0 ±1% | 1371.6 ±4% | 27.6 | 1.34 |
| Recursion with repeated calls (Fibonacci) (`recursion`) | 35 | 32.7 ±1% | 0.9 ±4% | 773.9 ±0% | 23.6 | 36.30 |
| Recursion (Takeuchi) (`calls`) | 9 | 21.9 ±0% | 19.5 ±0% | 417.4 ±0% | 19.1 | 1.12 |
| Going over a list (`list`) | 80,000 | 23.0 ±1% | 22.1 ±0% | 1674.6 ±1% | 72.9 | 1.04 |
| Insertion sort (`sort`) | 120 | 22.5 ±0% | 10.4 ±1% | 1652.0 ±1% | 73.5 | 2.16 |
| Table of 300,000 numbers (`table`) | 40 | 38.0 ±2% | 37.4 ±6% | 1843.9 ±5% | 48.6 | 1.01 |
| Comparing and measuring Arabic words (`words`) | 4,000,000 | 244.9 ±1% | 236.6 ±1% | 1465.7 ±1% | 6 | 1.04 |
| Building Arabic texts (`texts`) | 6,000,000 | 669.8 ±3% | 438.9 ±2% | 853.9 ±3% | 1.3 | 1.53 |
| Object with a checked property (`objects`) | 8,000,000 | 26.1 ±0% | 25.4 ±0% | 1516.9 ±1% | 58.0 | 1.03 |
| Texts to numbers, once (`parse_once`) | 40,000 | 105.7 ±0% | 105.8 ±0% | 1533.7 ±1% | 14.5 | 1.00 |
| Texts to numbers, every round (`parse_always`) | 20,000 | 201.7 ±5% | 216.3 ±1% | 1436.3 ±4% | 7.1 | 0.93 |
| Large list as a parameter (`parameter`) | 8,000,000 | 25.1 ±1% | 24.3 ±1% | 1395.6 ±3% | 55.5 | 1.04 |
| Copy a list, only read it (`assign`) | 12,000,000 | 36.0 ±1% | 35.3 ±1% | 1549.9 ±3% | 43.1 | 1.02 |
| Copy a list, change one element (`assign_one`) | 1,500,000 | 100.9 ±1% | 55.3 ±1% | 2243.4 ±5% | 22.2 | 1.82 |
| Copy a list, change every element (`assign_many`) | 30,000 | 19.0 ±1% | 5.5 ±1% | 1235.0 ±1% | 65.0 | 3.44 |
| Printing 800,000 lines (`output`) | 800,000 | 21.3 ±3% | 35.4 ±1% | 1208.8 ±1% | 56.7 | 0.60 |
| Greeting (start and stop) (`startup`) | 0 | 0.8 ±2% | 0.9 ±6% | 10.4 ±2% | 12.3 | 0.99 |

After every change a 3aql program is built again. Building and running it once, against Python:

| Program | 3aql, build and run | Python | Faster |
|---|--:|--:|---|
| Integer loop with conditions | 211 | 1556 | 3aql |
| Whole-number division (Collatz) | 319 | 1779 | 3aql |
| Decimal arithmetic (Mandelbrot) | 208 | 1372 | 3aql |
| Recursion with repeated calls (Fibonacci) | 179 | 774 | 3aql |
| Recursion (Takeuchi) | 170 | 417 | 3aql |
| Going over a list | 193 | 1675 | 3aql |
| Insertion sort | 209 | 1652 | 3aql |
| Table of 300,000 numbers | 322 | 1844 | 3aql |
| Comparing and measuring Arabic words | 410 | 1466 | 3aql |
| Building Arabic texts | 817 | 854 | 3aql |
| Object with a checked property | 177 | 1517 | 3aql |
| Texts to numbers, once | 266 | 1534 | 3aql |
| Texts to numbers, every round | 895 | 1436 | 3aql |
| Large list as a parameter | 266 | 1396 | 3aql |
| Copy a list, only read it | 201 | 1550 | 3aql |
| Copy a list, change one element | 270 | 2243 | 3aql |
| Copy a list, change every element | 201 | 1235 | 3aql |
| Printing 800,000 lines | 166 | 1209 | 3aql |
| Greeting (start and stop) | 62 | 10 | Python |

Python programmers would use a built-in function for some of these. The same work with it:

| Program | Python with the built-in | ÷ 3aql |
|---|--:|--:|
| Going over a list | 324.6 ±1% | 14.1 |
| Insertion sort | 35.2 ±2% | 1.6 |
| Printing 800,000 lines | 128.6 ±3% | 6 |

Insertion sort gets slower with the square of the length, and Python's `sort` doesn't. About as many elements in all:

| Elements in a list | Insertion sort in 3aql | Insertion sort in C | `sort` in Python |
|--:|--:|--:|--:|
| 1,000 | 22.5 | 10.4 | 35.3 |
| 4,000 | 81.5 | 34.8 | 37.7 |
| 16,000 | 337.9 | 138.3 | 42.2 |

## C without the flag that 3aql needs

`-fno-optimize-sibling-calls` lets 3aql notice a function that calls itself for ever. People who write C don't use it. The C programs with `-O2` alone:

| Program | C | C, `-O2` alone | 3aql ÷ C | 3aql ÷ C, `-O2` alone |
|---|--:|--:|--:|--:|
| Integer loop with conditions | 60.1 ±0% | 60.2 ±0% | 1.07 | 1.07 |
| Whole-number division (Collatz) | 43.8 ±0% | 43.6 ±1% | 3.31 | 3.32 |
| Decimal arithmetic (Mandelbrot) | 37.0 ±1% | 37.0 ±1% | 1.34 | 1.34 |
| Recursion with repeated calls (Fibonacci) | 0.9 ±4% | 13.6 ±1% | 36.30 | 2.40 |
| Recursion (Takeuchi) | 19.5 ±0% | 15.5 ±1% | 1.12 | 1.41 |
| Going over a list | 22.1 ±0% | 22.1 ±0% | 1.04 | 1.04 |
| Insertion sort | 10.4 ±1% | 10.4 ±1% | 2.16 | 2.16 |
| Table of 300,000 numbers | 37.4 ±6% | 37.1 ±0% | 1.01 | 1.02 |
| Comparing and measuring Arabic words | 236.6 ±1% | 236.8 ±1% | 1.04 | 1.03 |
| Building Arabic texts | 438.9 ±2% | 436.1 ±4% | 1.53 | 1.54 |
| Object with a checked property | 25.4 ±0% | 25.4 ±0% | 1.03 | 1.03 |
| Texts to numbers, once | 105.8 ±0% | 105.9 ±1% | 1.00 | 1.00 |
| Texts to numbers, every round | 216.3 ±1% | 214.5 ±3% | 0.93 | 0.94 |
| Large list as a parameter | 24.3 ±1% | 24.2 ±1% | 1.04 | 1.04 |
| Copy a list, only read it | 35.3 ±1% | 35.2 ±1% | 1.02 | 1.02 |
| Copy a list, change one element | 55.3 ±1% | 55.3 ±1% | 1.82 | 1.82 |
| Copy a list, change every element | 5.5 ±1% | 5.5 ±1% | 3.44 | 3.46 |
| Printing 800,000 lines | 35.4 ±1% | 35.6 ±1% | 0.60 | 0.60 |
| Greeting (start and stop) | 0.9 ±6% | 0.8 ±2% | 0.99 | 1.02 |

## Against aql 0.2.1

The same programs, built by the older version and run in turns with the others.

| Program | aql 0.2.1 | aql 0.4.0 | Change |
|---|--:|--:|--:|
| Integer loop with conditions | 61.7 ±0% | 64.4 ±0% | +4% |
| Whole-number division (Collatz) | 141.2 ±0% | 145.0 ±2% | +3% |
| Decimal arithmetic (Mandelbrot) | 49.5 ±2% | 49.7 ±3% | +0% |
| Recursion with repeated calls (Fibonacci) | 32.5 ±0% | 32.7 ±1% | +1% |
| Recursion (Takeuchi) | 25.7 ±1% | 21.9 ±0% | -15% |
| Going over a list | 23.0 ±0% | 23.0 ±1% | +0% |
| Insertion sort | 22.4 ±0% | 22.5 ±0% | +1% |
| Table of 300,000 numbers | 37.8 ±10% | 38.0 ±2% | +1% |
| Comparing and measuring Arabic words | 243.2 ±0% | 244.9 ±1% | +1% |
| Building Arabic texts | 677.3 ±3% | 669.8 ±3% | -1% |
| Object with a checked property | can't build it | 26.1 ±0% | |
| Texts to numbers, once | 105.9 ±0% | 105.7 ±0% | -0% |
| Texts to numbers, every round | 199.9 ±1% | 201.7 ±5% | +1% |
| Large list as a parameter | 25.2 ±2% | 25.1 ±1% | -0% |
| Copy a list, only read it | 35.9 ±1% | 36.0 ±1% | +0% |
| Copy a list, change one element | 100.5 ±1% | 100.9 ±1% | +0% |
| Copy a list, change every element | 19.1 ±0% | 19.0 ±1% | -0% |
| Printing 800,000 lines | 23.9 ±2% | 21.3 ±3% | -11% |
| Greeting (start and stop) | 0.8 ±1% | 0.8 ±2% | +1% |

## Work alone

The same, minus a run with n = 1. This leaves out starting, stopping and what is done once.

| Program | 3aql | C | Python | Python ÷ 3aql | 3aql ÷ C |
|---|--:|--:|--:|--:|--:|
| Integer loop with conditions | 63.6 | 59.2 | 1544.7 | 24.3 | 1.07 |
| Whole-number division (Collatz) | 144.1 | 42.9 | 1768.3 | 12.3 | 3.36 |
| Decimal arithmetic (Mandelbrot) | 48.9 | 36.1 | 1360.4 | 27.8 | 1.35 |
| Recursion with repeated calls (Fibonacci) | 31.9 | 0.0 | 763.0 | 23.9 | C too short to tell |
| Recursion (Takeuchi) | 21.0 | 18.6 | 406.5 | 19.3 | 1.13 |
| Going over a list | 22.1 | 21.2 | 1663.6 | 75.2 | 1.04 |
| Insertion sort | 21.4 | 9.5 | 1627.9 | 76.0 | 2.26 |
| Table of 300,000 numbers | 34.4 | 34.2 | 1774.7 | 51.5 | 1.01 |
| Comparing and measuring Arabic words | 244.0 | 235.7 | 1454.8 | 6 | 1.04 |
| Building Arabic texts | 668.9 | 438.0 | 842.9 | 1.3 | 1.53 |
| Object with a checked property | 25.3 | 24.5 | 1505.9 | 59.6 | 1.03 |
| Texts to numbers, once | 104.8 | 104.8 | 1522.3 | 14.5 | 1.00 |
| Texts to numbers, every round | 200.7 | 215.3 | 1424.7 | 7.1 | 0.93 |
| Large list as a parameter | 24.3 | 23.4 | 1384.4 | 57.0 | 1.04 |
| Copy a list, only read it | 35.1 | 34.4 | 1538.8 | 43.9 | 1.02 |
| Copy a list, change one element | 100.0 | 54.4 | 2232.2 | 22.3 | 1.84 |
| Copy a list, change every element | 18.1 | 4.7 | 1223.7 | 67.5 | 3.88 |
| Printing 800,000 lines | 20.4 | 34.6 | 1197.9 | 58.6 | 0.59 |

## Building, memory and copies

Building is the median in ms from source to program; for 3aql it includes the C compiler. Python has no such step. Memory is the most that was in use, in MB. Copies are lists that 3aql copied, from a build that counts them.

| Program | Build 3aql | Build C | Memory 3aql | Memory C | Memory Python | Lists copied | Elements copied |
|---|--:|--:|--:|--:|--:|--:|--:|
| Integer loop with conditions | 146 | 30 | 1.5 | 1.8 | 11.7 | 0 | 0 |
| Whole-number division (Collatz) | 174 | 31 | 1.5 | 1.8 | 11.6 | 0 | 0 |
| Decimal arithmetic (Mandelbrot) | 158 | 33 | 1.5 | 1.8 | 11.7 | 0 | 0 |
| Recursion with repeated calls (Fibonacci) | 147 | 36 | 1.5 | 1.8 | 11.7 | 0 | 0 |
| Recursion (Takeuchi) | 148 | 29 | 1.5 | 1.8 | 11.7 | 0 | 0 |
| Going over a list | 170 | 32 | 1.5 | 1.8 | 11.7 | 0 | 0 |
| Insertion sort | 186 | 36 | 1.5 | 1.8 | 11.7 | 0 | 0 |
| Table of 300,000 numbers | 284 | 34 | 3.6 | 4.0 | 23.0 | 300 | 300,000 |
| Comparing and measuring Arabic words | 165 | 36 | 1.5 | 1.8 | 11.7 | 0 | 0 |
| Building Arabic texts | 147 | 32 | 1.6 | 1.8 | 11.7 | 0 | 0 |
| Object with a checked property | 150 | 31 | 1.5 | 1.8 | 11.8 | 0 | 0 |
| Texts to numbers, once | 161 | 31 | 1.5 | 1.8 | 11.8 | 0 | 0 |
| Texts to numbers, every round | 693 | 34 | 1.5 | 1.8 | 11.6 | 0 | 0 |
| Large list as a parameter | 241 | 48 | 1.5 | 1.8 | 11.7 | 0 | 0 |
| Copy a list, only read it | 165 | 32 | 1.5 | 1.8 | 11.5 | 0 | 0 |
| Copy a list, change one element | 169 | 34 | 1.5 | 1.8 | 11.7 | 1,500,000 | 1,500,000,000 |
| Copy a list, change every element | 182 | 36 | 1.5 | 1.8 | 11.8 | 30,000 | 30,000,000 |
| Printing 800,000 lines | 145 | 28 | 1.5 | 1.8 | 11.7 | 0 | 0 |
| Greeting (start and stop) | 61 | 25 | 1.5 | 1.6 | 11.5 | 0 | 0 |

## Mistakes

![What happens after a mistake](linux-cloud-mistakes.svg)

| Mistake | 3aql | C | Python |
|---|---|---|---|
| Reads one element too many (`index`) | stops with a message | warning, and it still runs | stops with a message |
| A product too large for 64 bits (`overflow`) | stops with a message | wrong or missing answer, no word about it | does what was meant |
| The average of 7 over 2 (`division`) | does what was meant | wrong or missing answer, no word about it | does what was meant |
| Prints a variable that never got a value (`no_value`) | refused before it runs | warning, and it still runs | stops with a message |
| A misspelled name (`typo`) | refused before it runs | refused before it runs | stops with a message |
| Joins a text and a number with + (`text_plus_number`) | refused before it runs | warning, and it still runs | stops with a message |
| The user types a word instead of a number (`wrong_input`) | stops with a message | warning, and it still runs | stops with a message |
| The remainder of a division by zero (`zero`) | stops with a message | crashes without an explanation | stops with a message |
| A function that forgets a result on one path (`no_result`) | refused before it runs | warning, and it still runs | wrong or missing answer, no word about it |
| = instead of == in a condition (`one_equals`) | refused before it runs | warning, and it still runs | refused before it runs |
| A bracket or block that is not closed (`not_closed`) | refused before it runs | refused before it runs | refused before it runs |
| Compares two texts with == (`same_text`) | does what was meant | warning, and it still runs | does what was meant |
| Changes a copy of a list (`copied_list`) | does what was meant | wrong or missing answer, no word about it | wrong or missing answer, no word about it |
| A function changes the list it is given (`changed_parameter`) | wrong or missing answer, no word about it | does what was meant | does what was meant |
| A type mistake in a branch that does not run (`hidden_branch`) | refused before it runs | warning, and it still runs | works, and the mistake stays hidden |
| A function that calls itself for ever (`endless_calls`) | stops with a message | warning, and it still runs | stops with a message |
| A call with an argument missing (`missing_argument`) | refused before it runs | refused before it runs | stops with a message |

## Length

All 19 speed programs together. A word is a name, a number, a text or one symbol. 3aql can't make a list of a chosen length, so nine of its programs have about 1,000 values written out.

| | 3aql | C | Python |
|---|--:|--:|--:|
| Lines | 250 | 421 | 236 |
| Words, where a list of equal values counts as one | 1,451 | 2,881 | 1,607 |
| Words, all of them | 20,051 | 2,881 | 1,607 |
