# heme-rt

What Blood's compiler and standard library give to a program, for the crates that `blood2rs` translates from Blood.
It is not a general library: names, argument order, and stops are Blood's.
The translator is not in this repository yet.

## Where the code comes from

- `src/made/` is output of `genrt.py`, from `std` at the pinned commit. It holds the functions that the translated
  programs use, and what those use in turn. Never edit it.
- Everything else is written by hand or edited after the translation. The table lists it. What has a source in Blood is
  to be replaced by output of the translator.

| Files in `src` | Lines | What it is |
| --- | --- | --- |
| `entry.rs` | 108 | the start of a program: `main`, the standard streams, the arguments |
| `str.rs` | 996 | text (`str`): up to 23 bytes in place |
| `bytes.rs`, `bytes_.rs`, `spare.rs` | 580 | `std.bytes`: parts that write past the length of a buffer |
| `map/` | 3485 | `std.Map`, `std.Set`: translated, then edited |
| `pool.rs`, `tasks.rs`, `sync.rs` | 1493 | `std.tasks`, `std.sync`, and how their threads wait |
| `term_exit/` | 1016 | `std.rt.term_exit`: translated, with the system calls by hand |
| `raw/`, `ffi.rs` | 2399 | system calls, for one file of Blood each |
| `mmap.rs`, `fd_read.rs` | 422 | `std.ReadMap`, reads into a buffer |
| `service.rs`, `scope.rs`, `oneof.rs`, `errno.rs`, `errors.rs`, `flags.rs`, `deep.rs`, `prelude.rs`, `intrinsics.rs`, `facade.rs` | 873 | the language itself: services, `defer`, errors, `@intrinsic`, names |
| `tape.rs`, `tape_rng.rs`, `testing.rs`, `steps.rs`, `trap.rs`, `perf.rs` | 601 | the test runner: seeds, budgets, stops |
| `hash.rs`, `json.rs`, `num.rs`, `os.rs`, `path.rs`, `rand.rs`, `text.rs`, `text_more.rs` | 205 | what the translated modules take from outside |

## What to know when reading it

- `Str` is one alias for the owned text type. `Bytes` is `Vec<u8>` and grows as Blood's does: 64 bytes at first, then
  twice the size.
- A service (`rt::sys::fs`, `rt::sys::env`, ...) is a set of functions that call the layer in scope, or the machine when
  there is none. `X::provide(..)` replaces it until the returned value is dropped, also after a panic. Tasks inherit it.
- A function that fails in several ways returns `OneOf2` to `OneOf7`, with the errors sorted by name.
- `Flow` is how a block with a `defer` is left.

## Replaced by Rust or a crate

| Blood | Here | Why it is the same |
| --- | --- | --- |
| `std.simd` | [`heme-simd`](heme-simd.md) | the same lanes and operations |
| `std.bytes.Bytes`, `buf<T>`, `Vec<T>` | `Vec` | the same growth where a program can see it |
| `std.slice.sort` and its relatives | the sorts of Rust | the same order; other numbers of comparisons and allocations. The translated sorts come with the next version |

## Test map

Blood's `std` has tests for all of it. In range are the 676 that test what `heme-regex` and `hsed` use, directly or through other functions. 590 of them are
translated and pass, each with the eight seeds that Blood's runner uses. 86 are left out; the table gives the reason for each. Tests of other parts of `std` come
with the first tool that uses the part. With the tests of what is written by hand there are 673 tests.

**Not covered yet:** 275 more tests of Blood belong to parts of which this crate holds code, but not the tests: the simulated file system (71), signals (47), the file
system in memory (44), polling (43), temporary directories (22), pipes of child processes (19), and others (29). They were translated for an
earlier version and come back with the next one.

A test that has a limit in time can fail on a busy machine. Before this version was finished,
`process_run_with_timeout_ns_wakes_promptly_on_fast_exit_zero_timeout_and_expiry` (a wait must end within 50 ms) failed once with a load of about 280 and
passed 40 of 40 times alone.

