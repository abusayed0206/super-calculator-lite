# TI-84 Evo emulator

The library crates of [ti84evo-emu](https://github.com/connerglover/ti84evo-emu) at revision
5e7df95, under the [MIT licence](LICENSE). `ti-evo-machine` fits them to the app.

Changes: the GDB server and the USB file transfer (`gdb.rs`, `connect.rs`, `connect_files.rs`), the
optional comparison with Unicorn and the integration tests are left out. The `Cargo.toml` files
no longer need the original workspace.

It is also faster here, with the same results: after starting, typing and plotting, the saved
states were identical to those of the original.

- The fast loop of `Cpu::run_steps` also runs while SysTick counts, as it always does in TI's OS.
  The original only used it with SysTick off. `Cpu::settle_ticks` explains how.
- It looks up the compact form of each instruction instead of building blocks of them, and
  `fast.rs` has more of these forms.
- The instruction cache holds 32,768 entries instead of 4,096.
- The trace of recent steps, a debugging aid, is not recorded in the fast loop.
