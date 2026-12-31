# Native Color/Text fixture checkpoint (Switchblade v0.1.25)

The native Blood emitter now translates the exact, compiler-checked `switchblade-color` target from Switchblade `2398cb866bc79787ecbebb255540b96c3591e1c4`. This is a five-source pure target, not a claim of whole-application conversion.

At this checkpoint all 108 declarations were emitted, with no post-processing or editing of generated Rust; official Blood v0.0.28 (`c3b7430d145ebedb7248e0b92a86780d14c8c211`) and Rust 1.100.1 ran the identical 20 named original tests (20/20 each). Ten projected original `@budget(max_heap_allocs: 0)` guards were emitted and identity-checked. The normal target wrapper also verified the exact dependency workspace, compiler and parser identities, the generated code, original test identities, and the pinned Cargo registry checksums. The runtime test guards are scoped to tests, not production allocation instrumentation.

The exact source/workspace digest is `664b1d714c45b6812cfb1bd75dea7589a62201afb8bf182ad2aad1a82b17aab9`; generated Rust digest `6492a170017898b58cd91b7e11731a5ec4595764b8799d07f4b0fc9894bdc171`. The native converter executable digest is `020e6a90b8575ae8c6c10d040a05f6be09406145e3aac3e08665addfb1305460`. The independent syntax projection is `0c0c2de785787daca90afe66504afdeab73267c77f0cbacc9773072f38c4b99a`, semantic v2.3 reader `5f0cc937b4ee7c153498bec0b8671cbb5b9c5018b204c47df4828ff137fbd2da`.

## Reproduce through the normal target entry
Use pinned source, original compiler toolchains, and the reader patches documented under `experimental/compiler-facts` and `native/compiler`:
```
python3 -B scripts/blood2rs/target.py --source "$SWITCHBLADE" \
  --target scripts/blood2rs/targets/switchblade-color.json \
  --blood "$BLOOD_ROOT" --compiler "$BLOOD" --out "$EXPORT" \
  --export-only --batch-reader --exporter "$FACTS_READER" \
  --adapter-patch "$SEMANTIC_PATCH"
python3 -B scripts/blood2rs/target_native.py --export-run "$EXPORT" \
  --native-emitter "$NATIVE_EMITTER" --syntax-reader "$SYNTAX_READER" \
  --compiler "$BLOOD" --out "$VERIFY_OUT" --verify
```
Choose new output paths. `$BLOOD_ROOT` is the exact compiler source checkout, `$BLOOD` the official compiler executable, and compiled readers must correspond to the pinned patches and source hashes. `--verify` is mandatory for any compatibility claim. The original source staging, JSON identity and dependency selection are Python orchestration; the actual Rust emission is implemented and compiled as Blood in this directory.

## Generic lowerings validated by this target
- Checked `std.bytes.Bytes` becomes native `Vec<u8>`; `str` becomes `String`/`&str` according to ownership context. Byte append, slicing, copy, boundary checks and hex formatting use exact checked operations and the pinned Heme runtime where needed.
- Source `try`/default on the supported canonical number parse, strict UTF-8 byte conversion and transactional percent-decode calls uses their exact failure sets, argument types/modes and actual checked Result/Option representation. The current adapter intentionally rejects other fallible constructs; it is not a general proof of failure routing.
- Byte predicate higher-order calls accept actual checked same-body closure result temporary linkage to the parent argument. Supported named ASCII predicates have exact pinned compiler binding anchors; a pipe lambda supports a primitive Copy read-only comparison and actual checked capture/local identities, no inferred arbitrary captures or mutable/escaping borrows.
- The compiler's known synthetic format/while/comprehension spans are resolved only with actual typed/checked value/operation evidence and relevant Surface ancestry. Owned String branch results are unified when immediately borrowed. Struct type lookup across sibling private source files follows exact compiler contract anchors rather than guessing a short name.
- Non-Copy Option matches/conditions require actual checked take; read-only string literal matches borrow. Binding flow through `&&` is preserved via Rust 2024 let chains and exact compiler local/bind evidence. Pinned math and encoding/text implementations are reused rather than guessing platform equivalents.

The tested runtime is the pinned Heme `heme-math` and `heme-rt` implementations. This finite original-test observation does not establish full semantic equivalence, memory-representation parity, complete stdlib/effect support or a whole-application native build. `Bytes`/String allocation representation differs, so performance and broader allocation guarantees beyond the tested source budgets remain separate.
