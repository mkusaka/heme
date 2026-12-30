# heme-rt

What Blood's compiler and standard library give to a program, for the crates that `blood2rs` translates from Blood.
It is not a general library: names, argument order, and stops are Blood's.
The translator is in `scripts/blood2rs`.

## Where the code comes from

- `src/made/` is output of `genrt.py`, from `std` at the pinned commit. It holds the functions that the translated
  programs use, and what those use in turn. Never edit it.
- Everything else is written by hand or edited after the translation. The table lists it. What has a source in Blood is
  to be replaced by output of the translator.

| Files in `src` | Lines | What it is |
| --- | --- | --- |
| `entry.rs` | 220 | the start of a program: `main`, the standard streams, the arguments |
| `str.rs` | 1036 | text (`str`): up to 23 bytes in place |
| `bytes.rs`, `bytes_.rs`, `spare.rs` | 752 | `std.bytes`: parts that write past the length of a buffer |
| `map/` | 9802 | `std.Map`, `std.Set`: translated, then edited |
| `threads/handwritten`, `sync.rs` | 2380 | `std.tasks`, `std.sync`, and how their threads wait |
| `threads/translated` | 28000 | the same by Blood's own runtime, translated. Not used, see [below](#the-thread-pool-stays-hand-written) |
| `term_exit/` | 9242 | `std.rt.term_exit`: translated, with the system calls by hand |
| `raw/`, `ffi.rs` | 2696 | system calls, for one file of Blood each |
| `mmap.rs`, `shared_rw.rs`, `fd_read.rs` | 845 | `std.ReadMap`, `std.SharedReadMap`, `std.SharedReadWriteMap`, reads into a buffer |
| `service.rs`, `scope.rs`, `oneof.rs`, `errno.rs`, `errors.rs`, `flags.rs`, `deep.rs`, `prelude.rs`, `intrinsics.rs`, `facade.rs` | 1362 | the language itself: services, `defer`, errors, `@intrinsic`, names |
| `tape.rs`, `tape_rng.rs`, `testing.rs`, `steps.rs`, `trap.rs`, `perf.rs` | 876 | the test runner: seeds, budgets, stops |
| `hash.rs`, `json.rs`, `num.rs`, `hot.rs`, `os.rs`, `path.rs`, `rand.rs`, `text.rs`, `text_more.rs` | 393 | what the translated modules take from outside |

## What to know when reading it

- `Str` is one alias for the owned text type. `Bytes` is `Vec<u8>` and grows as Blood's does: 64 bytes at first, then
  twice the size.
- A service (`rt::sys::fs`, `rt::sys::env`, ...) is a set of functions that call the layer in scope, or the machine when
  there is none. `X::provide(..)` replaces it until the returned value is dropped, also after a panic. Tasks inherit it.
- A function that fails in several ways returns `OneOf2` to `OneOf7`, with the errors sorted by name.
- `Flow` is how a block with a `defer` is left.

## Replaced by Rust or a crate

Everything else in `src/made` is a translation of the body that Blood has. `std.simd` is [`heme-simd`](heme-simd.md). These functions have a body in Blood that is
not taken; `scripts/blood2rs/replaced.tsv` is the same list, and `replaced.py` fails when a function is missing in it. The names are patterns, without `std.`. The numbers are
instructions of Rust for one of Blood on macOS ARM64, in loops of one function. Those over 1.1 stay because no tool gets slower by them than 1.10 times Blood in the measurements
of the tools.

| Blood | Here | Reason | Checked by | Instructions |
| --- | --- | --- | --- | --- |
| `Vec.contains` | translated for items other than text; a loop with `==` for text | the loop of Rust took 1.97 | std_vec | 0.98 (text: 0.43 to 1.0) |
| `slice.(copy_within)\|Vec.copy_within\|bytes.Bytes.copy_within` | `<[T]>::copy_within` behind the check of Blood | a body of raw addresses | std_buf, buf_copy; test copy_within_* | 1.35 for 8 bytes at a time: five instructions a call |
| `Vec.(insert\|insert_copy\|remove\|remove_copy\|swap_remove\|pop\|pop_linear\|try_pop\|try_push\|push\|push_linear\|append_copy\|append_move\|truncate\|clear\|swap\|retain\|dedup_by\|drain_with\|reverse\|view_of\|view_of_mut\|view_linear\|get\|get_view\|get_cloned\|set\|slice\|slice_mut\|len\|len_linear\|is_empty\|is_empty_linear\|new\|new_linear\|cap\|reserve\|with_capacity\|with_capacity_default\|with_capacity_u8\|filled\|zeroed_u8\|read_at\|into_empty)\|slice.(is_empty\|swap\|fill\|to_vec\|copy_bytes)` | the function of `Vec` or of a slice | a `Vec` of Rust owns the memory that these bodies change by address | std_vec, vec_ops, vec_hof, view_mut, std_checked; tests of std/vec | push 0.91, insert at the front 1.17, remove at the front 0.91, swap_remove 0.58, retain 0.69, dedup 1.06, reverse 0.48, filled 0.87, fill 1.01, to_vec 0.84 |
| `(bytes.Bytes\|bytes.SpareWriter).*\|Vec.(write_spare_u8\|write_zeroed_u8\|push_bytes\|push_hex_decoded\|copy_from_slice\|copy_from_str\|into_str\|zeroize\|truncate_zeroize)\|bytes.spare_write_exact_uninit\|cpath_in_bytes\|read_map_from_raw\|swar_pack_4x8` | functions of `heme-rt/src/bytes.rs`, `bytes_more.rs`, `spare.rs` | `Bytes` is a `Vec<u8>`; the growth is that of Blood | std_bytes_edit, std_bytes_spare, bytes_ops, buf_copy, u8_text; tests of std/bytes | push_byte 1.27, push_bytes 0.95, from text of ASCII 1.25, from other text 1.05 |
| `bytes.(load\|store)_*` | `from_le_bytes`, `from_be_bytes` and back | the bodies put single bytes together | std_bytes_edit | not measured alone: one load or store and a check of the length in both |
| `bytes.(eq\|starts_with\|ends_with\|of_str\|to_str)\|slice.eq\|rt.(slice_eq_u8\|str_equal)\|text.(starts_with\|ends_with\|contains\|is_empty)` | `==`, `starts_with`, `ends_with`, `contains` of Rust | the same question about bytes | std_text, std_search, str_ops | starts_with 0.31, == of 8 bytes 0.69, contains 0.43 |
| `text.(eq_ignore_ascii_case\|ascii_lower\|ascii_upper\|is_ascii_alpha\|is_ascii_digit\|from_utf8_slice\|trim)` | `eq_ignore_ascii_case`, `to_ascii_lowercase`, `trim_ascii` and so on; UTF-8 by the translated `validate_utf8` | the same set of bytes (rustfns.tsv) | std_text, text_unicode, str_trim, u8_text; tests validate_utf8_is_std_* | eq_ignore_ascii_case 0.36 to 0.49, trim 0.43 |
| `text.(show\|reserve\|with_capacity\|clear\|zeroize)\|rt.(str_reserve\|str_clear\|str_cap)` | `Str` of `heme-rt/src/str.rs` | `Str` has the three forms of `str` of Blood; the bodies change it by address | str_ops, show_num, show_text, std_text_edit; tests in str.rs | push of a short text 0.56, a number as text 1.16 to 1.19, a float as text 1.20, two texts as one 0.75 |
| `slice.hash` | `rt::Hash` | the hash of Blood, item by item; bytes together where Blood does that | std_wyhash_split, std_map; tests of std/hash | numbers 1.00, texts 0.91 |
| `hash.blake3*` | crate `heme-blake3` | measured before 009 (docs/tools/hhash.md) | tests of std/hash; hhash against Blood | see docs/tools/hhash.md |
| `json.encode` | the trait `rt::Json` | the converter writes what Blood's compiler derives | tests of std/json | not measured alone; hjq and hbench as a whole |
| `num.(min\|max\|clamp)\|mem.*\|Ordering.*\|(Option\|Result).*\|Box.*\|(f32\|f64).fma\|clamp_bounds_ok` | the function of Rust with this name | the same meaning (rustfns.tsv) | int_std, float_std, float_minmax, options, order_cmp, float_math | min and max 1.12 (with the loop around them); the others are moves of registers |
| `time.millis\|os.macos\|sys.Stat.file_id\|os.Fd.borrow\|bind.byte` | the same expression in place | one line | os_branch, target_os | no loop, no call |
| `tasks.*` | `heme-rt/src/threads/handwritten`: the same pool, counts and order, on threads of `std` | Blood starts its threads and its fibers by address | tasks, scopes; tests of std/tasks | par_map 0.44 |
| `rt.(pool_*\|park_u32\|wake_*\|blocking_width\|enter_blocking\|exit_blocking\|block_token_*\|cancel_*\|fibers_active\|host_cpu_word\|set_host_cpu_word\|cpu_count\|root_at\|rt_root_u32_cached\|lockdep_*\|add_sat_u64)` | `heme-rt/src/threads/handwritten`, `ffi.rs` | the inside of the pool | tasks; tests of std/tasks and std/sys/poll | part of par_map |
| `sync.*` | `Arc`, `Mutex` of `heme-rt/src/sync.rs` | the memory model of Blood (cells, addresses, marks of who owns a block) is not there; the type of Rust owns the memory | cov_shared; tests of std/sync | not measured alone: an atomic instruction in both |
| `rt.(cell_*\|arena_alloc)` | none: a `Vec`, a `Box` or `rt::Arena` in their place | the memory model of Blood (cells, addresses, marks of who owns a block) is not there; the type of Rust owns the memory | deep_drop, std_buf | not a function here |
| `(sys.)?(Shared(Read\|ReadWrite\|Rw)?(Map\|Handle\|Pin\|RwHandle\|RwPin\|ReadMap\|ReadWriteMap)).*\|sys.mmap_shm_rw_fd\|shared_map_from_raw\|rt.read_map_*` | `heme-rt/src/mmap.rs`, `shared_rw.rs` | a map has an owner, who takes it away | tests of std/mmap and std/sys/fs | system calls: the same number |
| `rt.(perf_self_*\|env_*\|arg*\|cstr_bytes\|ffi_*\|th_unpack_winsize\|profile_process_exit\|rt_*\|linux_sigaction*)\|with_cpath_bytes\|heap_cpath_buf\|retry_fdat_eintr\|sys.(write_at_non_append_fd\|close_quiet)\|Vec.read_from_*` | `heme-rt/src/os.rs`, `ffi.rs`, `fd_read.rs`, `raw/` | what Blood's runtime has from the start of the process or asks the C library for | os_rt; tests of std/sys, std/os; tests/process.rs, tests/entry.rs | system calls: the same number |
| `os.(ExitCleanup.*\|term_*)` | `heme-rt/src/term_exit/`: the same functions, translated by hand | the state is a table that a signal handler reads; the converter has no rule for it | tests of std/os | a few calls in a program |
| `hot.*` | `heme-rt/src/hot.rs`: a `Box` of Rust | Blood keeps a value over the reload of a program's code, which there is none of here | tests of hdu | not measured alone |
| `mk_raw_cpath\|sl_is_type\|sort_is_type` | `ffi.rs`, `intrinsics.rs` | an address, or two types compared | tests of std/slice | decided while compiling |
| `Tape.*\|tape.*\|test.*` | `heme-rt/src/tape.rs`, `testing.rs` | only tests use it; the draws are those of Blood | tests of std/tape | only in tests |

