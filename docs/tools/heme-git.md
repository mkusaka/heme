# heme-git

The part of Blood's `pkg/git` that `bfd` uses, translated by `blood2rs`: `oid.blood`, `repo.blood`, `config/lex.blood`, and `index/`. Blood keeps the
index in the namespace `git.index`. Here it is the module `gitindex`, so that its `Repo` and `Error` stay apart from those of
`git`. The rest of `pkg/git` (objects, references, revisions, `status`, `diff`) is not translated, because no tool uses it.

| Blood | Rust |
| --- | --- |
| `oid.blood`, `repo.blood` | `src/git/oid.rs`, `src/git/repo.rs` |
| `config/lex.blood` | `src/git/config/lex.rs` |
| `index/format.blood`, `index/parse.blood`, `index/repo.blood` | `src/gitindex/format.rs`, `parse.rs`, `repo.rs` |

## Hand edits

Only in the tests:

| File | Places | Why |
| --- | --- | --- |
| `tests/index.rs` | 1 | A view of a value without a name |
| `tests/index.rs` | 1 | Two texts are compared, one of them owned |
| `tests/index.rs` | 3 | `git` runs without the settings of the user and the machine: a commit must not ask for the key of whoever runs the tests |

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `pkg/git/config/lex_tests.blood` | `src/git/tests/lex.rs` | 4 |
| `pkg/git/repo_tests.blood` | `src/git/tests/repo.rs` | 13 of 15 |
| `pkg/git/index/index_tests.blood` | `src/gitindex/tests/index.rs` | 47 |

Two `repo_tests.blood` integration tests require parts of Git outside the port:

- `repo object_format: linked worktree with relativeWorktrees reads branch and status` needs `git.refs` and `git.status`.
- `repo config: extensions.worktreeConfig and config.worktree core.filemode` needs synthetic repository fixtures, `git.status` and `git.diff`. The config reader itself includes the per-worktree override.

## Checks

- Blood v0.0.28: `cargo test -p heme-git` passed all 64 translated tests on macOS ARM64.

### Earlier checks (v0.0.25)

- Upstream tests: 59 of 59 on macOS ARM64, Linux ARM64 and Linux x86-64.
- `hfd` uses all of it: see the comparisons with `bfd` in [hfd](hfd.md#checks-v0028).
- Clippy without a warning on macOS ARM64 and Linux x86-64.
