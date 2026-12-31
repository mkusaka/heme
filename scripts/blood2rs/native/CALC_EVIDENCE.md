# Native Calc target checkpoint (Switchblade v0.1.25)

The same Blood-native emitter, now with checked scalar defaults, numeric stdlib adapters, owned and read-only pattern lowering, exact compiler-erased view arguments, and static literal text arrays, translated the formal `switchblade-calc` dependency target end-to-end.

- Release `v0.1.25`: exact Switchblade `2398cb866bc79787ecbebb255540b96c3591e1c4`.
- Official Blood v0.0.28 / source `c3b7430d145ebedb7248e0b92a86780d14c8c211`; official Rust 1.100.1.
- 247/247 declarations with zero translation diagnostic, unmodified generated Rust. Same exact 24 original named tests on Blood (24/24) and Rust (24/24), with 35 source-projected allocation guards identity-checked. Cargo registry dependency checksums verified against the pinned Heme lock.
- Generated Rust SHA256 `ebff19589a24a9bb64747ea3e162a066dff79c36f4662a64928a3bd028a734c3`; native emitter SHA256 `0e55192ca4f7d49860aa1efb52ba1eb6ab9384a3deccf19a8e77232bbd791bcb`. Formal receipt SHA256 `c6230e55eebf1283ee2a58fb173710ee6b461cb3a2b0db22770589c18fd61541`.

## Exact scope
The target tool includes five complete source files (Calc, Calc math, Calc tests, shared Text, Text tests), and four dependency files (`datetime.blood`, `datetime_calc.blood`, `datetime_zones.blood`, `locale.blood`) whose unselected declarations are automatically replaced with spaces preserving byte offsets and line structure during dependency-closure staging. The selected declarations and original tests retain exact original source bytes; neither the original checkout nor any generated Rust was hand-edited.

This is the **selected pure Calc/date/time closure**, not the whole Switchblade application or all zone/clock APIs. The direct checked whole-source compiler report and exact dependency receipt establish the boundary; unavailable effectful system services are not silently stubbed. All original 24 tests *in this selected closure* were executed, not all tests in the repository.

## Reproduce
Use the identical `target.py --export-only --batch-reader` and `target_native.py --verify` workflow in [COLOR_TEXT_EVIDENCE.md](COLOR_TEXT_EVIDENCE.md), changing the target spec to `scripts/blood2rs/targets/switchblade-calc.json`. The actual v2.3 semantic reader and v24 independent Surface syntax projection are the same as for Color/Text. Keep the immutable original report and its workspace digest; use the formal receipt to verify all generated Rust, dependencies and test identities.

## Additional checked lowerings
- Closed typed scalar field defaults including exact zero/actual compiler float literals.
- Pinned std numeric constant anchors, digit value, floor division/remainder, byte length, text repeat, and the exact `std.Vec.pop` `NotFound` failure set.
- An inlined `Vec.with_capacity` operation requires the real pinned binding anchor, checked buffer constructor/grow/struct path, zero-used temporary and capacity child temporary identity.
- Literal text array constants use a Rust static slice array, only at checked index consumers. An owned result materializes the String; a verified view stays borrowed. A compiler-erased index use requires an exact typed source value and checked parent place/view/read identity. Other non-Copy index operations remain refused.
- Read-only structural predicates keep scrutinees borrowed and lower exact checked string-literal equality to Rust guards. A view iterator can lend tuples of text and Copy values with exact read evidence. Owned non-Copy tuple destructuring requires checked take for its non-Copy members.
- Runtime trusts the exact pinned Heme `heme-rt` and `heme-math` implementations, not platform-dependent substitutes. Source tests and allocation guards are concrete verification rather than a whole-application or formal equivalence claim.

The negative fixture driver `tests/verify_v24_negative.py` intentionally supplies local altered copies of actual compiler reports with recomputed transport digests to check the emitter's explicit refusal rules. These altered fixtures are not compiler evidence and must never be used in a real translation. Run against the corresponding verified manifest with `--suite color`/`--suite calc` and a new output directory. The original compiler reports remain unchanged.
