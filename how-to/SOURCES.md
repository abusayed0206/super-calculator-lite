# Where calculator images come from

The app runs the original software of each calculator. That software belongs to its maker, so it
is not in this repository. You need your own copy.

## Is it allowed?

This project does not ask where your copy came from, and it does not check. That
is your decision, and the answer depends on your country.

This is not legal advice.

- **Old does not mean free.** Copyright lasts for decades, usually far longer than a product is
  sold. The oldest model here is from 1972. Some early ROMs may be out of protection in some
  countries, but nobody has confirmed that for this project.
- **Free to download does not mean free to share.** Makers offer OS updates for their own
  calculators, under their own terms.
- **TI's terms are strict.** Its download form said that an OS may only be used on a TI calculator
  or an emulator provided by TI.
- **HP's ROMs have no distribution licence** that we know of. The
  [Emu48 manual](https://hp.giesselink.com/Emu48/Emu48.htm) says so as well.
- **Reading out a calculator you own** is the route most emulator projects recommend.

## By family

| Family | What the app expects | Official place to look |
|---|---|---|
| Casio fx-CG, fx-9860G and GRAPH | The OS from Casio's updater, with its boot block | [Casio support, OS updates](https://support.casio.com/en/support/osdeviceSearch.php?cid=004002) |
| Casio ClassPad | The OS from Casio's updater, with initial storage | [Casio support](https://support.casio.com/en/support/osdeviceSearch.php?cid=004002) |
| Casio ClassWiz, ES PLUS | The calculator program inside Casio's PC emulator, or the ROM of the calculator | [Casio emulators](https://edu.casio.com/intl/software/emulators/). The ClassWiz one is discontinued |
| TI-73, TI-83 Plus, TI-84 Plus | TI's OS joined to a BootFree boot page | [education.ti.com](https://education.ti.com/), see below |
| TI-89, TI-92 Plus, Voyage 200 | TI's OS with a start sector built from it | [education.ti.com](https://education.ti.com/), see below |
| TI-84 Evo | A prepared flash image, made from TI's OS bundle | [TI's updater](https://education.ti.com/en/products/calculators/graphing-calculators/ti-84-evo/update.html) |
| TI-85, TI-86 | The complete ROM | None. Read out your own calculator |
| HP 38G to 49G | The complete ROM | None. Read out your own calculator |
| HP, TI and Sinclair, 1972 to 1983 | The ROM words, as the machine crate stores them | None |

The links were checked on 23 December 2026. TI's old OS pages for these models gave "Error 404" on
that day, although search engines still listed them. Search TI's site or ask TI.

A page can move or change its terms. Read the terms before you download.

## Check the file you have

```sh
bash how-to/check-image.sh <your file>
```

It prints the size, the SHA-256, SHA-1 and MD5, the model that matches, and the
path where the app looks for the file. [images.csv](images.csv) holds the same
hashes for every accepted file.

## Making the images

- **TI-84 Evo**: this repository has the tool. It does once what the factory does.
  `cargo run --release -p ti-evo-machine --example prepare -- <bundle.84b2> roms/ti-84-evo/guest.bin`
- **TI-73, TI-83 Plus, TI-84 Plus**: the image is the whole flash, 32, 64 or 128 pages of 16 KB.
  OS pages below 10h go to their own place and the others to the top. The last page is BootFree,
  which is [part of Wabbitemu](https://github.com/sputt/wabbitemu/tree/master/gui/ROM) and has its
  own terms. The certificate page is blank except for 00h at offset 0 and FEh at 1FE0h. Offset 56h
  of the image holds 5Ah A5h.
- **TI-89 family**: the OS goes to 12000h. The first 256 bytes are bytes 88h to 187h of the OS, and
  a hardware parameter block follows at 100h, as in [TiEmu](https://github.com/debrouxl/tiemu).
- **Casio graphing**: the image is the complete update payload, from the boot block on. The board
  name is at offset 300h.

The extraction tools for Casio's packages are not included.

## Skins

The pictures in `skins/` were drawn for this project. The original artwork of Casio, HP and TI
belongs to them and is not included. The key positions in the code are measurements of the
original layouts.
