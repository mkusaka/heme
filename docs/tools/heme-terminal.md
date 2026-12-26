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
| `terminal/encode.blood` | `encode.rs` | same | Statistics, inline screens, links, titles, progress, notifications and cursor shapes are left out as unused. |
| `terminal/color_caps.blood` | `caps.rs` | same | Redefining the palette and following the background colour are left out as unused. |
| `terminal/input.blood`, `input/*.blood` | `input/*.rs` | same | Includes the Kitty protocol. |
| `terminal/sanitize.blood` | `sanitize.rs` | same | `push_sanitized` serves titles and is left out. |
| `terminal/host.blood` | `host.rs` | same | The clipboard, the step clock and inline screens are left out as unused. |
| `terminal/screen.blood`, `wake.blood` | none | left out | Neither tool uses them. |
| `terminal/win_console.blood` | none | left out | Windows. |
| `std/rt/term_exit/*` | `exit.rs` | replaced | The standard library's exit guard. The order of the bytes, the time limits and the signals are the same. It serves one session on descriptors 0 and 1, so ownership checks for others are left out. |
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

Not started. `pkg/terminal` has 397 tests and `pkg/tui` 240. Those for the parts above are still to
be ported one for one; the comparison with Blood does not replace them.

## Not verified

- Behaviour on Linux. The crate and its tests type-check for `x86_64-unknown-linux-gnu`.
