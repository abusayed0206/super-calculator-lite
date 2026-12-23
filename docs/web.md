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

## Run your own

1. **Get the site.** Open the newest run of the
   [Web workflow](https://github.com/abusayed0206/super-calculator-lite/actions/workflows/web.yml)
   and download the `web` artifact. GitHub asks you to sign in and keeps it for 7 days. Or
   build it with the commands in [web.yml](../.github/workflows/web.yml).
2. **Add the pictures.** Copy every `roms/<id>/face.png` of this repository to the same
   path in the site.
3. **Add your images.** Copy each one to `roms/<id>/guest.bin` in the site. A calculator
   without an image shows an error when it is opened.
4. **Serve the folder.** Any static host will do if it sends these two headers. Without
   them the Casio graphing models, ClassPads and the TI-84 Evo do not start. The file
   `_headers` sets them on Cloudflare.

   ```
   Cross-Origin-Opener-Policy: same-origin
   Cross-Origin-Embedder-Policy: require-corp
   ```

The page must come from `https://` or `localhost`.

### On Cloudflare

The free plan is enough: the largest image is 22.4 MiB, and the limit for a file is 25 MiB.

1. In Zero Trust, add a self-hosted Access application for your address, with a policy that
   allows only your e-mail address. Do this **before** the upload, so that the images are
   never public.
2. Upload the site with this `wrangler.jsonc` and `npx wrangler deploy`. It turns off the
   `workers.dev` address and previews, which the login would not cover.

   ```jsonc
   {
     "name": "super-calculator",
     "compatibility_date": "2026-12-01",
     "workers_dev": false,
     "preview_urls": false,
     "routes": [{ "pattern": "calculators.example.com", "custom_domain": true }],
     "assets": { "directory": "./site" }
   }
   ```

3. Open the address in a private window. Every path, such as
   `/roms/fx-991ex/guest.bin`, must lead to the login page.

The images belong to the calculator makers, so do not put them on a public site.

## Checks

The `check` artifact runs the tests of `app/src/verify` in a browser. Serve it with the
same `roms/` folder and the two `Cross-Origin` headers, and open `check.html`. The checks
that use a thread are left out, one or two for each of the slow models.
