# Super Calculator Lite

Desktop emulator for Casio, HP, Texas Instruments and Sinclair calculators,
written in Rust with eframe. It emulates the processors and hardware of 338
calculators and versions, and draws a working keypad and display.

**This repository contains no calculator software.** The app needs a ROM or OS
image for each calculator you want to use, and you have to supply it yourself.
[how-to/SOURCES.md](how-to/SOURCES.md) explains where images come from and who
owns them. [how-to/images.csv](how-to/images.csv) lists the exact files the app
accepts.

This is an independent project. It is not affiliated with or endorsed by Casio,
HP, Texas Instruments or Sinclair. Product names belong to their owners and are
used only to say which calculators the app emulates.

## Using it

- Click a calculator to open it in its own window. Several can be open at once.
- **Real size** shows it as large as the real one, and **Fit** returns to the size that
  fits the screen. Some heights are estimates. **Check** corrects the scale with a bank card.
- Closing a calculator or the app saves its memory, and opening it again continues from
  there. See [memory](docs/memory.md#saved-between-runs).
- **Reset** offers Restart, and Erase memory, which deletes the saved memory at once.

Known limits:

- Casio graphing models start slowly the first time, up to about half a minute.
- The multiplication key of a number pad does nothing.
- A crash loses what happened since the calculator was opened.
- Restarting a ClassPad returns to its last saved state.

## Repository layout

| Path | Contents |
|---|---|
| `app/` | Desktop app, catalog and panels |
| `crates/` | Processor, machine and panel crates |
| `how-to/` | [Start here](how-to/GET-STARTED.md), [where images come from](how-to/SOURCES.md), [instructions for AI agents](how-to/AGENTS.md), [accepted files](how-to/images.csv) and [image formats](how-to/FORMATS.md) |
| `roms/` | Face pictures for every model, and the empty place for your own images, see [roms/README.md](roms/README.md) |
| `skins/` | Face images for 24 models, used by the bundled builds |
| `docs/` | [Calculator tests](docs/verification.md), [memory use](docs/memory.md), the [Android plan](docs/android.md) and the [packaging plan](docs/packaging.md) |
| `.github/workflows/` | Checks |
| `llms.txt` | Short index for AI agents |

## Run

[how-to/GET-STARTED.md](how-to/GET-STARTED.md) is the short path. These are the
four commands:

```sh
# 1. Find the row for your model, and note bytes, sha256, sha1, md5.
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
slower or need files that are not here.

A calculator without an image shows an error that names the missing file. For
bundled builds, the app shows pictures and original skins. Source builds have no
face images and draw plain keys.

To open one image directly:

```sh
./target/release/super-calculator --firmware roms/fx-991ex/guest.bin
```

Any path works: the app names the model from the file itself, so you can try a
file before you know which model it is. A wrong file gives `Incorrect guest for
…` instead of a crash.

On Linux, install the Wayland and X11 development packages listed in
[ci.yml](.github/workflows/ci.yml).

## Tests

The checks on GitHub cover the code that needs no image. The calculator tests in
`app/src/verify` need the images, and fail without them.

## Supported families

Counted from the entries in `MODELS` in `app/src/catalog.rs`.

| Family | Entries |
|---|---|
| Casio scientific | 113 |
| Casio graphing | 85 |
| ClassPad | 9 |
| HP | 47 |
| TI | 85 |
| Sinclair | 1 |
| Total | 340 |

The total includes the two monochrome models behind the `mono` feature; the
default catalog has 338.

## Contributing

Do not add ROMs, OS files, firmware or links to unofficial copies of them. The
face pictures are here, but no calculator software is. Put your own images in
`roms/` next to their face picture and do not commit them.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE), because the processor in
`crates/u8-cpu` is ported from a GPL program. `crates/ti-evo/vendor` is under the
[MIT licence](crates/ti-evo/vendor/LICENSE).

If something here belongs to you and should not be here, please open an issue.

## Credits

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