The sorts were functions of Rust up to version 009. They are translated now: the numbers of comparisons and allocations are those of Blood, and the sorts of numbers are
radix sorts as in Blood. The code of these sorts works on addresses. Every address that is written through comes from a borrow for changing.
Miri (tree borrows, permissive provenance) accepts them: `.github/workflows/miri.yml` runs, every week and after a change of this code, the 14 tests of `src/tests/sort_paths.rs` and the tests of `sort_by_key`
from Blood. The 14 tests reach every function of the sorts that uses an address, but for two paths that Miri has not seen: `sort_unstable_str_msd`, the radix sort of texts, which
`slice::sort_unstable` never reaches because its condition is always false here, and `sort_by_key_idx64`, which only lists of more than 2^32 items need.

## Test map

The v0.0.28 update is partial. The source patch no longer inserts a second unlock in the descriptor test: Blood now unlocks the shared lock itself. The lock probe renaming includes the extended Windows path cases. The source lists track the moved and new test files. The skip list has been rebased by test name, not yet recomputed to a fixed point. With the v0.0.28 sources, `rt.py check` applied the patch but reported 855 additional omissions and 53,905 differing lines across the 359-file runtime tree. Do not overwrite `src/made` with that output. Recompute the lists and reconcile the missing translations and manual edits first.

The checked-in runtime includes the new terminal hazard checks and escaping, the shared `Vec<u8>` / `Bytes` lossy conversion, and the file-system layer's bounded read preallocation hint. Full regeneration of `src/made` and reconciliation of `edits/heme-rt.patch` are pending. Do not treat a matching test name as evidence that all changed assertions have been ported or run.

Of 5,654 tests in Blood's `std`, the name check finds 1,989 in `heme-rt` or `heme-cli` and lists 3,665 omissions. Entries marked “Not yet ported” still need translation or a more specific diagnosis. The following historical examples refer to v0.0.25 line numbers.

These were left out only after they had been translated and had failed or not ended, because they look at the inside of Blood:

| Test in `std` | Why it cannot pass here |
| --- | --- |
| `sys/poll_tests.blood:1368`, `:1468`, `:2187` | They read the wake channel that a cancelled scope writes to. Here a wait looks for the cancellation in short steps. |
| `sync/shared_tests.blood:926` | It never ends: the consumer is started first and waits for the producer on the same thread. That works only on the fibers of Blood's interpreter; the comment in the test says that a native program of Blood blocks for ever as well. |
| `vec/try_push_tests.blood:351` | It asks for the room of a list whose items have no size. A `Vec` of Rust has no limit there. |

Two tests run without a few of their lines: `crypto/secret_tests.blood:17` does not ask for the capacity of `Bytes` (3 lines), and
`vec_tests.blood` has one stop less, that of a list of 2^64 - 1 items without a size.

The list below has every source file of `std` with tests. `scripts/blood2rs/std-tests.tsv` has the reason for each test that is left out, and

```sh
python3 scripts/blood2rs/std_tests.py .blood/src/std crates/heme-rt scripts/blood2rs/std-tests.tsv --cli crates/heme-cli --nextest .config/nextest.toml
```

fails when a test is neither here nor explained, when the sums do not agree, or when `nextest.toml` names a test that does not exist.

A test with a limit in time can fail on a busy machine: `.config/nextest.toml` runs those alone and tries them again. The limits of `@budget(max_steps: n)` are
checked only where the system counts the instructions of a process. Linux does not, and neither does a virtual Mac, as those of GitHub are. A change of this
crate needs one run of the tests on a real Mac.