| Test in `std` | Reason |
| --- | --- |
| `bytes_tests.blood:2932` Vec<u8> SipHash, SecureMap, and generic Vec calls stay unambiguous | Its subject is `SecureMap`, which this version of heme-rt does not have. The tests of it come with the tool that uses it (hawk, hsqlite). |
| `bytes_tests.blood:3184` read_from_fd_upto, borrowed reads, read_at, and recv_from_fd bound reads and roll back on error | It needs a UDP socket. No tool uses the network. |
| `enc_tests.blood:69` push_hex_in matches the nibble digits at every length up to 130 in both cases | Tests `std.enc.push_hex_in`, which this version of heme-rt does not have. |
| `enc_tests.blood:84` push_hex_in covers all 256 byte values and keeps a prefix | Tests `std.enc.push_hex_in`, which this version of heme-rt does not have. |
| `enc_tests.blood:110` push_hex_in matches the nibble digits across 4096 bytes | Tests `std.enc.push_hex_in`, which this version of heme-rt does not have. |
| `enc_tests.blood:1297` hex_nibble, base64_str, and push_percent pre-reserve | Tests `std.enc.push_percent` and `std.enc.base64_str`, which this version of heme-rt does not have. |
| `enc_tests.blood:1696` push_percent matches scalar oracle for all ASCII bytes, every boundary, UTF-8, and all PercentSets | Tests `std.enc.push_percent`, which this version of heme-rt does not have. |
| `enc_tests.blood:1773` push_percent_decode handles escapes, plus, and malformed offsets at every block boundary | Tests `std.enc.push_percent_decode`, which this version of heme-rt does not have. |
| `enc_tests.blood:1835` push_percent_decode validates UTF-8 across SIMD blocks, literals, escapes, and errors | Tests `std.enc.push_percent_decode`, which this version of heme-rt does not have. |
| `enc_tests.blood:1945` push_percent_bytes matches push_percent and encodes non-UTF-8 and all 256 bytes | Tests `std.enc.push_percent_bytes`, which this version of heme-rt does not have. |
| `enc_tests.blood:2196` percent_decode_bytes and percent_decode_form_bytes decode raw, non-UTF-8, NUL, plus, and all 256 bytes | Tests `std.enc.percent_decode_bytes` against `std.enc.push_percent`, which this version of heme-rt does not have. |
| `enc_tests.blood:2277` percent_decode_bytes allocates nothing on empty input or immediate malformed escape (native) | Tests `std.enc.percent_decode_bytes`, which this version of heme-rt does not have. |
| `enc_tests.blood:2668` w2 percent SIMD expand, single-escape, all-escape, compress, and UTF-8 replay | Tests `std.enc.push_percent_decode` and its relatives, which this version of heme-rt does not have. |
| `fs_ops_tests.blood:195` Fs.list, os.list_dir, Fs.remove, and Fs.write handle scale dirs and kinds | It needs the translated sorts of `std.slice`, which this version of heme-rt does not have. |
| `fs_ops_tests.blood:466` Fs.list and os.list_dir skip non-UTF-8 dirents without dropping valid siblings | It needs the translated sorts of `std.slice`, which this version of heme-rt does not have. |
| `fs_ops_tests.blood:558` DirFd list_dir and list_dir_into read directly from open descriptor without extra open | It needs the translated sorts of `std.slice`, which this version of heme-rt does not have. |
| `hash_tests.blood:51` blake3 official vectors: empty through single chunk | Tests std.hash.Blake3, which this version of heme-rt does not have. |
| `hash_tests.blood:66` blake3 reference-vector differential: 0 B, 1 KB, 4 KB, 64 KB and 1 MB | Tests std.hash.Blake3, which this version of heme-rt does not have. |
| `hash_tests.blood:74` blake3 official vectors: multi-chunk boundaries through 102400 B | Tests std.hash.Blake3, which this version of heme-rt does not have. |
| `hash_tests.blood:94` blake3 streaming split updates match one-shot across chunk/subtree boundaries | Tests std.hash.Blake3, which this version of heme-rt does not have. |
| `hash_tests.blood:119` blake3 4-chunk SIMD batches stream and hash one-shot to the official 64 KiB vector | Tests std.hash.Blake3, which this version of heme-rt does not have. |
| `hash_tests.blood:139` blake3 keyed, derive_key and XOF finish_into | Tests std.hash.Blake3, which this version of heme-rt does not have. |
| `hash_tests.blood:189` blake3 keyed and derive_key root_into finish and XOF match across depths | Tests std.hash.Blake3, which this version of heme-rt does not have. |
| `hash_tests.blood:542` WyHash.update wraps h.len past u64.MAX without trapping and agrees across streaming splits | It also tests BLAKE3, which this version of heme-rt does not have. Neither program hashes with `std.hash`; the test comes with the first tool that does. |
| `hash_tests.blood:656` blake3 16-chunk boundaries, 16 MiB vector, unaligned streaming splits, keyed and derive_key | Tests std.hash.Blake3, which this version of heme-rt does not have. |
| `map/ordered_tests.blood:164` an ordered map answers every call as a plain list does | Tests std.OrderedMap, which this version of heme-rt does not have. |
| `map/secure_tests.blood:511` SipHash byte path matches SipKey.hash13 bit-for-bit across lengths 0..=64 and extreme keys | Tests std.SecureMap, which this version of heme-rt does not have. |
| `mem_tests.blood:457` std.mem.trim_heap executes cleanly before and after dropping multi-MiB heap buffers | Asks Blood's own allocator to give memory back (`std.mem.trim_heap`); Rust programs use another allocator. |
| `os_tests.blood:703` A17-P1-6: EnvRawSys.getenv_raw uses pointer handle with zero heap allocations on lookup staging and >255B arena keys | Rust or its runtime has no such thing: it reads the registers of Blood's arena to see that a lookup does not touch it. The lookup itself is covered by other tests. |
| `os/fd_tests.blood:1570` win_fd_table alloc, linear pin/unpin deferred close, ABA generation bump, flags, stdio, and scoped with_win32_handle/socket | Windows only: the table that gives Windows handles POSIX numbers. |
| `os/fd_tests.blood:1835` with_win32_handle and with_win32_socket inline ambient extern services, mut captures, wrong-kind skip, and unpin on normal + ? exit | Windows only: scoped use of Windows handles and sockets. |
| `os/sys_abi_tests.blood:1155` accept sets FD_CLOEXEC and std.os.send_all suppresses SIGPIPE under SIG_DFL | Tests sockets (`accept` and `send_all`), which this version of heme-rt does not have. |
| `slice_tests.blood:1338` eq and cmp handle block boundaries, custom equality, nested JSON, and floats | It reads JSON into values, which this version of heme-rt does not have. |
| `slice_tests.blood:1686` stable sort preserves order and ties on fixed small and medium slices | It needs the translated sorts of `std.slice`, which this version of heme-rt does not have. |
| `slice_tests.blood:1716` stable sort matches the reference and preserves ties on random small and medium slices | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:1765` stable sort preserves order and ties across deterministic shapes through 513 | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:1774` stable sort preserves order and ties on fixed large and wide-element slices | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:1799` sort_by and sort_indexed_by stay stable and honor allocation bounds on fixed slices | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:1883` sort_by stays stable, honors allocation bounds, and forwards comparator rows on random slices | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:1917` stable and unstable sort preserve all items on fixed non-transitive inputs | It needs the translated sorts of `std.slice`, which this version of heme-rt does not have. |
| `slice_tests.blood:1937` stable and unstable sort terminate and keep every item under random non-transitive orders | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2025` unstable sort finishes ordered, equal, nearly sorted, and rotated slices without allocating | It needs the translated sorts of `std.slice`, which this version of heme-rt does not have. |
| `slice_tests.blood:2094` unstable sort keeps comparisons within linear bounds on random duplicate slices | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2118` unstable sort keeps every field intact on fixed narrow, medium, and wide structs | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2174` unstable sort keeps every field intact on random narrow, medium, and wide structs | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2260` unstable sort handles fixed heap, equal, empty, and reverse-sorted strings | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2353` unstable sort handles fixed large primitives, shared prefixes, and outliers | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2421` unstable sort matches the reference on random large primitives, prefixes, and reversed wrappers | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2572` sort_i64, sort_u32, and sort_i32 match the reference on extremes and fixed distributions | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2691` sort_i64, sort_u32, and sort_i32 match the reference on random distributions | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2742` stable integer radix sorts match the reference, allocate one scratch at len >= 256, and skip constant byte lanes | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2850` float sorts preserve order, exact bits, and stable tie order on fixed f64 and f32 fixtures | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:2974` float sorts preserve order, exact bits, and stable tie order on random f64 and f32 slices | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `slice_tests.blood:3042` core slice operations and stable sort evaluate identically at compile time | It needs the translated sorts of `std.slice`, which this version of heme-rt does not have. |
| `slice_tests.blood:3049` pure slice operations require no capabilities or failure rows | it needs the translated sorts of `std.slice`. Until then heme-rt sorts with Rust's own functions, which compare in another order, take another number of blocks, and stop when a comparison contradicts itself. |
| `sort_tests.blood:6` tape sorts use the portable key and unstable paths | Tests sort_by_key, which this version of heme-rt does not have. |
| `sort_tests.blood:34` Vec.sort_by_key handles empty, singleton, pair, already-sorted, and reversed inputs | Tests sort_by_key, which this version of heme-rt does not have. |
| `sort_tests.blood:73` Vec.sort_by_key is stable across heavy ties and past 256 items with O(n) key calls | Tests sort_by_key, which this version of heme-rt does not have. |
| `sort_tests.blood:95` Vec.sort_by_key works with owned str keys, negative i64 keys, and descending ties | Tests sort_by_key, which this version of heme-rt does not have. |
| `sort_tests.blood:129` std.sort.sort_by_key and slice.sort_by_key sort slices directly and stably | Tests sort_by_key, which this version of heme-rt does not have. |
| `sort_tests.blood:151` sort_by_key permutes non-Clone owned containers without copies or leaks | Tests sort_by_key, which this version of heme-rt does not have. |
| `sort_tests.blood:196` sort_by_key keeps exact stability across BlockQuicksort sizes and heavy ties | Tests sort_by_key, which this version of heme-rt does not have. |
| `sort_tests.blood:279` sort_by_key gather permutation preserves stability and live scratch for <= 16-byte structs | Tests sort_by_key, which this version of heme-rt does not have. |
| `sort_tests.blood:332` sort_by_key preserves stability across radix lanes, cutoffs, floats, and owned strings | Tests sort_by_key, which this version of heme-rt does not have. |
| `sort_tests.blood:468` sort_unstable str MSD radix matches cmp across SSO boundaries, NULs, UTF-8, and mixed representations | It needs the translated sorts of `std.slice`, which this version of heme-rt does not have. |
| `sort_tests.blood:578` sort_unstable u64/i64 radix handles leaf and recursive MSD buckets past 4096 | It needs the translated sorts of `std.slice`, which this version of heme-rt does not have. |
| `sort_tests.blood:693` sort_by_key preserves 8- and 16-byte padded structs across reverse and gather paths | Tests sort_by_key, which this version of heme-rt does not have. |
| `sort_tests.blood:762` sort_by_key preserves 8- and 16-byte pointer-bearing items across reverse and gather paths | Tests sort_by_key, which this version of heme-rt does not have. |
| `sys_host_tests.blood:122` net listens on a kernel-picked port, connects, and carries bytes both ways | No tool uses it: the sockets of std.sys.Net. |
| `sys/fs_tests.blood:1509` win_ntstatus_to_errno, FILETIME conversion, name-surrogate mode/CStat packing, and high-sentinel lock invariants | Windows only: error codes, times and file attributes of Windows. |
| `sys/process_tests.blood:1347` a Net.stream socket survives a closed peer: send fails EPIPE, never dies of SIGPIPE | No tool uses it: the sockets of std.sys.Net. |
| `sys/process_tests.blood:1389` Net.Live.send_from rejects from > len with Invalid instead of trapping and sends valid slices | No tool uses it: the sockets of std.sys.Net. |
| `text_tests.blood:284` decode_char reads no byte past a view that ends mid-scalar | The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `text_tests.blood:1953` char_count, repeat, replace, lower/upper, pad_start and find_fold_from fast paths | The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `text_tests.blood:2125` camel_case produces valid UTF-8 and preserves ASCII case splits on malformed bytes | The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `text/ops_tests.blood:38` trim_matches handles invalid UTF-8 without trapping or matching partial scalar bytes | The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `text/utf8_tests.blood:57` decode_char rejects invalid RFC 3629 lead bytes 0xC0..0xC1 and 0xF5..0xFF | The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `text/utf8_tests.blood:100` decode_char stops at non-continuation bytes without desyncing Chars or lower/upper | The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `text/utf8_tests.blood:133` decode_char rejects truncated impossible second bytes (overlong, surrogate, >U+10FFFF) | The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `text/utf8_tests.blood:170` decode_char returns U+FFFD and exact prefix length for EOF-truncated sequences | The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `text/utf8_tests.blood:194` Chars.next, lower, and upper replace stray continuation bytes without trapping | The test starts from a `str` whose bytes are not UTF-8. A `str` of Rust always is UTF-8, so that value cannot be made without undefined behavior. What a tool does with input that is not UTF-8 is covered by the tests of the byte functions and of the tool. |
| `vec/deque_tests.blood:498` owned str and Vec<u64> drop cleanly on pop, balanced split, clear, and scope exit | Tests std.VecDeque, which this version of heme-rt does not have. |
| `mem/box_tests.blood:16` a box moves a vector into one slot and reuses it after take | Its subject is `std.Box`; heme-rt uses the `Box` of Rust. |
| `mem/box_tests.blood:181` Box Hash matches the boxed value and hashes an empty box to zero | Its subject is `std.Box`; heme-rt uses the `Box` of Rust. |
| `mem/mmap_table_tests.blood:139` ReadMap.view_of, linear MmapTable, and Vec.new_linear/push_linear/view_linear own mappings cleanly | Its subject is `std.MmapTable`, which no tool uses. |
| `mem/mmap_table_tests.blood:228` ReadView refuses double close without unmapping recycled VMA and traps use_after_free after close | Its subject is `std.ReadView`, the owner of a mapping that only `std.MmapTable` uses. |

