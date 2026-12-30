# heme-tui, heme-ui-tokens, heme-ui-doc

Three packages of Blood at the pinned commit, translated by `blood2rs`, file by file:

| Crate | Package | What it is |
| --- | --- | --- |
| `heme-tui` | `pkg/tui` | Views for terminals: layout, focus, input, tables, lists, widgets, themes, and the loop that runs them. `hpm` uses it. |
| `heme-ui-tokens` | `pkg/ui/tokens` | Width of text, cutting and wrapping, rich text, themes and colours, design tokens. |
| `heme-ui-doc` | `pkg/ui/doc` | The text of an editor: edits, undo, panes. `heme-tui` uses it for its input. |

`ui.tokens` and `ui.doc` are `ui_tokens` and `ui_doc` while they are translated, because the names of Rust's crates have no dots.

## Hand edits

`mods.rs` imports the runtime's `ColorDepth` through `heme-terminal`.

| Place | Edit | Reason |
| --- | --- | --- |
| `heme-tui`, `tests/spine.rs`, one test | expects the message of Rust and an end by `SIGABRT` | See the difference below. The test looked for the text `blood trap:`. |

## Difference

- A list that is far too long to allocate (`Decl::new(u64::MAX / 32 + 1)`) ends the program with `SIGABRT` and "memory allocation of .. bytes failed". Blood ends with status 101 and a text of its own.
  No tool asks for such a list.

## Test map

`heme-tui`:

| Upstream | Rust | Tests |
| --- | --- | --- |
| `budget_tests.blood` | `tests/budget.rs` | 3 |
| `focus_tests.blood` | `tests/focus.rs` | 17 |
| `harness_tests.blood` | `tests/harness.rs` | 7 |
| `input_widget_tests.blood` | `tests/input_widget.rs` | 22 |
| `layout_tests.blood` | `tests/layout.rs` | 39 |
| `link_tests.blood` | `tests/link.rs` | 3 |
| `paint_tests.blood` | `tests/paint.rs` | 44 |
| `r10_tests.blood` | `tests/r10.rs` | 21 |
| `r11_tests.blood` | `tests/r11.rs` | 9 |
| `runtime_tests.blood` | `tests/runtime.rs` | 46 |
| `spine_tests.blood` | `tests/spine.rs` | 15 |
| `table_tests.blood` | `tests/table.rs` | 7 |
| `vlist_tests.blood` | `tests/vlist.rs` | 11 |
| `widgets_tests.blood` | `tests/widgets.rs` | 3 |

`heme-ui-tokens`:

| Upstream | Rust | Tests |
| --- | --- | --- |
| `rich_text_tests.blood` | `tests/rich_text.rs` | 19 |
| `spec_tests.blood` | `tests/spec.rs` | 4 |
| `text_tests.blood` | `tests/text.rs` | 34 |
| `theme_tests.blood` | `tests/theme.rs` | 8 |
| `tokens_tests.blood` | `tests/tokens.rs` | 8 |
| `pt64_tests.blood` | `tests/pt64.rs` | 1 |

`heme-ui-doc`:

| Upstream | Rust | Tests |
| --- | --- | --- |
| `doc_tests.blood` | `tests/doc.rs` | 32 |
| `limit_tests.blood` | `tests/limit.rs` | 4 |

357 upstream tests, 0 without a Rust test.

## Checks

- 1,200,000 answers of `contrast_ratio`, `relative_luminance` and `oklch_to_srgba8` for random colours are the same as Blood's, compared as hashes of 3,000 each, on Linux x86-64, Linux ARM64 and macOS ARM64.
  They are rounded to `f32` or 8 bits, so a last digit that differs in between would not show.

How the translation was compared with Blood, on macOS ARM64:

| Crate | Functions, by the code of both compilers | Calls with every argument equal | Functions, by their conditions |
| --- | --- | --- | --- |
| `heme-tui` | 575, 0 without a partner | 2546 of 3488 | 611 |
| `heme-ui-tokens` | 288, 0 without a partner | 1052 of 1482 | 294 |
| `heme-ui-doc` | 32, 0 without a partner | 75 of 83 | 34 |

What differs was read against the source: branches of other systems, library calls that one side puts in place, and other ways to write the same. Of the calls that are not in the
third column, most have one argument or none, or belong to `std`, which has other forms in Rust. Nothing that the converter dropped is without a reason (`reads.py`), and no number got
its type from Rust's default where the result depends on it (`numfb.py`).