| File in `std` | Tests | Here | Left out | Reasons |
| --- | ---: | ---: | ---: | --- |
| `algebra/map_algebra_tests.blood` | 15 | 0 | 15 | 15 need parts that no tool uses: `std.Map.difference`, `std.Map.union_with`, `std.Map.filter`, ... |
| `algebra/set_ops_tests.blood` | 15 | 0 | 15 | 15 need parts that no tool uses: `std.Set.difference`, `std.Set.append`, `std.Set.intersection`, ... |
| `arena_tests.blood` | 19 | 0 | 19 | 17 need parts that no tool uses: `std.arena.Arena.new`, `std.arena.SlabArena.new`, `std.arena.Arena.filled`, ... 2: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `asserts_tests.blood` | 2 | 1 | 1 | 1 need parts that no tool uses: `std.test.assert_msg_tag`. |
| `bigint_tests.blood` | 55 | 54 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `bind/bind_tests.blood` | 33 | 0 | 33 | 4 need parts that no tool uses: `std.bind.finished`, `std.bind.reader`, `std.bind.reader_with_budget`. 22: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 6: The converter has no rule yet for something in this test. 1: The converter takes `std.bind.Reader` for the type `Reader` of `std.compress.gzip` here. |
| `bind/pack_tests.blood` | 22 | 0 | 22 | 11 need parts that no tool uses: `std.bind.reader_with_budget`, `std.bind.reader`, `std.bind.get_le`, ... 7: The converter takes `std.bind.Reader` for the type `Reader` of `std.compress.gzip` here. 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: The converter has no rule yet for something in this test. |
| `bind/scalars_tests.blood` | 4 | 1 | 3 | 2: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: The converter has no rule yet for something in this test. |
| `bind/tuple_tests.blood` | 6 | 0 | 6 | 4: The converter takes `std.bind.Reader` for the type `Reader` of `std.compress.gzip` here. 2: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `bit/bitflags_tests.blood` | 18 | 0 | 18 | 4 need parts that no tool uses: `std.Flags.from_bits`, `std.BitFlags.all_mask`, `std.Flags.from_bits_truncate`, ... 10: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 4: The converter has no rule yet for something in this test. |
| `bit/bitmatrix_tests.blood` | 6 | 0 | 6 | 6 need parts that no tool uses: `std.BitMatrix.MAX_WORDS`, `std.BitMatrix.clear`, `std.BitMatrix.clear_all`, ... |
| `bit/bitset_tests.blood` | 22 | 0 | 22 | 19 need parts that no tool uses: `std.BitSet.clear`, `std.BitSet.MAX_BITS`, `std.BitSet.first_set`, ... 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `bits_tests.blood` | 19 | 12 | 7 | 5 need parts that no tool uses: `std.u64.sub_borrow`, `std.u16.mul_wide`. 2: It works out a value while it compiles, with a function that Rust does not run there. |
| `btree/btree_tests.blood` | 20 | 0 | 20 | 18 need parts that no tool uses: `std.BTreeMap.insert`, `std.BTreeMap.clear`, `std.BTreeMap.contains`, ... 1: The converter has no rule yet for something in this test. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `bytes/cursor_tests.blood` | 10 | 5 | 5 | 5: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `bytes/ops_tests.blood` | 12 | 12 | 0 |  |
| `bytes/set_tests.blood` | 6 | 6 | 0 |  |
| `bytes_tests.blood` | 39 | 36 | 3 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: It needs a UDP socket. No tool uses the network. |
| `cell_tests.blood` | 5 | 0 | 5 | 4 need parts that no tool uses: `std.cell.Cell.get`. 1: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `cli/cli_f32_tests.blood` | 2 | 2 | 0 |  |
| `cli/cli_tests.blood` | 147 | 139 | 8 | 8: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `cli/complete/bash_tests.blood` | 3 | 3 | 0 |  |
| `cli/complete/fish_tests.blood` | 1 | 1 | 0 |  |
| `cli/complete_tests.blood` | 58 | 58 | 0 |  |
| `cli/derive_tests.blood` | 74 | 28 | 46 | 45: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: Not yet ported from v0.0.28: the CLI test suite is translated separately in heme-cli. |
| `cli/error_tests.blood` | 22 | 22 | 0 |  |
| `cli/help_tests.blood` | 24 | 24 | 0 |  |
| `cli/hits_tests.blood` | 3 | 3 | 0 |  |
| `cli/internal/internal_tests.blood` | 4 | 0 | 4 | 2: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 2: Not yet ported from v0.0.28: the CLI test suite is translated separately in heme-cli. |
| `cli/parse_tests.blood` | 30 | 30 | 0 |  |
| `cli/spec_tests.blood` | 57 | 57 | 0 |  |
| `compress/deflate_tests.blood` | 29 | 0 | 29 | 26 need parts that no tool uses: `std.compress.deflate.DEFAULT_MAX_BLOCKS`, `std.compress.deflate.CompressScratch.new`, `std.compress.deflate.adler32_from`, ... 3: The converter has no rule yet for something in this test. |
| `compress/gzip_tests.blood` | 44 | 0 | 44 | 43 need parts that no tool uses: `std.compress.gzip.DEFAULT_MAX_OUT`, `std.compress.gzip.Decoder.finish`, `std.compress.gzip.decompress`, ... 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `compress/zstd_decode_audit_tests.blood` | 6 | 0 | 6 | 6 need parts that no tool uses: `std.compress.gzip.Decoder.finish`, `std.compress.zstd.fse_read_counts_i16`, `std.compress.zstd.huff_4stream_small`, ... |
| `compress/zstd_dict_tests.blood` | 45 | 0 | 45 | 45 need parts that no tool uses: `std.compress.zstd.DEFAULT_MAX_OUT`, `std.compress.zstd.Dict.parse`, `std.compress.zstd.Decoder.finish_reuse`, ... |
| `compress/zstd_options_tests.blood` | 3 | 0 | 3 | 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `compress/zstd_tests.blood` | 33 | 0 | 33 | 33 need parts that no tool uses: `std.compress.zstd.DEFAULT_MAX_OUT`, `std.compress.zstd.BLOCK_MAX`, `std.compress.gzip.Decoder.finish`, ... |
| `core_tests.blood` | 4 | 2 | 2 | 2: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `cpu_tests.blood` | 2 | 0 | 2 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: heme-simd has no vectors of floats; no tool uses them. |
| `crypto/aes_gcm_tests.blood` | 28 | 0 | 28 | 27 need parts that no tool uses: `std.crypto.AEAD_TAG_LEN`, `std.crypto.AesGcmKey.new`, `std.crypto.aes_encrypt`, ... 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `crypto/argon2_tests.blood` | 12 | 1 | 11 | 11 need parts that no tool uses: `std.crypto.argon2_into`, `std.crypto.argon2`, `std.crypto.ARGON2_MAX_PARALLELISM`. |
| `crypto/blake2b_tests.blood` | 10 | 0 | 10 | 10 need parts that no tool uses: `std.crypto.Blake2b.finish`, `std.crypto.Blake2b.finish_into_wipe`, `std.crypto.BLAKE2B_BLOCK_LEN`, ... |
| `crypto/blake2s_tests.blood` | 10 | 0 | 10 | 10 need parts that no tool uses: `std.crypto.Blake2s.finish`, `std.crypto.BLAKE2S_BLOCK_LEN`, `std.crypto.Blake2s.finish_into_wipe`, ... |
| `crypto/chacha20_poly1305_tests.blood` | 38 | 1 | 37 | 37 need parts that no tool uses: `std.crypto.AEAD_TAG_LEN`, `std.text.from_hex`, `std.crypto.chacha20_xor`, ... |
| `crypto/ct_tests.blood` | 10 | 4 | 6 | 6 need parts that no tool uses: `std.crypto.ct_eq_fixed`, `std.crypto.ct_select_u32`, `std.crypto.ct_copy_if`, ... |
| `crypto/ed25519_tests.blood` | 20 | 1 | 19 | 19 need parts that no tool uses: `std.crypto.FE_ONE`, `std.crypto.ED_B_ODD`, `std.crypto.ed25519_public`, ... |
| `crypto/hkdf_tests.blood` | 7 | 0 | 7 | 7 need parts that no tool uses: `std.crypto.HKDF_SHA256_MAX_LEN`, `std.crypto.hkdf_sha256_expand`, `std.crypto.hkdf_sha384_expand`, ... |
| `crypto/hmac_tests.blood` | 16 | 0 | 16 | 16 need parts that no tool uses: `std.crypto.HmacSha256.finish`, `std.crypto.hmac_sha1`, `std.crypto.HmacSha384.finish`, ... |
| `crypto/kdf_rss_tests.blood` | 2 | 0 | 2 | 2 need parts that no tool uses: `std.crypto.argon2id`, `std.crypto.SCRYPT_DEFAULT_MAX_MEM`. |
| `crypto/md5_tests.blood` | 4 | 0 | 4 | 4 need parts that no tool uses: `std.crypto.md5`, `std.crypto.MD5_LEN`. |
| `crypto/pbkdf2_tests.blood` | 4 | 0 | 4 | 4 need parts that no tool uses: `std.crypto.pbkdf2_hmac_sha1`, `std.crypto.pbkdf2_hmac_sha256_into`, `std.crypto.pbkdf2_hmac_sha512`, ... |
| `crypto/redacted_tests.blood` | 10 | 0 | 10 | 4 need parts that no tool uses: `std.Redacted.expose`, `std.Redacted.eq_str`, `std.Redacted.eq_bytes`. 6: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `crypto/scrypt_tests.blood` | 4 | 0 | 4 | 4 need parts that no tool uses: `std.crypto.SCRYPT_DEFAULT_MAX_MEM`. |
| `crypto/secret_tests.blood` | 14 | 1 | 13 | 10 need parts that no tool uses: `std.crypto.Secret.expose_bytes`, `std.crypto.Secret.init_with`, `std.crypto.Secret.from_mut`, ... 3: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `crypto/sha1_hw_tests.blood` | 2 | 1 | 1 | 1 need parts that no tool uses: `std.crypto.sha1_compress_blocks`. |
| `crypto/sha1_tests.blood` | 10 | 3 | 7 | 6 need parts that no tool uses: `std.crypto.Sha1.finish_into`, `std.crypto.Sha1.is_wiped`. 1 look inside what is written another way here: `std.rt.rt_slice_mut_at`. |
| `crypto/sha256_tests.blood` | 10 | 10 | 0 |  |
| `crypto/sha3_tests.blood` | 13 | 0 | 13 | 13 need parts that no tool uses: `std.crypto.Keccak256.finish`, `std.crypto.Sha3_224.finish`, `std.crypto.SHA3_224_LEN`, ... |
| `crypto/sha512_hw_tests.blood` | 1 | 0 | 1 | 1 need parts that no tool uses: `std.crypto.SHA384_IV`. |
| `crypto/sha512_tests.blood` | 6 | 0 | 6 | 6 need parts that no tool uses: `std.crypto.Sha384.finish_into_wipe`, `std.crypto.Sha384.finish`, `std.crypto.sha384`. |
| `crypto/siphash_tests.blood` | 9 | 8 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `crypto/x25519_tests.blood` | 11 | 0 | 11 | 11 need parts that no tool uses: `std.crypto.x25519`, `std.crypto.x25519_public`, `std.crypto.x25519_shared`, ... |
| `derive_generic_tests.blood` | 13 | 4 | 9 | 7: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 2: A type holds a value of its own type. Blood puts that behind a pointer by itself, and the converter has no rule for it in std. |
| `derived_chain_walk_tests.blood` | 1 | 0 | 1 | 1: The converter has no rule yet for something in this test. |
| `draw_tests.blood` | 33 | 0 | 33 | 28 need parts that no tool uses: `std.Draw.draw`, `std.draw.ascii_str`, `std.draw.bytes_biased`, ... 4: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: The converter has no rule yet for something in this test. |
| `enc_base32_tests.blood` | 8 | 0 | 8 | 8 need parts that no tool uses: `std.enc.base32_decode_into`, `std.enc.base32_decode_vec`, `std.enc.base32_decode`. |
| `enc_base32_trap_tests.blood` | 2 | 0 | 2 | 2 need parts that no tool uses: `std.enc.base32_encode_into`, `std.enc.base32_decode_vec`. |
| `enc_tests.blood` | 52 | 4 | 48 | 32 need parts that no tool uses: `std.enc.push_percent_decode`, `std.enc.base64_decode_into`, `std.enc.base64_decode`, ... 9 look inside what is written another way here: `std.rt.rt_slice_mut_at`. 3: The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. 1: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: Tests `std.enc.push_percent` and `std.enc.base64_str`, which this version of heme-rt does not have. 1: Tests `std.enc.percent_decode_bytes` against `std.enc.push_percent`, which this version of heme-rt does not have. 1: Tests `std.enc.push_percent_decode` and its relatives, which this version of heme-rt does not have. |
| `ffi/cfn_tests.blood` | 2 | 1 | 1 | 1 need parts that no tool uses: `std.ffi.CFn.from_raw`. |
| `ffi/cstr_tests.blood` | 10 | 1 | 9 | 3 need parts that no tool uses: `std.ffi.CStr.len`. 6 look inside what is written another way here: `CStrLibc.getenv`, `CStrLibc.strlen`, `std.rt.ffi_cstr_to_str`, ... |
| `ffi/ptr_tests.blood` | 6 | 0 | 6 | 3 need parts that no tool uses: `std.ffi.MutPtr.add`, `std.ffi.MutPtr.is_null`. 3 look inside what is written another way here: `HeapProbe.alloc`, `PtrProbe.memchr`. |
| `ffi/sink_tests.blood` | 6 | 0 | 6 | 6 need parts that no tool uses: `std.ffi.StringPool.check_tail`, `std.ffi.StringPool.capacity`, `std.ffi.StringPool.get`, ... |
| `ffi/types_tests.blood` | 5 | 1 | 4 | 1 need parts that no tool uses: `std.ffi.CLong.from_i64`. 3 look inside what is written another way here: `CLongSys.labs`, `CSizeSys.strlen`, `COffSys.lseek`. |
| `fs_ops_tests.blood` | 27 | 23 | 4 | 2 need parts that no tool uses: `std.os.list_dir`. 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `gen_tests.blood` | 17 | 0 | 17 | 17 need parts that no tool uses: `std.Gen.Memory`. |
| `hash_tests.blood` | 40 | 10 | 30 | 17 need parts that no tool uses: `std.hash.Blake3`, `std.hash.crc32_tables_from`, `std.hash.crc32c`, ... 10: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `hash_trap_tests.blood` | 2 | 0 | 2 | 1 need parts that no tool uses: `std.hash.CHUNK_BLOCKS`. 1: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `heap/binary_heap_tests.blood` | 13 | 0 | 13 | 12 need parts that no tool uses: `std.BinaryHeap.capacity`, `std.BinaryHeap.from_vec`, `std.BinaryHeap.into_sorted_vec`, ... 1: The converter has no rule yet for a trait function of std that a type parameter calls. |
| `hof_extra_tests.blood` | 5 | 3 | 2 | 1 need parts that no tool uses: `std.Option.and_then`. 1: The converter does not translate this test correctly yet. rustc says: type mismatch in closure arguments. |
| `hot/rt_tests.blood` | 1 | 0 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `hot_tests.blood` | 57 | 0 | 57 | 1 need parts that no tool uses: `std.test.expect_clean`. 43 look inside what is written another way here: `std.hot.box_drop`, `std.hot.box_into_inner`, `std.hot.box_new_shared`, ... 9: The converter has no rule yet for something in this test. 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `io_tests.blood` | 37 | 34 | 3 | 3 need parts that no tool uses: `std.io.StdinLineReader.line`, `std.io.StdoutWriter.finish`. |
| `iter_tests.blood` | 7 | 0 | 7 | 7 need parts that no tool uses: `std.iter.range`, `std.iter.filter_map_fold`, `std.iter.range_inclusive`. |
| `json/cursor_tests.blood` | 36 | 0 | 36 | 32 need parts that no tool uses: `std.json.Pull.at_end`, `std.json.Pull.enter_array`, `std.json.Cursor.bool_or`, ... 2: The converter has no rule yet for `?` on a call of a type parameter that cannot fail. 2: The converter has no rule yet for something in this test. |
| `json/derive_fields_tests.blood` | 10 | 0 | 10 | 1 need parts that no tool uses: `std.get_u32_slow`. 7: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `json/derive_runtime_tests.blood` | 12 | 1 | 11 | 4 need parts that no tool uses: `std.json_derive_table_push`, `std.json.Value.from_i64`. 7: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `json/doc_tests.blood` | 64 | 0 | 64 | 64 need parts that no tool uses: `std.json.Doc.parse_bytes`, `std.json.Doc.parse`, `std.json.doc_at`, ... |
| `json/encode_tests.blood` | 20 | 0 | 20 | 20 need parts that no tool uses: `std.json.Doc.encode`, `std.json.Doc.parse`, `std.json.DOC_TAG_ARRAY`, ... |
| `json/framer_tests.blood` | 12 | 0 | 12 | 12 need parts that no tool uses: `std.json.Framer.feed`, `std.json.Cursor.as_i64`, `std.json.Framer.depth`. |
| `json/map_tests.blood` | 20 | 0 | 20 | 13 need parts that no tool uses: `std.json.decode_secure_map_bytes_with_key`, `std.json_object_after_value`, `std.json.decode_secure_map`. 7: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `json/patch_tests.blood` | 4 | 0 | 4 | 3 need parts that no tool uses: `std.json.Cursor.patch_field`, `std.FieldPatch.apply`. 1: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `json/rename_all_fields_tests.blood` | 4 | 0 | 4 | 4: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `json/schema_tests.blood` | 7 | 0 | 7 | 7 need parts that no tool uses: `std.json.JsonSchema`. |
| `json/value_tests.blood` | 15 | 0 | 15 | 12 need parts that no tool uses: `std.json.ObjectBuilder.finish`, `std.json.Bad.format_in`, `std.json.Value.as_i64`, ... 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `json/writer_tests.blood` | 13 | 0 | 13 | 13 need parts that no tool uses: `std.json.Writer.begin_array`, `std.json.Writer.array`, `std.json.Writer.begin_object`, ... |
| `json_derive_orphan_tests.blood` | 2 | 0 | 2 | 1: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: The converter has no rule yet for something in this test. |
| `json_derive_tests.blood` | 110 | 0 | 110 | 3 need parts that no tool uses: `std.json.format_pretty`, `std.json.Doc.decode`. 106: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `json_f32_tests.blood` | 3 | 0 | 3 | 3 need parts that no tool uses: `std.get_f32_slow`. |
| `json_tests.blood` | 27 | 5 | 22 | 17 need parts that no tool uses: `std.json.ObjectBuilder.finish`, `std.json.check_depth_at`, `std.json.str_encoded_len`, ... 1 look inside what is written another way here: `std.json.StringSpan`. 2: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: A type holds a value of its own type. Blood puts that behind a pointer by itself, and the converter has no rule for it in std. 1: The converter has no rule yet for something in this test. |
| `log_tests.blood` | 13 | 0 | 13 | 13 need parts that no tool uses: `std.Log.Null`, `std.Log.debug`, `std.Log.info`, ... |
| `map/ordered_tests.blood` | 9 | 0 | 9 | 9 need parts that no tool uses: `std.OrderedMap.capacity`, `std.OrderedMap.for_each`, `std.OrderedMap`, ... |
| `map/secure_tests.blood` | 27 | 3 | 24 | 13 need parts that no tool uses: `std.SecureMap.get`, `std.SecureMap.for_each`, `std.SecureMap.ensure_str`, ... 10: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `map/writes_tests.blood` | 4 | 0 | 4 | 4: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `map_tests.blood` | 77 | 75 | 2 | 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `math/float_scratch_tests.blood` | 4 | 3 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `math/special_tests.blood` | 9 | 4 | 5 | 5: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `math_tests.blood` | 41 | 13 | 28 | 14 need parts that no tool uses: `std.f32.lerp`, `std.f32.fract`, `std.f32.round_ties_even`, ... 9: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 4: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: The converter does not translate this test correctly yet. rustc says: mismatched types. |
| `mem/box_tests.blood` | 29 | 0 | 29 | 19: Its subject is `std.Box`; heme-rt uses the `Box` of Rust. 6: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 3: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: The converter has no rule yet for something in this test. |
| `mem/mmap_table_tests.blood` | 11 | 1 | 10 | 8: Its subject is `std.MmapTable`, which no tool uses. 2: Its subject is `std.ReadView`, the owner of a mapping that only `std.MmapTable` uses. |
| `mem_tests.blood` | 24 | 16 | 8 | 3 need parts that no tool uses: `std.f16.to_f32`, `std.mem.same_type`. 2: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: `f16` is not part of stable Rust. 1: heme-simd has no vectors of floats; no tool uses them. 1: Asks Blood's own allocator to give memory back (`std.mem.trim_heap`); Rust programs use another allocator. |
| `memdb_layer_tests.blood` | 2 | 2 | 0 |  |
| `meta/derive_array_tests.blood` | 12 | 4 | 8 | 4: The converter has no rule yet for something in this test. 3: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: A type holds a value of its own type. Blood puts that behind a pointer by itself, and the converter has no rule for it in std. |
| `meta/derive_tests.blood` | 27 | 0 | 27 | 18: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 8: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: The converter has no rule yet for something in this test. |
| `meta/dispatch_tests.blood` | 21 | 0 | 21 | 19: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 2: The converter has no rule yet for something in this test. |
| `meta/walk_tests.blood` | 15 | 0 | 15 | 13: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `meta_tests.blood` | 4 | 0 | 4 | 1 need parts that no tool uses: `std.bind.reader_with_budget`. 3: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `mime_tests.blood` | 13 | 0 | 13 | 13 need parts that no tool uses: `std.mime.from_extension`, `std.mime.sniff`, `std.mime.from_path`. |
| `num_tests.blood` | 11 | 10 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `option_tests.blood` | 14 | 3 | 11 | 3 need parts that no tool uses: `std.Option.and_then`, `std.Option.map_or`, `std.Result.and_then`. 6: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: The converter has no rule yet for something in this test. 1: The converter does not translate this test correctly yet. rustc says: type annotations needed. |
| `ord_tests.blood` | 2 | 1 | 1 | 1 need parts that no tool uses: `std.Ordering.then_with`. |
| `os/errno_tests.blood` | 3 | 3 | 0 |  |
| `os/fd_tests.blood` | 35 | 30 | 5 | 2 need parts that no tool uses: `std.WIN_FD_FLAG_TEST_NOCLOSE`. 1 look inside what is written another way here: `std.rt.RtSys.mmap`. 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `os/ktls_tests.blood` | 5 | 0 | 5 | 5 need parts that no tool uses: `std.os.ktls_pack_tls13`, `std.os.ktls_attach_ulp`, `std.os.accept`, ... |
| `os/net_tests.blood` | 24 | 1 | 23 | 18 need parts that no tool uses: `std.sys.Net`, `std.os.accept`, `std.os.accept_nonblocking`, ... 5: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `os/poll_entry_tests.blood` | 13 | 7 | 6 | 5 need parts that no tool uses: `std.os.uname_arch`, `std.os.machine_arch`, `std.os.host_arch`, ... 1 look inside what is written another way here: `std.rt.win_proc_arch_word`. |
| `os/sys_abi_tests.blood` | 8 | 5 | 3 | 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: Tests sockets (`accept` and `send_all`), which this version of heme-rt does not have. |
| `os/unix_tests.blood` | 14 | 1 | 13 | 12 need parts that no tool uses: `std.sys.Unix`, `std.os.unix_accept`, `std.os.unix_listen`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `os_sys_soundness_tests.blood` | 18 | 16 | 2 | 1 need parts that no tool uses: `std.os.Libc.shutdown`. 1 look inside what is written another way here: `std.rt.win_rmdir`. |
| `os_tests.blood` | 29 | 26 | 3 | 1 need parts that no tool uses: `std.os_tests.os_test_state_get`. 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `parse/float_tests.blood` | 2 | 0 | 2 | 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `parse_tests.blood` | 38 | 35 | 3 | 1 need parts that no tool uses: `std.i32.unsigned_abs`. 2: Its subject is the checked types `std.NonZeroU*` and `std.NonMaxU*`. No tool names them; only the inside of std (threads, log, arena) does, and that part is not translated. |
| `patch/field_patch_tests.blood` | 1 | 0 | 1 | 1 need parts that no tool uses: `std.FieldPatch.apply`. |
| `path/os_path_tests.blood` | 18 | 17 | 1 | 1 need parts that no tool uses: `std.path.OsPath.to_cstr`. |
| `path_tests.blood` | 34 | 28 | 6 | 5 need parts that no tool uses: `std.path.win_mkdir_ends`, `std.path.with_extension`, `std.path.win_has_parent_segment`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `perf/bench_tests.blood` | 5 | 0 | 5 | 4 need parts that no tool uses: `std.perf.ratio_ci_95`, `std.perf.BENCH_MAX_WARMUP_BATCHES`, `std.perf.BenchSample.to_json`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `perf/paired_tests.blood` | 24 | 4 | 20 | 20 need parts that no tool uses: `std.perf.EpochLock.epoch`, `std.perf.PairedRun.next`, `std.perf.PairedReport.from_samples`, ... |
| `perf/stats_tests.blood` | 30 | 5 | 25 | 24 need parts that no tool uses: `std.perf.stats.PerfVerdict.reason`, `std.perf.stats.PerfVerdict.ratio`, `std.perf.stats.analyze_ns`, ... 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `perf_tests.blood` | 49 | 10 | 39 | 36 need parts that no tool uses: `std.perf.HwCounters.open`, `std.perf.BENCH_MAX_FIXED_BATCH_ITERS`, `std.perf.HwCounters.open_inherited`, ... 3: It works out a value while it compiles, with a function that Rust does not run there. |
| `process_batch_tests.blood` | 19 | 14 | 5 | 4 need parts that no tool uses: `std.sys.run_argvs`, `std.sys.MAX_WIDTH`. 1: The converter does not translate this test correctly yet. rustc says: mismatched types. |
| `rand_tests.blood` | 17 | 4 | 13 | 13 need parts that no tool uses: `std.rand.Rng.normal`, `std.rand.Rng.unit`, `std.sim.SimTapeStore`, ... |
| `result_tests.blood` | 8 | 1 | 7 | 6 need parts that no tool uses: `std.Result.and_then`, `std.Result.map`, `std.Result.unwrap_or_else`, ... 1: The converter does not translate this test correctly yet. rustc says: type annotations needed. |
| `rt/arena_tests.blood` | 27 | 0 | 27 | 27 look inside what is written another way here: `std.rt.STATE_ARENA_BASE`, `std.rt.ARENA_TAIL_BYTES`, `std.rt.ARENA_SLAB_BYTES`, ... |
| `rt/args_tests.blood` | 14 | 2 | 12 | 11 look inside what is written another way here: `std.rt.rt_win_parse_cmdline`, `std.rt.RT_WIN_CACHE_HDR_BYTES`, `std.rt.check_lossy`, ... 1: The converter has no rule yet for something in this test. |
| `rt/blocking_tests.blood` | 16 | 0 | 16 | 16 look inside what is written another way here: `std.rt.BLK_HEAD_OFF`, `std.rt.rtb_exited_zero`, `std.rt.BLK_QUEUED_OFF`, ... |
| `rt/buf_realloc_tests.blood` | 12 | 2 | 10 | 10 look inside what is written another way here: `std.rt.CACHE_SAN_INIT`, `std.rt.BUF_GUARD_BYTES`, `std.rt.BUF_CACHE_CLASSES`, ... |
| `rt/buf_tests.blood` | 140 | 2 | 138 | 1 need parts that no tool uses: `std.arena.Arena.with_capacity`. 127 look inside what is written another way here: `std.rt.BUF_CACHE_CLASSES`, `std.rt.CACHE_SAN_INIT`, `std.rt.STATE_HEAP_ALLOCS`, ... 4: The converter has no rule yet for something in this test. 3: It works out a value while it compiles, with a function that Rust does not run there. 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: A type holds a value of its own type. Blood puts that behind a pointer by itself, and the converter has no rule for it in std. |
| `rt/clotmon_tests.blood` | 13 | 0 | 13 | 1 need parts that no tool uses: `std.json.format_pretty`. 12 look inside what is written another way here: `std.rt.ClotmonConfig.default`, `std.rt.CLOTMON_KEEPALIVE_BASE_NS`, `std.rt.TasksStatsConfig.enabled`, ... |
| `rt/cstr_tests.blood` | 2 | 0 | 2 | 1 need parts that no tool uses: `std.ffi.CStr.len`. 1 look inside what is written another way here: `std.rt.FFI_CSTR_POOL_MIN_OWNER_SLOTS`. |
| `rt/det/runtime_tests.blood` | 17 | 0 | 17 | 7 look inside what is written another way here: `std.rt.DET_DEFAULT_MAX_TASKS`, `std.rt.DetSchedConfig.with_seed`, `std.rt.DET_RUN_ALIGN`, ... 10: The converter has no rule yet for something in this test. |
| `rt/det_tests.blood` | 26 | 0 | 26 | 26 look inside what is written another way here: `std.rt.DET_DEFAULT_MAX_TASKS`, `std.rt.DetSchedCore.advance_clock_to_next_deadline`, `std.rt.DetSchedCore.park`, ... |
| `rt/futex_tests.blood` | 22 | 1 | 21 | 20 look inside what is written another way here: `std.rt.WAIT_FALLBACK_INIT_NS`, `std.rt.DARWIN_WAIT_MAX_NS`, `std.rt.OffPoolTasks`, ... 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `rt/guard_tests.blood` | 33 | 0 | 33 | 28 look inside what is written another way here: `std.rt.guard_faulted`, `std.rt.guard`, `std.rt.GUARD_CTL_RING_HEAD`, ... 5: The converter has no rule yet for something in this test. |
| `rt/inj_grow_tests.blood` | 5 | 0 | 5 | 5: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `rt/interrupt_tests.blood` | 24 | 0 | 24 | 24 look inside what is written another way here: `std.rt.TLS_MASK_DEPTH`, `std.hot.TLS_HELD_HOT_LEASE`, `std.rt.CONT_STATE_INTERRUPTED`, ... |
| `rt/io_tests.blood` | 7 | 0 | 7 | 7 look inside what is written another way here: `std.rt.diag_location`, `std.rt.RtSys.mmap`, `std.rt.diag_prepare`, ... |
| `rt/lent_token_tests.blood` | 20 | 0 | 20 | 1 need parts that no tool uses: `std.os.unix_listen`. 7 look inside what is written another way here: `std.rt.lent_all_back`, `std.rt.POOL_PAGE_BYTES`, `std.rt.POOL_BASE_TARGET_OFF`, ... 10: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 2: The converter has no rule yet for something in this test. |
| `rt/libc_tests.blood` | 7 | 0 | 7 | 6 look inside what is written another way here: `std.rt.ROOT_TRIM_FP`, `std.rt.RtSys.dlerror`, `std.rt.RtSys.mmap`, ... 1: The converter has no rule yet for something in this test. |
| `rt/lockdep_tests.blood` | 30 | 0 | 30 | 1 need parts that no tool uses: `std.dbg_site`. 29 look inside what is written another way here: `std.rt.child_enable_lockdep`, `std.rt.G_TLS_BUMP`, `std.rt.G_NODE_LIVE`, ... |
| `rt/lockdep_waker_tests.blood` | 7 | 0 | 7 | 7 look inside what is written another way here: `std.rt.wld_exited`, `std.rt.STATE_ENVIRON`. |
| `rt/scratch_tests.blood` | 4 | 0 | 4 | 4 look inside what is written another way here: `std.rt.BUF_GUARD_BYTES`, `std.rt.CACHE_SAN_INIT`, `std.rt.GLIBC_MMAP_TRIGGER`. |
| `rt/slab_tests.blood` | 38 | 0 | 38 | 36 look inside what is written another way here: `std.rt.SLAB_BYTES`, `std.rt.BUF_CACHE_EXT_BYTES`, `std.rt.SLAB_BITS_WORDS`, ... 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `rt/slab_torture_tests.blood` | 5 | 0 | 5 | 5 look inside what is written another way here: `std.rt.st_assert_child`, `std.rt.SLAB_KEEP`. |
| `rt/str_tests.blood` | 30 | 26 | 4 | 1 look inside what is written another way here: `std.rt.str_push_bytes`. 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `rt/sync_tests.blood` | 179 | 2 | 177 | 2 need parts that no tool uses: `std.os.eprint`, `std.os.nproc_soft_limit`. 169 look inside what is written another way here: `A17WaitUnwindChild.alarm`, `std.rt.OffPoolTasks`, `std.rt.recovery_race_status`, ... 6: The converter has no rule yet for something in this test. |
| `rt/task_box_tests.blood` | 5 | 0 | 5 | 5: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `rt/term_exit/abi_tests.blood` | 1 | 0 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `rt/term_exit/host_tests.blood` | 13 | 13 | 0 |  |
| `rt/term_exit/signal_tests.blood` | 3 | 3 | 0 |  |
| `rt/term_exit/state_tests.blood` | 5 | 5 | 0 |  |
| `rt/term_exit/win_exit_tests.blood` | 5 | 0 | 5 | 5 look inside what is written another way here: `std.rt.ROOT_SLAB_L1`, `std.rt.TWX_HEADER_BYTES`, `std.rt.TWX_ARMED`, ... |
| `rt/thread_tests.blood` | 7 | 0 | 7 | 3 look inside what is written another way here: `std.rt.thread_alloc_control_utf16`, `std.rt.thread_test_check_saturation`, `ThreadSys.self_id`. 4: The converter has no rule yet for something in this test. |
| `rt/wait_line_tests.blood` | 24 | 0 | 24 | 24 look inside what is written another way here: `std.rt.WAIT_BACKEND_NATIVE`, `std.rt.WAIT_BACKEND_DET`, `std.rt.WAIT_BACKEND_CONT`, ... |
| `rt/width_ctl_tests.blood` | 58 | 0 | 58 | 1 need parts that no tool uses: `std.json.format_pretty`. 57 look inside what is written another way here: `std.rt.WidthController.new`, `std.rt.CtlConfig.default`, `std.rt.WidthController.completed_delta`. |
| `sim/env_tests.blood` | 26 | 0 | 26 | 23 need parts that no tool uses: `std.sys.Net`, `SimRandom`, `SimTapeStore`, ... 2 look inside what is written another way here: `PoolTasks`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sim/fs_tests.blood` | 75 | 73 | 2 | 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sim/net_edge_tests.blood` | 6 | 0 | 6 | 6: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sim/net_tests.blood` | 46 | 0 | 46 | 43 need parts that no tool uses: `std.sys.Net`, `SimTapeStore`, `std.sim.SIMNET_LOOPBACK`. 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `simd_tests.blood` | 27 | 2 | 25 | 19: heme-simd has no vectors of floats; no tool uses them. 4: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: The converter does not translate this test correctly yet. rustc says: no method named `to_array` found for struct `M8<R>` in the current scope. 1: heme-simd has masks of 16, 32 and 64 lanes; no tool uses others. |
| `slice_array_eq_tests.blood` | 5 | 5 | 0 |  |
| `slice_tests.blood` | 58 | 35 | 23 | 5 need parts that no tool uses: `std.slice.sort_i32`, `std.slice.sort_indexed_by`, `std.slice.sort_i32_stable`, ... 18 look inside what is written another way here: `std.rt.rt_slice_mut_at`. |
| `slot_map_tests.blood` | 12 | 12 | 0 |  |
| `soa_tests.blood` | 18 | 0 | 18 | 17: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sort_tests.blood` | 17 | 15 | 2 | 1 look inside what is written another way here: `std.rt.rt_slice_mut_at`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sync/atomic_tests.blood` | 15 | 2 | 13 | 2 need parts that no tool uses: `std.Vec.zeroed_atomic_u32`. 4 look inside what is written another way here: `std.sync.atomic_addr_of`, `std.sync.Atomic for this type`. 4: The converter has no rule yet for something in this test. 2: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: The converter does not translate this test correctly yet. rustc says: memory fences cannot have `Relaxed` ordering. |
| `sync/barrier_tests.blood` | 10 | 1 | 9 | 1 need parts that no tool uses: `std.Vec.zeroed_atomic_u32`. 7 look inside what is written another way here: `std.sync.atomic_addr_of`, `std.sync.Shared`, `std.tasks.fiber_seed`, ... 1: The converter has no rule yet for something in this test. |
| `sync/cache_padded_tests.blood` | 3 | 0 | 3 | 3 look inside what is written another way here: `std.sync.CACHE_LINE_BYTES`, `std.rt.shared_off_for`. |
| `sync/channel_inline_tests.blood` | 2 | 0 | 2 | 2 need parts that no tool uses: `std.sys.Net`, `std.cell.Cell.get`. |
| `sync/channel_tests.blood` | 80 | 10 | 70 | 1 need parts that no tool uses: `std.test.expect_exit`. 53 look inside what is written another way here: `std.sync.atomic_addr_of`, `std.rt.cell_store_at`, `std.rt.sink_from_raw`, ... 10: The converter has no rule yet for something in this test. 5: The converter has no rule yet for the way in which this test runs its tasks (`race`, `all`, a scope with a limit of time or of tasks). 1: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `sync/flight_tests.blood` | 14 | 0 | 14 | 14 look inside what is written another way here: `std.sync.SingleFlight.in_flight`, `std.sync.SingleFlight.new`, `std.sync.SingleFlight.forget`, ... |
| `sync/latch_tests.blood` | 8 | 0 | 8 | 1 need parts that no tool uses: `std.Vec.zeroed_atomic_u64`. 6 look inside what is written another way here: `std.sync.Latch.arrive_and_wait`, `std.sync.Latch.count`, `std.sync.Latch.count_down`, ... 1: The converter has no rule yet for the way in which this test runs its tasks (`race`, `all`, a scope with a limit of time or of tasks). |
| `sync/mutex_tests.blood` | 33 | 0 | 33 | 22 look inside what is written another way here: `std.sync.Mutex.is_held_by_current_task`, `std.sync.atomic_addr_of`, `std.sync.MUTEX_LOCKED`, ... 10: The converter has no rule yet for something in this test. 1: The converter does not translate this test correctly yet. rustc says: can't compare `&mut T` with `T`. |
| `sync/semaphore_tests.blood` | 15 | 0 | 15 | 13 look inside what is written another way here: `std.sync.Semaphore.acquire`, `std.sync.Semaphore.available_permits`, `std.sync.Semaphore.acquire_timeout`, ... 1: The converter has no rule yet for something in this test. 1: The converter has no rule yet for the way in which this test runs its tasks (`race`, `all`, a scope with a limit of time or of tasks). |
| `sync/shared_tests.blood` | 35 | 0 | 35 | 24 look inside what is written another way here: `std.sync.Shared`, `std.sync.Shared.try_unwrap_mutex`, `std.rt.shared_off_for`, ... 9: The converter has no rule yet for something in this test. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: The converter does not translate this test correctly yet. rustc says: can't compare `&mut T` with `T`. |
| `sync/wait_any_tests.blood` | 28 | 0 | 28 | 28 look inside what is written another way here: `std.sync.IoSlot.inbox`, `std.rt.POOL_IOSLOT_BIND_OFF`, `std.rt.cell_free`, ... |
| `sync/wait_flag_tests.blood` | 17 | 1 | 16 | 16 look inside what is written another way here: `std.sync.atomic_addr_of`, `std.sync.WAIT_FLAG_HAS_WAKE`, `std.tasks.fiber_now`, ... |
| `sys/advise_tests.blood` | 10 | 0 | 10 | 9 need parts that no tool uses: `std.sys.advise_file`, `std.sys.set_file_nocache`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/caps_tests.blood` | 3 | 0 | 3 | 3 need parts that no tool uses: `std.sys.Cap.fallback`, `std.sys.Caps.Denied`, `std.sys.Caps.Live`. |
| `sys/color_tests.blood` | 10 | 9 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/darwin_tls_roots_tests.blood` | 8 | 0 | 8 | 8 need parts that no tool uses: `std.darwin_decide`, `std.darwin_result`, `std.darwin_classify`, ... |
| `sys/dns_tests.blood` | 15 | 5 | 10 | 10 need parts that no tool uses: `std.sys.Dns.Memory`, `std.sys.Dns.Live`, `std.sys.dns_validate_host`, ... |
| `sys/env_tests.blood` | 10 | 9 | 1 | 1 look inside what is written another way here: `std.rt.OffPoolTasks`. |
| `sys/fs/lock_tests.blood` | 13 | 7 | 6 | 6: The converter has no rule yet for something in this test. |
| `sys/fs/os_tests.blood` | 13 | 7 | 6 | 1 need parts that no tool uses: `std.os.read`. 5: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/fs/tree_tests.blood` | 3 | 2 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/fs_tests.blood` | 104 | 96 | 8 | 1 look inside what is written another way here: `std.rt.read_map`. 7: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/ip_tests.blood` | 7 | 0 | 7 | 7 need parts that no tool uses: `std.sys.IpAddr.parse`, `std.sys.IpAddr.text`. |
| `sys/mmap_fd_tests.blood` | 11 | 6 | 5 | 4 need parts that no tool uses: `std.SharedReadWriteMap.close`. 1: The converter has no rule yet for something in this test. |
| `sys/net_tests.blood` | 54 | 0 | 54 | 46 need parts that no tool uses: `std.sys.Net`, `std.sim.SimTapeStore`, `std.sim.SimNet`, ... 4: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 4: The converter has no rule yet for the way in which this test runs its tasks (`race`, `all`, a scope with a limit of time or of tasks). |
| `sys/net_vectored_sendfile_tests.blood` | 15 | 1 | 14 | 11 need parts that no tool uses: `std.sys.Net`, `std.sim.SimTapeStore`. 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/watch_tests.blood` | 10 | 0 | 10 | 7 need parts that no tool uses: `std.sys.linux_add_after_eexist_err_kind`, `std.sys.linux_add_watch_if_id_finish`, `std.sys.linux_fdinfo_line_matches_watch`, ... 2 look inside what is written another way here: `PalWatchPinTestSys.chmod`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/win/fs/meta_tests.blood` | 4 | 0 | 4 | 4: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/win/fs/paths_tests.blood` | 3 | 0 | 3 | 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/win/fs_io_tests.blood` | 3 | 0 | 3 | 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/win/fs_tests.blood` | 2 | 0 | 2 | 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/win/host/console_read_tests.blood` | 1 | 0 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/win/host/console_write_tests.blood` | 8 | 2 | 6 | 5 need parts that no tool uses: `std.win_console_write_next`, `std.win_console_write_drive`, `std.win_console_chunk_len`, ... 1 look inside what is written another way here: `std.rt.OffPoolTasks`. |
| `sys/pal/win/host/random_tests.blood` | 2 | 1 | 1 | 1 need parts that no tool uses: `std.win_random_into`. |
| `sys/pal/win/io_tests.blood` | 25 | 10 | 15 | 13 need parts that no tool uses: `std.win_nofollow_errno`, `std.win_overlapped_complete`, `std.WIN_ERR_SHARING_VIOLATION`, ... 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/win/net_tests.blood` | 6 | 0 | 6 | 2 look inside what is written another way here: `std.rt.win_wsa_waker_open_pair`, `std.rt.wfd_close_raw`. 4: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/win/paths_tests.blood` | 22 | 14 | 8 | 7 need parts that no tool uses: `std.sys.canon_rel_path`, `std.sys.win_encode_wide_path_into`, `std.sys.win_encode_wide_nul_into`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/win/rename_tests.blood` | 13 | 8 | 5 | 4 need parts that no tool uses: `std.win_rename_has_dot_leaf`, `std.win_rename_classify_same_entry`, `std.win_rename_classify_posix_gle`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/pal/win/tls_roots_tests.blood` | 17 | 0 | 17 | 15 need parts that no tool uses: `std.sys.win_filter_disallowed_der`, `std.sys.WIN_MAX_CERT_DER_BYTES`, `std.sys.win_classify_eku_oids`, ... 2 look inside what is written another way here: `std.rt.win_load_system_dll`. |
| `sys/poll_tests.blood` | 53 | 43 | 10 | 1 need parts that no tool uses: `std.sim.SimPoll`. 4 look inside what is written another way here: `std.rt.cancel_poll_wake_cell`, `std.rt.WAIT_FALLBACK_INIT_NS`. 5: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/process/io_tests.blood` | 19 | 19 | 0 |  |
| `sys/process/linux_chdir_tests.blood` | 6 | 6 | 0 |  |
| `sys/process/spawn_tests.blood` | 5 | 3 | 2 | 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/process_tests.blood` | 85 | 79 | 6 | 3 need parts that no tool uses: `std.sys.Net`, `std.winp_validate_env_wtf8`. 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/read_pipe_tests.blood` | 4 | 4 | 0 |  |
| `sys/remove_all_tests.blood` | 5 | 5 | 0 |  |
| `sys/sh_tests.blood` | 20 | 0 | 20 | 16 need parts that no tool uses: `std.sys.ShBuilder.begin`. 4: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `sys/signals_tests.blood` | 47 | 47 | 0 |  |
| `sys/socket_addr_tests.blood` | 6 | 0 | 6 | 6 need parts that no tool uses: `std.sys.IpAddr.family`, `std.sys.Ipv4Addr.from_bits`, `std.sys.Ipv6Addr.from_octets`, ... |
| `sys/stdio_tests.blood` | 16 | 14 | 2 | 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/sys_ops_tests.blood` | 22 | 20 | 2 | 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/telemetry_tests.blood` | 14 | 0 | 14 | 12 need parts that no tool uses: `std.sys.TelemetrySnapshot.set_steal_since`, `std.sys.HostTelemetry.Live`, `std.sys.parse_cgroup_cpu_max`, ... 1 look inside what is written another way here: `TelemetryFifo.mkfifo`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/thread_tests.blood` | 10 | 0 | 10 | 8 need parts that no tool uses: `std.sys.Threads.Live`, `std.sys.Threads.Denied`. 2: The converter has no rule yet for something in this test. |
| `sys/timer_heap_tests.blood` | 15 | 1 | 14 | 14 need parts that no tool uses: `std.sys.TimerHeap.pop_due`, `std.sys.TimerHeap.due_of`, `std.sys.Token.timer_slot`, ... |
| `sys/tls_roots_tests.blood` | 12 | 0 | 12 | 12 need parts that no tool uses: `std.posix_tls_roots`, `std.MAX_TLS_ROOT_DIR_BYTES`, `std.tls_roots_is_absent`, ... |
| `sys/unix_tests.blood` | 9 | 1 | 8 | 8 need parts that no tool uses: `std.sys.Net`, `std.sys.Unix`. |
| `sys/uring_tests.blood` | 20 | 0 | 20 | 17 need parts that no tool uses: `std.sys.Net`, `std.sys.URING_ACCEPT_UD_BIT`, `std.sys.URING_PBUF_COUNT`, ... 3 look inside what is written another way here: `std.rt.MAP_FAILED`, `UringTestProcSys.alarm`. |
| `sys/win_process/argv_env_tests.blood` | 3 | 0 | 3 | 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/win_process/drain_race_tests.blood` | 12 | 10 | 2 | 1 need parts that no tool uses: `std.WINP_MAX_CANCEL_TAIL_READS`. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/win_process/dup_std_handle_tests.blood` | 1 | 0 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/win_process/pipes_tests.blood` | 2 | 2 | 0 |  |
| `sys/win_process/run_tests.blood` | 1 | 0 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/win_process/spawn_tests.blood` | 3 | 0 | 3 | 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys/win_process/stream_trunc_tests.blood` | 5 | 5 | 0 |  |
| `sys_host_tests.blood` | 42 | 38 | 4 | 2 need parts that no tool uses: `std.sys.Net`. 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `sys_time_tests.blood` | 4 | 1 | 3 | 3 need parts that no tool uses: `std.win_console_chunk_len`, `std.win_console_bytes_written`, `std.winp_budget_wait_ms`. |
| `tape/shrink_tests.blood` | 24 | 0 | 24 | 24 need parts that no tool uses: `std.tape.ShrinkCursor.best`, `std.tape.ShrinkCursor.new`, `std.Tape.mark`. |
| `tape_tests.blood` | 32 | 10 | 22 | 12 need parts that no tool uses: `std.tape.decode_token`, `std.tape.replay_token`, `std.tape.shortlex_lt`, ... 2 look inside what is written another way here: `std.sync.Shared`, `std.rt.prop_slot_open`. 6: The converter has no rule yet for something in this test. 1: The converter does not translate this test correctly yet. rustc says: field `bias_edges` of struct `tape::Tape` is private. 1: The converter does not translate this test correctly yet. rustc says: fields `bad`, `rng`, `mode`, `bias_edges` and `shown` of struct `tape::Tape` are private. |
| `tasks_combinators_tests.blood` | 15 | 0 | 15 | 15 look inside what is written another way here: `PoolTasks`, `std.tasks.fiber_sleep`, `std.tasks.all_n`. |
| `tasks_det_tests.blood` | 32 | 3 | 29 | 2 need parts that no tool uses: `SimClock`. 26 look inside what is written another way here: `std.tasks.cell_addr`, `std.tasks.fiber_sleep`, `std.tasks.fiber_now`, ... 1: The converter has no rule yet for something in this test. |
| `tasks_fork_cleanup_tests.blood` | 8 | 0 | 8 | 2 look inside what is written another way here: `std.tasks.TASK_BOX_INTERRUPTED`, `std.rt.TLS_PENDING_BOX`. 4: The converter has no rule yet for something in this test. 2: The converter has no rule yet for the way in which this test runs its tasks (`race`, `all`, a scope with a limit of time or of tasks). |
| `tasks_linear_join_tests.blood` | 2 | 0 | 2 | 2 look inside what is written another way here: `PoolTasks`. |
| `tasks_nested_tests.blood` | 21 | 0 | 21 | 19 look inside what is written another way here: `PoolTasks`, `std.tasks.fiber_now`, `std.rt.nested_sums`, ... 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `tasks_tests.blood` | 118 | 2 | 116 | 3 need parts that no tool uses: `std.os.eprint`. 87 look inside what is written another way here: `PoolTasks`, `std.rt.OffPoolTasks`, `std.rt.exchange_scope`, ... 18: The converter has no rule yet for something in this test. 6: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: The converter does not translate this test correctly yet. rustc says: use of moved value. 1: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `tasks_timeout_tests.blood` | 1 | 1 | 0 |  |
| `test/host_helpers_tests.blood` | 5 | 5 | 0 |  |
| `test/layers_tests.blood` | 15 | 12 | 3 | 3 need parts that no tool uses: `std.sys.TlsRoots`, `std.sim.SimClockStore`. |
| `test/memfs_tests.blood` | 46 | 45 | 1 | 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `test/temp_dir_tests.blood` | 26 | 23 | 3 | 3: The converter has no rule yet for something in this test. |
| `test/trap_tests.blood` | 8 | 1 | 7 | 6 need parts that no tool uses: `std.test.trap_report_has_kind`, `std.test.RecordAsserts`, `std.test.expect_clean`, ... 1 look inside what is written another way here: `std.rt.TRAP_ARENA_OUT_OF_MEMORY`. |
| `text/builder_tests.blood` | 9 | 6 | 3 | 3 need parts that no tool uses: `std.text.Builder.floor_char_boundary`, `std.text.Builder.push_show`. |
| `text/bytes_tests.blood` | 6 | 0 | 6 | 6 look inside what is written another way here: `std.rt.str_into_buf`, `std.rt.STR_CAP_BORROWED`. |
| `text/case_tests.blood` | 11 | 8 | 3 | 3: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `text/f64_tests.blood` | 11 | 10 | 1 | 1: It compares two tables of constants that only the private float writer of `std` reads. The tests of `push_f64_shortest` cover the results. |
| `text/float_tests.blood` | 17 | 17 | 0 |  |
| `text/fmt_tests.blood` | 10 | 10 | 0 |  |
| `text/norm_tests.blood` | 6 | 0 | 6 | 6: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `text/ops_tests.blood` | 7 | 6 | 1 | 1: The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `text/split_tests.blood` | 5 | 5 | 0 |  |
| `text/utf8_tests.blood` | 19 | 12 | 7 | 5: The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. 1: It works out a value while it compiles, with a function that Rust does not run there. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `text_tests.blood` | 97 | 93 | 4 | 1 need parts that no tool uses: `std.text.from_hex`. 3: The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `time_tests.blood` | 19 | 3 | 16 | 15 need parts that no tool uses: `std.time.format_rfc3339`, `std.time.format_date`, `std.time.format_datetime_utc`, ... 1: The converter has no rule yet for something in this test. |
| `tuple_tests.blood` | 7 | 2 | 5 | 1 need parts that no tool uses: `std.BitSet.new`. 1: The converter does not translate this test correctly yet. rustc says: cannot find `Eq` in `rt`. 1: The converter has no rule yet for something in this test. 1: The converter has no rule yet for a trait function of std that a type parameter calls. 1: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| `unicode_ascii_bounded_tests.blood` | 1 | 1 | 0 |  |
| `unicode_tests.blood` | 17 | 16 | 1 | 1: The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `url_tests.blood` | 71 | 0 | 71 | 52 need parts that no tool uses: `std.url.parse`, `std.url.decode_component`, `std.url.domain_to_ascii`, ... 10: The converter has no rule yet for something in this test. 4: The converter has no rule yet for `?` on a call of a type parameter that cannot fail. 4: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. 1: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `utf16_tests.blood` | 46 | 0 | 46 | 46 need parts that no tool uses: `std.utf16.utf16_to_wtf8`, `std.utf16.wtf8_to_utf16`, `std.utf16.utf16_to_utf8_lossy`, ... |
| `uuid_tests.blood` | 12 | 0 | 12 | 12 need parts that no tool uses: `std.Uuid.nil`, `std.Uuid.after`, `std.Uuid.parse`, ... |
| `vec/deque_tests.blood` | 17 | 0 | 17 | 17 need parts that no tool uses: `std.VecDeque.back`, `std.VecDeque.capacity`, `std.VecDeque.get`, ... |
| `vec/non_empty_tests.blood` | 8 | 0 | 8 | 8: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `vec/ops_tests.blood` | 11 | 3 | 8 | 6 look inside what is written another way here: `std.rt.rt_slice_mut_at`. 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. |
| `vec/try_push_tests.blood` | 8 | 6 | 2 | 1: It asks for the room of a list whose items have no size. Rust has no limit there, and Blood counts it. 1: It works out a value while it compiles, with a function that Rust does not run there. |
| `vec_hof_tests.blood` | 12 | 12 | 0 |  |
| `vec_tests.blood` | 44 | 35 | 9 | 4 look inside what is written another way here: `std.rt.rt_slice_mut_at`. 2: It works out a value while it compiles, with a function that Rust does not run there. 2: Not yet ported from v0.0.28: the runtime translator did not produce a matching test. 1: It asks for more memory than there is. A `Vec` of Rust ends the process then, which no test can catch. |
| `worklist_tests.blood` | 8 | 0 | 8 | 8 need parts that no tool uses: `std.IdSet.DEFAULT_CAP`, `std.BitSet.MAX_BITS`, `std.Worklist.clear`, ... |
| `ws/api_tests.blood` | 4 | 0 | 4 | 2: The converter has no rule yet for something in this test. 2: It tests what Blood's compiler derives while it compiles. The converter writes that for the types of the programs. |
| All | 5654 | 1989 | 3665 | |

