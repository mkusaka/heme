# heme-terminal

The terminal side of the interactive views of `hdu` and `hpm`: a Rust port of the part of Blood's
`pkg/terminal` that they use, with the reachable part of `pkg/tui` and the width rules of
`pkg/ui/tokens`.

## Use

- `Host::open` takes over the terminal and restores it however the process ends or stops.
  `Host::read` returns input, and a size report where it does not cut through a sequence.
- `InputStream::decode` turns bytes into events. `Event::typed` gives the key as a character; keys
  without one are constants such as `input::UP`.
- Draw into a `Grid` after `clear`, then `Encoder::diff` appends the bytes for what changed.
- `Runtime` combines these for a program that adapts to the terminal: it follows the replies about
  colour, version, width and modes, and negotiates the Kitty keyboard protocol. `hdu` does not use
  it, because `bdu` always writes 24-bit colour and never negotiates.

## Port map

| Blood | Heme | State | Note |
|---|---|---|---|
| `terminal/cell.blood` | `cell.rs` | same | Only 24-bit and default colours exist here, since neither tool uses others. Links and their bits are left out. |
| `terminal/grid.blood` | `grid.rs`, `pool.rs` | same | Lanes, damage bits, generations, row hashes, reused buffers, the cluster pool. Checks for stale pool entries are left out, because nothing can create one. The clip stack and the cursor are left out as unused. |
| `terminal/draw.blood` | `draw.rs` | same | The functions that the tools call. Dividers, signed positions and lane copies are left out. |
| `terminal/subcell.blood` | `Grid::put_eighth` | same | Octants, quadrants and Braille are left out as unused. |
| `terminal/scroll.blood` | `scroll.rs` | same | |
| `terminal/encode.blood` | `encode.rs` | same | Inline screens, links, titles, progress, notifications and cursor shapes are left out as unused. The tests count what a frame wrote from its bytes, where Blood's encoder keeps statistics. |
| `terminal/color_caps.blood` | `caps.rs` | same | Redefining the palette and following the background colour are left out as unused. |
| `terminal/input.blood`, `input/*.blood` | `input/*.rs` | same | Includes the Kitty protocol. |
| `terminal/sanitize.blood` | `sanitize.rs` | same | `push_sanitized` serves titles and is left out. |
| `terminal/host.blood` | `host.rs` | same | The clipboard, the step clock and inline screens are left out as unused. |
| `terminal/screen.blood`, `wake.blood` | none | left out | Neither tool uses them. |
| `terminal/win_console.blood` | none | left out | Windows. |
| `std/rt/term_exit/*` | `exit.rs` | replaced | The standard library's exit guard. The order of the bytes, the time limits and the signals are the same, crashes included. It serves one session on descriptors 0 and 1, so ownership checks for others are left out. |
| `tui/runtime.blood`, `tui/engine/host.blood`, `route_event` in `settle.blood` | `runtime.rs` | same | |
| the rest of `tui` | none | left out | `bpm` declares one canvas that fills the screen, so layout, focus, widgets and themes have no effect. |
| `ui/tokens/text.blood`, `measure.blood` | `text.rs` | same | Wrapping is left out as unused. |
| `std/unicode.blood` (clusters) | `text.rs`, `tables.rs` | same | The tables are converted from Blood's (Unicode 18), so widths cannot differ. |

## Tests

`tests/oracle/main.blood` runs scripts of drawing and input operations on Blood's packages, and
`tests/oracle.rs` runs the same ones here. Exact bytes and events are compared.

- `scripts.txt` and `scripts.golden` record 30 scripts.
- With `HEME_TERMINAL_ORACLE`, random scripts are compared too. 20,000 scripts gave no difference.
- `hdu` and `hpm` compare every byte of whole sessions with Blood on a pseudo-terminal
  (`bytes_match_blood`), including replies, Kitty keys, pastes and size changes.

## Test map

The tests are in `src/tests/`. 250 of Blood's 637 are ported: 234 of the 397 in `pkg/terminal`, and
16 of the 240 in `pkg/tui`.

