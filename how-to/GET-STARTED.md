# Start here

You need one image file for each calculator you want to open. This page gets you
from nothing to a working calculator in a few minutes.

This repository has no calculator software. Every file is your own.

## The short way

1. Find the model and its file name:

   ```sh
   awk -F, 'tolower($2) ~ /fx-991ex/' how-to/images.csv
   ```

2. Get that file. [SOURCES.md](SOURCES.md) says where, for each family.

3. Check it:

   ```sh
   bash how-to/check-image.sh /path/to/the/file
   ```

4. Place it and start the app:

   ```sh
   bash how-to/check-image.sh /path/to/the/file --install
   cargo run --release -p super-calculator
   ```

Type `2 + 3`. The display shows `5`.

On Windows, run the script in Git Bash. If you have no bash, copy the file by
hand to the `path` from its row.

## Which route fits your model

| Family | What the app wants | Where to look | How hard |
|---|---|---|---|
| Casio fx-CG, fx-9860G, GRAPH | The OS update, as it comes, with its boot block | [Casio support](https://support.casio.com/en/support/osdeviceSearch.php?cid=004002) | Easy: one download, no unpacking |
| Casio ClassPad | The OS update, with its initial storage | [Casio support](https://support.casio.com/en/support/osdeviceSearch.php?cid=004002) | Easy |
| Casio ClassWiz, ES PLUS | The calculator program inside the PC emulator | [Casio emulators](https://edu.casio.com/intl/software/emulators/) | Medium: unpack the installer, find a 262144-byte file |
| TI-73, TI-83 Plus, TI-84 Plus | TI's OS joined to a BootFree page | [education.ti.com](https://education.ti.com/) | Medium: the page must be joined, see [SOURCES.md](SOURCES.md) |
| TI-89, TI-92 Plus, Voyage 200 | TI's OS with a start sector | [education.ti.com](https://education.ti.com/) | Medium |
| TI-84 Evo | A flash image from TI's OS bundle | [TI updater](https://education.ti.com/en/products/calculators/graphing-calculators/ti-84-evo/update.html) | Easy: the repository has the tool |
| TI-85, TI-86 | The whole ROM | Your own calculator | Hard: read out the calculator |
| HP 38G to 49G | The whole ROM | Your own calculator | Hard |
| HP, TI and Sinclair, 1972 to 1983 | ROM words, as the machine crate stores them | Your own calculator | Hard |

The links were checked on 23 December 2026. A page can move or change its terms.
Read the terms before you download.

## If your file does not match

`check-image.sh` exits with 1 and prints the models that use the same size. A
wrong hash means one of these:

- The file is a package, not the image inside it.
- The file is another version of the same model, so its row is not in the table.
- The unpack or the conversion stopped early.

Read the error, then read [AGENTS.md](AGENTS.md#when-something-fails) or
[FORMATS.md](FORMATS.md).

## For an AI agent

[AGENTS.md](AGENTS.md) is written for agents. It gives the same steps with
commands, the error table and the rules.

## The other tables

- [images.csv](images.csv): every accepted file, with size, SHA-256, SHA-1 and MD5.
- [FORMATS.md](FORMATS.md): what each family's file looks like inside.
- [SOURCES.md](SOURCES.md): where images come from and who owns them.