- `std/rt/str_tests.blood:9` (`borrowed str_clone_val reads exactly 0 through 64 bytes ..`): the bytes of the text start at 33
  and not at 65. The 64th byte of upstream's text is 128, which is not UTF-8 by itself. Blood lets that pass; text of Rust
  cannot hold it. The lengths, the places and the assertions are the same.

## Functions of Rust with the name of one of Blood

`str::trim` takes the white space of Unicode, and `std.text.trim` five bytes of ASCII. `f64::sin` is the function of the C library, and `std.f64.sin` is computed
by Blood. The first versions of the translator wrote Rust's functions for both, and no test and no random comparison noticed it until a program ran on another
system. So the translator reads a list now, `scripts/blood2rs/rustfns.tsv`: what each of these functions does in Rust and in Blood, whether it may be written, and
the case in `scripts/blood2rs/tests/run` that compares every bit of the answers. A function that may not be written stops the translation. For code by hand,
`CLIPPY_CONF_DIR=scripts/blood2rs cargo clippy` forbids those of floating point numbers. It moves to the root of the repository when the last crate of the first port is gone.

## Reading what no check compares

`args.py` compares the arguments of each call in `std` with those of the translated call. In the version of 27 December it left out 955 calls: those that have
another form in Rust, 68 that differ in it, and 55 with another number of arguments. Of these, 603 have the same names and numbers in the same order, which a
script found. The other 352, and the 114 functions that are written by hand, were read side by side with the source. None was wrong.