| Blood | Tests | Heme | Ported | Not ported |
|---|---|---|---|---|
| `terminal/input_tests.blood` | 40 | `input.rs` | 40 | 0 |
| `terminal/decode_tests.blood` | 4 | `decode.rs` | 4 | 0 |
| `terminal/scroll_tests.blood` | 9 | `scroll.rs` | 9 | 0 |
| `terminal/resize_reuse_tests.blood` | 7 | `resize_reuse.rs` | 7 | 0 |
| `terminal/exit_signal_r7_tests.blood` | 4 | `host.rs` | 4 | 0 |
| `terminal/diff_tests.blood` | 24 | `diff.rs` | 21 | 3: links (2), inline |
| `terminal/encode_tests.blood` | 28 | `encode.rs` | 23 | 5: cursor shape, title, progress, inline, theme colours |
| `terminal/grid_tests.blood` | 16 | `grid.rs` | 12 | 4: links (2), `put_u64`, `put_lanes` |
| `terminal/grid_draw_tests.blood` | 13 | `grid_draw.rs` | 10 | 3: clip stack (2), `put_str_range` |
| `terminal/host_modes_tests.blood` | 13 | `host_modes.rs` | 11 | 2: `Screen`, key bindings |
| `terminal/r7_tests.blood` | 22 | `framing.rs` | 18 | 4: palette, inline, Windows (2) |
| `terminal/torture_tests.blood` | 31 | `torture.rs`, `host.rs` | 21 | 10: `put_lanes` (5), stale pool entries (3), `put_u64`, `frame_capacity` |
| `terminal/opentui_conformance_tests.blood` | 17 | `opentui.rs` | 14 | 3: notifications and clipboard, cursor shape, inline |
| `terminal/caps_encoder_tests.blood` | 18 | `caps_encoder.rs` | 13 | 5: palette entries in cells, theme colours, links, options, palette |
| `terminal/host_tests.blood` | 17 | `host.rs` | 10 | 7: inline (2), step clock, other owners (2), short buffers, Windows |
| `terminal/tty_tests.blood` | 6 | `host.rs` | 3 | 3: constants of Blood's library, other owners, inline |
| `terminal/r11_tests.blood` | 21 | `host.rs` | 6 | 15: see below |
| `terminal/subcell_tests.blood` | 6 | `palette.rs` | 3 | 3: octants and Braille |
| `terminal/palette_tests.blood` | 16 | `palette.rs` | 2 | 14: palette |
| `terminal/sanitize_tests.blood` | 11 | `sanitize.rs` | 3 | 8: `sanitize`, which serves titles |
| `terminal/ground_tests.blood` | 9 | | 0 | 9: following the background |
| `terminal/screen_tests.blood`, `screen_r7_tests.blood` | 19 | | 0 | 19: `Screen` |
| `terminal/inline_tests.blood` | 7 | | 0 | 7: inline |
| `terminal/r12_tests.blood` | 7 | | 0 | 7: other owners |
| `terminal/bulk_tests.blood` | 5 | | 0 | 5: `put_lanes` |
| `terminal/wake_tests.blood` | 5 | | 0 | 5: `wake.blood` |
| `terminal/exit_ir_audit_tests.blood` | 4 | | 0 | 4: they check Blood's source and LLVM code |
| `terminal/clip_tests.blood` | 1 | | 0 | 1: clipboard |
| `terminal/win_console_tests.blood` | 17 | | 0 | 17: Windows |
| `tui/runtime_tests.blood` | 45 | `runtime.rs` | 15 | 30: see below |
| `tui/r10_tests.blood` | 21 | `runtime.rs` | 1 | 20: layout and painting |
| the other 11 files of `tui` | 174 | | 0 | 174: layout, painting, focus, widgets, lists, tables, themes, test harness |

Why the others are not ported:

- They test functions that neither `hdu` nor `hpm` can reach, so the functions are not here: inline
  screens, links, titles, progress, notifications, the clipboard, cursor shapes, palettes of one's
  own, following the background, octants, clips, bulk copies of cells, `Screen`, and wake channels.
- Other owners: Blood's guard lets several hosts share descriptors. Here one session owns descriptors
  0 and 1.
- Stale pool entries: only `Pool::intern` makes an index and a compaction rewrites every cell, so no
  cell can have one that is out of range. Drawing one as `?` is tested all the same.
- 15 of `r11_tests.blood`: other owners (9), progress, palette, `Screen`, a wake channel, Windows,
  and a rollback that is interrupted twice, which `exit_signal_r7_tests.blood` covers for one
  interruption.
- 30 of `tui/runtime_tests.blood`: views, focus, hover, dialogs, themes, titles, inline screens, and
  the loop that calls them. `bpm` has its own loop.

Ported tests without some of their checks say so in a comment. The common cases: the cursor stays
hidden here, cells hold 24-bit colours where Blood's tests also use palette entries, and Blood's
budgets of interpreter steps are checks that no scroll was searched for. Budgets of allocations are
checked with a counting allocator.

Porting them found faults that are fixed: a signal during the restoration left the terminal in raw
mode, a crash or panic did not restore it, a terminal that took nothing after a stop was used on, and
encoding a frame allocated.

## Not verified

- The new tests on Linux. The crate and its tests type-check for `x86_64-unknown-linux-gnu`.