Changed on purpose:

- `std/rt/str_tests.blood:9` (`borrowed str_clone_val reads exactly 0 through 64 bytes ..`): the bytes of the text start at 33
  and not at 65. The 64th byte of upstream's text is 128, which is not UTF-8 by itself. Blood lets that pass; text of Rust
  cannot hold it. The lengths, the places and the assertions are the same.

## Differences

### Closed standard streams (all tools)

The owner of the repository has not decided yet whether this stays. Two other ways were compared with Blood on macOS ARM64 and Linux ARM64: to leave the
numbers free as Blood does, and to fill only standard output and standard error with a directory. With the second one no failure looks like a success. The
table shows what the present version does.

A tool that is started with a closed standard stream (`<&-`, `>&-`, `2>&-`) occupies its number with `/dev/null`, opened
the wrong way round (`guard_standard_streams` in `src/entry.rs`). Reads and writes fail as on a closed stream. Blood leaves
the number free, and the next file that is opened takes it. Seen with `bsed` and `hsed` on macOS:

| Command | Blood | heme-rt |
| --- | --- | --- |
| `sed -n p /dev/stdin <&-` | `Bad file descriptor`, status 2 | `Permission denied`, status 2 |
| `sed 's/a/b/w FILE' IN >&-` | the output goes into `FILE` as well, status 0 | `write error`, status 4; `FILE` stays empty |
| `sed 's/a/b/w FILE' IN MISSING 2>&-` | the message about `MISSING` goes into `FILE` | `FILE` has only its own line |

