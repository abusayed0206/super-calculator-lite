# Your images go here

Git ignores everything else in this folder.

| Path | Contents |
|---|---|
| `roms/<id>/guest.bin` | The image of that calculator |
| `roms/mono/<id>.guest` | The two models behind the `mono` feature |

[how-to/images.csv](../how-to/images.csv) gives the ID, size and SHA-256 of every image. The app
refuses most files that differ. Casio graphing images are checked by size, board and OS version.

To check yours, compare the output with the `sha256` column:

```sh
sha256sum roms/*/guest.bin
```
