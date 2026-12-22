# Instructions for AI agents

Your user has this app and wants a calculator to work in it. This page says how to help with the
image it needs.

## Steps

1. **Find the exact file.** Look up the calculator in [images.csv](images.csv): `id`, `version`,
   `path`, `bytes` and `sha256`. Several versions of one model are separate rows.
2. **Ask what the user has.** An image they read out themselves, the calculator, or an installed
   program or updater from the maker is the best start.
3. **Look only at the maker's own sites.** [SOURCES.md](SOURCES.md) lists them. Search with the
   maker's domain, for example:
   - `site:support.casio.com fx-CG50 OS update`
   - `site:edu.casio.com emulator`
   - `site:education.ti.com TI-84 Plus operating system`. Open each result, because many are dead.
4. **Show the terms and stop.** Tell the user the file name, the site, the size and what the
   terms say. The user decides, accepts the terms and downloads. Do not accept terms for them.
5. **Check the file.** Compare size and SHA-256 with `images.csv`. Most downloads are packages,
   so their own hash is not in the table. Only the finished image is.
6. **Put it in place** at `path`, start the app, open the calculator and calculate `2 + 3`.

## Reading out a calculator

Ask which model and which cable the user has, and look for the documentation of the emulator
project for that family: TilEm or Wabbitemu for TI's Z80 models, TiEmu for the TI-89 family,
Emu48 for HP. Explain each step before the user runs it, and make a backup first.

## Do not

- Link to, search for or download copies from ROM collections, file mirrors, torrents or forums.
- Get around a licence check, trial limit, password, signature or sign-in.
- Upload an image anywhere, or commit one. Git ignores `roms/`.
- Run an installer you downloaded without asking.
- Tell the user that a file is legal because it is old or free to download.

If the maker offers no file, say so. The answer is then to read out a calculator the user owns.

## Report

State the calculator and version, where the file came from, whether the hash matched, and what the
calculator showed for `2 + 3`. If the hash differs, say so. Do not edit the app to accept it.

## New versions

A version that is not in the table needs a new row in the model table of its machine crate and its
own test. Add its size and hash to `images.csv`. Never add the file itself.
