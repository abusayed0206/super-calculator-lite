# Android port plan

Status: planned, not started. This is a plan for later work. No code, Gradle project or dependency has been added.

## Facts checked against the code

- Root `Cargo.toml` is a workspace: `members = ["app", "crates/*"]`.
- `app/Cargo.toml` is a binary crate with no `[lib]`. Entry point is `main()` in `app/src/main.rs`. Android needs a `cdylib` with an android entry point.
- `eframe` 0.31.1 is used with `default-features = false` and features `default_fonts`, `glow`, `x11`, `wayland`. The cached eframe 0.31.1 source has `android-game-activity` and `android-native-activity` features (verified in `Cargo.toml` of that crate).
- All machine crates are plain Rust with no FFI in non-test code. `u8-cpu`, `sh-cpu` and `color` set `unsafe_code = "forbid"`. They depend only on `sha2`, `u8-cpu`, `sh-cpu` or `ex-panel`. The `mono` crate is the exception: it depends on `unicorn-engine` 2.1.5, which is a C library. Keep it out of any Android build.
- `std::time::Instant` is used in non-test code (`ex-machine/src/lib.rs`, `color/boot.rs`), and that works on Android.
- `roms/` holds 457 runtime files, 676 MB in total and 531 MB without duplicates.

## What can be reused unchanged

- Machine crates, `ex-panel`, `ex-machine`, panel data in `app/src/panels/*.rs`.
- Catalog data in `app/src/catalog.rs` (`MODELS`, `Profile`, `Model::keys`, `Model::size`, `Model::lcd`).
- Panel geometry and hit testing: `fit_panel`, `panel_rect_to_screen`, `screen_to_panel`, `hit_key`.
- LCD conversion: `lcd_to_rgba` (`main.rs`).
- Key mapping by label: `keyboard_labels`, `code_for_keyboard`, `diff_keys` (`main.rs`).
- Run loop for each family: `run_machine` (`main.rs`), with the per-family timing rules.
- egui drawing in `SuperCalculator::update` and `panel` (`main.rs`, `1078`), if the UI stays in egui.

## Desktop-only pieces to replace or gate

- Window and loop: `main()` (`main.rs`) builds `eframe::NativeOptions` with `ViewportBuilder` (inner 960x820, minimum 360x520) and calls `eframe::run_native`.
- CLI: `parse_args` (`main.rs`), `USAGE` (`main.rs`), `--firmware` and positional path. Android has no argv. Keep parsing for desktop only.
- Saved choices: `Chooser::default` (`app/src/chooser.rs`) reads `LOCALAPPDATA`, then `XDG_CONFIG_HOME`, then `HOME/.config`, and writes to `super-calculator/choices`. On Android none of these is set, so the saved directory becomes `None` and choices are not kept. Needs a context-supplied app-private directory.
- Firmware paths: `default_firmware` (`main.rs`), `open_model` (`main.rs`) and `load_machine` (`main.rs`) read `roms/<id>/guest.bin` relative to the working directory. Android needs bytes from app storage or a picked file.
- Keyboard: `update_keyboard` (`main.rs`) reads egui key events. Ctrl, Alt and Cmd combinations are ignored. A phone needs touch as the main input; the hardware keyboard is optional.
- Bundled ROMs: every `model!`, `graph!`, `vintage!`, `plus!`, `color!`, `classpad!` and `mono_model!` macro in `app/src/catalog.rs` uses `include_bytes!` for `guest.bin` and `face.png` under `#[cfg(feature = "bundled")]`. The bundled build puts all ROMs in the binary.
- Face textures: `face_image` (`main.rs`) downscales any face whose longest side is above `MAX_TEXTURE_SIDE = 2048`. The LCD texture is fixed at `LCD_W x LCD_H` = 192 x 64 (`main.rs`).
- Fixed panel sizes: each family's `Model::size()` in `catalog.rs` gives a fixed panel size. `fit_panel` scales it to the window. Phone aspect ratios must be tested.
- Memory of faces: `SuperCalculator::load_faces` (`main.rs`, bundled only) decodes every face at start-up and keeps every texture. Each decoded face takes width x height x 4 bytes. For example, a 284x597 face is about 0.68 MB and a 410x810 face is about 1.33 MB. About 250 choices means a lot of RAM. Load only the selected face on Android.
- Debug switches: `COLOR_TRACE`, `COLOR_TRACE_IO` (`color/boot.rs`) are read from the environment. Harmless on Android but should not be on in release.
- The repaint call `request_repaint_after(16 ms)` (`main.rs`) keeps the screen moving and costs battery.

## Approaches

(a) eframe on Android with the `android-game-activity` (or `android-native-activity`) feature, built with cargo-ndk, and packaged by Gradle or cargo-apk. Reuses almost all of the existing UI and tests. Cost: egui is not a native touch UI, there is no system text input, and the app needs an `android_main` entry plus a `cdylib` target. cargo-apk status unchecked.

