# hloc

Port of `blood-loc` 0.1.0 (`apps/blood-loc`, `pkg/walk`): files, lines, code, comments and blanks for 39
languages.

## How blood-loc works

- Workers take directories from a channel, list them (`getattrlistbulk` on macOS), apply the ignore rules and
  count the files with `openat`, reusing one 256 KiB buffer each.
- The scanner streams 256 KiB chunks. Vector paths classify 64 bytes at a time for plain text, code, block
  comments, markup and YAML; the rest is a state machine. JavaScript and TypeScript keep a scope stack to tell
  a regular expression from a division.
- Ignore rules are indexed by exact name and extension, with Bloom filters in front.

## How hloc works

- `walk.rs`: one `rayon` task per directory. A task lists its directory, spawns its subdirectories, then counts
  its files. Files are read whole into a buffer per thread.
- `scan/`: a state machine over the whole file. `mod.rs` holds the generic rules driven by the flags in
  `lang.rs`, and `js.rs`, `yaml.rs` and `markup.rs` the parts with their own context. `memchr` skips over
  comments, strings and plain text. A file with a NUL byte is binary and is skipped before scanning.
- `ignore.rs`: each directory adds a level to a shared linked list. A verdict is the highest tier with a
  matching rule (`.rgignore`, `.ignore`, `.gitignore`, exclude file, global), and the last match within a tier.
- `glob.rs`: a linear matcher with bounded brace expansion.

## Behavior worth knowing (same as blood-loc)

- Git's ignore files apply outside repositories too. Rules above the walked root apply up to its repository,
  but `/` itself is never read.
- Symbolic links are followed on the command line and nowhere else.
- A path given twice is counted twice.
- Comment detection is lexical: heredocs, shell `case` patterns and similar constructs are not understood.

## Differences

- Shell completion functions are called `_hloc_complete`. The runner rewrites the name before comparing.
- Files are opened by path, not with `openat`, so entries whose path is longer than `PATH_MAX` are reported as
  errors instead of counted.
- A file is held in memory while it is counted; blood-loc keeps 256 KiB of it.

## Verification

- Conformance: `heme-conformance hloc`. bconform has no suite for blood-loc.
- 105,000 random files built from tokens of all languages, and 120 files above 256 KiB, gave the same counts per
  file as `blood-loc`, as did the pinned Blood tree.
- 240 random trees with ignore files, repositories, pointer files and global rules (960 runs), and 6,000 random
  command lines, gave the same output.
- `tests/process.rs`: links, permissions, FIFOs, stdout errors, and equal reports for every thread count.
- Not checked: execution on Linux.