## Differences

### Closed standard streams (all tools)

There is no difference any more. A tool can be started with a closed standard stream (`<&-`, `>&-`, `2>&-`). Up to v0.0.23 Blood left the
number free, and the next file that was opened took it: `sed 's/a/b/w FILE' IN >&-` wrote its output into `FILE` as well, and `bsqlite`
could write its answer over the start of a database. `heme-rt` did not follow it there. Since v0.0.25 the compiler of Blood starts a
program with `__blood_reserve_stdio_fds`, which opens `/dev/null` in place of a closed stream: for reading in place of the input, for
writing in place of the outputs, and the end of an empty pipe where there is no `/dev/null`. `reserve_standard_streams` in `src/entry.rs`
does the same. Output that goes to a closed stream is therefore lost without an error, in Blood and here.

### Names of temporary files (all tools)

A file that is replaced is first written beside it as `.NAME.heme-tmp-PID-N`; Blood writes `.NAME.blood-tmp-PID-N`. A file
that is left behind then tells which program left it. Everything that makes or recognizes such a name uses the same text:
the converter replaces it in one place. The new text is one byte shorter. The name
is cut to 255 bytes, so of a very long NAME one byte more is kept than Blood keeps. `hsed -i` and `bsed -i` give the same
result and leave nothing behind for every length from 200 to 255 bytes, in ASCII and with letters of two bytes.

