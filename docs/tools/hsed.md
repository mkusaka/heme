# hsed

Port of `bsed` (`apps/bsed`, which uses `pkg/regex`). The reference is Blood v0.0.23, which itself
targets `LC_ALL=C` GNU sed 4.9.

## Blood's design

- All `-e` and `-f` sources become one script. Each source except the last ends on its own line, and
  text or a regex may not run across that boundary.
- Ten whole-buffer "fast plans" cover common scripts (literal chains, `y`, `/re/d`, line slices, one
  `s`, pair joins, ...). Everything else runs on an instruction VM with pattern and hold space.
- Regexes match bytes. A pattern is translated to `pkg/regex` syntax and picks the cheapest engine: a
  literal search, a bare anchor, a class table, a pivot byte, a DFA, or a backtracking PCRE engine
  for backreferences. The DFA gives POSIX leftmost-longest spans; captures come from a Pike VM.
- Single threaded. Input is read in 256 KiB blocks. SIMD is used for byte searches.
- `-i` writes a sibling temporary (mode 0600, then the original's mode), syncs it, renames it, and
  syncs the directory.

## Port

| File | Role |
|---|---|
| `script.rs` | Script parser and label resolution |
| `regex.rs` | BRE/ERE parser, byte sets, leftmost-longest search and captures |
| `backtrack.rs` | Backtracking VM for backreferences, with Blood's step limit |
| `subst.rs` | `s` semantics: empty matches, `Ng`, case conversion |
| `vm.rs` | The cycle, addresses, spaces, append queue |
| `fast.rs` | Whole-buffer plans |
| `entry.rs` | C entry point that keeps closed standard streams unusable |
| `io.rs` | Input lookahead, output, `w` files, in-place commit |

- Without backreferences a pattern compiles to `regex-automata`. Its leftmost-first match gives the
  start. When the end could differ, an anchored lazy DFA with "all matches" semantics finds the
  longest end. A static check skips that second pass when greedy matching is provably longest.
- If the longest span differs from the first-priority one, captures are recomputed with the pattern
  anchored to the end of that span, as Blood does.
- `[class]+` and `[class]+c[class]+` are matched with byte tables and a byte search instead.
- The plans search a whole block with a variant of the pattern that cannot cross a line. A global `s`
  that never matches the empty string is applied to the block directly. Otherwise the search finds
  candidate lines and the per-line logic runs on those.
  They cover copy, `y`, chains of `s`, one-regex filters and line slices. `-u` always uses the VM,
  which the tests use to check that both paths agree.
- `G;h;$!d` prepends to the hold space instead of copying it, so reversing a file stays linear.

## Behaviour kept from Blood

- `D` restarts the script without printing queued `a`/`r` text first.
- `q` on an unterminated last line adds the newline.
- With backreferences the match is chosen in PCRE priority order, not leftmost-longest, and a
  quantifier after `\<` or `\>` binds to half of the assertion only.
- A runtime error discards output that was still buffered.
- `-i` replaces a symlink with a regular file and breaks hard links. Setuid bits are dropped.
- `--debug`, `--follow-symlinks`, `--sandbox` and `-b` are unknown options.

## Differences

- The temporary of `-i` is called `.NAME.heme-tmp-PID-N`.
- A standard stream that is closed at start fails when it is used, as in Blood. In Blood a file
  opened later can take the free number, so `bsed 'w out' t >&-` prints into `out` and
  `bsed -i 'w /dev/stdout' t >&-` into the edited file, both with status 0. The same happens with
  `bsed -i 'w /dev/stderr' t 2>&-`. hsed reports a write error
  and leaves the files alone.
- With standard input closed, naming `/dev/stdin` gives "Permission denied" instead of "Bad file
  descriptor". The status is the same.
- The step limit for backreferences counts slightly different steps, so a pattern very close to the
  limit may fail in one program only.
- A read error in the middle of an input says `read error on NAME` or just `read error`, depending on
  whether a whole-buffer plan ran. The two programs do not use plans for exactly the same scripts.
- Not measured: how Blood's internal budgets for very large patterns compare. Patterns over Blood's
  node limit (2,097,152) or nesting limit (31 groups) are refused in the same way.

## Checks

- `conformance/cases/hsed.toml`: 898 cases, taken from the tables in Blood's tests plus command
  line, file, `w`/`r`/`R`, in-place, NUL and non-UTF-8 cases.
- `crates/heme-sed/tests/cli.rs`: pipes, permissions, links, failures, and plan/VM agreement over
  inputs larger than one block.
- Random scripts and inputs were compared with `bsed` during development.
