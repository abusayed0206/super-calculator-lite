# Image formats

What each family's file looks like, and what the app checks. This page is for
building a file from one you already have. It lists no place that holds copies.

Sizes and hashes of every accepted file are in [images.csv](images.csv).

## What the app checks

- **Size**, in bytes, exactly.
- **SHA-256 of the whole file**, for most families. `how-to/check-image.sh`
  prints all three hashes and says whether the table knows the file.
- **Board name and OS version**, for Casio colour models. The board name sits at
  offset `300h` of the payload.
- **The machine it belongs to**, at start: the app identifies a file by its
  content, so a wrong file gives `Incorrect guest for …`, not a crash.

A file with the right size and a different hash is refused. Do not patch the app
to take it.

## Casio scientific: ClassWiz and ES PLUS

- The image is the calculator program that sits inside the maker's PC emulator.
- It is 262144 bytes for most models. The bytes are the program, not a package.
- One file can serve several models. For example `fx-991ex` and `fx-570ex` share
  one program.
- Some models ship the program as `RCDATA` in a Windows executable. `7z l` on the
  installer shows the parts. The image is the largest part of 262144 bytes.

## Casio graphing: fx-9860G, fx-CG, GRAPH

- The image is the whole OS update payload, from the boot block on. Use it as
  your updater gives it. Do not cut off the boot block.
- The board name is the text at offset `300h`, for example `810A`.
- The OS version follows the board name. The app compares both with the row.
- Payload sizes differ: the app knows the valid sizes for each series, and
  rejects a file of an unknown size.

## Casio ClassPad

- The image is the OS update, including the start of its storage area.
- The app takes the staged size or the colour size, and finds the model from the
  content.
- A ClassPad restarts to its last saved state. That is normal, not a bad image.

## TI-73, TI-83, TI-83 Plus, TI-84 Plus

The image is the whole flash memory, as one file.

1. 32, 64 or 128 pages of 16 KB, so the size is one of those three totals.
2. OS pages below page `10h` stay at their place. Pages at `10h` and above go to
   the top of the flash.
3. The last page is the BootFree boot page, from the Wabbitemu project (MIT
   licence). TI's own boot page does not work here.
4. The certificate page is blank, except `00h` at offset 0 and `FEh` at `1FE0h`.
5. Offset `56h` holds `5Ah` then `A5h`.

The OS itself comes from TI. Keep any file you make for your own use.

## TI-89, TI-92 Plus, Voyage 200

1. The OS goes to `12000h`.
2. The first 256 bytes of the image are bytes `88h` to `187h` of the OS.
3. A hardware parameter block follows at `100h`, as TiEmu writes it.

## TI-84 Evo

- The maker gives an OS bundle, `.84b2`. The image is not that bundle.
- This repository has the tool that prepares the image, and it does once what the
  factory does:

  ```sh
  cargo run --release -p ti-evo-machine --example prepare -- <bundle.84b2> roms/ti-84-evo/guest.bin
  ```

- A ready image is about 2 MB.

## HP 38G to 49G, TI-85 and TI-86

- The image is the whole ROM of the calculator.
- Names and hashes are in [images.csv](images.csv). Some models share a ROM, so
  the folder name decides which model opens.
- No maker offers these ROMs for download. Read out a calculator you own.

## Every model from 1972 to 1983

- These images are ROM words, stored as the machine crate holds them, not as a
  flash file.
- The app identifies them by SHA-256 alone.
- The `.bin` file for these models is the same bytes that the crate keeps. Do not
  reorder or pad them.

## After you build a file

```sh
bash how-to/check-image.sh your-file
```

It names the model and the target path, or exits with 1 and lists the models of
the same size. Never accept a wrong hash, and never edit the app to take one.
