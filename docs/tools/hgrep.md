# hgrep

Port of Blood `bgrep` 0.1.9 (`apps/bgrep`, with `pkg/regex` and `pkg/walk`): a recursive line searcher with
the command line and output of ripgrep 16.

## How bgrep works

- A pattern becomes one of four engines: a single literal, a set of literals, a lazy DFA with required-literal
  prefilters, or a backtracking PCRE machine for `-P`. Literal scans use SIMD on the two rarest bytes.
- Files are read in 256 KiB chunks into a reused buffer; modes that can stop early start with 64 KiB. Large
  named files are cut into ranges read with `pread` on several threads and printed in order.
- The walk keeps a queue of directories shared by the workers. On macOS `getattrlistbulk(2)` returns names,
  kinds and metadata of a directory in one call.
- Each worker formats a whole file into its own buffer, so files never interleave.
- `--cache` stores, per file, which followers of up to eight chosen byte pairs occur, plus snapshots of whole
  directory listings. Later searches skip files that cannot contain a required trigram.
- `-z` decodes gzip and zstd in process and runs `bzip2`, `xz`, `lz4` or `uncompress` for the rest.

## How hgrep works

- `regex/parse.rs` ports Blood's parser, because which patterns are refused, and with which byte range, is
  visible. The default dialect is lowered to a `regex-automata` program built from `regex_syntax`'s HIR, which
  brings the literal prefilters, SIMD and linear time. `regex/backtrack.rs` runs `-P` and the few constructs
  the automata lack, with a step budget that ends in an error instead of a hang.
- Without `-U`, `\n` is removed from every class and the anchors become line anchors. One program is then exact
  on a whole buffer, so the scan jumps from match to match instead of running once per line.
- `search.rs` streams whole lines in blocks. Files up to 2 MiB are read in one call; memory stays bounded for
  anything larger. `multiline.rs` needs the whole document.
- `parallel.rs` splits a named file of 4 MiB or more into 1 MiB ranges read with `pread`. A range is printed
  only after the next one is known to hold no NUL, because the first NUL hands over to the serial rules.
- `walk.rs` lists directories and searches files from one shared stack. `--sort path` walks on one thread,
  searches on all of them, and prints in walk order, at most about 500 files ahead.
- `ignore.rs` links each directory's rules to those of its parent instead of copying them.
- At most 12 threads run by default, the number of CPUs if that is lower. `-j` overrides it.
- `os.rs` records before `main` whether `SIGPIPE` was ignored and whether stdout was closed, since Rust's
  runtime changes both. A closed pipe then ends the process by signal, and a closed stdout stays an error.

## NUL bytes

What a file with a NUL prints depends on how ripgrep would have read it, and bgrep reproduces that:

- A walked file stops at its first NUL. Complete lines in earlier 64 KiB blocks still print, followed by a
  warning when any of them matched.
- A named file prints text up to the read buffer that receives the NUL, then a notice if anything else matches.
  The buffer rolls to its last line end and triples when one line fills it.
- On Linux a few named files count as memory-mapped: only their first 64 KiB is checked, and later NULs matter
  only on lines that would print. `--mmap` and `--no-mmap` choose. macOS never maps, as in ripgrep.

## Behavior worth knowing (same as bgrep)

- Ignore sources rank by kind before depth: `.rgignore`, `.ignore`, `.gitignore`, `.git/info/exclude`, then
  the global file.
- An empty match that touches the end of the previous match is dropped, and empty matches step by one byte,
  even inside a multi-byte character.
- `-w` requires valid UTF-8 non-word characters on both sides, so `\x80foo` is not a word match.
- `-q` skips the walk's order, and with `--stats` or `--json` it still searches everything.
- `-m 0` exits with 1 without reading anything.
- `--completions SHELL` prints the help page.
- `-z` finishes decoding after `-l` found a match, so a damaged archive is still reported.

## Differences

- `--version` and the first line of `--help` carry hgrep's own version. The help names `HGREP_CACHE`.
- `HGREP_CONFIG_PATH`, `HGREP_CACHE`, `HGREP_NO_CACHE` and `HGREP_CACHE_DIR` are read first. bgrep's names
  still work.
- `--cache` stores something else. hgrep remembers which files a query did not match, keyed by device, inode,
  size, modification and change time, so it helps a repeated query and not a different one. There are no
  directory snapshots. Files changed in the current second are never recorded. The output is the same with and
  without it. `--stats`, `--json`, `-v`, `--passthru`, `--include-zero` and `--files-without-match` bypass it.
- hgrep lists directories with `readdir` and opens files by path. The system-call savings above are not ported.
- A parallel bgrep walk leaves some separators between files out of the `bytes printed` statistic, and the
  number changes from run to run. hgrep always reports what `-j1` reports.
- After an empty match in front of a multi-byte character, bgrep misjudges the next boundary. hgrep copies that
  for `-w` and for patterns that begin with `\b{start-half}`, but not for `\b{start-half}` inside an alternation
  or for `(?-u:\B)`, where a few empty matches differ.

## Verification

- 1,418 conformance cases against the pinned binary: every option, the regex dialects, ignore rules, NUL
  bytes, encodings, compressed input, configuration and argument errors. The only divergences are the four
  help and version cases.
- `tests/cli.rs` covers what the runner cannot: symlinks, file times, terminals, signals, closed descriptors,
  timings, external decompressors, the cache, and equal output for every thread count. With `HEME_BLOOD_BIN`
  set it also compares 150 random searches with bgrep.
- Random patterns, flags, ignore trees and data were compared with bgrep outside the repository. That found the
  `crlf-empty`, `multiline-invert`, `word-after-multibyte` and `null-data` cases and the differences listed above.
- The 49 cases of the bconform suite against ripgrep give the same result for hgrep and bgrep, as do the
  manifest cases. The ones that fit the runner are in the conformance file, the rest in `tests/cli.rs`.
- The mapped-file rules for NUL bytes and non-UTF-8 file names only apply on Linux. That code has been
  type-checked for Linux but not run there.
