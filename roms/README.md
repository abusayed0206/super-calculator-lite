# Images

This folder holds a face picture for every model, and an empty place for the
calculator image that you supply. No calculator software is in this repository.

| Path | Contents |
|---|---|
| `roms/<id>/guest.bin` | The image of that calculator. You supply it |
| `roms/<id>/face.png` | Face picture for that model. Included |
| `roms/mono/<id>.guest` | The two models behind the `mono` feature. You supply them |
| `roms/mono-panel/<id>/face.png` | Face picture for those two models. Included |

Some folders hold a face picture but no image, because several OS versions of a
model share one face.

## Put an image in place

```sh
bash how-to/check-image.sh <your file>            # names the model and the path
bash how-to/check-image.sh <your file> --install  # copies it to that path
```

Or copy it by hand to the `path` column of its row in
[how-to/images.csv](../how-to/images.csv).

The app finds a model at `roms/<id>/guest.bin`, with the one exception of the
first card, which reads `roms/fx-991ex/guest.bin`. An image for a mono model goes
to `roms/mono/<id>.guest`.

## Check an image by hand

`images.csv` gives `bytes`, `sha256`, `sha1` and `md5` of every accepted file.

```sh
wc -c roms/fx-991ex/guest.bin
sha256sum roms/fx-991ex/guest.bin
sha1sum roms/fx-991ex/guest.bin
md5sum roms/fx-991ex/guest.bin
```

Compare the four numbers with the row. The app checks the size and the SHA-256
and refuses anything else:

| Symptom | Meaning |
|---|---|
| `Firmware not found: …` | The file is not at the path the app asked for |
| `Incorrect guest for …` | The file is a different model |
| The app refuses the file | Size or hash differs from the row |

## Families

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

## Ownership

- The 24 pictures that are also in [skins/](../skins) were drawn for this project.
  The other face pictures come from existing calculator software and photos. They
  belong to their owners and are not covered by this project's licence.
- The calculator software belongs to its maker. It is your own copy, and it stays
  out of this repository.
- Do not commit an image. CI refuses any software file.

See [how-to/SOURCES.md](../how-to/SOURCES.md) for the terms of each maker.