The same holds for `/dev/fd/N`. The documents of the tools refer to this section.

On Linux the first line of the table is worse. `/dev/stdin` and `/dev/fd/0` open the file behind the number anew there, so
the `/dev/null` can be read: `hbat /dev/stdin <&-` prints nothing and ends with status 0, as if the input were empty.
Blood's `bbat` says `Bad file descriptor` and ends with status 1 (compared on Linux ARM64). `-` fails in both.

A closed output that is named as an input can be read on both systems, because its number was opened for reading:
`hsd -p foo bar /dev/fd/1 >&-` and `hsd -p foo bar /dev/fd/2 2>&-` print nothing and end with status 0, Blood's `blood-sd`
with status 2 (compared on macOS ARM64 and Linux ARM64).

### Names of temporary files (all tools)

A file that is replaced is first written beside it as `.NAME.heme-tmp-PID-N`; Blood writes `.NAME.blood-tmp-PID-N`. A file
that is left behind then tells which program left it. Everything that makes or recognizes such a name uses the same text:
the converter replaces it in one place. The new text is one byte shorter. The name
is cut to 255 bytes, so of a very long NAME one byte more is kept than Blood keeps. `hsed -i` and `bsed -i` give the same
result and leave nothing behind for every length from 200 to 255 bytes, in ASCII and with letters of two bytes.
