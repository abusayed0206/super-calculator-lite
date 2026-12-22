# Calculator tests

These tests need the images, which are not in this repository. The results are from 22 December 2026, with the images listed in [images.csv](../how-to/images.csv).

Each calculator has its own test in `app/src/verify/models.rs`. It opens the calculator through the app, presses its keys and reads its display. "Verified" in the catalogue means that every check for that model passes. It does not mean that the model was compared with a real calculator.

There are 333 tests for 338 catalogue cards, because five cards share the ROM and skin of another card.

## How answers are checked

The test types a calculation, then types the expected number, and compares the two answers on the display. Error screens never count as an answer, and two different numbers may not look the same. The 1972 to 1983 models have readable segment displays, so their text is compared directly.

## What is checked

| Calculators | Checks |
|---|---|
| All | Start, 1 + 2, every key, memory growth, memory freed on closing |
| Scientific | Arithmetic, brackets, decimals, fractions, powers, roots, trigonometry, logarithms, last answer, stored number, division by zero |
| Casio graphing | The above, a plot of y = x², stored number after switching off and on. The fx-CG100 family has no plot or stored number check |
| ClassPad | Arithmetic and algebra, the Menu and Main icons below the screen |
| HP graphing | The scientific checks, a plot (not on the HP 49G), stored number after switching off and on |
| TI graphing | The scientific checks, a plot, lists (TI-83 Plus and TI-84) or algebra (TI-89, TI-92 and Voyage), stored number after switching off and on |
| 1972 to 1983 | Arithmetic, storage, functions, and known answers and programs for each model where available |

A check is skipped when the model has no key for it. `app/src/verify/verified.csv` lists how many checks each model passes. A test fails if its result differs from that list, so the label cannot go out of date.

## Input as in the app

Casio graphing models and ClassPads run on their own thread (`app/src/live.rs`). Their tests also click keys and touch the screen through the app's own window code, with no pause between clicks. `<id>-live.txt` in the test output lists the seconds until the model was ready, including its setup questions, and the seconds for four short calculations.

## Known limits

- After switching off, Casio graphing models keep showing the logo and ignore the first key presses. Press AC again until the screen returns. Stored numbers are kept.
- The real-size window uses published heights where they were found. Relatives of those models share the value, so some sizes are a few millimetres off.
- Statistics, matrices, equation solvers, most menus and programs on graphing models are not tested.
- The two monochrome models that need the optional `mono` feature are not tested.

## Run one test

```
cargo test --release -p super-calculator verify::models::fx_991ex
```
