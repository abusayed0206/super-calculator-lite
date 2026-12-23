# Images

This folder holds a face picture for every model: `roms/<id>/face.png` and
`roms/mono-panel/<id>/face.png`. The calculator software is not here. Put your
own image in the same folder as its face picture.

| Path | Contents |
|---|---|
| `roms/<id>/guest.bin` | The image of that calculator, which you supply |
| `roms/<id>/face.png` | Face picture for that model, included |
| `roms/mono/<id>.guest` | The two models behind the `mono` feature, which you supply |
| `roms/mono-panel/<id>/face.png` | Face picture for those two models, included |

[how-to/images.csv](../how-to/images.csv) gives the ID, size and SHA-256 of every image. The app
refuses most files that differ. Casio graphing images are checked by size, board and OS version.

To check yours, compare the output with the `sha256` column:

```sh
sha256sum roms/*/guest.bin
```
