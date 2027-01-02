# blood2rs：Blood から Rust への変換

**現在の入口は [README.md](README.md#convert-a-whole-program) の `blood2rs convert`（`bir` 経路）です。** Blood 製で、Python を使わず、無編集の Switchblade v0.1.25 全体を1コマンドで変換・ビルド・起動できます（2027-01-02、macOS arm64）。確認範囲・速度・制限も同じ節にあります。以下は、それ以前の経路（4範囲）の記録です。

## 以前の経路の記録

2026-12-31。原本・生成Rustは無編集。凍結済みv24/directと追加の統合Stageを分けて記録します。全アプリ移植は未完です。

## 0. mainから使う現在の変換入口

**新しく試す方は [直接変換・検証手順](native/stage/DIRECT_CONVERSION.md) を利用してください。** 現行コードに過去の納品ZIPのpatchを重ねません。元Blood v0.0.28とSwitchblade v0.1.25は下記の固定commitです。旧v24/directのHeme再現commitは `94bc6dc2851cdae7b872ab6dfe386893924426afa8fdb6a6c780b23afa02e192`（新しい統合Stageとは別）。

| 統合Stageでfresh再実測したv24対象 | Blood選択宣言 | 同名原本テスト（Blood/Rust各） | allocation guard |
|---|---:|---:|---:|
| Spring | 81 | 16 | 16 |
| Matcher | 33 | 7 | 21 |
| Color/Text | 108 | 20 | 10 |
| Calc | 247 | 24 | 35 |
| 4範囲の実行合計 | 469 | 67 | 82 |

統合Stageの同一実行ファイルで4範囲すべてを実際に再生成・Cargo check・両言語テストしました。旧v24出力と全Rust byte同一、Bloodテストcache0。固有件数は452宣言・66テスト・76 guards・20原本path（31新規stage check、22 scope files）。以前のPython版277固有テストや既存receipt再検証とは別の実測です。[各scopeの実測と生成SHA](native/stage/DIRECT_CONVERSION.md#actual-combined-four-scope-result)。

- **通常入口:** [run_native_verified_four.sh](native/stage/run_native_verified_four.sh) で原本Gitから依存収集・公式Blood型検査・生成Rust・Cargo lock検査・同名原本Bloodと生成Rustのテストまで別々の証跡を作成します。通常実行はPython不要。固定の公式Blood、reader2個、Blood製変換器・統合Stageに加え、実Cargo/rustc・Clang/mold・信頼済みoffline Cargo cacheが必要です。Linux x86_64、devのみ。
- **生成だけ:** [run_native_four.sh](native/stage/run_native_four.sh) を使います。Python/Cargo/rustc不要です。直接変換のreceiptは `rust_checked=false, tests_executed=false, host_executed=false`。
- **準備・補助:** 初回のreader build recipe、従来のPython変換/検証入口、任意の独立照合ハーネスにはPythonが残ります。既存ログのnative検証 `--verify-paired` は再実行ではありません。詳細は [paired execution](native/stage/PAIRED_TEST_EXECUTION.md)。
- 出力は全入力checkout・実行ファイルの親ディレクトリから外れた新規絶対パスにすること。未対応構文・型・capability/service/FFIや不正な証跡を黙殺しません。本アプリ起動や他環境の挙動等価を意味しません。

### 0.1 追加のコンパイラ証跡・限定変換（明示選択の実験経路）

通常の統合Stageは上の4範囲を対象とするままです。以下は最新mainに
置かれた**別の実験用ソース・パッチと再現手順**で、通常入口から自動的に
選ばれるわけではありません。

- [インスタンス取得の高速化](experimental/compiler-facts/instance-perf/README.md)：
  公式Bloodの固定ソースから隔離したreaderを構築し、O2／並列数を比較。
- [実原本のorigin・全Link証跡・限定再取得](experimental/compiler-facts/instance-origin/README.md)：
  別の固定readerと独立検証。全17,530 Link製品中、選定321件を独立確認。
  残17,209件は未採取であり、変換失敗件数ではありません。
- [実験版Blood製変換器](experimental/compiler-facts/instance-origin/consumer/README.md)：
  既存変換器の固定ソースを新規ディレクトリに再構成して、厳密に対応する
  パッチを適用します。[局所provide・ネストと依存](experimental/compiler-facts/instance-origin/consumer/local-provide/LOCAL_PROVIDE_V7_REPRODUCTION.md)、
  [原本CLI・Glass/Accent・Onboarding](experimental/compiler-facts/instance-origin/consumer/multifile/README.md)、
  [最新の一時借用・parse_u64既定値処理](experimental/compiler-facts/instance-origin/consumer/multifile/transient-fallible-view/README.md)が起点です。
  追加の原本範囲で24固有宣言と850同条件判定を確認（上の452宣言との
  重複除外なしには合算しません）。別合成fixtureは原本宣言数に含めません。
  [最新の実験CI](https://github.com/mkusaka/heme/actions/runs/53133970136)は9サンプル中15 Rustテスト成功。
  一時借用fixtureの同条件Rust oracleは別著作テストです。旧Rev3/R1の
  拒否件数は当時の記録で、現在の全体変換失敗数ではありません。

公式Bloodや既存runtimeの置換、原本・生成Rustの手編集、異版DBの再利用、
拒否の回避は行いません。固定版・ツール・隔離DB・資源上限を各手順で
確認してください。本体全体の変換・外部capability/FFI/実機等は未達です。
実験専用CIは指定実験branchのみで起動し、通常mainのCIとは分離しています。

以下の §1 以降は **旧v23 ZIPの再現方法と従来Python経路の実測記録** を保持する歴史的手順です。現行mainへの追加patch手順ではありません。統合Stageの通常入口とは混ぜないでください。

## 1. 旧v23 ZIPからの再現（従来経路）

### 固定バージョン

| 対象 | 固定値 |
|---|---|
| Heme元commit | fd05e41bdad5f2112e13651adfcee50a6d09eab919c69e9c8dce1d3dc0520788 |
| Blood v0.0.28 | c3b7430d145ebedb7248e0b92a86780d14c8c211 |
| Switchblade v0.1.25 | 2398cb866bc79787ecbebb255540b96c3591e1c4 |
| 実環境 | Linux x86_64、公式Rust/Cargo 1.100.1、Clang 19.1.7、mold 2.37.1、Python 3.11+ |

Git、bash、Python、Rust/Cargo、Cコンパイラ・リンカーが必要。今回は公式Cargoで検証し、Ohmは用いていません。[公式Blood v0.0.28](https://github.com/anomalyco/blood/releases/tag/v0.0.28)の配布ファイルの blood と隣接 std-store/ をセットで使用。Linux x86_64配布tar.gzのSHA-256は 6722f48ec0407017595c0539682077132385607710f1657e3766884a6483365b、展開したblood binaryは 988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10。他の配布物のSHAは Heme conformance/upstream.toml に記載あり。別バージョン・platformは未検証。

納品ZIPの展開ルートを BUNDLE、公式配布の実binaryを BLOOD_BIN とする。以下は元Heme用の全体patchルート。既に厳密なv22c適用済みtreeの場合は納品READMEの追加patchルートのみ（verified-v22c-tree.jsonと全source bytes/mode一致必須）。両patchを重ねない。

```sh
BUNDLE=/absolute/path/to/unpacked-bundle
(cd "$BUNDLE"; sha256sum -c SHA256SUMS)
mkdir blood2rs-repro && cd blood2rs-repro
git clone --no-checkout https://github.com/mkusaka/heme.git heme
git -C heme checkout --detach fd05e41bdad5f2112e13651adfcee50a6d09eab919c69e9c8dce1d3dc0520788
git clone --no-checkout https://github.com/anomalyco/blood.git blood-src
git -C blood-src checkout --detach c3b7430d145ebedb7248e0b92a86780d14c8c211
git clone --no-checkout https://github.com/anomalyco/switchblade.git switchblade
git -C switchblade checkout --detach 2398cb866bc79787ecbebb255540b96c3591e1c4

BLOOD_SRC="$(realpath blood-src)"
SWITCHBLADE="$(realpath switchblade)"
BLOOD_BIN=/absolute/path/to/extracted/toolchain/blood
export PATH="$(dirname "$BLOOD_BIN"):$PATH"
export BLOOD_STD_STORE="$(dirname "$BLOOD_BIN")/std-store"
export BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0
export BLOOD_JOBS=1 BLOOD_THREADS=1
blood --version; rustc --version; cargo --version

cd heme
python3 "$BUNDLE/verify-blood2rs-tree.py" --root "$PWD" --manifest "$BUNDLE/clean-base-tree.json"
git apply --check "$BUNDLE/heme-blood2rs-v23-full.patch"
git apply "$BUNDLE/heme-blood2rs-v23-full.patch"
python3 "$BUNDLE/verify-blood2rs-tree.py" --root "$PWD" --manifest "$BUNDLE/final-v23-tree.json"
python3 -B -m unittest discover -s scripts/blood2rs/tests -q
# 初回だけCargoの依存crate取得。以後の検証はoffline。
cargo fetch --locked
B2R="$(realpath scripts/blood2rs)"
RUN="$(mktemp -d)"
export B2R_JOBS=1 CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR="$RUN/cargo"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
```

### A. Python版（patched compilerのselfbuild不要）

```sh
python3 "$B2R/target.py" --source "$SWITCHBLADE" \
  --target "$B2R/targets/switchblade-matcher.json" \
  --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" \
  --out "$RUN/matcher" --verify
```

原本Git blobから対象を選択→実Blood checkerの診断から依存宣言を固定点まで追加→無編集Rust生成→Cargo all-target check→両言語の元同名テスト実行を1コマンドにした入口。実Matcherは3 source・7/7 original tests。最初は --stage-only で依存チェック。**--verify は信頼済み原本のネイティブコードを実行します。offlineはsandboxではありません。**

実測済みの独立7範囲をまとめて再現する入口:

```sh
# 計画だけ（実行しない）
python3 "$B2R/tested_scopes.py" --source "$SWITCHBLADE" \
  --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" --out "$RUN/plan"
# 実行
python3 "$B2R/tested_scopes.py" --source "$SWITCHBLADE" \
  --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" --out "$RUN/acceptance" --verify
```

Spring16、handoff15、render-plan15、doc18、authority21、複数src統合138、純粋plugin.host graph54（release）。元テスト277固有（dev223/release54、重複なし）。旧個別実測合算308回ずつ・277原本固有、再試験は固有数に加えません。このdriverは既存各入口を直列実行して scope_report.py で集計します。個別7コマンドは targets/README.md。bwasm元Blood devでは12/14（2 SIGSEGV）、release14/14両側成功と別記録。

### B. compiler情報付き厳密Python / Blood-native変換

初回だけv2.3 ValueBody-aware semantic batch reader、独立したbudget付きSurface parser、Blood製変換器をビルドする。

```sh
F="$B2R/experimental/compiler-facts"
PATCH="$F/compiler-v2.3-value.patch"
SYNTAX_BASE="$F/compiler-v2.1.patch"
bash "$F/build-reader-v2.sh" "$BLOOD_SRC" "$RUN/reader" "$PATCH"
READER="$RUN/reader/blood-facts-v2"
# syntax-only entryは固定v2.1パッチ＋test/budget投影。v2.2/v2.3を渡さない。
bash "$B2R/native/compiler/build_syntax_reader_from_combined.sh" \
  "$BLOOD_BIN" "$BLOOD_SRC" "$SYNTAX_BASE" "$RUN/syntax-reader"
SYNTAX="$RUN/syntax-reader/blood-syntax"
NATIVE="$RUN/blood2rs-native"
(cd "$B2R/native"; "$BLOOD_BIN" check --offline; \
  "$BLOOD_BIN" build --offline --dev -o "$NATIVE")
```

自己コンパイラbuildは重い。実v2.3の初回warm buildはview escape access診断で停止し、actual solver proofをowned cloneする限定修正後のwarm buildが6m47で実成功しました。v2.3 private query DBは旧版と互換がなく、既存DBを拒否します。実compile結果とfailureも証跡に保持。実v2.2 warm buildは22m10（既存object再利用、新LLVM tile7）、budget parser warm build約2m50。新syntax readerの3220全source file同一性を照合済みですが、空cacheからの全所要時間は未測定。10GiB程度以上のメモリと十分なディスクを推奨。原本checkoutを上書きしないこと。

```sh
# 5元sourceまとめてchecked export（1 reader起動）
python3 "$B2R/target.py" --source "$SWITCHBLADE" \
  --target "$B2R/targets/switchblade-spring.json" \
  --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" \
  --out "$RUN/spring-export" --export-only --batch-reader \
  --exporter "$READER" --adapter-patch "$PATCH"

# Python厳密生成
B2R_FACTS_STRICT=1 python3 "$B2R/target.py" --source "$SWITCHBLADE" \
  --target "$B2R/targets/switchblade-spring.json" \
  --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" \
  --out "$RUN/spring-python-typed" --reuse-export "$RUN/spring-export" \
  --exporter "$READER" --adapter-patch "$PATCH" \
  --canonical-bindings --verify-budgets --verify

# Bloodプログラム自身によるRust生成・元テスト対照
python3 "$B2R/target_native.py" --export-run "$RUN/spring-export" \
  --compiler "$BLOOD_BIN" --native-emitter "$NATIVE" \
  --syntax-reader "$SYNTAX" --out "$RUN/spring-native" --verify
```

実Spring: Blood-nativeが81/81元宣言（65非test+16test）を診断0で一括生成、Cargo checkと16/16原本Blood/Rust test、16 original budget argument→guard identity成功。Python厳密版も16/16、76 exact checked direct call routes、16 guard。Matcher厳密Python版は3 source・7/7、94 checked routes（別ファイルの同User package private61）、21 guard。各結果は無編集Rustで実測。

**v2.3追加でwhole Matcherも33/33元選択宣言の自動生成に成功**。従来missing checked bodyだったmatch_class_is_contiguousをactual compiler AccessUnit.Value（DefId 7:22、identity_match=true、facts_complete=true）として観測し、旧全typed rows保持+1 checked body/+10 checked expr/+1 checked declarationを実取得。上記のSpring specを targets/switchblade-matcher.json に置き換え、3 source（元matcher/test root2全byte保持+checker選択search.blood 3宣言の同座標slice）のbatch export（74.913秒）から正式target_native.pyでCargo check・元Blood/Rust7/7・21 original guard合格。以前のtest-root自動31/7/20の実績と区別する。別の追加probeでは全13 enum variantsのhelper出力が公式BloodとRustで完全一致し、各Rust呼出の0 allocation guardが実際に働きました。追加13観測は元テスト数に加算しません。

v2.3同じ標準入口で元Spring5 sourceは全旧semantic rows/全syntax JSON不変（120.492秒）、native81/81宣言生成byte同一・16/16両言語tests・16 guardの非退行確認。厳密Python経路もv2.3実報告でMatcher7/7・21 guard・94 canonical route、Spring16/16・16 guard・76 canonical routeを両言語実行し、旧v22c生成Rust全ファイルのSHA一致を確認。

v2.2実batchはSpring5ファイルで旧10起動（facts5+syntax5）→1起動122.670秒、11,065式/CFG行・227 calls・551 references・39条件、full syntaxと旧v2.1 canonical semantic rowが一致。Matcher3も1起動96.818秒。異なる負荷条件での速度倍率は主張しません。

添付reader-reports/spring と reader-reports/matcher のraw bundleは、実reader/patch/source/workspace SHAが全一致する場合のみ対応する --import-checked "$BUNDLE/reader-reports/spring" または matcher のディレクトリを指定し --export-only に置き換え可（--batch-readerと併用不可）。異なるbuild/環境ではfresh export。実測receiptの絶対パスは記録であり、入力として使わず再生成する。SHAは信頼できるreportの同一性確認で、署名ではありません。

## 2. 任意の原本に使う手順

固定Bloodでcheckできる信頼済みGit原本を用意。まず純粋なpackage/function/testから。以下は実際に原本finite_poseだけ指定→Pose自動収集→無編集Rust生成まで確認したspec。

```sh
cat >"$RUN/one-target.json" <<'JSON'
{
  "name": "switchblade-native-example",
  "revision": "2398cb866bc79787ecbebb255540b96c3591e1c4",
  "package": "libs/ui",
  "namespace": "ui.motion",
  "roots": ["spring.blood::finite_pose"]
}
JSON
python3 "$B2R/target.py" --source "$SWITCHBLADE" \
  --target "$RUN/one-target.json" --blood "$BLOOD_SRC" \
  --compiler "$BLOOD_BIN" --out "$RUN/example-check" --stage-only
python3 "$B2R/target.py" --source "$SWITCHBLADE" \
  --target "$RUN/one-target.json" --blood "$BLOOD_SRC" \
  --compiler "$BLOOD_BIN" --out "$RUN/example-rust"
```

任意のprojectではrevision/package/namespace/roots、--sourceを合わせる。Git committed blobsを使用するので未commit変更は反映しない。rootsは package内file.blood全体、file.blood::namespace.Name（1宣言）、file.blood::test:正確な原本名（正のテスト選択）、@package（capabilityなし、dependency/FFI/entry/nativeなしのleaf package全体）。曖昧名や競合は拒否。未選択テストを成功に含めない。

- 同revision/package/namespaceの複数specは target_combine.py --target A.json --target B.json ... で一つのcrate。実5spec合成で36 Blood→38 Rust、60追加宣言、139 membership→138 unique、両言語138/138。whole/partialやmixed名集合の競合は拒否。
- 構成packageの依存グラフは package_graph.py --root-package NAME --revision PIN --stage-only（他の共通引数はtargets/README.md）。pure local graphの実plugin.host（bwasm→plugin→plugin.host）41 Blood→47 Rust、3 cratesのCargo check、54 release原本test両側通過。host entryは起動しない。
- 原本appのworkspace inventory / checkは target.py --workspace-inventory または --workspace-check。16 packages/20,576 defsを公式Bloodで実check済み。Rustアプリbuildとは別。

## 3. 成功判定と失敗時の扱い

receipt.jsonはchecked/exported/translated/tested/incompleteを分離。translatedは型検査やtest合格ではない。testedと元Blood/Rust同名・元source位置/hash・cached0・failed/skipped/refused/ignored0を確認。Nativeはaudit.json、test-identities.json、budget-identities.jsonも確認。生成Rustは編集せず、膨らんだtest数や出力ディレクトリの存在を成功扱いしない。

実際の拒否を保持: duplicate/path不正batch、stale raw、branch bool→f32矛盾、original expression型競合、old budget projection欠落、allocation budget0で実際に1回allocateしたRust testの意図的failure。synthetic controlsと本物のcompiler/原本テストを分離。productionにCounting allocator/guardは追加しない。per-function call coverageは測定していない。

## 4. 既知の限界・未対応

- **Switchbladeアプリ全体は未移植。** 公式Blood原本entry workspaceは外部2依存frozen offline、16 packages・20,576 defs check成功。全Rust host entry compile/link/Mac SDK/FFI・アプリ実行は未達。Linux C prototype239/242、raw Rust ABI layout22/23検証。UI6衝突群のうち実Ink型2つ+Tok canonical lower/元Show名保持の19出力一致、残りgeneric/dynamic/ABI deriverなど未完。
- Parser 914/914 source構文（template1は静的に読めても展開拒否）、2,672,515位置付きAST nodeは全変換率ではない。quote/deriver、一般的trait/generic monomorph、ownership/linear/view/lifetime、全stdlib、外部FFIは未完成。stdの未展開21ファイル警告も実scopeが利用しない限り変換結果とは区別。
- Compilerは型・intrinsic・trait resolution・ownership CFG/arg・依存anchor・branch-onlyを実取得するが、利用可否は別の厳密判定。v2.2では全Matcher33宣言要求の1件をchecked body不足で拒否。v2.3で実AccessUnit.Value解析を保存し本対象を33/33解決したが、他の未知Access形状や全アプリ対象の完全性は未証明。未取得bodyの成功扱いや黙った除外はしない。
- **旧v23経路のPython残存:** 依存閉包stage、original AST独立検査、manifest/hash、reader/Cargo/元両言語test orchestration、旧実用変換経路はPython。Native生成本体はBlood。source→Rust全機能がBlood化したわけではない。
- allocationは単一fnのliteral max_heap_allocs限定。test-only現在threadのguard、実元テストと正負対照の確認。production trap/他resource budget/全関数invoke coverage/形式的等価性/速度全体の証明とは別。
- 旧v23時点の最優先はnativeのtry/fails・lambda/closure・借用とgeneric/stdlib binding。他の実元scopeのSurfaceだけの静的観測では、Color/Text 108宣言/20 test中にtry/lambda未投影5箇所、Calc 247宣言/24 test中6箇所（構文投影の結果でnative変換成功数ではない）。並行して正規entry graphの外部lock/capability・compiler derive展開・C/Metal ABI/host境界の自動化を進め、最後に無編集Rust全体build/linkと対応platformの元テストまで。原本1,586追跡ファイル・src/libs914 Blood source（3,426静的test宣言）のうち、実paired scopeは95 unique source paths・277試験であり、全体変換率や完了とはみなさない。測定した選択範囲とnative生成crateは#![forbid(unsafe_code)]で検査済み。既存runtime内部/FFIのunsafeまでゼロとは主張しない。

納品ZIPには適用可能なpatch、原本ライセンス、実raw facts/scopes/logとSHA256SUMS。実行バイナリ、credential、開発キャッシュは含めません。