## The thread pool stays hand-written

`src/threads/handwritten` is the one large part of `std` that is written by hand. Blood's own runtime of threads (`rt/sync.blood`, `rt/blocking.blood`, `tasks.blood` and what is below them) was translated as well. It is in
`src/threads/translated`, with its tests and models, behind the feature `made-pool`. `src/threads/README.md` describes both versions and has the commands.

`hsort`, `hfd` and `hdu` as blood2rs writes them, `hgrep` by hand with its workers on this pool. Mean over the works of `benchmarks/workloads` and one small work for each tool, Blood v0.0.25 = 1, hand-written / translated. Least of 20 rounds in
turns for times, median for memory, median of three runs under `strace` for system calls. On x86-64 built with `target-cpu=x86-64-v3`. The output was the same.

| System | Tool | Wall | CPU | Peak memory | System calls | Threads |
| --- | --- | --- | --- | --- | --- | --- |
| Linux x86-64, Xeon 6975P-C | `hsort` | 0.98 / 0.99 | 1.00 / 1.00 | 0.93 / 0.95 | 0.78 / 0.88 | 0.87 / 1.00 |
| | `hfd` | 0.92 / 0.93 | 0.98 / 0.98 | 0.85 / 0.90 | 0.98 / 0.98 | 0.84 / 1.00 |
| | `hdu` | 0.93 / 0.95 | 0.93 / 0.96 | 0.89 / 0.95 | 0.96 / 0.96 | 0.80 / 1.00 |
| | `hgrep` | 0.92 / 0.93 | 0.94 / 0.95 | 0.85 / 0.90 | 0.88 / 0.92 | 0.81 / 1.00 |
| Linux ARM64, Neoverse-N2 | `hsort` | 0.94 / 0.96 | 0.94 / 0.95 | 0.94 / 0.96 | 0.83 / 0.87 | 0.87 / 1.00 |
| | `hfd` | 0.94 / 0.95 | 0.95 / 0.95 | 0.81 / 0.87 | 0.98 / 0.98 | 0.84 / 1.00 |
| | `hdu` | 0.94 / 0.96 | 0.94 / 0.96 | 0.84 / 0.92 | 0.96 / 0.97 | 0.80 / 1.00 |
| | `hgrep` | 0.86 / 0.88 | 0.85 / 0.87 | 0.80 / 0.84 | 0.90 / 0.94 | 0.81 / 1.00 |
| macOS ARM64, Apple M1 | `hsort` | 0.99 / 0.96 | 0.99 / 0.97 | 0.94 / 0.95 | - | - |
| | `hfd` | 0.98 / 0.97 | 0.97 / 1.01 | 0.79 / 0.83 | - | - |
| | `hdu` | 0.99 / 0.99 | 1.01 / 1.01 | 0.81 / 0.85 | - | - |
| | `hgrep` | 0.96 / 0.93 | 0.95 / 0.92 | 0.79 / 0.83 | - | - |

