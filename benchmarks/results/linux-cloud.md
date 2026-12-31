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
| C compiler, for 3aql and C | gcc (Ubuntu 13.3.0-6ubuntu2~24.04.2) 13.3.0 |
| Flags, for 3aql and C | -std=c11 -O2 -fno-optimize-sibling-calls -lm |
| Python | CPython 3.13.18 |
| Measured runs of each program | 12 |
| Runs before them that are not counted | 1 |
| Note | shared cloud machine |

## Whole program

From start to exit, median in ms. ± is the width of the middle half of the runs.

| Program | n | 3aql | C | Python | Python ÷ 3aql | 3aql ÷ C |
|---|--:|--:|--:|--:|--:|--:|
| Integer loop with conditions (`integers`) | 12,000,000 | 64.4 ±2% | 60.4 ±1% | 1555.9 ±1% | 24.1 | 1.07 |
| Whole-number division (Collatz) (`halving`) | 250,000 | 145.6 ±1% | 43.9 ±0% | 1776.4 ±1% | 12.2 | 3.32 |
| Decimal arithmetic (Mandelbrot) (`decimals`) | 1,000 | 49.5 ±1% | 37.5 ±3% | 1410.5 ±5% | 28.5 | 1.32 |
| Recursion with repeated calls (Fibonacci) (`recursion`) | 35 | 37.3 ±1% | 0.9 ±12% | 781.9 ±6% | 21.0 | 39.31 |
| Recursion (Takeuchi) (`calls`) | 9 | 22.0 ±0% | 19.6 ±1% | 419.1 ±1% | 19.1 | 1.12 |
| Going over a list (`list`) | 80,000 | 22.9 ±1% | 22.1 ±0% | 1668.6 ±1% | 72.8 | 1.04 |
| Insertion sort (`sort`) | 120 | 22.5 ±2% | 10.5 ±29% | 1691.4 ±5% | 75.1 | 2.14 |
| Table of 300,000 numbers (`table`) | 40 | 37.6 ±1% | 37.2 ±1% | 1821.3 ±3% | 48.4 | 1.01 |
| Comparing and measuring Arabic words (`words`) | 4,000,000 | 246.2 ±2% | 237.1 ±2% | 1499.8 ±21% | 6.1 | 1.04 |
| Building Arabic texts (`texts`) | 6,000,000 | 677.5 ±3% | 863.9 ±2% | 863.6 ±7% | 1.3 | 0.78 |
| Object with a checked property (`objects`) | 8,000,000 | 26.1 ±1% | 25.4 ±0% | 1554.1 ±4% | 59.5 | 1.03 |
| Texts to numbers, once (`parse_once`) | 40,000 | 106.1 ±1% | 105.9 ±0% | 1535.6 ±1% | 14.5 | 1.00 |
| Texts to numbers, every round (`parse_always`) | 20,000 | 201.8 ±1% | 218.7 ±3% | 1436.1 ±2% | 7.1 | 0.92 |
| Large list as a parameter (`parameter`) | 8,000,000 | 25.1 ±1% | 24.1 ±1% | 1376.8 ±1% | 54.8 | 1.04 |
| Copy a list, only read it (`assign`) | 12,000,000 | 35.9 ±0% | 35.2 ±0% | 1537.6 ±1% | 42.8 | 1.02 |
| Copy a list, change one element (`assign_one`) | 1,500,000 | 100.5 ±0% | 55.2 ±0% | 2237.5 ±3% | 22.3 | 1.82 |
| Copy a list, change every element (`assign_many`) | 30,000 | 19.1 ±1% | 5.5 ±1% | 1238.0 ±1% | 64.8 | 3.46 |
| Printing 800,000 lines (`output`) | 800,000 | 21.1 ±2% | 35.2 ±1% | 1210.2 ±1% | 57.2 | 0.60 |
| Greeting (start and stop) (`startup`) | 0 | 0.8 ±3% | 0.8 ±1% | 9.7 ±2% | 11.7 | 1.01 |

After every change a 3aql program is built again. Building and running it once, against Python:

