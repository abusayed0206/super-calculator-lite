<div align="center">

<img src="app/assets/icon.png" width="96" alt="">

# Super Calculator Lite

**Classic and modern calculators from Casio, HP, Texas Instruments and Sinclair, in one desktop app.**

[![CI](https://github.com/abusayed0206/super-calculator-lite/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/abusayed0206/super-calculator-lite/actions/workflows/ci.yml)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)

**[Website and film: super-calculator.sayed.app](https://super-calculator.sayed.app)**

[My story](#my-story) · [Screenshots](#screenshots) · [In a browser](#in-a-browser) · [Handheld](#as-a-handheld) · [Run it](#run-it) · [ROMs](#about-the-roms) · [Calculators](#supported-calculators) · [Credits](#credits)

<img src="docs/media/casio-demo.gif" width="620" alt="The Casio fx-991EX solves the integral of x squared from 0 to 1, and the fx-991CW adds two fractions and simplifies the square root of 8">

</div>

Super Calculator emulates the processors and hardware of 338 calculators and
versions, from the 1970s to today, with a working keypad and display. It is
written in Rust with eframe.

> [!IMPORTANT]
> This repository contains no calculator software. The app needs a ROM or OS image
> for each calculator, and you have to supply it yourself. See [About the ROMs](#about-the-roms).

## My story

I always wanted to buy a graphing calculator and find out how they work.

I started with a Casio fx-82 in 2010/2011. After that came the fx-991ES, then the
fx-991EX, and finally the fx-991CW. Now that I live in Germany, I use the
fx-991DE CW.

But there were always more calculators I wanted to try than I could buy. This app
is my solution: all of them in one place, running their original software.

## Screenshots

These were recorded in the full version of the app, with its ROMs and skins. The
Lite version does not show skins yet and draws plain keys instead.

<div align="center">

<img src="docs/media/ti-demo.gif" width="760" alt="A TI-84 Plus draws a sine graph, an SR-50A works out a sine and a square root, and a TI-89 Titanium factors x squared minus 1">

*TI-84 Plus, SR-50A and TI-89 Titanium*

</div>

| fx-991EX | fx-991CW | TI-84 Plus | SR-50A | TI-89 Titanium |
|:---:|:---:|:---:|:---:|:---:|
| <img src="docs/media/fx-991ex-integral.png" width="150" alt="fx-991EX showing an integral with the result 1/3"> | <img src="docs/media/fx-991cw-exact-root.png" width="150" alt="fx-991CW showing the square root of 8 as 2 times the square root of 2"> | <img src="docs/media/ti-84-plus-graph.png" width="150" alt="TI-84 Plus showing a sine graph"> | <img src="docs/media/sr-50a-square-root.png" width="150" alt="SR-50A showing 1.414213562"> | <img src="docs/media/ti-89-titanium-factor.png" width="150" alt="TI-89 Titanium showing a factored expression"> |

<details>
<summary><b>The catalog</b></summary>
<br>

**Casio ClassWiz CW**

<img src="docs/media/catalog-casio-cw.png" alt="Catalog page with the Casio ClassWiz CW calculators">

**Casio ClassWiz EX and X**

<img src="docs/media/catalog-casio-ex.png" alt="Catalog page with the Casio ClassWiz EX and X calculators">

**Texas Instruments graphing**

<img src="docs/media/catalog-ti-graphing.png" alt="Catalog page with the Texas Instruments graphing calculators">

</details>

## In a browser

The same app also runs in a web browser, with nothing to install. It is built for
WebAssembly, so the calculators run on your own computer and not on a server.

<img src="docs/media/web-catalog.png" alt="The catalog in a browser, with a switch between tab and window next to the search box">

| TI-84 Evo | ClassPad | Starting an fx-CG50 |
|:---:|:---:|:---:|
| <img src="docs/media/web-ti-84-evo.png" width="250" alt="TI-84 Evo in a browser, showing a sine graph"> | <img src="docs/media/web-classpad.png" width="250" alt="ClassPad in a browser, showing its menu"> | <img src="docs/media/web-progress.png" width="250" alt="fx-CG50 in a browser, with a progress bar that shows 25 percent and the time left"> |

- **Tab or window.** Each calculator opens in its own browser tab, or in a window of
  its usual size.
- **Progress.** Slow calculators show how far they are and about how long it still takes.
- **Remembers everything.** The memory of each calculator stays in that browser.

**My own copy is online and in use** at
[calculators.sayed.app](https://calculators.sayed.app). It holds the ROMs, so it is
private: it runs on Cloudflare behind a Cloudflare Access login that only lets me in.

**You can run your own web version too**, with your own images.
[docs/web.md](docs/web.md) explains how. Keep a copy that holds images behind a login,
because the software in them belongs to the calculator makers.

## As a handheld

[Super Calculator ESP](https://github.com/abusayed0206/super-calculator-esp) puts 19 of these calculators on an
ESP32-P4 board with a 7 inch touchscreen. It runs in an emulator of that chip, but
has not run on a real board yet.

## Features

- **Several at once.** Each calculator opens in its own window.
- **Remembers everything.** Closing a calculator or the app saves its memory, and
  opening it again continues from there. See [memory](docs/memory.md#saved-between-runs).
- **Real size.** Shows a calculator as large as the real one, and **Fit** returns to
  the size that fits the screen. Some heights are estimates. **Check** corrects the
  scale with a bank card.
- **Reset.** Choose Restart, or Erase memory, which deletes the saved memory at once.

<details>
<summary><b>Known limits</b></summary>

- Casio graphing models start slowly the first time, up to about half a minute.
- The multiplication key of a number pad does nothing.
- A crash loses what happened since the calculator was opened.
- Restarting a ClassPad returns to its last saved state.

</details>

## Run it

You need [Rust](https://rustup.rs). On Linux, also install the Wayland and X11
development packages listed in [ci.yml](.github/workflows/ci.yml).

[how-to/GET-STARTED.md](how-to/GET-STARTED.md) is the short path. These are the
four commands:

```sh
# 1. Find the row for your model, and note bytes, sha256, sha1 and md5.
awk -F, '$1=="fx-991ex"' how-to/images.csv

# 2. Check the file you have. It prints the model, the hashes and the path.
bash how-to/check-image.sh /path/to/your/file

# 3. Copy it to that path.
bash how-to/check-image.sh /path/to/your/file --install

# 4. Build once, then start the app.
cargo build --release -p super-calculator
./target/release/super-calculator
```

`cargo run --release -p super-calculator` also works, and rebuilds what changed.
Build the app only: `--workspace`, `--features mono` and `--features bundled` are
slower, or need files that are not here.

A calculator without an image shows an error that names the missing file. A
source build draws plain keys, without a face picture.

To open one image directly:

```sh
./target/release/super-calculator --firmware roms/fx-991ex/guest.bin
```

Any path works: the app names the model from the file itself, so you can try a
file before you know which model it is. A wrong file gives `Incorrect guest for
…` instead of a crash.

## About the ROMs

I collected and tested the ROM files myself. They are in my private
`super-calculator` repository and are not part of this one, because the software in
them belongs to the calculator makers.

To use your own images:

| Guide | What it tells you |
|---|---|
| [GET-STARTED.md](how-to/GET-STARTED.md) | The short path, and the route for each family |
| [SOURCES.md](how-to/SOURCES.md) | Where images come from and who owns them |
| [images.csv](how-to/images.csv) | The exact files the app accepts, with size, SHA-256, SHA-1 and MD5 |
| [FORMATS.md](how-to/FORMATS.md) | What each family's file looks like inside |
| [AGENTS.md](how-to/AGENTS.md) | Instructions for AI agents |
| [roms/README.md](roms/README.md) | Where to put the files |

`how-to/check-image.sh` names a file against the table, and `--install` copies it
to the right place. `llms.txt` is a short index for AI agents.

## Supported calculators

| Family | Entries |
|---|---:|
| Casio scientific | 113 |
| Casio graphing | 85 |
| Casio ClassPad | 9 |
| Texas Instruments | 85 |
| HP | 47 |
| Sinclair | 1 |
| **Total** | **340** |

Counted from `MODELS` in `app/src/catalog.rs`. The total includes two monochrome
models behind the `mono` feature; the default catalog has 338.

## Inside the repository

| Path | Contents |
|---|---|
| `app/` | Desktop app, catalog and panels |
| `crates/` | Processor, machine and panel crates |
| `how-to/` | Guides, the check script and the list of accepted files |
| `roms/` | Face pictures for every model, and the place for your own images |
| `skins/` | Plain skins drawn for this project |
| `docs/` | [Browser version](docs/web.md), [calculator tests](docs/verification.md), [memory use](docs/memory.md) and the pictures on this page |
| `website/` | The page at [super-calculator.sayed.app](https://super-calculator.sayed.app) |
| `llms.txt` | Short index for AI agents |

The checks on GitHub cover the code that needs no image. The calculator tests in
`app/src/verify` need the images, and fail without them.

## Contributing

Do not add ROMs, OS files, firmware or links to unofficial copies of them. The
face pictures are here, but no calculator software is. Put your own images in
`roms/` next to their face picture and do not commit them.

## Credits

This project builds on the work of many emulator authors.

<details>
<summary><b>Projects used and followed</b></summary>

- `crates/u8-cpu` is ported from SimU8 (GPL-3.0-or-later). Parts of
  `crates/ex-machine` derive from SimU8 and follow CasioEmu and CasioEmuMsvc
  (GPL-3.0).
- `crates/vintage` followed Nonpareil (GPL-2.0), Ken Shirriff's calculator
  simulators (GPL-2.0), the TMS0500 simulator (LGPL) and rcl57.
- `crates/saturn` followed Emu48 (GPL-2.0+), Copyright S. Carlier and
  C. Giesselink.
- `crates/ti-68k` followed TiEmu (GPL-2.0-or-later). `crates/ti-z80` followed
  Wabbitemu (MIT) and TilEm. It expects the BootFree boot page by Benjamin Moody
  in the TI-73, TI-83 Plus and TI-84 Plus images, not TI's.
- `crates/ti-evo/vendor` is ti84evo-emu by Conner (MIT).
- `crates/mono`, enabled by the `mono` feature, links Unicorn (GPL-2.0) through
  `unicorn-engine`.

</details>

## Licence

The code is GPL-3.0-or-later, see [LICENSE](LICENSE), because the processor in
`crates/u8-cpu` is ported from a GPL program. `crates/ti-evo/vendor` is under the
[MIT licence](crates/ti-evo/vendor/LICENSE).

This is an independent project. It is not affiliated with or endorsed by Casio, HP,
Texas Instruments or Sinclair. Product names, logos and the calculator designs in
the screenshots belong to their owners and are shown only to say which calculators
the app emulates. If something here belongs to you and should not be here, please
open an issue.