- On Linux the translated pool takes 0 to 3 % more wall time in the mean of a tool. The macOS machine is a virtual one with 3 CPUs, where the same work varied by 20 %, so that no difference can be told.
- It takes one thread more and about 0.3 MiB.
- Works of 1 to 3 ms on Linux, by the median: in two runs on each system `hsort` and `hfd` take 1 % less to 4 % more with the translated pool, `hgrep` 5 to 7 % more, `hdu` 3 to 10 % more, which is 0.12 ms at most.
- Works that are only forks and joins turn out otherwise. With tiny jobs, or scopes inside of jobs, the translated pool needs 32 to 57 % of the time of the hand-written one. None of these tools does that.

### Why the translation was slower at first

As blood2rs wrote it, works of 1 to 2 ms with `hfd`, `hdu` and `hgrep` took 11 to 14 % longer than with the hand-written pool, now 4 to 5 %. Parts were taken out one at a time, on Neoverse-V3, Neoverse-N2, Xeon 8370C, and EPYC 7763 and 9V74:

| Part | Share of a small work | What was done |
| --- | --- | --- |
| Reading the table of mounts, to find the limits of the control groups | 9 to 10 % | Not read where it can only say one thing |
| The first sample of the load of the system by the rescue thread | 2 to 4 % | 5 ms later |
| The rescue thread itself: starting it, and ending it with the process | 3 to 5 % | Kept. It is part of what Blood promises |
| Zeroes written over a new page | 2 to 3 % | Left out |
| Rounds before a thread sleeps, looking for sleeping holders of a token | not measurable | Kept |