| Program | 3aql, build and run | Python | Faster |
|---|--:|--:|---|
| Integer loop with conditions | 219 | 1556 | 3aql |
| Whole-number division (Collatz) | 342 | 1776 | 3aql |
| Decimal arithmetic (Mandelbrot) | 211 | 1411 | 3aql |
| Recursion with repeated calls (Fibonacci) | 214 | 782 | 3aql |
| Recursion (Takeuchi) | 170 | 419 | 3aql |
| Going over a list | 195 | 1669 | 3aql |
| Insertion sort | 226 | 1691 | 3aql |
| Table of 300,000 numbers | 321 | 1821 | 3aql |
| Comparing and measuring Arabic words | 411 | 1500 | 3aql |
| Building Arabic texts | 826 | 864 | 3aql |
| Object with a checked property | 173 | 1554 | 3aql |
| Texts to numbers, once | 263 | 1536 | 3aql |
| Texts to numbers, every round | 907 | 1436 | 3aql |
| Large list as a parameter | 190 | 1377 | 3aql |
| Copy a list, only read it | 200 | 1538 | 3aql |
| Copy a list, change one element | 270 | 2237 | 3aql |
| Copy a list, change every element | 191 | 1238 | 3aql |
| Printing 800,000 lines | 180 | 1210 | 3aql |
| Greeting (start and stop) | 60 | 10 | Python |

Python programmers would use a built-in function for some of these. The same work with it:

| Program | Python with the built-in | ÷ 3aql |
|---|--:|--:|
| Going over a list | 323.4 ±1% | 14.1 |
| Insertion sort | 35.4 ±2% | 1.6 |
| Printing 800,000 lines | 125.2 ±2% | 5.9 |

## Work alone

The same, minus a run with n = 1. This leaves out starting, stopping and what is done once.

| Program | 3aql | C | Python | Python ÷ 3aql | 3aql ÷ C |
|---|--:|--:|--:|--:|--:|
| Integer loop with conditions | 63.5 | 59.5 | 1544.6 | 24.3 | 1.07 |
| Whole-number division (Collatz) | 144.7 | 43.0 | 1765.2 | 12.2 | 3.37 |
| Decimal arithmetic (Mandelbrot) | 48.6 | 36.6 | 1398.8 | 28.8 | 1.33 |
| Recursion with repeated calls (Fibonacci) | 36.4 | 0.1 | 770.6 | 21.2 | C too short to tell |
| Recursion (Takeuchi) | 21.1 | 18.8 | 408.3 | 19.4 | 1.12 |
| Going over a list | 22.0 | 21.2 | 1657.6 | 75.3 | 1.04 |
| Insertion sort | 21.5 | 9.6 | 1667.3 | 77.6 | 2.24 |
| Table of 300,000 numbers | 34.1 | 33.9 | 1752.1 | 51.4 | 1.00 |
| Comparing and measuring Arabic words | 245.3 | 236.2 | 1488.6 | 6.1 | 1.04 |
| Building Arabic texts | 676.6 | 863.0 | 852.6 | 1.3 | 0.78 |
| Object with a checked property | 25.2 | 24.4 | 1542.7 | 61.2 | 1.03 |
| Texts to numbers, once | 105.2 | 105.0 | 1524.4 | 14.5 | 1.00 |
| Texts to numbers, every round | 200.8 | 217.8 | 1424.8 | 7.1 | 0.92 |
| Large list as a parameter | 24.3 | 23.2 | 1365.9 | 56.3 | 1.05 |
| Copy a list, only read it | 35.0 | 34.3 | 1526.4 | 43.6 | 1.02 |
| Copy a list, change one element | 99.6 | 54.4 | 2226.5 | 22.4 | 1.83 |
| Copy a list, change every element | 18.2 | 4.7 | 1227.0 | 67.4 | 3.91 |
| Printing 800,000 lines | 20.3 | 34.3 | 1199.5 | 59.2 | 0.59 |

## Building, memory and copies

Building is the median in ms from source to program; for 3aql it includes the C compiler. Python has no such step. Memory is the most that was in use, in MB. Copies are lists that 3aql copied, from a build that counts them.

