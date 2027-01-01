# Next original CLI boundary (observed, not implemented here)

The v6 ordinary audit progressed beyond the first local holder loan, but did not emit the whole original `switchblade.parse_cli`. On pinned Switchblade v0.1.25, source `src/cli_args.blood` SHA-256 `148c39a3d3e96c2e3b78d7db1fe5c3a30396cd7a2ab98d9598f574ac04846096`:

- bytes 16893–16904 `args[i + 1]`: **index of non-Copy value needs checked read access**
- bytes 16875–16910 `std.num.parse_u64(args[i + 1]) ?? 0`: **default operand lacks supported checked Option/failure set**

Original actual checked Cfg: the addition is op321 `Add<u64>`, output temp286 and traps=true; op322 is the actual `std.num.parse_u64` slot9, argument `str` view Place38/Use57, release=read, changes=0, lent=false, transient=true, checked failures precisely `std.Overflow` and `std.Malformed`. Place38 has local0 root, parent Place3 and steps field0 → element temp286. Its erased Path9 omits the index temp. Use57 acquisition and consumer op are both 322. There is no local holder/Fill of this argument. This is a different direct-place problem from the previous `buf_get` temp → local view holder proof.

The actual typed slot9 definition anchor is `std/parse.blood` bytes 21004–22366, SHA-256 `835130280ce8bdc260d7cb7bc1c7d7a45d5cd6690b9e0cad8af877299828e90f`. The source call has exact success and two failure edges (checked op323 Fill Overflow, op324 Fill Malformed; their default branch literal 0 op325, succeeding value/default merge Fill ops806/807). Next lowering needs an independently checked source/Place/Use binding with no escape/extraneous receiver effects, retain index/addition traps and evaluation order, plus exact two-failure default propagation. A generic conversion must not treat all fallible values as `Option` or swallow unknown failures. A runtime primitive or source conversion must preserve original `Malformed.at` byte offsets and distinguish Overflow; a substitution based only on similarly named Rust `parse` is not evidence.

The pinned original `std/parse_tests.blood` SHA-256 `488a528bbe3a519e71999c920a14f60ddb919d9cddaaa7e3dd06937670be91e2` contains authored tests for:
- 1–19 decimal nines and overflow at 20; maximum value and one past it
- first invalid ASCII/UTF-8 byte, leading plus, invalid surrounding characters, long leading zeroes
- precedence of malformed byte versus overflow, round-trip formatting, every SWAR chunk lane and const-eval consistency

The exact source behavior, direct transient read, failure set, and original authored tests are useful independent next acceptance gates. **This file records the observed next blocker only. No additional parser lowering, runtime substitution, original std parser test execution, or whole CLI/app conversion is claimed by this patch.**