Without the rescue thread, these works are level with the hand-written pool (up to 1 % longer). Starting it only when a thread finds no work leaves 2 to 3 %. Neither was done: when all threads sleep in calls that the runtime does not know
of, only this thread can see it and let another one run the jobs that wait. The hand-written pool does not have it, so there such jobs wait until one of the calls ends.

### Differences from Blood

- Hand-written: no rescue thread; one queue under a lock, and not a deque for each carrier; a panic of a task goes on in the owner of the scope, where Blood ends the program or recovers.
- Translated: the rescue thread is there from the first fork, but makes its first pass after 5 ms unless somebody asks for one. So a job that nobody announced, a loan of a token and the first look at the load of the system can come up to
  5 ms later. A panic of a task goes on in the owner of the scope here, too.

### What it would take to use the translation

- The recovery after a trap: 66 functions, 1,581 lines of Blood v0.0.23, what v0.0.25 has added to them, and 92 upstream tests that need it. The translation stops there with a message.
- A lifetime for `CancelToken`. In the translation it is an address that must not outlive its scope, and only Blood's compiler checks that.
- 398 blocks of `unsafe` where there are 15 now.

### Checks of the translation

439 ported tests on Linux x86-64, Linux ARM64 and macOS; 4 more are ignored, three because they need the recovery. 54 models with loom, which find all of 24 versions with one mistake. ThreadSanitizer had no report before the changes by
hand that save time. Miri ran all tests before the changes by hand, and the 68 about scopes, places and the rescue thread after them. Of all, 54 cannot run there and 12 are too slow or depend on time. One still stops at the place in a scope
that is waited for as the lower half of a 64-bit atomic: Heme now reads all 64 bits, but the `futex` call looks at 32, and Miri counts that as an access of another size. The rest pass. The other tests of heme-rt pass on the translation as
well, but one that counts open files fails now and then on Linux, probably because of one that the pool's own thread has open for a moment.