(b) Kotlin and Jetpack Compose for UI, over a small Rust library called through JNI or UniFFI. Gives a native look, system keyboard, file picker and lifecycle. Cost: the panel drawing, hit testing, keyboard map and texture code must be written again in Kotlin, and a new API surface must be kept in step with the catalog. UniFFI not checked against current docs.

Recommendation: (a) first. Reason: the whole calculator UI and its tests already exist in egui and eframe already ships the Android features. Move to (b) only if touch input or file access proves poor on a real device.

## File size

Problem: a 531 MB APK (or AAB base) is far above the Google Play limits. Check before starting: current Play limits for APK size, asset pack sizes and total app size. 

Options:
1. Deduplicate by content hash. Keep one copy per unique image.
2. Compress. Measure with zip or zstd on a copy first; firmware images may compress poorly.
3. Play Asset Delivery: per-family asset packs, install-time or on-demand. Check the official rules.
4. Import from storage: the user picks their own image files through the Android document picker. No ROMs in the store build.

Recommendation: option 4 for any store release, plus option 1 for private sideload builds. The images belong to their makers. Check the rights before any store release; a store build should not contain them. A private APK may bundle them.

## App lifecycle

- No pause, resume or save code exists in `app/src/main.rs`. `SuperCalculator` holds the live `Session` in memory (`main.rs`). When Android kills the process, guest state is lost. A first version can start fresh each time, but should say so.
- Saved choices: written only by `Chooser::remember`. The app writes on selection change, not on exit.
- Pause: stop the repaint requests and the machine loop when the activity is paused. Resume: reset `last_run` (`main.rs`) so the first frame does not run for a long wall-time gap. `run_machine` uses `last_run` for wall-time families.
- Wall-time families: `Graph` (saturn, ti-z80, ti-68k), `Vintage`, `Color`. `ClassWiz` runs a fixed step budget per frame (`STEPS_PER_FRAME = 20_000`, `run_at`). `Plus` polls on a 15 ms timer (30 or 36 polls). `ClassPad` runs only on taps.
- Battery: `Graph`, `Vintage`, `Color` and `ClassWiz` keep running while a model is open and the screen is active. Idle screens should stop repaints.

## CPU speed risk

- Heaviest: `Color` (fx-CG series, SH-4A via `sh-cpu`) and `ClassPad` (SH-4A via `sh-cpu`). `app/Cargo.toml` comments that color guests need hundreds of millions of SH-4A instructions to boot, and it raises the dev opt-level for these crates.
- Next: `Graph` (Saturn, Z80, 68000 cores) and `Vintage`.
- `Color::run_for` is capped at 12 ms of host time per frame (`main.rs`), so a slow phone shows a slow boot, not a freeze.
- Measure first: release build of one `Color` model and one `ClassPad` model on a physical arm64 phone, recording frames per second and the time to first LCD output. Use `cargo test --release` on the desktop as the baseline.

## Phased steps

1. Build `app` for `aarch64-linux-android` as a `cdylib` with `android-game-activity`. Load one fx-991EX guest from a path given by the test harness. Done when the app starts on one arm64 phone and the LCD shows the same first frame as the desktop build for the same key sequence.
2. Touch input: map taps to `hit_key`. Done when tapping `1`, `+`, `2`, `=` on the phone shows `3` on the LCD, same as desktop.
3. Lifecycle: pause, resume, and process-kill recovery. Done when rotating the phone and switching apps keeps the fx-991EX state, or the app restarts cleanly.
4. Storage import of one guest and its face through the document picker. Done when a user-picked fx-991EX file loads and the choice persists across restarts.
5. All ClassWiz models (`ex-machine`). Done when each ClassWiz model in the catalog boots to its first LCD frame on the phone.
6. Remaining families, one at a time, gated by the speed measurements. Done when each family's headless test passes on the device or the family is marked unsupported with the measured speed.
7. Release packaging and store checks. Separate work.

## Small desktop refactors (listed only, not done)

- Pass firmware bytes into the app instead of reading `roms/...` paths (`default_firmware`, `open_model`, `load_machine`).
- Give `Chooser` a directory from the caller instead of reading environment variables in `Default`.
- Move the `NativeOptions` and `run_native` setup out of `main()` into a function that both the desktop and Android entry points can call.
- Load face textures on demand instead of in `load_faces`.
- Remove or gate the `COLOR_TRACE` environment reads.

## Open questions

- Which Android devices and minimum API level? Need at least one physical arm64 phone for the CPU tests.
- Store release or private sideload? The answer decides how ROMs reach the app.
- Touch-first or keyboard-first on the phone?
- Include the `mono` family at all? It needs Unicorn, which is C code.
- Does the user want saved state across process kills, or is a fresh guest acceptable?
