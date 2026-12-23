# Browser version

The same app, built for WebAssembly. `app/src/web.rs` and `app/web/` replace what a page
does not have:

| Desktop | Browser |
|---|---|
| Calculator windows | One tab or window per calculator, `/?open=<id>` |
| Threads of the slow models | Web workers, which need the headers in `app/web/_headers` |
| Images and faces in the app | Loaded from `/roms/` when a calculator is opened |
| Saved memory on disk | IndexedDB of that browser |
| Segoe UI | Selawik, which has the same measurements |

## Build

The `Web` workflow builds the `web` artifact. It holds everything but the calculator
images, which are not in this repository. To complete a site, copy
`roms/<id>/guest.bin` and `roms/<id>/face.png` into it.

Host a site with images only behind a login. The images belong to the calculator makers.

## Checks

The `check` artifact runs the tests of `app/src/verify` in a browser. Serve it with the
same `roms/` folder and the two `Cross-Origin` headers, and open `check.html`. The checks
that use a thread are left out, one or two for each of the slow models.
