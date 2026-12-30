# heme-terminal

`pkg/terminal` of Blood at the pinned commit, translated by `blood2rs`: the grid of cells, drawing, the encoder that writes what changed, colours, the decoder of input, and the
host that takes over a terminal and gives it back. Each file of Blood is the Rust file of the same name. `hdu` and `hpm` use it, and [heme-tui](heme-tui.md) builds on it.

The guard that restores the terminal however the process ends (`std/rt/term_exit`) is in [heme-rt](heme-rt.md). In one case it does not restore, as in Blood: see
"a terminal that is not restored" in [hdu](hdu.md).

## Hand edits

`src/lib.rs` re-exports the runtime's `ColorDepth` for the terminal, TUI and process monitor.

| Place | Edit | Reason |
| --- | --- | --- |
| `tests/exit_signal_r7.rs` (3), `tests/r11.rs` (1) | `fork` stands in `unsafe`, with the reason why it may | It asks something of its caller. |
| `tests/exit_ir_audit.rs`, one test | ignored | It reads the LLVM code that Blood's compiler writes for Blood's own sources, to show that the exit guard calls only what a signal handler may. There is no such file here. Nothing automatic stands in for it: that the Rust guard keeps to such calls was only read. |

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `bulk_tests.blood` | `tests/bulk.rs` | 5 |
| `caps_encoder_tests.blood` | `tests/caps_encoder.rs` | 19 |
| `clip_tests.blood` | `tests/clip.rs` | 1 |
| `decode_tests.blood` | `tests/decode.rs` | 18 |
| `diff_tests.blood` | `tests/diff.rs` | 25 |
| `encode_tests.blood` | `tests/encode.rs` | 29 |
| `exit_ir_audit_tests.blood` | `tests/exit_ir_audit.rs` | 4, 1 ignored |
| `exit_signal_r7_tests.blood` | `tests/exit_signal_r7.rs` | 4 |
| `grid_draw_tests.blood` | `tests/grid_draw.rs` | 16 |
| `grid_tests.blood` | `tests/grid.rs` | 17 |
| `ground_tests.blood` | `tests/ground.rs` | 9 |
| `host_modes_tests.blood` | `tests/host_modes.rs` | 13 |
| `host_tests.blood` | `tests/host.rs` | 20 |
| `inline_tests.blood` | `tests/inline.rs` | 7 |
| `input_tests.blood` | `tests/input.rs` | 44 |
| `opentui_conformance_tests.blood` | `tests/opentui_conformance.rs` | 17 |
| `palette_tests.blood` | `tests/palette.rs` | 17 |
| `r11_tests.blood` | `tests/r11.rs` | 21 |
| `r12_tests.blood` | `tests/r12.rs` | 7 |
| `r7_tests.blood` | `tests/r7.rs` | 24 |
| `resize_reuse_tests.blood` | `tests/resize_reuse.rs` | 7 |
| `sanitize_tests.blood` | `tests/sanitize.rs` | 11 |
| `screen_r7_tests.blood` | `tests/screen_r7.rs` | 5 |
| `screen_tests.blood` | `tests/screen.rs` | 14 |
| `scroll_tests.blood` | `tests/scroll.rs` | 9 |
| `subcell_tests.blood` | `tests/subcell.rs` | 6 |
| `torture_tests.blood` | `tests/torture.rs` | 31 |
| `tty_tests.blood` | `tests/tty.rs` | 6 |
| `wake_tests.blood` | `tests/wake.rs` | 5 |
| `win_console_tests.blood` | `tests/win_console.rs` | 17 |
| `split_scrollback_tests.blood` | `tests/split_scrollback.rs` | 20 |
| `input_options_tests.blood` | `tests/input_options.rs` | 14 |
| `encode_parity_tests.blood` | `tests/encode_parity.rs` | 6 |
| `color_caps_parity_tests.blood` | `tests/color_caps_parity.rs` | 12 |

480 upstream tests, 0 without a Rust test, 1 of them ignored.

A test that limits the steps of Blood's interpreter counts instructions here, on macOS only, with Blood's limits. Interrupts of the kernel only ever add to the count, so a test
that went over is measured again, up to five times, and prints each count.

## Checks

- `tests/oracle/main.blood` runs scripts of drawing and input on Blood's packages, and `tests/oracle.rs` runs the same ones here. Exact bytes and events are compared.
  `scripts.txt` and `scripts.golden` record 30 scripts. With `HEME_TERMINAL_ORACLE`, random ones are compared too: 20,000 gave no difference (macOS ARM64).
- `hdu` and `hpm` compare every byte of whole sessions with Blood on a pseudo-terminal (`bytes_match_blood`).

How the translation was compared with Blood, on macOS ARM64:

| Crate | Functions, by the code of both compilers | Calls with every argument equal | Functions, by their conditions |
| --- | --- | --- | --- |
| `heme-terminal` | 548, 0 without a partner | 2568 of 3211 | 585 |

What differs was read against the source: branches of other systems, library calls that one side puts in place, and other ways to write the same. Of the calls that are not in the
third column, most have one argument or none, or belong to `std`, which has other forms in Rust. Nothing that the converter dropped is without a reason (`reads.py`), and no number got
its type from Rust's default where the result depends on it (`numfb.py`).

## Not verified

- Windows. The console code is translated and its tests run against the simulated console of Blood.