| Program | Build 3aql | Build C | Memory 3aql | Memory C | Memory Python | Lists copied | Elements copied |
|---|--:|--:|--:|--:|--:|--:|--:|
| Integer loop with conditions | 154 | 34 | 1.5 | 1.7 | 11.7 | 0 | 0 |
| Whole-number division (Collatz) | 196 | 37 | 1.5 | 1.7 | 11.7 | 0 | 0 |
| Decimal arithmetic (Mandelbrot) | 162 | 34 | 1.5 | 1.7 | 11.7 | 0 | 0 |
| Recursion with repeated calls (Fibonacci) | 177 | 44 | 1.5 | 1.7 | 11.8 | 0 | 0 |
| Recursion (Takeuchi) | 148 | 29 | 1.5 | 1.7 | 11.7 | 0 | 0 |
| Going over a list | 172 | 34 | 1.5 | 1.7 | 11.8 | 0 | 0 |
| Insertion sort | 204 | 39 | 1.5 | 1.7 | 11.8 | 0 | 0 |
| Table of 300,000 numbers | 284 | 34 | 3.6 | 4.0 | 23.1 | 300 | 300,000 |
| Comparing and measuring Arabic words | 165 | 35 | 1.5 | 1.7 | 11.8 | 0 | 0 |
| Building Arabic texts | 148 | 34 | 1.6 | 1.7 | 11.7 | 0 | 0 |
| Object with a checked property | 147 | 29 | 1.5 | 1.7 | 11.7 | 0 | 0 |
| Texts to numbers, once | 157 | 30 | 1.5 | 1.7 | 11.7 | 0 | 0 |
| Texts to numbers, every round | 706 | 36 | 1.5 | 1.7 | 11.7 | 0 | 0 |
| Large list as a parameter | 165 | 32 | 1.5 | 1.7 | 11.7 | 0 | 0 |
| Copy a list, only read it | 164 | 31 | 1.5 | 1.7 | 11.7 | 0 | 0 |
| Copy a list, change one element | 170 | 34 | 1.5 | 1.7 | 11.7 | 1,500,000 | 1,500,000,000 |
| Copy a list, change every element | 172 | 34 | 1.5 | 1.7 | 11.8 | 30,000 | 30,000,000 |
| Printing 800,000 lines | 159 | 32 | 1.5 | 1.7 | 11.6 | 0 | 0 |
| Greeting (start and stop) | 60 | 24 | 1.4 | 1.5 | 11.5 | 0 | 0 |

## Mistakes

![What happens after a mistake](linux-cloud-mistakes.svg)

| Mistake | 3aql | C | Python |
|---|---|---|---|
| Reads one element too many (`index`) | stops with a message | wrong or missing answer, no word about it | stops with a message |
| A product too large for 64 bits (`overflow`) | stops with a message | wrong or missing answer, no word about it | does what was meant |
| The average of 7 over 2 (`division`) | does what was meant | wrong or missing answer, no word about it | does what was meant |
| Prints a variable that never got a value (`no_value`) | refused before it runs | warning, and it still runs | stops with a message |
| A misspelled name (`typo`) | refused before it runs | refused before it runs | stops with a message |
| Joins a text and a number with + (`text_plus_number`) | refused before it runs | warning, and it still runs | stops with a message |
| The user types a word instead of a number (`wrong_input`) | stops with a message | wrong or missing answer, no word about it | stops with a message |
| The remainder of a division by zero (`zero`) | stops with a message | crashes without an explanation | stops with a message |
| A function that forgets a result on one path (`no_result`) | refused before it runs | warning, and it still runs | wrong or missing answer, no word about it |
| = instead of == in a condition (`one_equals`) | refused before it runs | warning, and it still runs | refused before it runs |
| A bracket or block that is not closed (`not_closed`) | refused before it runs | refused before it runs | refused before it runs |
| Compares two texts with == (`same_text`) | does what was meant | warning, and it still runs | does what was meant |
| Changes a copy of a list (`copied_list`) | does what was meant | wrong or missing answer, no word about it | wrong or missing answer, no word about it |
| A type mistake in a branch that does not run (`hidden_branch`) | refused before it runs | warning, and it still runs | works, and the mistake stays hidden |
| A function that calls itself for ever (`endless_calls`) | stops with a message | warning, and it still runs | stops with a message |
| A call with an argument missing (`missing_argument`) | refused before it runs | refused before it runs | stops with a message |

## Length

All 19 speed programs together. A word is a name, a number, a text or one symbol.

| | 3aql | C | Python |
|---|--:|--:|--:|
| Lines | 250 | 427 | 236 |
| Words | 1,451 | 2,938 | 1,607 |
