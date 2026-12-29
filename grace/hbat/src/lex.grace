use std.str
use utf
use detect

// Each span packs the exclusive end and token index. Merge adjacent equal kinds.
pub fn push_span(mut v: Vec[i64],end: i64,kind: i64) {
    if end<=0 || end>4294967295 { return }
    let x=end*32+kind
    let n=v.len()
    if n>0 {
        if end<=v[n-1]/32 { return }
        if kind==v[n-1]%32 { v[n-1]=x; return }
    }
    v.push(x)
}
fn emit_span(mut v: Vec[i64],end: i64,kind: i64,emit: bool) {
    if emit { push_span(mut v,end,kind) }
}
// LexState slots: mode, resume, depth, delimiter, heredoc length, CSS value,
// JS position, conditions, blocks, extra, shell arithmetic, quoting, template
// nesting and fence (language * 2^24 + delimiter * 2^16 + width).
fn reset(mut state: Vec[i64]) { for i in 0..state.len() { state[i]=0 } }
fn lex_width(n: i64) -> i64 { if n>65535 { 65535 } else { n } }
fn char_class(b: i64) -> i64 {
    if b>=128 { return 128 }
    if b>=97 && b<=122 { if b<=102 { return 29 }; return 25 }
    if b>=65 && b<=90 { if b<=70 { return 93 }; return 89 }
    if b>=48 && b<=57 { return 22 }
    if b==95 { return 24 }
    if b==32 || (b>=9 && b<=13) { return 32 }
    0
}
fn find_byte(b: Bytes,i: i64,n: i64,q: i64) -> i64 {
    let j=b.find_byte(q,i)
    if j<0 || j>n { return n }
    j
}
fn find_byte2(b: Bytes,i: i64,n: i64,q: i64,r: i64) -> i64 {
    for j in i..n { if b[j]==q || b[j]==r { return j } }
    n
}
fn find_byte3(b: Bytes,i: i64,n: i64,q: i64,r: i64,t: i64) -> i64 {
    for j in i..n { if b[j]==q || b[j]==r || b[j]==t { return j } }
    n
}
pub fn slice_eq_b(b: Bytes,i: i64,end: i64,s: str) -> bool {
    if end-i!=str.len(s) || end>b.len() { return false }
    for j in i..end { if b[j]!=str.byte_at(s,j-i) { return false } }
    true
}
pub fn slice_starts_b(b: Bytes,i: i64,s: str) -> bool { slice_eq_b(b,i,i+str.len(s),s) }
fn slice_eq_ci(b: Bytes,i: i64,end: i64,s: str) -> bool {
    if end-i!=str.len(s) || end>b.len() { return false }
    for j in i..end {
        let v=str.byte_at(s,j-i)
        let a=b[j] | 32
        if b[j]!=v && (a<97 || a>122 || a!=(v | 32)) { return false }
    }
    true
}
fn kw_to_upper16(b: Bytes,i: i64,n: i64,mut buf: Bytes) {
    for j in 0..n {
        let a=b[i+j]
        buf[j]=if a>=97 && a<=122 { a-32 } else { a }
    }
}
fn kw_has_b0(mask: i64,b: i64) -> bool { b>=65 && b<129 && ((mask>>(b-65)) & 1)!=0 }
fn kw_tag_n(b: Bytes,i: i64,n: i64,tbl: str) -> i64 {
    if n<=0 || i<0 || i>b.len()-n { return 0 }
    let initial=b[i]
    var j=0
    let end=str.len(tbl)
    while j+n<end {
        if initial!=str.byte_at(tbl,j) { j+=n+1; continue }
        var k=1
        while k<n && b[i+k]==str.byte_at(tbl,j+k) { k+=1 }
        if k==n { return str.byte_at(tbl,j+n) }
        j+=n+1
    }
    0
}
fn fnv1a_byte(h: i64,b: i64) -> i64 { ((h ^ b)*16777619) & 4294967295 }
fn fnv1a_32(line: Bytes,start: i64,end: i64) -> i64 {
    var h=2166136261
    for i in start..end { h=fnv1a_byte(h,line[i]) }
    h
}
const KPlain: i64 = 0
const KComment: i64 = 1
const KKeyword: i64 = 2
const KControl: i64 = 3
const KTypeName: i64 = 4
const KFunction: i64 = 5
const KStringLit: i64 = 6
const KEscape: i64 = 7
const KNumber: i64 = 8
const KConstant: i64 = 9
const KOperator: i64 = 10
const KPunctuation: i64 = 11
const KAttribute: i64 = 12
const KTag: i64 = 13
const KProperty: i64 = 14
const KVariable: i64 = 15
const KDiffAdd: i64 = 16
const KDiffDel: i64 = 17
const KDiffHunk: i64 = 18
const KHeading: i64 = 19
const KLink: i64 = 20
const KPlaintext: i64 = 0
const KRust: i64 = 1
const KBlood: i64 = 2
const KTypeScript: i64 = 3
const KJavaScript: i64 = 4
const KPython: i64 = 5
const KGo: i64 = 6
const KC: i64 = 7
const KCpp: i64 = 8
const KJson: i64 = 9
const KYaml: i64 = 10
const KToml: i64 = 11
const KMarkdown: i64 = 12
const KShell: i64 = 13
const KSql: i64 = 14
const KHtml: i64 = 15
const KXml: i64 = 16
const KCss: i64 = 17
const KDockerfile: i64 = 18
const KDiff: i64 = 19
const KMakefile: i64 = 20
const KZig: i64 = 21
const KJava: i64 = 22
const KIni: i64 = 23
const KNormal: i64 = 0
const KBlockComment: i64 = 1
const KRustRaw: i64 = 2
const KGoRaw: i64 = 3
const KJavaText: i64 = 4
const KCString: i64 = 5
const KYamlScalar: i64 = 6
const KTripleString: i64 = 7
const KPyString: i64 = 8
const KShellDouble: i64 = 9
const KShellSingle: i64 = 10
const KShellAnsi: i64 = 11
const KHeredoc: i64 = 12
const KSqlSingle: i64 = 13
const KSqlDollar: i64 = 14
const KMakeDefine: i64 = 15
const KMakeContinuation: i64 = 16
const KMakeRecipeContinuation: i64 = 17
const KTemplate: i64 = 18
const KInterpolation: i64 = 19
const KJsxTag: i64 = 20
const KMarkupComment: i64 = 21
const KBogusComment: i64 = 22
const KCdata: i64 = 23
const KMarkupTag: i64 = 24
const KDeclaration: i64 = 25
const KAttributeValue: i64 = 26
const KCssBlock: i64 = 27
const KStatement: i64 = 0
const KExpectValue: i64 = 1
const KAfterValue: i64 = 2
const KCondition: i64 = 4
const KAfterTag: i64 = 5
const CC_ALPHA: i64 = 1
const CC_DIGIT: i64 = 2
const CC_HEX: i64 = 4
const CC_IDENT_START: i64 = 8
const CC_IDENT_CONT: i64 = 16
const CC_SPACE: i64 = 32
const CC_UPPER: i64 = 64
const CC_NON_ASCII: i64 = 128

fn is_alpha(b: i64) -> bool {
    (char_class(b) & CC_ALPHA) != 0
}

fn is_digit(b: i64) -> bool {
    (char_class(b) & CC_DIGIT) != 0
}

fn is_hex(b: i64) -> bool {
    (char_class(b) & CC_HEX) != 0
}

fn is_ident_start(b: i64) -> bool {
    (char_class(b) & CC_IDENT_START) != 0
}

fn is_ident_cont(b: i64) -> bool {
    (char_class(b) & CC_IDENT_CONT) != 0
}

fn is_word_cont(b: i64) -> bool {
    (char_class(b) & (CC_IDENT_CONT | CC_NON_ASCII)) != 0
}

fn is_space(b: i64) -> bool {
    (char_class(b) & CC_SPACE) != 0
}

fn is_upper(b: i64) -> bool {
    (char_class(b) & CC_UPPER) != 0
}
const PUNCT10_LO: i64 = 0x0C00530000000000

fn is_ascii_punct10(b: i64) -> bool {
    if b < 64 {
        ((PUNCT10_LO >> b) & 1) != 0
    } else {
        var lo: i64 = b | 0x20
        lo == 123 || lo == 125
    }
}

fn kw_tag_kind(tag: i64) -> i64 {
    match tag {
        75 => KKeyword,
        67 => KControl,
        84 => KTypeName,
        86 => KConstant,
        83 => KVariable,
        79 => KOperator,
        70 => KFunction,
        _ => KPlain,
    }
}

fn scan_ident(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n && is_ident_cont(line[i]) {
        i += 1
    }
    i
}

fn scan_hspace(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n && (line[i] == 32 || line[i] == 9) {
        i += 1
    }
    i
}

fn is_screaming_ident(line: Bytes, from: i64, to: i64) -> bool {
    if to - from < 2 {
        return false
    }
    var has_upper: bool = false
    var i: i64 = from
    while i < to {
        var b: i64 = line[i]
        if b>=97 && b<=122 {
            return false
        }
        if b>=65 && b<=90 {
            has_upper = true
        }
        i += 1
    }
    has_upper
}

fn scan_number(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    if i + 1 < n && (line[i] == 43 || line[i] == 45) && is_digit(line[i + 1]) {
        i += 1
    }
    if i + 1 < n && line[i] == 48 {
        var p: i64 = line[i + 1]
        if p == 120 || p == 88 {
            i += 2
            while i < n && (is_hex(line[i]) || line[i] == 95) {
                i += 1
            }
            while i < n && is_ident_cont(line[i]) {
                i += 1
            }
            return i
        }
        if p == 98 || p == 66 || p == 111 || p == 79 {
            i += 2
            while i < n && (is_digit(line[i]) || line[i] == 95) {
                i += 1
            }
            while i < n && is_ident_cont(line[i]) {
                i += 1
            }
            return i
        }
    }
    while i < n && (is_digit(line[i]) || line[i] == 95) {
        i += 1
    }
    if i + 1 < n && line[i] == 46 && is_digit(line[i + 1]) {
        i += 1
        while i < n && (is_digit(line[i]) || line[i] == 95) {
            i += 1
        }
    }
    if i < n && (line[i] == 101 || line[i] == 69) {
        var j: i64 = i + 1
        if j < n && (line[j] == 43 || line[j] == 45) {
            j += 1
        }
        if j < n && is_digit(line[j]) {
            i = j + 1
            while i < n && (is_digit(line[i]) || line[i] == 95) {
                i += 1
            }
        }
    }
    while i < n && is_ident_cont(line[i]) {
        i += 1
    }
    i
}

fn scan_quoted(line: Bytes, at: i64, q: i64, mut spans: Vec[i64], emit: bool, style: i64) -> i64 {
    var n = line.len()
    var i = if at < n { at + 1 } else { n }
    var escaped = false
    var esc_on: bool = style == 1
    while i < n {
        var lim: i64 = if n - i < 24 { n } else { i + 24 }
        var hit: i64 = n
        var j: i64 = i
        while j < lim {
            var c: i64 = line[j]
            if c == q || (esc_on && c == 92) { hit = j; break }
            j += 1
        }
        if hit >= n && j < n {
            hit = if esc_on {
                find_byte2(line, j, n, q, 92)
            } else {
                find_byte(line, j, n, q)
            }
        }
        if hit >= n { break }
        if line[hit] == q {
            emit_span(mut spans, hit + 1, KStringLit, emit)
            return (hit+1)*2+if escaped { 1 } else { 0 }
        }
        escaped = true
        emit_span(mut spans, hit, KStringLit, emit)
        i = if hit + 1 < n { hit + 2 } else { n }
        emit_span(mut spans, i, KEscape, emit)
    }
    emit_span(mut spans, n, KStringLit, emit)
    n*2+if escaped { 1 } else { 0 }
}

fn lex_quoted_string(line: Bytes, at: i64, q: i64, mut spans: Vec[i64], emit: bool) -> i64 {
    scan_quoted(line, at, q, mut spans, emit, 1)/2
}

fn classify_ident_fallback(line: Bytes, from: i64, to: i64) -> i64 {
    var after: i64 = scan_hspace(line, to)
    if after < line.len() && line[after] == 40 {
        return KFunction
    }
    var b0: i64 = line[from]
    if (b0 < 97 || b0 > 122) && is_screaming_ident(line, from, to) {
        return KConstant
    }
    if is_upper(b0) {
        return KTypeName
    }
    KPlain
}
const FNV_OFFSET_32: i64 = 2166136261

// lex/cfamily/keywords.blood

fn cfam_classify_ident(kind: i64, line: Bytes, from: i64, to: i64) -> i64 {
    var slen: i64 = to - from
    if slen >= 2 && slen <= 16 {
        var kw: i64 = match kind {
            1 => cfam_kw_rust(line, from, to),
            2 => cfam_kw_blood(line, from, to),
            7 => cfam_kw_c(line, from, to),
            8 => cfam_kw_cpp(line, from, to),
            6 => cfam_kw_go(line, from, to),
            21 => cfam_kw_zig(line, from, to),
            22 => cfam_kw_java(line, from, to),
            _ => 0,
        }
        if !(kw == KPlain) {
            return kw
        }
    } else if slen == 1 && (kind == KBlood) && from < line.len() && line[from] == 95 {
        return KKeyword
    }
    if (kind == KRust) || (kind == KBlood) {
        if to < line.len() && line[to] == 33 {
            if to + 1 >= line.len() || line[to + 1] != 61 {
                return KFunction
            }
        }
    }
    classify_ident_fallback(line, from, to)
}

fn cfam_kw_rust(line: Bytes, from: i64, to: i64) -> i64 {
    if from >= line.len() { return KPlain }
    var b0: i64 = line[from]
    var tag: i64 = match to - from {
        2 => if kw_has_b0(0x0010012100004000, b0) { kw_tag_n(line, from, 2, "OkVasKfnKifCinKioTi8Tu8T") } else { 0 },
        3 => if kw_has_b0(0x001ED92E00200013, b0) { kw_tag_n(line, from, 3, "ArcTBoxTErrVVecTboxKcmpTdynKforCfmtTf16Tf32Tf64Ti16Ti32Ti64TletKmodKmutKmemTopsTpubKptrTrefKstrTtryKuseKu16Tu32Tu64T") } else { 0 },
        4 => if kw_has_b0(0x001C19360004A00C, b0) { kw_tag_n(line, from, 4, "CellTCopyTDropTNoneVPathTSelfTSomeVSendTSyncTboolTcharTelseCenumKf128TimplKi128TloopCmoveKselfStypeKtrueVu128T") } else { 0 },
        5 => if kw_has_b0(0x015C11270014500D, b0) { kw_tag_n(line, from, 5, "AsRefTAsMutTCloneTDebugTMutexTOsStrTSizedTUnpinTasyncKawaitCbreakCconstKcrateKfalseVisizeTmatchCsuperKtraitKunionKusizeTwhereKwhileCyieldC") } else { 0 },
        6 => if kw_has_b0(0x0016001000064000, b0) { kw_tag_n(line, from, 6, "OptionTResultTRwLockTStringTexternKreturnCstaticKstructKunsafeK") } else { 0 },
        7 => if kw_has_b0(0x00000008000A8088, b0) { kw_tag_n(line, from, 7, "DisplayTHashMapTHashSetTPathBufTRefCellTTryFromTTryIntoTdefaultK") } else { 0 },
        8 => if kw_has_b0(0x000000040028410A, b0) { kw_tag_n(line, from, 8, "BTreeMapTBTreeSetTDurationTIteratorTOsStringTOrderingTToStringTVecDequeTcontinueC") } else { 0 },
        9 => if slice_eq_b(line, from, to, "PartialEq") { 84 } else { 0 },
        10 => kw_tag_n(line, from, 10, "BinaryHeapTPartialOrdT"),
        12 => if slice_eq_b(line, from, to, "IntoIterator") { 84 } else { 0 },
        _ => 0,
    }
    kw_tag_kind(tag)
}

fn cfam_kw_blood(line: Bytes, from: i64, to: i64) -> i64 {
    if from >= line.len() { return KPlain }
    var b0: i64 = line[from]
    var tag: i64 = match to - from {
        1 => if b0 == 95 { 75 } else { 0 },
        2 => if kw_has_b0(0x0010012000004000, b0) { kw_tag_n(line, from, 2, "OkVfnKifCinKisOi8Tu8T") } else { 0 },
        3 => if kw_has_b0(0x001C992B00241010, b0) { kw_tag_n(line, from, 3, "ErrVMapTSetTVecTallCbufTdynKforCf16Tf32Tf64Ti16Ti32Ti64TletKmutKpubKstrTtryCu16Tu32Tu64T") } else { 0 },
        4 => if kw_has_b0(0x002E993600042000, b0) { kw_tag_n(line, from, 4, "NoneVSelfTSomeVboolTcopyKenumKelseCfromKfailCforkCimplKloopCmoveKprivKraceCselfSsimdTtypeKtestKtrueVviewK") } else { 0 },
        5 => if kw_has_b0(0x004F382E00000002, b0) { kw_tag_n(line, from, 5, "BytesTbreakCconstKcatchCdeferCfailsKfalseVlayerKmatchCneedsKquoteKrecurCscopeCtraitKwhereKwhileC") } else { 0 },
        6 => if kw_has_b0(0x0006081300024000, b0) { kw_tag_n(line, from, 6, "OptionTResultTassertKbundleKexternKlinearKreturnCstructK") } else { 0 },
        7 => if kw_has_b0(0x0004801800000000, b0) { kw_tag_n(line, from, 7, "defaultKensuresKprovideKserviceK") } else { 0 },
        8 => if kw_has_b0(0x0002001400000000, b0) { kw_tag_n(line, from, 8, "continueCerrdeferCrequiresK") } else { 0 },
        9 => if kw_has_b0(0x0004200000000000, b0) { kw_tag_n(line, from, 9, "namespaceKshareableK") } else { 0 },
        _ => 0,
    }
    kw_tag_kind(tag)
}

fn cfam_kw_c(line: Bytes, from: i64, to: i64) -> i64 {
    var tag: i64 = match to - from {
        2 => kw_tag_n(line, from, 2, "doCifC"),
        3 => kw_tag_n(line, from, 3, "forCintT"),
        4 => kw_tag_n(line, from, 4, "FILETNULLVautoKboolTcaseCcharTelseCenumKgotoClongTtrueVvoidT"),
        5 => kw_tag_n(line, from, 5, "_BoolTbreakCconstKfalseVfloatTshortTunionKwhileC"),
        6 => kw_tag_n(line, from, 6, "doubleTexternKinlineKint8_tTreturnCsignedKsize_tTsizeofOstaticKstructKswitchC"),
        7 => kw_tag_n(line, from, 7, "defaultCint16_tTint32_tTint64_tTssize_tTtypedefKuint8_tTva_listTwchar_tT"),
        8 => kw_tag_n(line, from, 8, "SEEK_CURVSEEK_ENDVSEEK_SETV_AlignasK_AlignofK_GenericKcontinueCintmax_tTintptr_tTregisterKrestrictKuint16_tTuint32_tTuint64_tTunsignedKvolatileK"),
        9 => kw_tag_n(line, from, 9, "_NoreturnKptrdiff_tTuintptr_tT"),
        12 => kw_tag_n(line, from, 12, "EXIT_FAILUREVEXIT_SUCCESSV"),
        13 => if slice_eq_b(line, from, to, "_Thread_local") { 75 } else { 0 },
        14 => if slice_eq_b(line, from, to, "_Static_assert") { 75 } else { 0 },
        _ => 0,
    }
    kw_tag_kind(tag)
}

fn cfam_kw_cpp(line: Bytes, from: i64, to: i64) -> i64 {
    var ck: i64 = cfam_kw_c(line, from, to)
    if ck != KPlain {
        return ck
    }
    var tag: i64 = match to - from {
        3 => kw_tag_n(line, from, 3, "cinSnewOstdT"),
        4 => kw_tag_n(line, from, 4, "cerrScoutSendlVpairTthisS"),
        5 => kw_tag_n(line, from, 5, "catchCclassKfinalKmutexTthrowCusingK"),
        6 => kw_tag_n(line, from, 6, "deleteOexportKfriendKimportKmoduleKpublicKstringTvectorT"),
        7 => kw_tag_n(line, from, 7, "alignasKconceptKmutableKnullptrVprivateKvariantTvirtualK"),
        8 => kw_tag_n(line, from, 8, "co_awaitCco_yieldCdecltypeKexplicitKnoexceptKoperatorKoptionalToverrideKrequiresKtemplateKtypenameK"),
        9 => kw_tag_n(line, from, 9, "co_returnCconstevalKconstexprKconstinitKnamespaceKprotectedK"),
        10 => kw_tag_n(line, from, 10, "shared_ptrTunique_ptrT"),
        11 => if slice_eq_b(line, from, to, "static_cast") { 79 } else { 0 },
        12 => kw_tag_n(line, from, 12, "dynamic_castOthread_localK"),
        13 => kw_tag_n(line, from, 13, "static_assertKunordered_mapTunordered_setT"),
        16 => if slice_eq_b(line, from, to, "reinterpret_cast") { 79 } else { 0 },
        _ => 0,
    }
    kw_tag_kind(tag)
}

fn cfam_kw_go(line: Bytes, from: i64, to: i64) -> i64 {
    var tag: i64 = match to - from {
        2 => kw_tag_n(line, from, 2, "goCifC"),
        3 => kw_tag_n(line, from, 3, "anyTforCintTmapTnilVvarK"),
        4 => kw_tag_n(line, from, 4, "boolTbyteTcaseCchanTelseCfuncKgotoCint8TruneTtrueVtypeKuintT"),
        5 => kw_tag_n(line, from, 5, "breakCconstKdeferCerrorTfalseVint16Tint32Tint64TrangeCuint8T"),
        6 => kw_tag_n(line, from, 6, "importKreturnCselectCstringTstructKswitchCuint16Tuint32Tuint64T"),
        7 => kw_tag_n(line, from, 7, "defaultCfloat32Tfloat64TpackageKuintptrT"),
        8 => if slice_eq_b(line, from, to, "continue") { 67 } else { 0 },
        9 => kw_tag_n(line, from, 9, "complex64TinterfaceK"),
        10 => if slice_eq_b(line, from, to, "complex128") { 84 } else { 0 },
        11 => if slice_eq_b(line, from, to, "fallthrough") { 67 } else { 0 },
        _ => 0,
    }
    kw_tag_kind(tag)
}

fn cfam_kw_zig(line: Bytes, from: i64, to: i64) -> i64 {
    var tag: i64 = match to - from {
        2 => kw_tag_n(line, from, 2, "fnKi8TifCorOu8T"),
        3 => kw_tag_n(line, from, 3, "andOasmKf16Tf32Tf64TforCi16Ti32Ti64TpubKtryCu16Tu32Tu64TvarK"),
        4 => kw_tag_n(line, from, 4, "boolTelseCenumKf128TnullVtestKtrueVtypeTvoidT"),
        5 => kw_tag_n(line, from, 5, "asyncKbreakCc_intTcatchCconstKdeferCerrorTfalseVisizeTunionKusizeTwhileC"),
        6 => kw_tag_n(line, from, 6, "c_longTc_uintTexportKexternKinlineKopaqueKorelseOpackedKresumeCreturnCstructKswitchC"),
        7 => kw_tag_n(line, from, 7, "anytypeKc_shortTc_ulongTnoaliasKsuspendC"),
        8 => kw_tag_n(line, from, 8, "anyerrorTanyframeTc_ushortTcallconvKcomptimeKcontinueCerrdeferCnoinlineKnoreturnTvolatileK"),
        9 => kw_tag_n(line, from, 9, "addrspaceKallowzeroKnosuspendKundefinedV"),
        10 => if slice_eq_b(line, from, to, "c_longlong") { 84 } else { 0 },
        11 => kw_tag_n(line, from, 11, "c_ulonglongTlinksectionKthreadlocalKunreachableC"),
        12 => if slice_eq_b(line, from, to, "comptime_int") { 84 } else { 0 },
        14 => kw_tag_n(line, from, 14, "comptime_floatTusingnamespaceK"),
        _ => 0,
    }
    kw_tag_kind(tag)
}

fn cfam_kw_java(line: Bytes, from: i64, to: i64) -> i64 {
    var tag: i64 = match to - from {
        2 => kw_tag_n(line, from, 2, "doCifC"),
        3 => kw_tag_n(line, from, 3, "forCintTnewOtryCvarK"),
        4 => kw_tag_n(line, from, 4, "ByteTLongTMathTbyteTcaseCcharTelseCenumKgotoClongTnullVthisStrueVusesKvoidT"),
        5 => kw_tag_n(line, from, 5, "ClassTFloatTShortTbreakCcatchCclassKconstKfalseVfinalKfloatTshortTsuperSthrowCwhileCyieldC"),
        6 => kw_tag_n(line, from, 6, "ObjectTStreamTStringTSystemTThreadTassertCdoubleTimportKmoduleKnativeKpublicKrecordKreturnCsealedKstaticKswitchCthrowsK"),
        7 => kw_tag_n(line, from, 7, "BooleanTHashMapTHashSetTIntegerTbooleanTdefaultCexportsKextendsKfinallyCpackageKpermitsKprivateK"),
        8 => kw_tag_n(line, from, 8, "OptionalTabstractKcontinueCprovidesKstrictfpKvolatileK"),
        9 => kw_tag_n(line, from, 9, "ArrayListTCharacterTExceptionTinterfaceKprotectedKtransientK"),
        10 => kw_tag_n(line, from, 10, "implementsKinstanceofO"),
        11 => if slice_eq_b(line, from, to, "IOException") { 84 } else { 0 },
        12 => if slice_eq_b(line, from, to, "synchronized") { 75 } else { 0 },
        13 => if slice_eq_b(line, from, to, "StringBuilder") { 84 } else { 0 },
        16 => if slice_eq_b(line, from, to, "RuntimeException") { 84 } else { 0 },
        _ => 0,
    }
    kw_tag_kind(tag)
}

// lex/cfamily.blood
const CFAM_DQ: i64 = 34
const CFAM_SQ: i64 = 39
const CFAM_BT: i64 = 96
const CFAM_BS: i64 = 92

fn lex_cfamily_line(kind: i64, line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) {
    var n: i64 = line.len()
    if n == 0 {
        return
    }
    var at: i64 = cfam_resume(kind, line, mut state, mut spans, emit)
    if at < n && (state[0] == KNormal) {
        cfam_scan_normal(kind, line, at, mut state, mut spans, emit)
    }
    emit_span(mut spans, n, KPlain, emit)
}

fn cfam_resume(kind: i64, line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    if state[0] == KNormal {
        return 0
    }
    if state[0] == KBlockComment {
        if kind == KRust {
            return cfam_scan_block_nested(line, 0, mut state, mut spans, emit)
        }
        return cfam_scan_block_plain(line, 0, mut state, mut spans, emit)
    }
    if state[0] == KRustRaw {
        var d: i64 = state[2]
        return cfam_scan_rust_raw(line, 0, d, mut state, mut spans, emit)
    }
    if state[0] == KGoRaw {
        return cfam_scan_backtick(line, 0, mut state, mut spans, emit)
    }
    if state[0] == KJavaText {
        return cfam_scan_java_text(line, 0, mut state, mut spans, emit)
    }
    if state[0] == KCString {
        return cfam_scan_c_string(line, 0, mut state, mut spans, emit)
    }
    0
}

fn cfam_scan_normal(kind: i64, line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) {
    var n: i64 = line.len()
    var i: i64 = at
    var is_rb: bool = (kind == KRust) || (kind == KBlood)
    var is_c_cpp: bool = (kind == KC) || (kind == KCpp)
    while i < n {
        var b: i64 = line[i]
        if b == 32 || b == 9 {
            var w: i64 = scan_hspace(line, i + 1)
            emit_span(mut spans, w, KPlain, emit)
            i = w
            continue
        }
        var cls: i64 = char_class(b)
        if (cls & CC_IDENT_START) != 0 {
            var maybe_pref: bool = if i + 1 < n {
                var nxt: i64 = line[i + 1]
                nxt == CFAM_DQ || nxt == 35 || (nxt == 114 && (b == 98 || b == 99)) || (nxt == 56 && b == 117) || (nxt == 82 && (kind == KCpp))
            } else {
                false
            }
            if !maybe_pref {
                var we: i64 = cfam_scan_word(line, i + 1)
                if emit { push_span(mut spans, we, cfam_classify_ident(kind, line, i, we)) }
                i = we
                continue
            }
        }
        if is_ascii_punct10(b) {
            var j: i64 = i + 1
            while j < n && is_ascii_punct10(line[j]) { j += 1 }
            emit_span(mut spans, j, KPunctuation, emit)
            i = j
            continue
        }
        if (cls & CC_SPACE) != 0 {
            emit_span(mut spans, i + 1, KPlain, emit)
            i += 1
            continue
        }
        if b == 47 && i + 1 < n {
            if line[i + 1] == 47 {
                emit_span(mut spans, n, KComment, emit)
                return
            }
            if line[i + 1] == 42 && !(kind == KZig) && !(kind == KBlood) {
                if kind == KRust {
                    state[2] = 1
                    state[0] = KBlockComment
                    i = cfam_scan_block_nested(line, i + 2, mut state, mut spans, emit)
                } else {
                    state[2] = 0
                    state[0] = KBlockComment
                    i = cfam_scan_block_plain(line, i + 2, mut state, mut spans, emit)
                }
                if !(state[0] == KNormal) {
                    return
                }
                continue
            }
        }
        if b == CFAM_DQ {
            if (kind == KJava) && i + 2 < n && line[i + 1] == CFAM_DQ && line[i + 2] == CFAM_DQ {
                state[0] = KJavaText
                i = cfam_scan_java_text(line, i + 3, mut state, mut spans, emit)
                if !(state[0] == KNormal) {
                    return
                }
                continue
            }
            if is_c_cpp {
                i = cfam_scan_c_string(line, i + 1, mut state, mut spans, emit)
                if !(state[0] == KNormal) {
                    return
                }
                continue
            }
            i = lex_quoted_string(line, i, CFAM_DQ, mut spans, emit)
            continue
        }
        if (b == 114 || b == 98 || b == 99) && is_rb && i + 1 < n {
            var nxt: i64 = line[i + 1]
            if b == 114 && nxt == 35 && i + 2 < n && (is_ident_start(line[i + 2]) || line[i + 2] >= 0x80) {
                var end = cfam_scan_word(line, i + 2)
                if emit { push_span(mut spans, end, classify_ident_fallback(line, i + 2, end)) }
                i = end
                continue
            }
            if (b == 114 && (nxt == 35 || nxt == CFAM_DQ)) || (b != 114 && nxt == 114) {
                var rh: i64 = cfam_rust_raw_hashes(line, i)
                if rh>=0 {
                    var hs=rh
                    var q: i64 = cfam_rust_raw_open_at(line, i, hs)
                    i = cfam_scan_rust_raw(line, q + 1, hs, mut state, mut spans, emit)
                    if !(state[0] == KNormal) {
                        return
                    }
                    continue
                }
            }
        }
        if b == CFAM_BT && (kind == KGo) {
            state[0] = KGoRaw
            i = cfam_scan_backtick(line, i + 1, mut state, mut spans, emit)
            if !(state[0] == KNormal) {
                return
            }
            continue
        }
        if b == CFAM_BS && (kind == KZig) && i + 1 < n && line[i + 1] == CFAM_BS {
            emit_span(mut spans, n, KStringLit, emit)
            return
        }
        if b == CFAM_SQ {
            if is_rb {
                var clen: i64 = cfam_rust_char_len(line, i)
                if clen > 0 {
                    i = lex_quoted_string(line, i, CFAM_SQ, mut spans, emit)
                    continue
                }
                var we: i64 = cfam_scan_word(line, i + 1)
                if we > i + 1 {
                    emit_span(mut spans, we, KVariable, emit)
                    i = we
                    continue
                }
                emit_span(mut spans, i + 1, KOperator, emit)
                i += 1
                continue
            }
            var ce: i64 = cfam_skip_char(line, i)
            if ce > i + 1 {
                i = lex_quoted_string(line, i, CFAM_SQ, mut spans, emit)
                continue
            }
            emit_span(mut spans, i + 1, KOperator, emit)
            i += 1
            continue
        }
        if b == 35 {
            if kind == KRust {
                i = cfam_scan_attr(line, i, mut spans, emit)
                continue
            }
            if is_c_cpp && cfam_at_line_start(line, i) {
                i = cfam_scan_preproc(line, i, mut spans, emit)
                continue
            }
        }
        if b == 64 && ((kind == KBlood) || (kind == KZig) || (kind == KJava)) {
            var de: i64 = scan_ident(line, i + 1)
            if de > i + 1 {
                emit_span(mut spans, de, KAttribute, emit)
                i = de
                continue
            }
        }
        if is_digit(b) {
            var ne: i64 = scan_number(line, i)
            emit_span(mut spans, ne, KNumber, emit)
            i = ne
            continue
        }
        if is_alpha(b) && i + 1 < n {
            if (kind == KCpp) && (b == 82 || b == 76 || b == 85 || b == 117) {
                var opener: i64 = cfam_cpp_raw_open(line, i)
                if opener>=0 {
                    emit_span(mut spans, (opener & 4294967295) + 1, KStringLit, emit)
                    i = cfam_scan_cpp_raw(line, (opener & 4294967295) + 1, (opener >> 32) + 1, (opener & 4294967295), mut spans, emit)
                    continue
                }
            }
            var nxt: i64 = line[i + 1]
            var may_prefix: bool = (nxt == CFAM_DQ && (b == 98 || b == 99 || b == 76 || b == 85 || b == 117)) || (b == 117 && nxt == 56)
            if may_prefix {
                var plen: i64 = cfam_string_prefix_len(kind, line, i)
                if plen > 0 {
                    if is_c_cpp {
                        i = cfam_scan_c_string(line, i + plen + 1, mut state, mut spans, emit)
                        if !(state[0] == KNormal) {
                            return
                        }
                    } else {
                        i = lex_quoted_string(line, i + plen, CFAM_DQ, mut spans, emit)
                    }
                    continue
                }
            }
        }
        if is_ident_start(b) || b >= 0x80 {
            var we: i64 = cfam_scan_word(line, i)
            if emit { push_span(mut spans, we, cfam_classify_ident(kind, line, i, we)) }
            i = we
            continue
        }
        emit_span(mut spans, i + 1, KOperator, emit)
        i += 1
    }
}

fn cfam_scan_block_nested(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var depth: i64 = if state[2] > 0 { state[2] } else { 1 }
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte2(line, i, n, 42, 47)
        if hit >= n {
            break
        }
        if line[hit] == 42 {
            if hit + 1 < n && line[hit + 1] == 47 {
                if depth == 1 {
                    state[2] = 0
                    state[0] = KNormal
                    emit_span(mut spans, hit + 2, KComment, emit)
                    return hit + 2
                }
                depth -= 1
                i = hit + 2
            } else {
                i = hit + 1
            }
        } else if hit + 1 < n && line[hit + 1] == 42 {
            if depth < 60000 {
                depth += 1
            }
            i = hit + 2
        } else {
            i = hit + 1
        }
    }
    state[2] = depth
    state[0] = KBlockComment
    emit_span(mut spans, n, KComment, emit)
    n
}

fn cfam_scan_block_plain(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte(line, i, n, 42)
        if hit >= n {
            break
        }
        if hit + 1 < n && line[hit + 1] == 47 {
            state[2] = 0
            state[0] = KNormal
            emit_span(mut spans, hit + 2, KComment, emit)
            return hit + 2
        }
        i = hit + 1
    }
    state[0] = KBlockComment
    emit_span(mut spans, n, KComment, emit)
    n
}

fn cfam_scan_rust_raw(line: Bytes, at: i64, hashes: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte(line, i, n, CFAM_DQ)
        if hit >= n {
            break
        }
        var j: i64 = hit + 1
        var k: i64 = 0
        while k < hashes && j + k < n && line[j + k] == 35 {
            k += 1
        }
        if k == hashes {
            state[2] = 0
            state[0] = KNormal
            emit_span(mut spans, j + hashes, KStringLit, emit)
            return j + hashes
        }
        i = hit + 1
    }
    state[0] = KRustRaw
    state[2] = lex_width(hashes)
    emit_span(mut spans, n, KStringLit, emit)
    n
}

fn cfam_scan_backtick(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var hit: i64 = find_byte(line, at, n, CFAM_BT)
    if hit >= n {
        state[0] = KGoRaw
        emit_span(mut spans, n, KStringLit, emit)
        return n
    }
    state[0] = KNormal
    emit_span(mut spans, hit + 1, KStringLit, emit)
    hit + 1
}

fn cfam_scan_java_text(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte(line, i, n, CFAM_DQ)
        if hit >= n {
            break
        }
        var start = hit
        while start > at && line[start - 1] == CFAM_BS { start -= 1 }
        if (hit - start) % 2 != 0 {
            i = hit + 1
            continue
        }
        if hit + 2 < n && line[hit + 1] == CFAM_DQ && line[hit + 2] == CFAM_DQ {
            state[0] = KNormal
            emit_span(mut spans, hit + 3, KStringLit, emit)
            return hit + 3
        }
        i = hit + 1
    }
    state[0] = KJavaText
    emit_span(mut spans, n, KStringLit, emit)
    n
}

fn cfam_scan_c_string(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte2(line, i, n, CFAM_DQ, CFAM_BS)
        if hit >= n {
            break
        }
        if line[hit] == CFAM_DQ {
            state[0] = KNormal
            emit_span(mut spans, hit + 1, KStringLit, emit)
            return hit + 1
        }
        emit_span(mut spans, hit, KStringLit, emit)
        if hit + 1 >= n {
            state[0] = KCString
            emit_span(mut spans, n, KEscape, emit)
            return n
        }
        emit_span(mut spans, hit + 2, KEscape, emit)
        i = hit + 2
    }
    state[0] = KNormal
    emit_span(mut spans, n, KStringLit, emit)
    n
}


fn cfam_raw_delim_byte(b: i64) -> bool {
    b != 32 && b != 9 && b != 40 && b != 41 && b != 92
}

fn cfam_cpp_raw_open(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var r: i64 = at
    var b: i64 = line[at]
    if b == 76 || b == 85 {
        r = at + 1
    } else if b == 117 {
        r = if at + 1 < n && line[at + 1] == 56 { at + 2 } else { at + 1 }
    } else if b != 82 {
        return -1
    }
    if r + 1 >= n || line[r] != 82 || line[r + 1] != CFAM_DQ { return -1 }
    var quote: i64 = r + 1
    var from: i64 = quote + 1
    var k: i64 = from
    while k < n && k - from < 16 && cfam_raw_delim_byte(line[k]) {
        k += 1
    }
    if k >= n || line[k] != 40 { return -1 }
    (quote << 32) | k
}

fn cfam_raw_delim_eq(line: Bytes, at: i64, from: i64, dlen: i64) -> bool {
    var k: i64 = 0
    while k < dlen {
        if line[at + k] != line[from + k] { return false }
        k += 1
    }
    true
}

fn cfam_scan_cpp_raw(line: Bytes, at: i64, delim_from: i64, delim_to: i64, mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var dlen: i64 = delim_to - delim_from
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte(line, i, n, 41)
        if hit >= n { break }
        if hit + 1 + dlen < n && line[hit + 1 + dlen] == CFAM_DQ && cfam_raw_delim_eq(line, hit + 1, delim_from, dlen) {
            var end: i64 = hit + 2 + dlen
            emit_span(mut spans, end, KStringLit, emit)
            return end
        }
        i = hit + 1
    }
    emit_span(mut spans, n, KStringLit, emit)
    n
}

fn cfam_rust_raw_hashes(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var p: i64 = if line[at] == 114 {
        at + 1
    } else if (line[at] == 98 || line[at] == 99) && at + 1 < n && line[at + 1] == 114 {
        at + 2
    } else {
        return -1
    }
    var h: i64 = 0
    while p + h < n && line[p + h] == 35 {
        h += 1
    }
    if p + h < n && line[p + h] == CFAM_DQ {
        h
    } else {
        -1
    }
}

fn cfam_rust_raw_open_at(line: Bytes, at: i64, hashes: i64) -> i64 {
    var p: i64 = if line[at] == 114 { at + 1 } else { at + 2 }
    p + hashes
}

fn cfam_string_prefix_len(kind: i64, line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var b: i64 = line[at]
    if kind == KRust || kind == KBlood {
        if (b == 98 || b == 99) && at + 1 < n && line[at + 1] == CFAM_DQ {
            return 1
        }
        return 0
    }
    if kind == KC || kind == KCpp {
        if b == 76 || b == 85 {
            if at + 1 < n && line[at + 1] == CFAM_DQ {
                return 1
            }
            return 0
        }
        if b == 117 {
            if at + 1 < n && line[at + 1] == CFAM_DQ {
                return 1
            }
            if at + 2 < n && line[at + 1] == 56 && line[at + 2] == CFAM_DQ {
                return 2
            }
            return 0
        }
        return 0
    }
    0
}

fn cfam_rust_char_len(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var j: i64 = at + 1
    if j >= n {
        return 0
    }
    if line[j] == CFAM_BS {
        var k: i64 = j + 2
        while k < n && k < at + 12 {
            if line[k] == CFAM_SQ {
                return k + 1 - at
            }
            k += 1
        }
        return 0
    }
    if j + 1 < n && line[j + 1] == CFAM_SQ {
        return 3
    }
    if line[j] >= 0x80 {
        var k: i64 = j + 1
        while k < n && k < j + 4 && line[k] >= 0x80 {
            k += 1
        }
        if k < n && line[k] == CFAM_SQ {
            return k + 1 - at
        }
    }
    0
}

pub fn cfam_skip_char(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var j: i64 = at + 1
    if j >= n {
        return n
    }
    if line[j] == CFAM_BS {
        var k: i64 = j + 2
        while k < n && k < at + 12 {
            if line[k] == CFAM_SQ {
                return k + 1
            }
            k += 1
        }
        return n
    }
    if line[j] >= 0x80 {
        var seq=utf.width(utf.decode_utf8_unit(line,j,n))
        if seq > 1 && n - j > seq && line[j + seq] == CFAM_SQ {
            return j + seq + 1
        }
        return at + 1
    }
    if j + 1 < n && line[j + 1] == CFAM_SQ {
        return j + 2
    }
    at + 1
}

fn cfam_scan_word(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n && is_word_cont(line[i]) {
        i += 1
    }
    i
}

fn cfam_at_line_start(line: Bytes, at: i64) -> bool {
    var i: i64 = at
    while i > 0 {
        i -= 1
        var b: i64 = line[i]
        if b != 32 && b != 9 {
            return false
        }
    }
    true
}

fn cfam_scan_attr(line: Bytes, at: i64, mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var j: i64 = at + 1
    var b: i64 = if j < n && line[j] == 33 { j + 1 } else { j }
    if b >= n || line[b] != 91 {
        emit_span(mut spans, at + 1, KPunctuation, emit)
        return at + 1
    }
    var depth: i64 = 0
    var k: i64 = b
    while k < n {
        if line[k] == CFAM_DQ || line[k] == CFAM_SQ || line[k] == 47 || line[k] == 35 {
            emit_span(mut spans, b + 1, KAttribute, emit)
            return b + 1
        }
        if line[k] == 91 {
            depth += 1
        } else if line[k] == 93 {
            depth -= 1
            if depth == 0 {
                emit_span(mut spans, k + 1, KAttribute, emit)
                return k + 1
            }
        }
        k += 1
    }
    emit_span(mut spans, n, KAttribute, emit)
    n
}

fn cfam_scan_preproc(line: Bytes, at: i64, mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var hs: i64 = scan_hspace(line, at + 1)
    var de: i64 = scan_ident(line, hs)
    if de <= hs {
        emit_span(mut spans, at + 1, KPunctuation, emit)
        return at + 1
    }
    emit_span(mut spans, de, KAttribute, emit)
    var inc: bool = slice_eq_b(line, hs, de, "include") || slice_eq_b(line, hs, de, "include_next") || slice_eq_b(line, hs, de, "import")
    if !inc {
        return de
    }
    var p = scan_hspace(line, de)
    if p >= n || (line[p] != 60 && line[p] != CFAM_DQ) { return de }
    emit_span(mut spans, p, KPlain, emit)
    if line[p] == 60 {
        var q: i64 = find_byte(line, p + 1, n, 62)
        if q >= n {
            emit_span(mut spans, n, KStringLit, emit)
            return n
        }
        emit_span(mut spans, q + 1, KStringLit, emit)
        return q + 1
    }
    var q: i64 = find_byte(line, p + 1, n, CFAM_DQ)
    if q >= n {
        emit_span(mut spans, n, KStringLit, emit)
        return n
    }
    emit_span(mut spans, q + 1, KStringLit, emit)
    q + 1
}

// lex/data/config.blood

fn lx_scan_json_number(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    if i < n && line[i] == 45 {
        i += 1
    }
    while i < n && is_digit(line[i]) {
        i += 1
    }
    if i < n && line[i] == 46 {
        i += 1
        while i < n && is_digit(line[i]) {
            i += 1
        }
    }
    if i < n && (line[i] == 101 || line[i] == 69) {
        var j: i64 = i + 1
        if j < n && (line[j] == 43 || line[j] == 45) {
            j += 1
        }
        if j < n && is_digit(line[j]) {
            i = j + 1
            while i < n && is_digit(line[i]) {
                i += 1
            }
        }
    }
    i
}

fn lx_json_const(line: Bytes, from: i64, to: i64) -> bool {
    slice_eq_b(line, from, to, "true") || slice_eq_b(line, from, to, "false") || slice_eq_b(line, from, to, "null")
}

fn lex_json_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64]) {
    var n: i64 = line.len()
    var i: i64 = 0
    while i < n {
        var b: i64 = line[i]
        if b == 34 {
            let hit=find_byte2(line,i+1,n,34,92)
            let esc=hit<n && line[hit]==92
            var send=if hit<n { hit+1 } else { n }
            if esc {
                var se=scan_quoted(line, i, 34, mut spans, false, 1)/2
                send = se
            }
            var is_key: bool = if send < n {
                var nb: i64 = line[send]
                if nb == 58 { true } else if nb == 44 || nb == 125 || nb == 93 { false } else {
                    var after: i64 = scan_hspace(line, send)
                    after < n && line[after] == 58
                }
            } else {
                false
            }
            if is_key {
                push_span(mut spans, send, KProperty)
                i = send
            } else if esc {
                i = lex_quoted_string(line, i, 34, mut spans, true)
            } else {
                push_span(mut spans, send, KStringLit)
                i = send
            }
        } else if b == 58 || b == 44 || b == 123 || b == 125 || b == 91 || b == 93 {
            push_span(mut spans, i + 1, KPunctuation)
            i += 1
        } else if b == 32 || b == 9 {
            i = scan_hspace(line, i + 1)
            push_span(mut spans,i,KPlain)
        } else if b == 45 || is_digit(b) {
            i = lx_scan_json_number(line, i)
            push_span(mut spans, i, KNumber)
        } else if is_ident_start(b) {
            var e: i64 = scan_ident(line, i + 1)
            if lx_json_const(line, i, e) {
                push_span(mut spans, e, KConstant)
            } else {
                push_span(mut spans, e, KPlain)
            }
            i = e
        } else {
            i += 1
            push_span(mut spans,i,KPlain)
        }
    }
}

fn lx_yaml_ind_end(line: Bytes, from: i64) -> i64 {
    var n = line.len()
    var j = from
    var sign = j < n && (line[j] == 43 || line[j] == 45)
    if sign { j += 1 }
    if j < n && line[j] >= 49 && line[j] <= 57 { j += 1 }
    if !sign && j < n && (line[j] == 43 || line[j] == 45) { j += 1 }
    j
}
const YAML_PLAIN_STOP_LO: i64 = 0x440014E700003E00
const YAML_PLAIN_STOP_HI: i64 = 0x3800000128000001

fn lx_scan_plain(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var b: i64 = line[i]
        if b < 64 {
            if ((YAML_PLAIN_STOP_LO >> b) & 1) != 0 { return i }
        } else if b < 128 {
            if ((YAML_PLAIN_STOP_HI >> (b - 64)) & 1) != 0 { return i }
        }
        i += 1
    }
    i
}

fn lx_scan_tag(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n && !is_space(line[i]) && line[i] != 44 && line[i] != 91 && line[i] != 93 && line[i] != 123 && line[i] != 125 {
        i += 1
    }
    i
}

fn lx_yaml_const(line: Bytes, from: i64, to: i64) -> bool {
    var slen: i64 = to - from
    if slen < 2 || slen > 5 || from > line.len() || slen > line.len() - from { return false }
    var buf=Bytes.zeroed(16)
    kw_to_upper16(line, from, slen, mut buf)
    match slen {
        2 => kw_tag_n(buf, 0, 2, "NOKONK") != 0,
        3 => kw_tag_n(buf, 0, 3, "NILKOFFKYESK") != 0,
        4 => kw_tag_n(buf, 0, 4, "NULLKTRUEK") != 0,
        5 => slice_eq_b(buf, 0, 5, "FALSE"),
        _ => false,
    }
}

fn lx_yaml_numberish(line: Bytes, from: i64, to: i64) -> bool {
    var has_digit: bool = false
    var i: i64 = from
    while i < to {
        var b: i64 = line[i]
        if is_digit(b) {
            has_digit = true
        } else if b == 95 || b == 46 || b == 58 || b == 45 || b == 43 || b == 101 || b == 69 || b == 84 || b == 90 || b == 116 || b == 122 || b == 120 || b == 88 || b == 111 || b == 79 || b == 98 || b == 66 || (b >= 97 && b <= 102) || (b >= 65 && b <= 70) {
            ()
        } else {
            return false
        }
        i += 1
    }
    has_digit
}

fn lx_yaml_plain_kind(line: Bytes, from: i64, to: i64) -> i64 {
    if to <= from {
        return KPlain
    }
    if lx_yaml_const(line, from, to) {
        return KConstant
    }
    var b: i64 = line[from]
    var numeric_start: bool = is_digit(b) || ((b == 45 || b == 43 || b == 46) && from + 1 < to && is_digit(line[from + 1]))
    if numeric_start && lx_yaml_numberish(line, from, to) {
        return KNumber
    }
    KPlain
}

fn lex_yaml_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) {
    var n: i64 = line.len()
    var first_indent: i64 = scan_hspace(line, 0)
    if state[0] == KYamlScalar {
        if first_indent >= n || first_indent > state[2] {
            emit_span(mut spans, n, KStringLit, emit)
            return
        }
        reset(mut state)
    }
    var i: i64 = 0
    var bol: bool = true
    var value_start = true
    while i < n {
        var b: i64 = line[i]
        if is_space(b) {
            i += 1
            continue
        }
        emit_span(mut spans, i, KPlain, emit)
        var can_open = value_start
        value_start = false
        if b == 35 && (i == 0 || is_space(line[i - 1])) {
            emit_span(mut spans, n, KComment, emit)
            return
        } else if bol && i + 3 <= n && (b == 45 || b == 46) && line[i + 1] == b && line[i + 2] == b && (i + 3 >= n || is_space(line[i + 3])) {
            emit_span(mut spans, i + 3, KTag, emit)
            value_start = b == 45
            i += 3
            bol = false
        } else if can_open && (b == 45 || b == 63) && (i + 1 >= n || is_space(line[i + 1])) {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            value_start = true
            i += 1
            bol = false
        } else if can_open && (b == 124 || b == 62) {
            var j: i64 = lx_yaml_ind_end(line, i + 1)
            var k: i64 = scan_hspace(line, j)
            if k >= n || (k > j && line[k] == 35) {
                emit_span(mut spans, j, KPunctuation, emit)
                reset(mut state)
                state[0] = KYamlScalar
                state[3] = b
                state[2] = lex_width(first_indent)
                i = j
                bol = false
            } else {
                i += 1
            }
        } else if b == 38 || b == 42 {
            value_start = can_open && b == 38
            var e = lx_scan_tag(line, i + 1)
            emit_span(mut spans, e, KVariable, emit)
            i = e
            bol = false
        } else if b == 33 {
            value_start = can_open
            var e: i64 = lx_scan_tag(line, i + 1)
            emit_span(mut spans, e, KAttribute, emit)
            i = e
            bol = false
        } else if bol && b == 37 {
            emit_span(mut spans, n, KTag, emit)
            i = n
        } else if b == 44 || b == 91 || b == 93 || b == 123 || b == 125 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i += 1
        } else if b == 58 {
            value_start = i + 1 < n && is_space(line[i + 1])
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i += 1
            bol = false
        } else if b == 126 && (i + 1 >= n || is_space(line[i + 1])) {
            emit_span(mut spans, i + 1, KConstant, emit)
            i += 1
            bol = false
        } else {
            var packed = if b == 34 {
                scan_quoted(line, i, b, mut spans, false, 1)
            } else if b == 39 {
                lx_find_quote_end(line,i,b)*2
            } else {
                lx_scan_plain(line,i)*2
            }
            var end=packed/2
            var escaped=(packed & 1)==1
            var e = if end > i { end } else { i + 1 }
            var after = scan_hspace(line, e)
            if after < n && line[after] == 58 && (after + 1 >= n || is_space(line[after + 1])) {
                emit_span(mut spans, e, KProperty, emit)
                emit_span(mut spans, after, KPlain, emit)
                emit_span(mut spans, after + 1, KPunctuation, emit)
                value_start = true
                i = after + 1
            } else if emit && escaped {
                i = lex_quoted_string(line, i, b, mut spans, true)
            } else {
                if emit {
                    var kind: i64 = if b == 34 || b == 39 { KStringLit } else { lx_yaml_plain_kind(line, i, e) }
                    push_span(mut spans, e, kind)
                }
                i = e
            }
            bol = false
        }
    }
    emit_span(mut spans, n, KPlain, emit)
}

pub fn toml_literal_end(line: Bytes, at: i64) -> i64 {
    var hit = find_byte(line, at + 1, line.len(), 39)
    if hit < line.len() { hit + 1 } else { hit }
}

fn lx_toml_find_eq(line: Bytes, from: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = from
    while i < n {
        var b: i64 = line[i]
        if b == 39 {
            i = toml_literal_end(line, i)
        } else if b == 34 {
            i = lx_find_quote_end(line, i, b)
        } else if b == 61 {
            return i
        } else if b == 35 {
            return n
        } else {
            i += 1
        }
    }
    n
}

fn lx_toml_header_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var dbl: bool = at + 1 < n && line[at + 1] == 91
    var off: i64 = if dbl { 2 } else { 1 }
    var i: i64 = at + off
    if dbl {
        var hit: i64 = lx_find_pair(line, i, 93, 93)
        if hit < n {
            return hit + 2
        }
        return n
    }
    var hit: i64 = find_byte(line, i, n, 93)
    if hit < n {
        return hit + 1
    }
    n
}

fn lx_toml_bool(line: Bytes, from: i64, to: i64) -> bool {
    slice_eq_b(line, from, to, "true") || slice_eq_b(line, from, to, "false")
}

fn lx_toml_word_num(line: Bytes, from: i64, to: i64) -> bool {
    slice_eq_b(line, from, to, "inf") || slice_eq_b(line, from, to, "nan")
}

fn lx_scan_toml_number(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    if i < n && (line[i] == 43 || line[i] == 45) {
        i += 1
    }
    if i + 1 < n && line[i] == 48 && (line[i + 1] == 120 || line[i + 1] == 111 || line[i + 1] == 98) {
        i += 2
        while i < n && (is_hex(line[i]) || line[i] == 95) {
            i += 1
        }
        return i
    }
    while i < n {
        var c: i64 = line[i]
        if is_digit(c) || c == 95 || c == 46 || c == 58 || c == 45 || c == 43 {
            i += 1
        } else if c == 84 || c == 90 || c == 116 || c == 122 || c == 101 || c == 69 {
            i += 1
        } else {
            break
        }
    }
    i
}

fn lex_toml_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) {
    var n: i64 = line.len()
    var ind: i64 = scan_hspace(line, 0)
    var i: i64 = 0
    var bol: bool = true
    if state[0] == KTripleString {
        var q: i64 = state[3]
        var hit: i64 = lx_find_triple(line, 0, q)
        if hit >= n {
            emit_span(mut spans, n, KStringLit, emit)
            return
        }
        emit_span(mut spans, hit + 3, KStringLit, emit)
        reset(mut state)
        i = hit + 3
        bol = false
    }
    if bol {
        if ind < n && line[ind] == 91 {
            var e: i64 = lx_toml_header_end(line, ind)
            emit_span(mut spans, ind, KPlain, emit)
            emit_span(mut spans, e, KTag, emit)
            i = e
        } else if ind < n && line[ind] == 35 {
            emit_span(mut spans, ind, KPlain, emit)
            emit_span(mut spans, n, KComment, emit)
            return
        } else if ind < n {
            var eq: i64 = lx_toml_find_eq(line, ind)
            if eq < n {
                var ke: i64 = lx_trim_end(line, ind, eq)
                emit_span(mut spans, ind, KPlain, emit)
                emit_span(mut spans, ke, KProperty, emit)
                i = eq
            }
        }
    }
    while i < n {
        var b: i64 = line[i]
        if is_space(b) {
            i += 1
        } else if b == 35 {
            emit_span(mut spans, i, KPlain, emit)
            if i == 0 || is_space(line[i - 1]) {
                emit_span(mut spans, n, KComment, emit)
            } else {
                emit_span(mut spans, n, KPlain, emit)
            }
            i = n
        } else if b == 34 || b == 39 {
            var triple: bool = i + 2 < n && line[i + 1] == b && line[i + 2] == b
            if triple {
                emit_span(mut spans, i, KPlain, emit)
                var hit: i64 = lx_find_triple(line, i + 3, b)
                if hit >= n {
                    emit_span(mut spans, n, KStringLit, emit)
                    reset(mut state)
                    state[0] = KTripleString
                    state[3] = b
                    return
                }
                emit_span(mut spans, hit + 3, KStringLit, emit)
                i = hit + 3
            } else if b == 39 {
                emit_span(mut spans, i, KPlain, emit)
                var e = toml_literal_end(line, i)
                emit_span(mut spans, e, KStringLit, emit)
                i = e
            } else {
                emit_span(mut spans, i, KPlain, emit)
                i = lex_quoted_string(line, i, b, mut spans, emit)
            }
        } else if b == 91 || b == 93 || b == 123 || b == 125 || b == 44 || b == 46 {
            emit_span(mut spans, i, KPlain, emit)
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i += 1
        } else if b == 61 {
            emit_span(mut spans, i, KPlain, emit)
            emit_span(mut spans, i + 1, KOperator, emit)
            i += 1
        } else if is_ident_start(b) {
            var e: i64 = scan_ident(line, i)
            var after: i64 = scan_hspace(line, e)
            emit_span(mut spans, i, KPlain, emit)
            if after < n && line[after] == 61 {
                emit_span(mut spans, e, KProperty, emit)
            } else if lx_toml_bool(line, i, e) {
                emit_span(mut spans, e, KConstant, emit)
            } else if lx_toml_word_num(line, i, e) {
                emit_span(mut spans, e, KNumber, emit)
            } else {
                emit_span(mut spans, e, KPlain, emit)
            }
            i = e
        } else if b == 43 || b == 45 || is_digit(b) {
            emit_span(mut spans, i, KPlain, emit)
            i = lx_scan_toml_number(line, i)
            emit_span(mut spans, i, KNumber, emit)
        } else {
            i += 1
        }
    }
    emit_span(mut spans, n, KPlain, emit)
}

// lex/data/markup.blood

fn lx_fence_run(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var b: i64 = line[at]
    var i: i64 = at
    while i < n && line[i] == b {
        i += 1
    }
    i - at
}

fn lx_heading_run(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n && line[i] == 35 {
        i += 1
    }
    i - at
}

fn markdown_fence_start(line: Bytes) -> i64 {
    var i: i64 = 0
    while i < 3 && i < line.len() && line[i] == 32 { i += 1 }
    i
}

fn lx_is_fence_close(line: Bytes, fence: i64) -> bool {
    var n: i64 = line.len()
    var ind = markdown_fence_start(line)
    var f: i64 = ((fence/65536) & 255)
    if f != 96 && f != 126 {
        return false
    }
    var i: i64 = ind
    var count: i64 = 0
    while i < n && line[i] == f {
        count += 1
        i += 1
    }
    if count < (fence & 65535) {
        return false
    }
    while i < n && is_space(line[i]) {
        i += 1
    }
    i >= n
}

fn lx_is_hr(line: Bytes) -> bool {
    var n: i64 = line.len()
    var i: i64 = scan_hspace(line, 0)
    if i >= n {
        return false
    }
    var c: i64 = line[i]
    if c != 45 && c != 42 && c != 95 {
        return false
    }
    var count: i64 = 0
    while i < n {
        if line[i] == c {
            count += 1
        } else if !is_space(line[i]) {
            return false
        }
        i += 1
    }
    count >= 3
}

fn lx_find_tick_run(line: Bytes, from: i64, to: i64, want: i64) -> i64 {
    var i: i64 = from
    while i < to {
        var hit: i64 = find_byte(line, i, to, 96)
        if hit >= to {
            return to
        }
        var run: i64 = lx_fence_run(line, hit)
        if run == want {
            return hit
        }
        i = hit + run
    }
    to
}

fn markdown_fence(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> bool {
    if state[13]!=0 {
        var fence=state[13]
        if lx_is_fence_close(line, fence) {
            emit_span(mut spans, line.len(), KComment, emit)
            reset(mut state)
        } else if (fence/16777216) == KPlaintext {
            emit_span(mut spans, line.len(), KStringLit, emit)
        } else {
            state[13]=0
            if emit {
                lex_dispatch((fence/16777216), line, mut state, mut spans, 1)
            } else {
                lex_dispatch((fence/16777216),line,mut state,mut spans,0)
            }
            state[13]=fence
        }
        return true
    }
    var ind = markdown_fence_start(line)
    if ind >= line.len() || (line[ind] != 96 && line[ind] != 126) { return false }
    var run: i64 = lx_fence_run(line, ind)
    if run < 3 { return false }
    if line[ind] == 96 && find_byte(line, ind + run, line.len(), 96) < line.len() {
        return false
    }
    state[13]=detect_fence_lang(line,ind+run)*16777216+line[ind]*65536+lex_width(run)
    emit_span(mut spans, line.len(), KComment, emit)
    true
}

fn lx_inline_link(line: Bytes, at: i64, mut next_close: i64) -> i64 {
    var n: i64 = line.len()
    if next_close <= at {
        next_close = find_byte(line, at + 1, n, 93)
    }
    var close: i64 = next_close
    if close >= n || close + 1 >= n || line[close + 1] != 40 { return at }
    var rp: i64 = find_byte(line, close + 2, n, 41)
    if rp < n {
        rp + 1
    } else {
        next_close = n
        at
    }
}

fn lex_markdown_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64]) {
    if markdown_fence(line, mut state, mut spans, true) { return }
    var n: i64 = line.len()
    var ind: i64 = scan_hspace(line, 0)
    if ind >= n {
        return
    }
    var b0: i64 = line[ind]
    if b0 == 35 {
        var h: i64 = lx_heading_run(line, ind)
        if h <= 6 && (ind + h >= n || is_space(line[ind + h])) {
            push_span(mut spans, n, KHeading)
            return
        }
    }
    if lx_is_hr(line) {
        push_span(mut spans, n, KPunctuation)
        return
    }
    if b0 == 62 {
        lx_gap(mut spans, ind)
        push_span(mut spans, n, KComment)
        return
    }
    var i: i64 = ind
    if (b0 == 45 || b0 == 42 || b0 == 43) && (ind + 1 >= n || is_space(line[ind + 1])) {
        lx_gap(mut spans, ind)
        push_span(mut spans, ind + 1, KOperator)
        i = ind + 1
    } else if is_digit(b0) {
        var de: i64 = lx_scan_digits(line, ind)
        if de < n && (line[de] == 46 || line[de] == 41) && de + 1 < n && is_space(line[de + 1]) && de - ind <= 9 {
            lx_gap(mut spans, ind)
            push_span(mut spans, de + 1, KOperator)
            i = de + 1
        }
    }
    var next_close: i64 = 0
    while i < n {
        if i >= n { break }
        var b: i64 = line[i]
        if b == 96 {
            var run: i64 = lx_fence_run(line, i)
            var hit: i64 = lx_find_tick_run(line, i + run, n, run)
            lx_gap(mut spans, i)
            if hit < n {
                push_span(mut spans, hit + run, KLink)
                i = hit + run
            } else {
                push_span(mut spans, n, KLink)
                i = n
            }
        } else if b == 42 {
            if i + 1 < n && line[i + 1] == 42 {
                var hit: i64 = lx_find_pair(line, i + 2, 42, 42)
                lx_gap(mut spans, i)
                if hit < n {
                    push_span(mut spans, hit + 2, KKeyword)
                    i = hit + 2
                } else {
                    push_span(mut spans, i + 2, KKeyword)
                    i += 2
                }
            } else {
                var hit: i64 = find_byte(line, i + 1, n, 42)
                lx_gap(mut spans, i)
                if hit < n {
                    push_span(mut spans, hit + 1, KAttribute)
                    i = hit + 1
                } else {
                    push_span(mut spans, i + 1, KAttribute)
                    i += 1
                }
            }
        } else if b == 95 {
            var prev_ok: bool = i == 0 || is_space(line[i - 1])
            if !prev_ok {
                i += 1
            } else if i + 1 < n && line[i + 1] == 95 {
                var hit: i64 = lx_find_pair(line, i + 2, 95, 95)
                if hit < n {
                    lx_gap(mut spans, i)
                    push_span(mut spans, hit + 2, KKeyword)
                    i = hit + 2
                } else {
                    i += 2
                }
            } else {
                var hit: i64 = find_byte(line, i + 1, n, 95)
                if hit < n && (hit + 1 >= n || !is_ident_cont(line[hit + 1])) {
                    lx_gap(mut spans, i)
                    push_span(mut spans, hit + 1, KAttribute)
                    i = hit + 1
                } else {
                    i += 1
                }
            }
        } else if b == 91 || (b == 33 && i + 1 < n && line[i + 1] == 91) {
            var end: i64 = lx_inline_link(line, i, mut next_close)
            if end > i {
                lx_gap(mut spans, i)
                push_span(mut spans, end, KLink)
                i = end
            } else {
                i += 1
            }
        } else if b == 92 && i + 1 < n {
            lx_gap(mut spans, i)
            push_span(mut spans, i + 2, KEscape)
            i += 2
        } else {
            i += 1
        }
    }
    push_span(mut spans, n, KPlain)
}

fn lx_docker_instr(line: Bytes, from: i64, to: i64) -> bool {
    var slen: i64 = to - from
    if slen < 2 || slen > 11 || from > line.len() || slen > line.len() - from { return false }
    var buf=Bytes.zeroed(16)
    kw_to_upper16(line, from, slen, mut buf)
    match slen {
        2 => slice_eq_b(buf, 0, 2, "AS"),
        3 => kw_tag_n(buf, 0, 3, "ADDKARGKCMDKENVKRUNK") != 0,
        4 => kw_tag_n(buf, 0, 4, "COPYKFROMKUSERK") != 0,
        5 => kw_tag_n(buf, 0, 5, "LABELKSHELLK") != 0,
        6 => kw_tag_n(buf, 0, 6, "EXPOSEKVOLUMEK") != 0,
        7 => kw_tag_n(buf, 0, 7, "ONBUILDKWORKDIRK") != 0,
        10 => kw_tag_n(buf, 0, 10, "ENTRYPOINTKMAINTAINERKSTOPSIGNALK") != 0,
        11 => slice_eq_b(buf, 0, 11, "HEALTHCHECK"),
        _ => false,
    }
}

fn lx_docker_var_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    if at + 1 >= n {
        return at + 1
    }
    if line[at + 1] == 123 {
        var hit: i64 = find_byte(line, at + 2, n, 125)
        if hit < n {
            return hit + 1
        }
        return n
    }
    var e: i64 = scan_ident(line, at + 1)
    if e > at + 1 {
        return e
    }
    at + 1
}

fn lx_scan_flag(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n && !is_space(line[i]) {
        i += 1
    }
    i
}

fn lex_dockerfile_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64]) {
    var n: i64 = line.len()
    var ind: i64 = scan_hspace(line, 0)
    if ind < n && line[ind] == 35 {
        lx_gap(mut spans, ind)
        push_span(mut spans, n, KComment)
        return
    }
    var i: i64 = 0
    var bol: bool = true
    while i < n {
        var b: i64 = line[i]
        if is_space(b) {
            i += 1
        } else if bol && is_alpha(b) {
            var e: i64 = scan_ident(line, i)
            lx_gap(mut spans, i)
            if lx_docker_instr(line, i, e) {
                push_span(mut spans, e, KKeyword)
            } else {
                push_span(mut spans, e, KPlain)
            }
            i = e
            bol = false
        } else if b == 36 {
            lx_gap(mut spans, i)
            var e: i64 = lx_docker_var_end(line, i)
            push_span(mut spans, e, KVariable)
            i = e
        } else if b == 45 && i + 1 < n && line[i + 1] == 45 && (i == 0 || is_space(line[i - 1])) {
            lx_gap(mut spans, i)
            var e: i64 = lx_scan_flag(line, i)
            push_span(mut spans, e, KProperty)
            i = e
        } else if b == 34 || b == 39 {
            lx_gap(mut spans, i)
            i = lex_quoted_string(line, i, b, mut spans, true)
        } else if b == 35 {
            lx_gap(mut spans, i)
            if i == 0 || is_space(line[i - 1]) {
                push_span(mut spans, n, KComment)
            } else {
                push_span(mut spans, n, KPlain)
            }
            i = n
        } else if b == 38 || b == 124 || b == 59 {
            lx_gap(mut spans, i)
            var e: i64 = if i + 1 < n && line[i + 1] == b { i + 2 } else { i + 1 }
            push_span(mut spans, e, KOperator)
            i = e
        } else if b == 61 || b == 92 {
            lx_gap(mut spans, i)
            push_span(mut spans, i + 1, KOperator)
            i += 1
        } else if is_digit(b) {
            lx_gap(mut spans, i)
            i = lx_scan_digits(line, i)
            push_span(mut spans, i, KNumber)
        } else if is_ident_start(b) {
            var e: i64 = scan_ident(line, i)
            lx_gap(mut spans, i)
            push_span(mut spans, e, KPlain)
            i = e
        } else {
            i += 1
        }
    }
    push_span(mut spans, n, KPlain)
}

fn lex_diff_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64]) {
    var n: i64 = line.len()
    if n == 0 {
        return
    }
    if slice_starts_b(line, 0, "+++ ") || slice_starts_b(line, 0, "--- ") {
        push_span(mut spans, n, KTag)
    } else if slice_starts_b(line, 0, "@@") {
        push_span(mut spans, n, KDiffHunk)
    } else if slice_starts_b(line, 0, "diff ") || slice_starts_b(line, 0, "index ") {
        push_span(mut spans, n, KTag)
    } else if slice_starts_b(line, 0, "new file mode ") || slice_starts_b(line, 0, "deleted file mode ") {
        push_span(mut spans, n, KTag)
    } else if slice_starts_b(line, 0, "old mode ") || slice_starts_b(line, 0, "new mode ") {
        push_span(mut spans, n, KTag)
    } else if slice_starts_b(line, 0, "similarity index ") || slice_starts_b(line, 0, "dissimilarity index ") {
        push_span(mut spans, n, KTag)
    } else if slice_starts_b(line, 0, "rename from ") || slice_starts_b(line, 0, "rename to ") {
        push_span(mut spans, n, KTag)
    } else if slice_starts_b(line, 0, "copy from ") || slice_starts_b(line, 0, "copy to ") {
        push_span(mut spans, n, KTag)
    } else if slice_starts_b(line, 0, "Binary files ") {
        push_span(mut spans, n, KTag)
    } else if line[0] == 43 {
        push_span(mut spans, n, KDiffAdd)
    } else if line[0] == 45 {
        push_span(mut spans, n, KDiffDel)
    } else {
        push_span(mut spans, n, KPlain)
    }
}

fn lx_ini_find_eq(line: Bytes, from: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = from
    while i < n {
        var b: i64 = line[i]
        if b == 35 || b == 59 {
            return n
        } else if b == 34 || b == 39 {
            i = lx_find_quote_end(line, i, b)
        } else if b == 61 {
            return i
        } else {
            i += 1
        }
    }
    n
}

fn lx_ini_const(line: Bytes, from: i64, to: i64) -> bool {
    if slice_eq_ci(line, from, to, "true") {
        return true
    }
    if slice_eq_ci(line, from, to, "false") {
        return true
    }
    if slice_eq_ci(line, from, to, "yes") {
        return true
    }
    if slice_eq_ci(line, from, to, "no") {
        return true
    }
    if slice_eq_ci(line, from, to, "on") {
        return true
    }
    if slice_eq_ci(line, from, to, "off") {
        return true
    }
    false
}

fn lex_ini_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64]) {
    var n: i64 = line.len()
    var ind: i64 = scan_hspace(line, 0)
    if ind < n && (line[ind] == 35 || line[ind] == 59) {
        lx_gap(mut spans, ind)
        push_span(mut spans, n, KComment)
        return
    }
    var i: i64 = 0
    if ind < n && line[ind] == 91 {
        var hit: i64 = find_byte(line, ind + 1, n, 93)
        var e: i64 = if hit < n { hit + 1 } else { n }
        lx_gap(mut spans, ind)
        push_span(mut spans, e, KTag)
        i = e
    } else if ind < n {
        var eq: i64 = lx_ini_find_eq(line, ind)
        if eq < n {
            var ke: i64 = lx_trim_end(line, ind, eq)
            lx_gap(mut spans, ind)
            push_span(mut spans, ke, KProperty)
            i = eq
        }
    }
    while i < n {
        var b: i64 = line[i]
        if is_space(b) {
            i += 1
        } else if b == 35 || b == 59 {
            lx_gap(mut spans, i)
            if i == 0 || is_space(line[i - 1]) {
                push_span(mut spans, n, KComment)
            } else {
                push_span(mut spans, n, KPlain)
            }
            i = n
        } else if b == 61 || b == 58 {
            lx_gap(mut spans, i)
            push_span(mut spans, i + 1, KOperator)
            i += 1
        } else if b == 34 || b == 39 {
            lx_gap(mut spans, i)
            i = lex_quoted_string(line, i, b, mut spans, true)
        } else if is_digit(b) || ((b == 45 || b == 43) && i + 1 < n && is_digit(line[i + 1])) {
            lx_gap(mut spans, i)
            i = scan_number(line, i)
            push_span(mut spans, i, KNumber)
        } else if is_ident_start(b) {
            var e: i64 = scan_ident(line, i)
            lx_gap(mut spans, i)
            if lx_ini_const(line, i, e) {
                push_span(mut spans, e, KConstant)
            } else {
                push_span(mut spans, e, KPlain)
            }
            i = e
        } else {
            i += 1
        }
    }
    push_span(mut spans, n, KPlain)
}

// lex/data.blood

fn lx_gap(mut spans: Vec[i64], at: i64) {
    push_span(mut spans, at, KPlain)
}

fn lx_trim_end(line: Bytes, from: i64, to: i64) -> i64 {
    var e: i64 = to
    while e > from && is_space(line[e - 1]) {
        e -= 1
    }
    e
}

fn lx_scan_digits(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n && is_digit(line[i]) {
        i += 1
    }
    i
}

fn lx_find_quote_end(line: Bytes, at: i64, q: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at + 1
    while i < n {
        var hit: i64 = find_byte(line, i, n, q)
        if hit >= n {
            return n
        }
        if q == 39 {
            if hit + 1 < n && line[hit + 1] == 39 {
                i = hit + 2
            } else {
                return hit + 1
            }
        } else {
            var bs: i64 = 0
            var j: i64 = hit
            while j > at && line[j - 1] == 92 {
                bs += 1
                j -= 1
            }
            if (bs & 1) == 0 {
                return hit + 1
            }
            i = hit + 1
        }
    }
    n
}

fn lx_find_pair(line: Bytes, from: i64, a: i64, b: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = from
    while i + 1 < n {
        var hit: i64 = find_byte(line, i, n, a)
        if hit + 1 >= n {
            return n
        }
        if line[hit + 1] == b {
            return hit
        }
        i = hit + 1
    }
    n
}

fn lx_find_triple(line: Bytes, from: i64, q: i64) -> i64 {
    var n = line.len()
    var i = from
    while i + 2 < n {
        var hit = if q == 34 {
            find_byte2(line, i, n, q, 92)
        } else {
            find_byte(line, i, n, q)
        }
        if hit + 2 >= n { return n }
        if line[hit] == 92 {
            i = hit + 2
        } else if line[hit + 1] == q && line[hit + 2] == q {
            var end = hit + 3
            while end < n && end < hit + 5 && line[end] == q { end += 1 }
            return end - 3
        } else {
            i = hit + 1
        }
    }
    n
}

fn lex_plaintext_line(line: Bytes, mut spans: Vec[i64]) {
    if line.len() > 0 {
        push_span(mut spans, line.len(), KPlain)
    }
}

fn detect_fence_lang(line: Bytes, from: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = from
    while i < n && is_space(line[i]) {
        i += 1
    }
    if i < n && line[i] == 123 {
        i += 1
    }
    if i < n && line[i] == 46 {
        i += 1
    }
    var start: i64 = i
    while i < n && (is_ident_cont(line[i]) || line[i] == 43 || line[i] == 35) {
        i += 1
    }
    var id=detect.lookup(line.slice_str(start,i-start),4)
    if id<0 { 0 } else { id }
}

fn lex_dispatch(lang: i64, line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], pass: i64) {
    var emit = pass == 1
    match lang {
        0 => if emit { lex_plaintext_line(line, mut spans) },
        1 => lex_cfamily_line(KRust, line, mut state, mut spans, emit),
        2 => lex_cfamily_line(KBlood, line, mut state, mut spans, emit),
        6 => lex_cfamily_line(KGo, line, mut state, mut spans, emit),
        7 => lex_cfamily_line(KC, line, mut state, mut spans, emit),
        8 => lex_cfamily_line(KCpp, line, mut state, mut spans, emit),
        21 => lex_cfamily_line(KZig, line, mut state, mut spans, emit),
        22 => lex_cfamily_line(KJava, line, mut state, mut spans, emit),
        3 => webjs_core(line, mut state, mut spans, KTypeScript, emit),
        4 => webjs_core(line, mut state, mut spans, KJavaScript, emit),
        15 => webmk_core(line, mut state, mut spans, KHtml, emit),
        16 => webmk_core(line, mut state, mut spans, KXml, emit),
        17 => webcss_core(line, mut state, mut spans, emit),
        9 => if emit { lex_json_line(line, mut state, mut spans) },
        18 => if emit { lex_dockerfile_line(line, mut state, mut spans) },
        19 => if emit { lex_diff_line(line, mut state, mut spans) },
        23 => if emit { lex_ini_line(line, mut state, mut spans) },
        12 => if emit { lex_markdown_line(line, mut state, mut spans) } else {
            var _ = markdown_fence(line, mut state, mut spans, false)
        },
        5 => lex_python_line(line, mut state, mut spans, emit),
        13 => lex_shell_line(line, mut state, mut spans, emit),
        14 => lex_sql_line(line, mut state, mut spans, emit),
        20 => lex_makefile_line(line, mut state, mut spans, emit),
        10 => lex_yaml_line(line, mut state, mut spans, emit),
        11 => lex_toml_line(line, mut state, mut spans, emit),
        _ => {},
    }
}

pub fn scan_state_only(lang: i64,line: Bytes,mut state: Vec[i64],mut spans: Vec[i64]) {
    spans.clear()
    lex_dispatch(lang,line,mut state,mut spans,0)
}

pub fn lex_line(lang: i64, line: Bytes, mut state: Vec[i64], mut spans: Vec[i64]) {
    spans.clear()
    lex_dispatch(lang, line, mut state, mut spans, 1)
    push_span(mut spans, line.len(), KPlain)
}

// lex/script/python.blood

fn py_is_quote(b: i64) -> bool {
    b == 34 || b == 39
}

fn py_is_punct_char(b: i64) -> bool {
    b == 40 || b == 41 || b == 91 || b == 93 || b == 123 || b == 125 || b == 44 || b == 59 || b == 58 || b == 46
}

fn py_prefix_pair(c0: i64, c1: i64) -> bool {
    if c0 == 114 {
        return c1 == 98 || c1 == 102 || c1 == 117
    }
    if c0 == 98 {
        return c1 == 114
    }
    if c0 == 102 {
        return c1 == 114
    }
    if c0 == 117 {
        return c1 == 114
    }
    false
}

fn py_prefix_len(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    if at + 1 >= n {
        return 0
    }
    var c0: i64 = line[at] | 0x20
    if c0 != 114 && c0 != 98 && c0 != 102 && c0 != 117 {
        return 0
    }
    var b1: i64 = line[at + 1]
    if b1 == 34 || b1 == 39 {
        return 1
    }
    if at + 2 < n {
        var b2: i64 = line[at + 2]
        if (b2 == 34 || b2 == 39) && py_prefix_pair(c0, b1 | 0x20) {
            return 2
        }
    }
    0
}

fn py_prefix_raw(line: Bytes, at: i64, len: i64) -> bool {
    var i: i64 = at
    var stop: i64 = at + len
    while i < stop {
        if (line[i] | 32) == 114 {
            return true
        }
        i += 1
    }
    false
}

fn py_scan_triple(line: Bytes, at: i64, q: i64, raw: bool, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte2(line, i, n, q, 92)
        if hit >= n {
            emit_span(mut spans, n, KStringLit, emit)
            return n
        }
        var b: i64 = line[hit]
        if b == 92 {
            var esc_end: i64 = if hit + 1 < n { hit + 2 } else { n }
            emit_span(mut spans, hit, KStringLit, emit)
            emit_span(mut spans, esc_end, if raw { KStringLit } else { KEscape }, emit)
            i = esc_end
            continue
        }
        if hit + 2 < n && line[hit + 1] == q && line[hit + 2] == q {
            emit_span(mut spans, hit + 3, KStringLit, emit)
            reset(mut state)
            return hit + 3
        }
        emit_span(mut spans, hit + 1, KStringLit, emit)
        i = hit + 1
    }
    emit_span(mut spans, n, KStringLit, emit)
    n
}

fn py_scan_single(line: Bytes, at: i64, q: i64, raw: bool, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte2(line, i, n, q, 92)
        if hit >= n {
            break
        }
        if line[hit] == 92 {
            var esc_end: i64 = if hit + 1 < n { hit + 2 } else { n }
            emit_span(mut spans, hit, KStringLit, emit)
            emit_span(mut spans, esc_end, if raw { KStringLit } else { KEscape }, emit)
            i = esc_end
            continue
        }
        emit_span(mut spans, hit + 1, KStringLit, emit)
        reset(mut state)
        return hit + 1
    }
    emit_span(mut spans, n, KStringLit, emit)
    if script_trailing_escape(line) {
        state[0] = KPyString
        state[3] = q
        state[9] = if raw { 1 } else { 0 }
    } else {
        reset(mut state)
    }
    n
}

fn py_string(line: Bytes, at: i64, pref: i64, raw: bool, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var q: i64 = line[at + pref]
    if at + pref + 2 < n && line[at + pref + 1] == q && line[at + pref + 2] == q {
        emit_span(mut spans, at + pref + 3, KStringLit, emit)
        state[0] = KTripleString
        state[3] = q
        state[9] = if raw { 1 } else { 0 }
        return py_scan_triple(line, at + pref + 3, q, raw, mut state, mut spans, emit)
    }
    emit_span(mut spans, at + pref + 1, KStringLit, emit)
    py_scan_single(line, at + pref + 1, q, raw, mut state, mut spans, emit)
}

fn py_decorator(line: Bytes, at: i64, mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var start: i64 = at + 1
    var fin: i64 = scan_ident(line, start)
    var i: i64 = fin
    while i + 1 < n && line[i] == 46 && is_ident_start(line[i + 1]) {
        i = scan_ident(line, i + 1)
    }
    if i > start {
        emit_span(mut spans, i, KAttribute, emit)
        return i
    }
    emit_span(mut spans, at + 1, KPunctuation, emit)
    at + 1
}

fn py_ident_kind(line: Bytes, from: i64, to: i64) -> i64 {
    if from >= line.len() { return KPlain }
    var b0: i64 = line[from]
    var tag: i64 = match to - from {
        2 => if kw_has_b0(0x0000410100000000, b0) { kw_tag_n(line, from, 2, "asKifCinKisKorK") } else { 0 },
        3 => if kw_has_b0(0x020C392D00000000, b0) { kw_tag_n(line, from, 3, "andKclsVdefKdelKforCintTlenFmapFnotKsetTstrTtryCzipF") } else { 0 },
        4 => if kw_has_b0(0x004C883E00082000, b0) { kw_tag_n(line, from, 4, "NoneVTrueVboolTcaseCdictTelifCelseCfromKlistTpassKselfVtypeTwithK") } else { 0 },
        5 => if kw_has_b0(0x014E902700000020, b0) { kw_tag_n(line, from, 5, "FalseVasyncKawaitCbreakCbytesTclassKfloatTmatchCprintFraiseCrangeFsuperFtupleTwhileCyieldC") } else { 0 },
        6 => if kw_has_b0(0x0002497100000000, b0) { kw_tag_n(line, from, 6, "assertCexceptCfilterFglobalKimportKlambdaKobjectTreturnC") } else { 0 },
        7 => if slice_eq_b(line, from, to, "finally") { 67 } else { 0 },
        8 => kw_tag_n(line, from, 8, "EllipsisVnonlocalK"),
        9 => kw_tag_n(line, from, 9, "ExceptionTenumerateF"),
        10 => if slice_eq_b(line, from, to, "isinstance") { 70 } else { 0 },
        _ => 0,
    }
    kw_tag_kind(tag)
}

fn py_operator_len(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    if at + 3 <= n {
        var a: i64 = line[at]
        var b: i64 = line[at + 1]
        if line[at + 2] == 61 && ((a == 42 && b == 42) || (a == 47 && b == 47) || (a == 62 && b == 62) || (a == 60 && b == 60)) {
            return 3
        }
    }
    if at + 2 <= n {
        var a: i64 = line[at]
        var b: i64 = line[at + 1]
        if b == 61 {
            if a == 61 || a == 33 || a == 60 || a == 62 || a == 43 || a == 45 || a == 42 || a == 47 || a == 37 || a == 38 || a == 124 || a == 94 || a == 64 || a == 58 {
                return 2
            }
        }
        if (a == 42 && b == 42) || (a == 47 && b == 47) || (a == 60 && b == 60) || (a == 62 && b == 62) || (a == 45 && b == 62) {
            return 2
        }
    }
    0
}

fn lex_python_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) {
    var n: i64 = line.len()
    if n == 0 {
        if state[0] == KPyString {
            reset(mut state)
        }
        return
    }
    var i: i64 = 0
    var at_start: bool = true
    if state[0] == KTripleString {
        var q: i64 = state[3]
        var raw: bool = state[9] == 1
        var after: i64 = py_scan_triple(line, 0, q, raw, mut state, mut spans, emit)
        if state[0] == KTripleString {
            return
        }
        i = after
        at_start = false
    } else if state[0] == KPyString {
        var q: i64 = state[3]
        var raw: bool = state[9] == 1
        var after: i64 = py_scan_single(line, 0, q, raw, mut state, mut spans, emit)
        if state[0] == KPyString {
            return
        }
        i = after
        at_start = false
    }
    while i < n {
        var b: i64 = line[i]
        if b == 32 || b == 9 {
            var e: i64 = scan_hspace(line, i)
            emit_span(mut spans, e, KPlain, emit)
            i = e
            continue
        }
        if b == 35 {
            emit_span(mut spans, n, KComment, emit)
            return
        }
        if b == 64 && at_start {
            i = py_decorator(line, i, mut spans, emit)
            at_start = false
            continue
        }
        if py_is_quote(b) {
            var e: i64 = py_string(line, i, 0, false, mut state, mut spans, emit)
            if state[0] == KTripleString {
                return
            }
            i = e
            at_start = false
            continue
        }
        if is_ident_start(b) {
            var pref: i64 = py_prefix_len(line, i)
            if pref > 0 {
                var raw: bool = py_prefix_raw(line, i, pref)
                var e: i64 = py_string(line, i, pref, raw, mut state, mut spans, emit)
                if state[0] == KTripleString {
                    return
                }
                i = e
                at_start = false
                continue
            }
            var e: i64 = scan_ident(line, i)
            if emit {
                var k = py_ident_kind(line, i, e)
                var kind = if k == KPlain { classify_ident_fallback(line, i, e) } else { k }
                push_span(mut spans, e, kind)
            }
            i = e
            at_start = false
            continue
        }
        if is_digit(b) || (b == 46 && i + 1 < n && is_digit(line[i + 1])) {
            var e: i64 = scan_number(line, i)
            emit_span(mut spans, e, KNumber, emit)
            i = e
            at_start = false
            continue
        }
        if b >= 0x80 {
            emit_span(mut spans, i + 1, KPlain, emit)
            i += 1
            at_start = false
            continue
        }
        var oplen: i64 = py_operator_len(line, i)
        if oplen > 1 {
            emit_span(mut spans, i + oplen, KOperator, emit)
            i += oplen
        } else if py_is_punct_char(b) {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i += 1
        } else {
            emit_span(mut spans, i + 1, KOperator, emit)
            i += 1
        }
        at_start = false
    }
    emit_span(mut spans, n, KPlain, emit)
}

// lex/script/shell.blood

fn sh_word_break(b: i64) -> bool {
    is_space(b) || b == 59 || b == 38 || b == 124 || b == 60 || b == 62 || b == 40 || b == 41 || b == 96
}

fn script_delimiter_len(n: i64) -> i64 {
    if n > 255 { 255 } else { n }
}

fn sh_heredoc_open(line: Bytes, at: i64, mut state: Vec[i64]) -> i64 {
    var n: i64 = line.len()
    var p = at + 2
    var strip = p < n && line[p] == 45
    var start = scan_hspace(line, if strip { p + 1 } else { p })
    if start == n || sh_word_break(line[start]) || line[start] == 35 { return start }
    var i = start
    var q: i64 = 0
    var len: i64 = 0
    var hash = FNV_OFFSET_32
    while i < n {
        var b = line[i]
        if q == 0 && sh_word_break(b) { break }
        i += 1
        if q == 0 && (b == 39 || b == 34) {
            q = b
            continue
        }
        if q != 0 && b == q {
            q = 0
            continue
        }
        if b == 92 && q != 39 {
            if i == n { return n }
            var next = line[i]
            if q == 0 || next == 36 || next == 34 || next == 92 || next == 96 {
                b = next
                i += 1
            }
        }
        hash = fnv1a_byte(hash, b)
        len += 1
    }
    if q != 0 { return i }
    state[2] = 1
    state[3] = if strip { 1 } else { 0 }
    state[4] = script_delimiter_len(len)
    state[9] = hash
    i
}

fn sh_heredoc_matches(line: Bytes, start: i64, st: Vec[i64]) -> bool {
    var n: i64 = line.len()
    if script_delimiter_len(n - start) != st[4] {
        return false
    }
    fnv1a_32(line, start, n) == st[9]
}

fn sh_var_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at + 1
    if i >= n {
        return n
    }
    var b: i64 = line[i]
    if b == 123 {
        var close: i64 = find_byte(line, i + 1, n, 125)
        if close >= n {
            return n
        }
        return close + 1
    }
    if is_ident_start(b) {
        return scan_ident(line, i)
    }
    if is_digit(b) || b == 63 || b == 36 || b == 33 || b == 35 || b == 42 || b == 64 || b == 45 {
        return i + 1
    }
    i
}

fn sh_quote_scan(line: Bytes, from: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n = line.len()
    var double = state[0] == KShellDouble
    var single = state[0] == KShellSingle
    var delim: i64 = if double { 34 } else { 39 }
    var i = from
    while i < n {
        var hit: i64 = if single {
            find_byte(line, i, n, delim)
        } else if double {
            find_byte3(line, i, n, delim, 92, 36)
        } else {
            find_byte2(line, i, n, delim, 92)
        }
        if hit >= n { break }
        var b = line[hit]
        if b == delim {
            emit_span(mut spans, hit + 1, KStringLit, emit)
            state[0] = KNormal
            return hit + 1
        }
        if b == 92 {
            emit_span(mut spans, hit, KStringLit, emit)
            i = if hit + 1 < n { hit + 2 } else { n }
            emit_span(mut spans, i, KEscape, emit)
        } else {
            if hit + 1 < n && line[hit + 1] == 40 {
                emit_span(mut spans, hit, KStringLit, emit)
                return hit
            }
            var end = sh_var_end(line, hit)
            if end > hit + 1 {
                emit_span(mut spans, hit, KStringLit, emit)
                emit_span(mut spans, end, KVariable, emit)
            }
            i = end
        }
    }
    emit_span(mut spans, n, KStringLit, emit)
    n
}

fn sh_ident_tag(line: Bytes, from: i64, to: i64) -> i64 {
    match to - from {
        2 => kw_tag_n(line, from, 2, "doOfiCifOinC"),
        3 => kw_tag_n(line, from, 3, "forCsetK"),
        4 => kw_tag_n(line, from, 4, "caseCdoneCechoKelifOelseOesacCevalKexecKexitCtestKthenOtimeOtrapKtrueK"),
        5 => kw_tag_n(line, from, 5, "breakCfalseKlocalKshiftCunsetKuntilOwhileO"),
        6 => kw_tag_n(line, from, 6, "coprocOexportKprintfKreturnCselectCsourceK"),
        7 => kw_tag_n(line, from, 7, "declareKtypesetK"),
        8 => kw_tag_n(line, from, 8, "continueCfunctionCreadonlyK"),
        _ => 0,
    }
}

fn sh_operator_len(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    if at + 2 <= n {
        var a: i64 = line[at]
        var b: i64 = line[at + 1]
        if a == 38 && (b == 38 || b == 62) {
            return 2
        }
        if a == 124 && (b == 124 || b == 38) {
            return 2
        }
        if a == 62 && (b == 62 || b == 38 || b == 124) {
            return 2
        }
        if a == 60 && (b == 60 || b == 38) {
            return 2
        }
        if a == 59 && (b == 59 || b == 38) {
            return 2
        }
        if (a == 61 || a == 33) && b == 61 {
            return 2
        }
        if (a == 91 && b == 91) || (a == 93 && b == 93) {
            return 2
        }
    }
    0
}

fn sh_arithmetic_pair(line: Bytes, from: i64) -> bool {
    var first = scan_hspace(line, from)
    if first >= line.len() || !is_ident_start(line[first]) { return true }
    var end = scan_ident(line, first)
    var next = scan_hspace(line, end)
    if next >= line.len() { return true }
    if next > end && is_ident_cont(line[next]) { return false }
    if slice_starts_b(line, next, "<<") {
        var start = if slice_starts_b(line, next, "<<-") { next + 3 } else { next + 2 }
        var word = scan_hspace(line, start)
        if word < line.len() && (line[word] == 39 || line[word] == 34 || line[word] == 92) { return false }
    }
    true
}

fn lex_shell_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) {
    var n: i64 = line.len()
    if state[0] == KNormal && state[2] == 1 {
        state[2] = 0
        state[0] = KHeredoc
    }
    if state[0] == KHeredoc {
        var start: i64 = if (state[3] & 1) != 0 { script_skip_tabs(line, 0) } else { 0 }
        if sh_heredoc_matches(line, start, state) {
            if start > 0 {
                emit_span(mut spans, start, KPlain, emit)
            }
            emit_span(mut spans, n, KTag, emit)
            state[0] = KNormal
            state[3] = 0
            state[4] = 0
            state[9] = 0
        } else {
            emit_span(mut spans, n, KStringLit, emit)
        }
        return
    }
    var i: i64 = 0
    var cmd: bool = true
    if (state[0] == KShellDouble || state[0] == KShellSingle || state[0] == KShellAnsi) {
        i = sh_quote_scan(line, 0, mut state, mut spans, emit)
        cmd = false
    }
    while i < n {
        var b: i64 = line[i]
        if b == 32 || b == 9 {
            var e: i64 = scan_hspace(line, i)
            emit_span(mut spans, e, KPlain, emit)
            i = e
            continue
        }
        if b == 35 {
            if i == 0 || is_space(line[i - 1]) || line[i - 1] == 59 || line[i - 1] == 38 || line[i - 1] == 124 || line[i - 1] == 40 {
                var shebang = i == 0 && n > 1 && line[1] == 33
                emit_span(mut spans, n, if shebang { KAttribute } else { KComment }, emit)
                return
            }
            emit_span(mut spans, i + 1, KPlain, emit)
            i += 1
            continue
        }
        var prefixed = b == 36 && i + 1 < n && (line[i + 1] == 34 || line[i + 1] == 39)
        if b == 34 || b == 39 || prefixed {
            if prefixed { i += 1 }
            state[0] = if line[i] == 34 { KShellDouble } else if prefixed { KShellAnsi } else { KShellSingle }
            i = sh_quote_scan(line, i + 1, mut state, mut spans, emit)
            cmd = false
            continue
        }
        if b == 96 {
            i = lex_quoted_string(line, i, 96, mut spans, emit)
            cmd = false
            continue
        }
        if b == 92 {
            i = if i + 1 < n { i + 2 } else { n }
            emit_span(mut spans, i, KEscape, emit)
            continue
        }
        var substitution = b == 36 && i + 1 < n && line[i + 1] == 40
        if substitution || b == 40 {
            var paren = if substitution { i + 1 } else { i }
            var pair = paren + 1 < n && line[paren + 1] == 40
            var outer_math = !substitution && (state[10] & 1) != 0
            state[10] = state[10] << 1
            state[11] = state[11] << 1
            if outer_math { state[10] = state[10] | 1 }
            if state[0] == KShellDouble {
                state[11] = state[11] | 1
                state[0] = KNormal
            }
            i = paren + 1
            if pair {
                state[10] = state[10] << 1
                state[11] = state[11] << 1
                i += 1
                if substitution || outer_math || sh_arithmetic_pair(line, i) { state[10] = state[10] | 1 }
            }
            emit_span(mut spans, i, KPunctuation, emit)
            cmd = (state[10] & 1) == 0
            continue
        }
        if b == 41 {
            var resume_double = (state[11] & 1) != 0
            state[10] = state[10] >> 1
            state[11] = state[11] >> 1
            i += 1
            emit_span(mut spans, i, KPunctuation, emit)
            if resume_double {
                state[0] = KShellDouble
                i = sh_quote_scan(line, i, mut state, mut spans, emit)
            }
            cmd = false
            continue
        }
        if b == 36 {
            var e: i64 = sh_var_end(line, i)
            emit_span(mut spans, e, if e > i + 1 { KVariable } else { KPlain }, emit)
            i = e
            cmd = false
            continue
        }
        if (state[10] & 1) == 0 && b == 60 && i + 1 < n && line[i + 1] == 60 && (i + 2 >= n || line[i + 2] != 60) {
            var e: i64 = sh_heredoc_open(line, i, mut state)
            emit_span(mut spans, e, KOperator, emit)
            i = e
            cmd = false
            continue
        }
        if is_ident_start(b) {
            var e: i64 = scan_ident(line, i)
            var tag: i64 = sh_ident_tag(line, i, e)
            if tag != 0 {
                emit_span(mut spans, e, if tag == 75 { KKeyword } else { KControl }, emit)
                cmd = tag == 79
                i = e
                continue
            }
            if e < n && line[e] == 61 && (e + 1 >= n || (line[e + 1] != 61 && line[e + 1] != 126)) {
                emit_span(mut spans, e, KVariable, emit)
                emit_span(mut spans, e + 1, KOperator, emit)
                i = e + 1
                cmd = false
                continue
            }
            emit_span(mut spans, e, if cmd { KFunction } else { KPlain }, emit)
            i = e
            cmd = false
            continue
        }
        if is_digit(b) {
            var e: i64 = scan_number(line, i)
            emit_span(mut spans, e, KNumber, emit)
            i = e
            cmd = false
            continue
        }
        if b >= 0x80 {
            emit_span(mut spans, i + 1, KPlain, emit)
            i += 1
            continue
        }
        var oplen: i64 = sh_operator_len(line, i)
        if oplen > 1 {
            emit_span(mut spans, i + oplen, KOperator, emit)
            if b == 59 || b == 124 || b == 38 {
                cmd = true
            }
            i += oplen
            continue
        }
        if b == 123 || b == 125 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            if b == 123 { cmd = true }
            i += 1
            continue
        }
        if b == 59 || b == 124 || b == 38 {
            emit_span(mut spans, i + 1, KOperator, emit)
            cmd = true
            i += 1
            continue
        }
        emit_span(mut spans, i + 1, KOperator, emit)
        i += 1
    }
    emit_span(mut spans, n, KPlain, emit)
}

// lex/script/sql.blood

fn sql_block_close(line: Bytes, from: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = from
    while i + 1 < n {
        var hit: i64 = find_byte(line, i, n, 42)
        if hit + 1 >= n {
            return n
        }
        if line[hit + 1] == 47 {
            return hit
        }
        i = hit + 1
    }
    n
}

fn sql_tag_at(line: Bytes, at: i64,mut hash: i64,mut size: i64) -> i64 {
    var n: i64 = line.len()
    var j: i64 = at + 1
    while j < n && is_ident_cont(line[j]) {
        j += 1
    }
    if j >= n || line[j] != 36 {
        return at
    }
    hash=fnv1a_32(line,at+1,j)
    size=script_delimiter_len(j-at-1)
    j+1
}

fn sql_squote_scan(line: Bytes, at: i64, escapes: bool, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = if escapes {
            find_byte2(line, i, n, 39, 92)
        } else {
            find_byte(line, i, n, 39)
        }
        if hit >= n {
            emit_span(mut spans, n, KStringLit, emit)
            return n
        }
        if line[hit] == 92 {
            emit_span(mut spans, hit, KStringLit, emit)
            var esc_end: i64 = if hit + 1 < n { hit + 2 } else { n }
            emit_span(mut spans, esc_end, KEscape, emit)
            i = esc_end
            continue
        }
        if hit + 1 < n && line[hit + 1] == 39 {
            emit_span(mut spans, hit + 2, KStringLit, emit)
            i = hit + 2
            continue
        }
        emit_span(mut spans, hit + 1, KStringLit, emit)
        state[0] = KNormal
        state[3] = 0
        return hit + 1
    }
    emit_span(mut spans, n, KStringLit, emit)
    n
}

fn sql_dollar_scan(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte(line, i, n, 36)
        if hit >= n {
            emit_span(mut spans, n, KStringLit, emit)
            return n
        }
        var tag_hash=0; var tag_len=0
        var tag_end=sql_tag_at(line,hit,mut tag_hash,mut tag_len)
        if tag_end > hit && tag_hash == state[9] && tag_len == state[3] {
            emit_span(mut spans, tag_end, KStringLit, emit)
            reset(mut state)
            return tag_end
        }
        i = hit + 1
    }
    emit_span(mut spans, n, KStringLit, emit)
    n
}

fn sql_ident_end(line: Bytes, at: i64) -> i64 {
    var q = line[at]
    var i = at + 1
    while i < line.len() {
        var hit = find_byte(line, i, line.len(), q)
        if hit >= line.len() { return line.len() }
        if hit + 1 == line.len() || line[hit + 1] != q { return hit + 1 }
        i = hit + 2
    }
    line.len()
}

fn sql_ident_kind(line: Bytes, from: i64, to: i64) -> i64 {
    var slen: i64 = to - from
    if slen < 2 || slen > 11 || from > line.len() || slen > line.len() - from { return KPlain }
    var buf=Bytes.zeroed(16)
    kw_to_upper16(line, from, slen, mut buf)
    var tag: i64 = match slen {
        2 => kw_tag_n(buf, 0, 2, "ASKBYKINKISKONKORK"),
        3 => kw_tag_n(buf, 0, 3, "ALLKANDKASCKAVGFENDKINTTKEYKMAXFMINFNOTKNOWFSETKSUMF"),
        4 => kw_tag_n(buf, 0, 4, "BLOBTCASEKCASTFCHARTDATETDESCKDROPKELSEKFROMKFULLKINTOKJOINKJSONTLASTKLEFTKLIKEKNULLVTEXTTTHENKTIMETTRUEVUUIDTVIEWKWHENKWITHK"),
        5 => kw_tag_n(buf, 0, 5, "ALTERKBEGINKBYTEATCHECKKCOUNTFCROSSKFALSEVFIRSTKFLOATTGROUPKILIKEKINDEXKINNERKJSONBTLIMITKLOWERFNULLSKORDERKOUTERKRIGHTKTABLEKUNIONKUPPERFWHEREK"),
        6 => kw_tag_n(buf, 0, 6, "BIGINTTCOMMITKCONCATFCREATEKDELETEKDOUBLETEXISTSKHAVINGKINSERTKOFFSETKSCHEMAKSELECTKSERIALTUNIQUEKUPDATEKVALUESK"),
        7 => kw_tag_n(buf, 0, 7, "BETWEENKBOOLEANTDECIMALTDEFAULTKFOREIGNKINTEGERTNUMERICTPRIMARYKVARCHART"),
        8 => kw_tag_n(buf, 0, 8, "COALESCEFDATABASEKDISTINCTKROLLBACKKSMALLINTT"),
        9 => kw_tag_n(buf, 0, 9, "RECURSIVEKRETURNINGKSUBSTRINGFTIMESTAMPT"),
        10 => kw_tag_n(buf, 0, 10, "CONSTRAINTKREFERENCESK"),
        11 => if slice_eq_b(buf, 0, 11, "TRANSACTION") { 75 } else { 0 },
        _ => 0,
    }
    kw_tag_kind(tag)
}

fn sql_operator_len(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    if at + 3 <= n && line[at] == 45 && line[at + 1] == 62 && line[at + 2] == 62 {
        return 3
    }
    if at + 2 <= n {
        var a: i64 = line[at]
        var b: i64 = line[at + 1]
        if a == 60 && (b == 62 || b == 61 || b == 60) {
            return 2
        }
        if a == 62 && (b == 61 || b == 62) {
            return 2
        }
        if a == 33 && b == 61 {
            return 2
        }
        if a == 124 && b == 124 {
            return 2
        }
        if a == 58 && b == 58 {
            return 2
        }
        if a == 45 && b == 62 {
            return 2
        }
        if a == 35 && b == 62 {
            return 2
        }
    }
    0
}

fn lex_sql_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) {
    var n: i64 = line.len()
    if n == 0 {
        return
    }
    var i: i64 = 0
    if state[0] == KBlockComment {
        var hit: i64 = sql_block_close(line, 0)
        if hit >= n {
            emit_span(mut spans, n, KComment, emit)
            return
        }
        emit_span(mut spans, hit + 2, KComment, emit)
        state[0] = KNormal
        i = hit + 2
    } else if state[0] == KSqlSingle {
        var after: i64 = sql_squote_scan(line, 0, state[3] == 1, mut state, mut spans, emit)
        if state[0] == KSqlSingle {
            return
        }
        i = after
    } else if state[0] == KSqlDollar {
        var after: i64 = sql_dollar_scan(line, 0, mut state, mut spans, emit)
        if state[0] == KSqlDollar {
            return
        }
        i = after
    }
    while i < n {
        var b: i64 = line[i]
        if b == 32 || b == 9 {
            var e: i64 = scan_hspace(line, i)
            emit_span(mut spans, e, KPlain, emit)
            i = e
            continue
        }
        if b == 45 && i + 1 < n && line[i + 1] == 45 {
            emit_span(mut spans, n, KComment, emit)
            return
        }
        if b == 47 && i + 1 < n && line[i + 1] == 42 {
            var hit: i64 = sql_block_close(line, i + 2)
            if hit >= n {
                emit_span(mut spans, n, KComment, emit)
                state[0] = KBlockComment
                return
            }
            emit_span(mut spans, hit + 2, KComment, emit)
            i = hit + 2
            continue
        }
        if (b == 69 || b == 101) && i + 1 < n && line[i + 1] == 39 {
            emit_span(mut spans, i + 2, KStringLit, emit)
            state[0] = KSqlSingle
            state[3] = 1
            var e: i64 = sql_squote_scan(line, i + 2, true, mut state, mut spans, emit)
            if state[0] == KSqlSingle {
                return
            }
            i = e
            continue
        }
        if b == 39 {
            emit_span(mut spans, i + 1, KStringLit, emit)
            state[0] = KSqlSingle
            state[3] = 0
            var e: i64 = sql_squote_scan(line, i + 1, false, mut state, mut spans, emit)
            if state[0] == KSqlSingle {
                return
            }
            i = e
            continue
        }
        if b == 34 || b == 96 {
            i = sql_ident_end(line, i)
            emit_span(mut spans, i, if b == 96 { KTag } else { KStringLit }, emit)
            continue
        }
        if b == 36 {
            var h=0; var l=0
            var e=sql_tag_at(line,i,mut h,mut l)
            if e > i {
                emit_span(mut spans, e, KStringLit, emit)
                state[0] = KSqlDollar
                state[9] = h
                state[3] = l
                var after: i64 = sql_dollar_scan(line, e, mut state, mut spans, emit)
                if state[0] == KSqlDollar {
                    return
                }
                i = after
                continue
            }
            emit_span(mut spans, i + 1, KVariable, emit)
            i += 1
            continue
        }
        if b == 58 && i + 1 < n && is_ident_start(line[i + 1]) {
            var e: i64 = scan_ident(line, i + 1)
            emit_span(mut spans, e, KVariable, emit)
            i = e
            continue
        }
        if b == 63 {
            emit_span(mut spans, i + 1, KVariable, emit)
            i += 1
            continue
        }
        if is_ident_start(b) {
            var e: i64 = scan_ident(line, i)
            if emit {
                var k = sql_ident_kind(line, i, e)
                if k == KPlain {
                    var p = scan_hspace(line, e)
                    if p < n && line[p] == 40 { k = KFunction }
                }
                push_span(mut spans, e, k)
            }
            i = e
            continue
        }
        if is_digit(b) || (b == 46 && i + 1 < n && is_digit(line[i + 1])) {
            var e: i64 = scan_number(line, i)
            emit_span(mut spans, e, KNumber, emit)
            i = e
            continue
        }
        if b >= 0x80 {
            emit_span(mut spans, i + 1, KPlain, emit)
            i += 1
            continue
        }
        var oplen: i64 = sql_operator_len(line, i)
        if oplen > 1 {
            emit_span(mut spans, i + oplen, KOperator, emit)
            i += oplen
            continue
        }
        if b == 40 || b == 41 || b == 44 || b == 59 || b == 46 || b == 91 || b == 93 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i += 1
            continue
        }
        emit_span(mut spans, i + 1, KOperator, emit)
        i += 1
    }
    emit_span(mut spans, n, KPlain, emit)
}

// lex/script.blood

fn script_skip_tabs(line: Bytes, from: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = from
    while i < n && line[i] == 9 {
        i += 1
    }
    i
}

fn script_trailing_escape(line: Bytes) -> bool {
    var n: i64 = line.len()
    var i: i64 = n
    while i > 0 && line[i - 1] == 92 {
        i -= 1
    }
    (n - i) % 2 == 1
}

fn mk_var_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at + 1
    if i >= n {
        return n
    }
    var b: i64 = line[i]
    if b == 40 || b == 123 {
        var close: i64 = if b == 40 { 41 } else { 125 }
        var depth: i64 = 1
        var j: i64 = i + 1
        while j < n && depth > 0 {
            var c: i64 = line[j]
            if c == b {
                depth += 1
            } else if c == close {
                depth -= 1
            }
            j += 1
        }
        return j
    }
    i + 1
}

fn mk_word_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var b: i64 = line[i]
        if is_ident_cont(b) || b == 46 || b == 45 || b == 37 || b == 47 || b == 42 {
            i += 1
        } else {
            break
        }
    }
    i
}

fn mk_name_end(line: Bytes, at: i64) -> i64 {
    if at < line.len() && line[at] == 36 {
        var e: i64 = mk_var_end(line, at)
        return mk_word_end(line, e)
    }
    mk_word_end(line, at)
}

fn mk_tail_mode(line: Bytes, continuation: i64) -> i64 {
    if script_trailing_escape(line) { continuation } else { KNormal }
}

fn mk_head_mode(line: Bytes, start: i64, end: i64) -> i64 {
    if slice_eq_b(line, start, end, "define") { KMakeDefine } else { mk_tail_mode(line, KMakeContinuation) }
}

fn mk_find_colon(line: Bytes, from: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = from
    while i < n {
        var b: i64 = line[i]
        if b == 36 {
            i = mk_var_end(line, i)
            continue
        }
        if b == 34 || b == 39 {
            var close: i64 = find_byte(line, i + 1, n, b)
            if close >= n {
                return n
            }
            i = close + 1
            continue
        }
        if b == 58 {
            if i + 1 < n && line[i + 1] == 61 {
                return n
            }
            return i
        }
        if b == 61 || b == 35 {
            return n
        }
        i += 1
    }
    n
}

fn mk_assign_op_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    if at >= n {
        return 0
    }
    var b: i64 = line[at]
    if b == 61 {
        if at + 1 < n && line[at + 1] == 61 {
            return 0
        }
        return at + 1
    }
    if b == 63 || b == 43 || b == 33 {
        if at + 1 < n && line[at + 1] == 61 {
            return at + 2
        }
        return 0
    }
    if b == 58 {
        if at + 1 < n && line[at + 1] == 61 {
            return at + 2
        }
        if at + 2 < n && line[at + 1] == 58 && line[at + 2] == 61 {
            return at + 3
        }
        return 0
    }
    0
}

fn mk_directive_kind(line: Bytes, from: i64, to: i64) -> i64 {
    if from >= to { return KPlain }
    var tag: i64 = match to - from {
        4 => kw_tag_n(line, from, 4, "elseCifeqC"),
        5 => kw_tag_n(line, from, 5, "endefKendifCifdefCifneqCvpathK"),
        6 => kw_tag_n(line, from, 6, ".PHONYK.POSIXKdefineKexportKifndefC"),
        7 => kw_tag_n(line, from, 7, ".IGNOREK.SILENTKincludeK"),
        8 => kw_tag_n(line, from, 8, "-includeK.DEFAULTKoverrideKsincludeKundefineKunexportK"),
        9 => kw_tag_n(line, from, 9, ".ONESHELLK.PRECIOUSK.SUFFIXESK"),
        10 => if slice_eq_b(line, from, to, ".SECONDARY") { 75 } else { 0 },
        12 => if slice_eq_b(line, from, to, ".NOTPARALLEL") { 75 } else { 0 },
        13 => if slice_eq_b(line, from, to, ".INTERMEDIATE") { 75 } else { 0 },
        16 => kw_tag_n(line, from, 16, ".DELETE_ON_ERRORK.SECONDEXPANSIONK"),
        21 => if slice_eq_b(line, from, to, ".EXPORT_ALL_VARIABLES") { 75 } else { 0 },
        _ => 0,
    }
    kw_tag_kind(tag)
}

fn mk_scan_range(line: Bytes, from: i64, to: i64, mode: i64, mut spans: Vec[i64]) {
    var i: i64 = from
    var cmd: bool = mode != 0
    while i < to {
        var b: i64 = line[i]
        if b == 32 || b == 9 {
            var e: i64 = scan_hspace(line, i)
            push_span(mut spans, e, KPlain)
            i = e
            continue
        }
        if mode != 1 && b == 35 {
            push_span(mut spans, to, KComment)
            return
        }
        if b == 36 {
            var e: i64 = mk_var_end(line, i)
            push_span(mut spans, e, KVariable)
            i = e
            if mode == 2 { cmd = false }
            continue
        }
        if mode != 1 && (b == 34 || b == 39) {
            i = lex_quoted_string(line, i, b, mut spans, true)
            if mode == 2 { cmd = false }
            continue
        }
        if mode == 2 && cmd && (b == 64 || b == 45 || b == 43) {
            push_span(mut spans, i + 1, KOperator)
            i += 1
            continue
        }
        if mode == 0 && is_digit(b) {
            var e: i64 = scan_number(line, i)
            push_span(mut spans, e, KNumber)
            i = e
            continue
        }
        if mode == 0 && is_ident_cont(b) {
            var e: i64 = scan_ident(line, i)
            push_span(mut spans, e, KPlain)
            i = e
            continue
        }
        if mode != 0 && (is_ident_cont(b) || b == 46 || b == 45 || b == 47 || (mode == 1 && (b == 37 || b == 42)) || (mode == 2 && (b == 61 || b == 58))) {
            var e: i64 = mk_word_end(line, i)
            if e == i {
                push_span(mut spans, i + 1, KPlain)
                i += 1
                continue
            }
            push_span(mut spans, e, if cmd { KFunction } else { KPlain })
            i = e
            if mode == 2 { cmd = false }
            continue
        }
        if mode != 1 && (b == 40 || b == 41 || b == 44 || b == 59 || b == 124 || b == 38 || b == 60 || b == 62 || (mode == 0 && (b == 61 || b == 58 || b == 92 || b == 37))) {
            push_span(mut spans, i + 1, KOperator)
            i += 1
            continue
        }
        push_span(mut spans, i + 1, KPlain)
        i += 1
    }
}

fn mk_scan_tail(line: Bytes, from: i64, mut spans: Vec[i64]) -> i64 {
    var n: i64 = line.len()
    mk_scan_range(line, from, n, 0, mut spans)
    n
}

fn mk_targets(line: Bytes, from: i64, to: i64, mut spans: Vec[i64]) {
    mk_scan_range(line, from, to, 1, mut spans)
}

fn mk_recipe(line: Bytes, from: i64, mut spans: Vec[i64]) {
    mk_scan_range(line, from, line.len(), 2, mut spans)
}

fn mk_define_body(line: Bytes, from: i64, mut spans: Vec[i64]) {
    var n: i64 = line.len()
    var i: i64 = from
    var run: i64 = from
    while i < n {
        if line[i] == 36 {
            var e: i64 = mk_var_end(line, i)
            if i > run {
                push_span(mut spans, i, KStringLit)
            }
            push_span(mut spans, e, KVariable)
            i = e
            run = e
            continue
        }
        i += 1
    }
    push_span(mut spans, n, KStringLit)
}

fn mk_assignment_at(line: Bytes, from: i64, mut spans: Vec[i64]) -> i64 {
    var p: i64 = scan_hspace(line, from)
    var ne: i64 = mk_name_end(line, p)
    if ne == p {
        return 0
    }
    var q: i64 = scan_hspace(line, ne)
    var op_end: i64 = mk_assign_op_end(line, q)
    if op_end == 0 {
        return 0
    }
    if p > from {
        push_span(mut spans, p, KPlain)
    }
    push_span(mut spans, ne, KVariable)
    push_span(mut spans, op_end, KOperator)
    op_end
}

fn lex_makefile_line(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) {
    var n: i64 = line.len()
    if n == 0 {
        if (state[0] == KMakeContinuation || state[0] == KMakeRecipeContinuation) { reset(mut state) }
        return
    }
    if state[0] == KMakeDefine {
        var s: i64 = scan_hspace(line, 0)
        var e: i64 = scan_ident(line, s)
        var closing = slice_eq_b(line, s, e, "endef")
        if closing { reset(mut state) }
        if !emit { return }
        if closing {
            push_span(mut spans, s, KPlain)
            push_span(mut spans, e, KControl)
            push_span(mut spans, n, KPlain)
        } else {
            mk_define_body(line, 0, mut spans)
        }
        return
    }
    if state[0] == KMakeContinuation {
        state[0] = mk_tail_mode(line, KMakeContinuation)
        if !emit { return }
        mk_scan_tail(line, 0, mut spans)
        push_span(mut spans, n, KPlain)
        return
    }
    if line[0] == 9 || state[0] == KMakeRecipeContinuation {
        state[0] = mk_tail_mode(line, KMakeRecipeContinuation)
        if !emit { return }
        var start: i64 = if line[0] == 9 { 1 } else { 0 }
        push_span(mut spans, start, KPlain)
        mk_recipe(line, start, mut spans)
        push_span(mut spans, n, KPlain)
        return
    }
    var s: i64 = scan_hspace(line, 0)
    if s >= n || line[s] == 35 {
        if !emit { return }
        push_span(mut spans, s, KPlain)
        push_span(mut spans, n, KComment)
        return
    }
    var wend: i64 = mk_name_end(line, s)
    state[0] = mk_head_mode(line, s, wend)
    if !emit { return }
    push_span(mut spans, s, KPlain)
    var kind: i64 = mk_directive_kind(line, s, wend)
    if kind != KPlain {
        push_span(mut spans, wend, kind)
        if state[0] == KMakeDefine || slice_eq_b(line, s, wend, "undefine") {
            var p: i64 = scan_hspace(line, wend)
            var ne: i64 = mk_word_end(line, p)
            if ne > p {
                push_span(mut spans, ne, KVariable)
            }
            mk_scan_tail(line, ne, mut spans)
            push_span(mut spans, n, KPlain)
            return
        }
        var aend: i64 = mk_assignment_at(line, wend, mut spans)
        if aend > 0 {
            mk_scan_tail(line, aend, mut spans)
        } else {
            mk_scan_tail(line, wend, mut spans)
        }
        push_span(mut spans, n, KPlain)
        return
    }
    var aend: i64 = mk_assignment_at(line, s, mut spans)
    if aend > 0 {
        mk_scan_tail(line, aend, mut spans)
        push_span(mut spans, n, KPlain)
        return
    }
    var cp: i64 = mk_find_colon(line, s)
    if cp < n {
        mk_targets(line, s, cp, mut spans)
        var op_end: i64 = if cp + 1 < n && line[cp + 1] == 58 { cp + 2 } else { cp + 1 }
        push_span(mut spans, op_end, KOperator)
        mk_scan_tail(line, op_end, mut spans)
        push_span(mut spans, n, KPlain)
        return
    }
    mk_scan_tail(line, s, mut spans)
    push_span(mut spans, n, KPlain)
}

// lex/web/js.blood

fn webjs_keyword_kind(line: Bytes, from: i64, to: i64, dialect: i64, mut position: i64) -> i64 {
    if from >= line.len() { return KPlain }
    var ts: bool = dialect == KTypeScript
    var b0: i64 = line[from]
    var tag: i64 = match to - from {
        2 => if kw_has_b0(0x0000410900000000, b0) { kw_tag_n(line, from, 2, "asqdoSifDinEisqofE") } else { 0 },
        3 => if kw_has_b0(0x0028282100043000, b0) { kw_tag_n(line, from, 3, "MapTNaNVSetTanytforDletKnewktryCvarK") } else { 0 },
        4 => if kw_has_b0(0x0068203400000000, b0) { kw_tag_n(line, from, 4, "caseEelseSenumqfromKnullVthisVtrueVtypeqvoidWwithD") } else { 0 },
        5 => if kw_has_b0(0x014C252700000001, b0) { kw_tag_n(line, from, 5, "ArrayTasyncKawaitkbreakCcatchDclassKconstKfalseVinferqkeyofqnevertsuperVthrowEwhileDyieldE") } else { 0 },
        6 => if kw_has_b0(0x000EF11A00020000, b0) { kw_tag_n(line, from, 6, "RecordTbiginttdeletekexportKimportKmoduleqnumbertobjecttpublicqreturnEstaticKstringtswitchDsymbolttypeofk") } else { 0 },
        7 => if kw_has_b0(0x0010803A00008000, b0) { kw_tag_n(line, from, 7, "PromiseTbooleantdeclareqdefaultKextendsKfinallyCprivatequnknownt") } else { 0 },
        8 => if kw_has_b0(0x0002402500000100, b0) { kw_tag_n(line, from, 8, "InfinityVabstractqcontinueCfunctionKoverrideqreadonlyq") } else { 0 },
        9 => kw_tag_n(line, from, 9, "interfaceqnamespaceqprotectedqsatisfiesqundefinedV"),
        10 => kw_tag_n(line, from, 10, "implementsqinstanceofk"),
        _ => 0,
    }
    match tag {
        75 => KKeyword,
        107 => { position = KExpectValue; KKeyword },
        67 => KControl,
        69 => { position = KExpectValue; KControl },
        68 => { position = KCondition; KControl },
        83 => { position = KStatement; KControl },
        84 => KTypeName,
        86 => KConstant,
        87 => { position = KExpectValue; if ts { KTypeName } else { KKeyword } },
        113 => if ts { KKeyword } else { KPlain },
        116 => if ts { KTypeName } else { KPlain },
        _ => KPlain,
    }
}

fn webjs_ident_kind(line: Bytes, from: i64, to: i64, dialect: i64, mut position: i64) -> i64 {
    var after_dot = position == KProperty
    position = KAfterValue
    if after_dot {
        var after: i64 = scan_hspace(line, to)
        if after < line.len() && line[after] == 40 { return KFunction }
        return KProperty
    }
    var slen: i64 = to - from
    if slen >= 2 && slen <= 10 {
        var kw: i64 = webjs_keyword_kind(line, from, to, dialect, mut position)
        if !(kw == KPlain) { return kw }
    }
    classify_ident_fallback(line, from, to)
}

fn webjs_operator_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var c: i64 = line[at]
    if at + 1 >= n { return at + 1 }
    var d: i64 = line[at + 1]
    if c == 61 && d == 62 { return at + 2 }
    var arith: bool = c == 61 || c == 43 || c == 45 || c == 42 || c == 47 || c == 37
    var bits: bool = c == 33 || c == 60 || c == 62 || c == 38 || c == 124 || c == 94
    if (arith || bits) && d == 61 {
        if at + 2 < n && line[at + 2] == 61 { return at + 3 }
        return at + 2
    }
    if (c == 38 && d == 38) || (c == 124 && d == 124) || (c == 63 && d == 63) { return at + 2 }
    if c == 63 && d == 46 { return at + 2 }
    if c == 42 && d == 42 { return at + 2 }
    if (c == 60 && d == 60) || (c == 62 && d == 62) {
        if at + 2 < n && line[at + 2] == 61 { return at + 3 }
        return at + 2
    }
    at + 1
}

fn webjs_jsx_at(line: Bytes, i: i64, position: i64, dialect: i64) -> bool {
    var n = line.len()
    if i + 1 >= n { return false }
    var a = line[i + 1]
    if a == 47 { return i + 2 < n && (line[i + 2] == 62 || is_ident_start(line[i + 2])) }
    var line_start = scan_hspace(line, 0) == i
    if !line_start && !((position == KExpectValue || position == KStatement || position == KAfterTag)) { return false }
    if a == 62 { return true }
    if !is_ident_start(a) { return false }
    if dialect == KJavaScript { return true }
    var end = scan_ident(line, i + 1)
    var next = scan_hspace(line, end)
    if next >= n { return true }
    if line[next] == 44 || slice_eq_b(line, next, scan_ident(line, next), "extends") { return false }
    if line[next] == 62 && a >= 65 && a <= 90 {
        var after = scan_hspace(line, next + 1)
        if after < n && line[after] == 40 { return false }
    }
    true
}

fn webjs_jsx_expr(line: Bytes, at: i64, mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at + 1
    var level: i64 = 1
    var in_template: bool = false
    var saved: Vec[i64] = Vec.new()
    while i < n {
        if in_template {
            var hit: i64 = find_byte3(line, i, n, WEB_TICK, WEB_BSLASH, WEB_DOLLAR)
            if hit >= n {
                emit_span(mut spans, n, KStringLit, emit)
                return n
            }
            var b: i64 = line[hit]
            if b == WEB_TICK {
                emit_span(mut spans, hit + 1, KStringLit, emit)
                i = hit + 1
                in_template = false
                if saved.len()==0 { return i }; level=saved.pop()
                continue
            }
            if b == WEB_BSLASH {
                emit_span(mut spans, hit, KStringLit, emit)
                var esc_end: i64 = if hit + 1 < n { hit + 2 } else { n }
                emit_span(mut spans, esc_end, KEscape, emit)
                i = esc_end
                continue
            }
            if hit + 1 < n && line[hit + 1] == 123 {
                emit_span(mut spans, hit, KStringLit, emit)
                emit_span(mut spans, hit + 2, KPunctuation, emit)
                i = hit + 2
                level = 1
                in_template = false
                continue
            }
            emit_span(mut spans, hit + 1, KStringLit, emit)
            i = hit + 1
            continue
        }
        var c: i64 = line[i]
        if c == 32 || c == 9 || c == 13 {
            var ws: i64 = web_space_end(line, i)
            emit_span(mut spans, ws, KPlain, emit)
            i = ws
            continue
        }
        if c == 123 {
            level += 1
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i += 1
            continue
        }
        if c == 125 {
            level -= 1
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i += 1
            if level == 0 {
                if saved.len() == 0 { return i }
                in_template = true
            }
            continue
        }
        if c == 34 || c == 39 {
            emit_span(mut spans, i + 1, KStringLit, emit)
            i = lex_quoted_string(line, i, c, mut spans, emit)
            continue
        }
        if c == WEB_TICK {
            emit_span(mut spans, i + 1, KStringLit, emit)
            saved.push(level)
            i += 1
            in_template = true
            continue
        }
        if is_ident_start(c) {
            var end: i64 = scan_ident(line, i)
            emit_span(mut spans, end, KProperty, emit)
            i = end
            continue
        }
        if is_digit(c) {
            var end: i64 = scan_number(line, i)
            emit_span(mut spans, end, KNumber, emit)
            i = end
            continue
        }
        emit_span(mut spans, i + 1, KPunctuation, emit)
        i += 1
    }
    n
}

fn webjs_regex_end_budgeted(line: Bytes, at: i64, mut fail_budget: i64) -> i64 {
    var n = line.len()
    if fail_budget == 0 || at >= n || n - at <= 1 { return -1 }
    var from = at + 1
    var limit = if fail_budget < n - from { from + fail_budget } else { n }
    var i = from
    var in_class = false
    while i < limit {
        var b = line[i]
        i += 1
        if b == WEB_BSLASH {
            if i >= limit { break }
            i += 1
        } else if b == 91 {
            in_class = true
        } else if b == 93 {
            in_class = false
        } else if b == 47 && !in_class {
            while i < n && is_alpha(line[i]) { i += 1 }
            return i
        }
    }
    var spent = i - from
    fail_budget = if spent >= fail_budget { 0 } else { fail_budget - spent }
    -1
}

fn webjs_code(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], dialect: i64, mut position: i64, mut regex_budget: i64, emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var c: i64 = line[i]
        if c == 32 || c == 9 || c == 13 {
            var ws: i64 = web_space_end(line, i)
            emit_span(mut spans, ws, KPlain, emit)
            i = ws
            continue
        }
        if c == 47 && i + 1 < n {
            var d: i64 = line[i + 1]
            if d == 47 {
                emit_span(mut spans, n, KComment, emit)
                return n
            }
            if d == 42 {
                emit_span(mut spans, i, KPlain, emit)
                state[1] = state[0]
                state[0] = KBlockComment
                return web_comment_star(line, i + 2, mut state, mut spans, emit)
            }
            if (position == KExpectValue || position == KStatement) && (i == 0 || line[i - 1] != 60) {
                var end=webjs_regex_end_budgeted(line,i,mut regex_budget)
                if end>=0 {
                    emit_span(mut spans, end, KStringLit, emit)
                    position = KAfterValue
                    i = end
                    continue
                }
            }
        }
        if c == WEB_TICK {
            if state[0] == KInterpolation {
                if state[12] < WEB_NEST_MAX {
                    state[9] = web_nest_pack(state[9], state[12], state[2])
                    state[12] += 1
                } else {
                    emit_span(mut spans, i + 1, KStringLit, emit)
                    i = lex_quoted_string(line, i, WEB_TICK, mut spans, emit)
                    position = KAfterValue
                    continue
                }
            }
            emit_span(mut spans, i + 1, KStringLit, emit)
            state[0] = KTemplate
            return i + 1
        }
        if c == 34 || c == 39 {
            emit_span(mut spans, i + 1, KStringLit, emit)
            i = lex_quoted_string(line, i, c, mut spans, emit)
            position = KAfterValue
            continue
        }
        if c == 125 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            if state[0] == KInterpolation {
                if state[2] > 0 && state[2] < WEB_BRACE_OVERFLOW { state[2] = state[2] - 1 }
                if state[2] == 0 {
                    state[0] = KTemplate
                    return i + 1
                }
            }
            position = if (state[8] & 1) != 0 { KStatement } else { KAfterValue }
            state[8] = state[8] >> 1
            i += 1
            continue
        }
        if c == 123 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            if state[0] == KInterpolation && state[2] < WEB_BRACE_OVERFLOW { state[2] = state[2] + 1 }
            var block = !((position == KExpectValue || position == KAfterTag))
            state[8] = state[8] << 1
            if block { state[8] = state[8] | 1 }
            position = if block { KStatement } else { KExpectValue }
            i += 1
            continue
        }
        if c == 60 && webjs_jsx_at(line, i, position, dialect) {
            var open = if line[i + 1] == 47 { i + 2 } else { i + 1 }
            emit_span(mut spans, open, KPunctuation, emit)
            var name_end: i64 = if open < n && is_ident_start(line[open]) { scan_ident(line, open) } else { open }
            if name_end > open { emit_span(mut spans, name_end, KTag, emit) }
            state[1] = state[0]
            state[0] = KJsxTag
            return name_end
        }
        if c == 64 && i + 1 < n && is_ident_start(line[i + 1]) {
            var end: i64 = scan_ident(line, i + 1)
            emit_span(mut spans, end, KAttribute, emit)
            i = end
            position = KAfterValue
            continue
        }
        if c == 35 && i + 1 < n && is_ident_start(line[i + 1]) {
            var end: i64 = scan_ident(line, i + 1)
            emit_span(mut spans, end, KProperty, emit)
            i = end
            position = KAfterValue
            continue
        }
        if is_ident_start(c) {
            var end: i64 = scan_ident(line, i)
            var kind = webjs_ident_kind(line, i, end, dialect, mut position)
            emit_span(mut spans, end, kind, emit)
            i = end
            continue
        }
        if is_digit(c) || (c == 46 && i + 1 < n && is_digit(line[i + 1])) {
            var end: i64 = scan_number(line, i)
            emit_span(mut spans, end, KNumber, emit)
            i = end
            position = KAfterValue
            continue
        }
        if c == 59 || c == 44 || c == 40 || c == 41 || c == 91 || c == 93 || c == 46 || c == 58 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            if c == 40 {
                state[7] = state[7] << 1
                if position == KCondition { state[7] = state[7] | 1 }
                position = KExpectValue
            } else if c == 41 {
                position = if (state[7] & 1) != 0 { KStatement } else { KAfterValue }
                state[7] = state[7] >> 1
            } else if c == 59 {
                position = KStatement
            } else {
                position = if c == 46 { KProperty } else if c == 93 { KAfterValue } else { KExpectValue }
            }
            i += 1
            continue
        }
        if (c == 43 || c == 45) && i + 1 < n && line[i + 1] == c {
            i += 2
        } else {
            var op_end = webjs_operator_end(line, i)
            position = if c == 63 && line[op_end - 1] == 46 {
                KProperty
            } else if c == WEB_DOLLAR || c >= 0x80 || (c == 33 && op_end == i + 1 && (dialect == KTypeScript) && ((position == KAfterValue || position == KAfterTag))) {
                KAfterValue
            } else {
                KExpectValue
            }
            i = op_end
        }
        emit_span(mut spans, i, KOperator, emit)
    }
    n
}

fn webjs_template(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], mut position: i64, emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte3(line, i, n, WEB_TICK, WEB_BSLASH, WEB_DOLLAR)
        if hit >= n {
            emit_span(mut spans, n, KStringLit, emit)
            return n
        }
        var b: i64 = line[hit]
        if b == WEB_TICK {
            position = KAfterValue
            emit_span(mut spans, hit + 1, KStringLit, emit)
            if state[12] > 0 {
                state[12] -= 1
                if state[12] < WEB_NEST_MAX {
                    state[2] = web_nest_unpack(state[9], state[12])
                } else {
                    state[2] = WEB_BRACE_OVERFLOW
                }
                state[0] = KInterpolation
            } else {
                state[0] = KNormal
                state[2] = 0
                state[9] = 0
            }
            return hit + 1
        }
        if b == WEB_BSLASH {
            emit_span(mut spans, hit, KStringLit, emit)
            var esc_end: i64 = if hit + 1 < n { hit + 2 } else { n }
            emit_span(mut spans, esc_end, KEscape, emit)
            i = esc_end
            continue
        }
        if hit + 1 < n && line[hit + 1] == 123 {
            emit_span(mut spans, hit, KStringLit, emit)
            emit_span(mut spans, hit + 2, KPunctuation, emit)
            state[0] = KInterpolation
            position = KExpectValue
            state[2] = 1
            return hit + 2
        }
        emit_span(mut spans, hit + 1, KStringLit, emit)
        i = hit + 1
    }
    emit_span(mut spans, n, KStringLit, emit)
    n
}

fn webjs_tag(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], mut position: i64, emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var c: i64 = line[i]
        if c == 32 || c == 9 || c == 13 {
            var ws: i64 = web_space_end(line, i)
            emit_span(mut spans, ws, KPlain, emit)
            i = ws
            continue
        }
        if c == 62 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            position = KAfterTag
            state[0] = state[1]
            state[1] = KNormal
            return i + 1
        }
        if c == 47 && i + 1 < n && line[i + 1] == 62 {
            emit_span(mut spans, i + 2, KPunctuation, emit)
            position = KAfterTag
            state[0] = state[1]
            state[1] = KNormal
            return i + 2
        }
        if c == 61 {
            emit_span(mut spans, i + 1, KOperator, emit)
            i += 1
            continue
        }
        if c == 34 || c == 39 {
            emit_span(mut spans, i + 1, KStringLit, emit)
            i = lex_quoted_string(line, i, c, mut spans, emit)
            continue
        }
        if c == 123 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i = webjs_jsx_expr(line, i, mut spans, emit)
            continue
        }
        if is_ident_start(c) {
            var end: i64 = scan_ident(line, i)
            emit_span(mut spans, end, KProperty, emit)
            i = end
            continue
        }
        if is_digit(c) {
            var end: i64 = scan_number(line, i)
            emit_span(mut spans, end, KNumber, emit)
            i = end
            continue
        }
        emit_span(mut spans, i + 1, KPunctuation, emit)
        i += 1
    }
    n
}

fn webjs_core(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], dialect: i64, emit: bool) {
    var n: i64 = line.len()
    var i: i64 = 0
    var position = state[6]
    var regex_budget: i64 = WEB_REGEX_PROBE_CAP
    while i < n {
        var mode: i64 = state[0]
        if mode == KBlockComment {
            i = web_comment_star(line, i, mut state, mut spans, emit)
        } else if mode == KTemplate {
            i = webjs_template(line, i, mut state, mut spans, mut position, emit)
        } else if mode == KJsxTag {
            i = webjs_tag(line, i, mut state, mut spans, mut position, emit)
        } else {
            i = webjs_code(line, i, mut state, mut spans, dialect, mut position, mut regex_budget, emit)
        }
    }
    state[6] = position
    emit_span(mut spans, n, KPlain, emit)
}

// lex/web/markup.blood

fn webmk_name_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n && (is_ident_cont(line[i]) || line[i] == 45 || line[i] == 58 || line[i] == 46) {
        i += 1
    }
    i
}

fn webmk_entity_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at + 1
    if i < n && line[i] == 35 {
        i += 1
        if i < n && (line[i] == 120 || line[i] == 88) { i += 1 }
        var start: i64 = i
        while i < n && is_hex(line[i]) {
            i += 1
        }
        if i == start { return at }
    } else {
        var start: i64 = i
        while i < n && (is_alpha(line[i]) || is_digit(line[i])) {
            i += 1
        }
        if i == start || i - start > 32 { return at }
    }
    if i < n && line[i] == 59 { i + 1 } else { at }
}

fn webmk_comment(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte(line, i, n, 45)
        if hit >= n {
            emit_span(mut spans, n, KComment, emit)
            return n
        }
        if hit + 2 < n && line[hit + 1] == 45 && line[hit + 2] == 62 {
            emit_span(mut spans, hit + 3, KComment, emit)
            state[0] = KNormal
            return hit + 3
        }
        i = hit + 1
    }
    emit_span(mut spans, n, KComment, emit)
    n
}

fn webmk_bogus_comment(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var hit: i64 = find_byte(line, at, n, 62)
    if hit >= n {
        emit_span(mut spans, n, KComment, emit)
        return n
    }
    emit_span(mut spans, hit + 1, KComment, emit)
    state[0] = KNormal
    hit + 1
}

fn webmk_cdata(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte(line, i, n, 93)
        if hit >= n {
            emit_span(mut spans, n, KPlain, emit)
            return n
        }
        if hit + 2 < n && line[hit + 1] == 93 && line[hit + 2] == 62 {
            emit_span(mut spans, hit, KPlain, emit)
            emit_span(mut spans, hit + 3, KPunctuation, emit)
            state[0] = KNormal
            return hit + 3
        }
        i = hit + 1
    }
    emit_span(mut spans, n, KPlain, emit)
    n
}

fn webmk_tag_name(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    if at >= n {
        state[0] = KMarkupTag
        return n
    }
    if !is_ident_start(line[at]) {
        emit_span(mut spans, at + 1, KPunctuation, emit)
        state[0] = KNormal
        return at + 1
    }
    var end: i64 = webmk_name_end(line, at)
    emit_span(mut spans, end, KTag, emit)
    state[0] = KMarkupTag
    end
}

fn webmk_attr_value(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var q: i64 = state[3]
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte2(line, i, n, q, 38)
        if hit >= n {
            emit_span(mut spans, n, KStringLit, emit)
            state[0] = KAttributeValue
            return n
        }
        if line[hit] == q {
            emit_span(mut spans, hit + 1, KStringLit, emit)
            state[0] = KMarkupTag
            return hit + 1
        }
        var end: i64 = webmk_entity_end(line, hit)
        if end > hit {
            emit_span(mut spans, hit, KStringLit, emit)
            emit_span(mut spans, end, KEscape, emit)
            i = end
        } else {
            emit_span(mut spans, hit + 1, KStringLit, emit)
            i = hit + 1
        }
    }
    emit_span(mut spans, n, KStringLit, emit)
    state[0] = KAttributeValue
    n
}

fn webmk_attr_tail(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var end: i64 = webmk_attr_value(line, at, mut state, mut spans, emit)
    if end < n {
        return webmk_tag(line, end, mut state, mut spans, emit)
    }
    n
}

fn webmk_tag(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    var after_eq: bool = false
    while i < n {
        var c: i64 = line[i]
        if c == 32 || c == 9 || c == 13 {
            var ws: i64 = web_space_end(line, i)
            emit_span(mut spans, ws, KPlain, emit)
            i = ws
            continue
        }
        if c == 62 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            state[0] = KNormal
            return i + 1
        }
        if c == 47 {
            if i + 1 < n && line[i + 1] == 62 {
                emit_span(mut spans, i + 2, KPunctuation, emit)
                state[0] = KNormal
                return i + 2
            }
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i += 1
            continue
        }
        if c == 61 {
            emit_span(mut spans, i + 1, KOperator, emit)
            after_eq = true
            i += 1
            continue
        }
        if c == 34 || c == 39 {
            emit_span(mut spans, i + 1, KStringLit, emit)
            state[3] = c
            i = webmk_attr_value(line, i + 1, mut state, mut spans, emit)
            after_eq = false
            continue
        }
        if after_eq && is_ident_start(c) {
            var end: i64 = webmk_name_end(line, i)
            emit_span(mut spans, end, KStringLit, emit)
            i = end
            after_eq = false
            continue
        }
        if is_ident_start(c) {
            var end: i64 = webmk_name_end(line, i)
            emit_span(mut spans, end, KProperty, emit)
            i = end
            after_eq = false
            continue
        }
        emit_span(mut spans, i + 1, KPunctuation, emit)
        i += 1
        after_eq = false
    }
    n
}

fn webmk_decl(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var c: i64 = line[i]
        if c == 62 {
            emit_span(mut spans, i + 1, KAttribute, emit)
            state[0] = KNormal
            return i + 1
        }
        if c == 34 || c == 39 {
            emit_span(mut spans, i + 1, KStringLit, emit)
            var end = scan_quoted(line, i, c, mut spans, emit, 0)/2
            i = end
            continue
        }
        var j: i64 = i
        while j < n && line[j] != 62 && line[j] != 34 && line[j] != 39 {
            j += 1
        }
        emit_span(mut spans, j, KAttribute, emit)
        i = j
    }
    n
}

fn webmk_text(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], dialect: i64, emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte2(line, i, n, 60, 38)
        if hit >= n {
            emit_span(mut spans, n, KPlain, emit)
            return n
        }
        if line[hit] == 38 {
            emit_span(mut spans, hit, KPlain, emit)
            var end: i64 = webmk_entity_end(line, hit)
            if end > hit {
                emit_span(mut spans, end, KEscape, emit)
                i = end
            } else {
                emit_span(mut spans, hit + 1, KPlain, emit)
                i = hit + 1
            }
            continue
        }
        emit_span(mut spans, hit, KPlain, emit)
        var rest: i64 = n - hit
        if rest >= 4 && slice_eq_b(line, hit, hit + 4, "<!--") {
            emit_span(mut spans, hit + 4, KComment, emit)
            state[0] = KMarkupComment
            return hit + 4
        }
        if rest >= 9 && slice_eq_b(line, hit, hit + 9, "<![CDATA[") {
            if dialect == KXml {
                emit_span(mut spans, hit + 9, KPunctuation, emit)
                state[0] = KCdata
            } else {
                emit_span(mut spans, hit + 9, KComment, emit)
                state[0] = KBogusComment
            }
            return hit + 9
        }
        if rest >= 2 && line[hit + 1] == 33 {
            emit_span(mut spans, hit + 2, KAttribute, emit)
            state[0] = KDeclaration
            return hit + 2
        }
        if rest >= 2 && line[hit + 1] == 63 {
            emit_span(mut spans, hit + 2, KAttribute, emit)
            state[0] = KDeclaration
            return hit + 2
        }
        if rest >= 2 && line[hit + 1] == 47 {
            emit_span(mut spans, hit + 2, KPunctuation, emit)
            return webmk_tag_name(line, hit + 2, mut state, mut spans, emit)
        }
        if rest >= 2 && is_ident_start(line[hit + 1]) {
            emit_span(mut spans, hit + 1, KPunctuation, emit)
            return webmk_tag_name(line, hit + 1, mut state, mut spans, emit)
        }
        emit_span(mut spans, hit + 1, KPlain, emit)
        i = hit + 1
    }
    n
}

fn webmk_core(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], dialect: i64, emit: bool) {
    var n: i64 = line.len()
    var i: i64 = 0
    while i < n {
        var mode: i64 = state[0]
        if mode == KMarkupComment {
            i = webmk_comment(line, i, mut state, mut spans, emit)
        } else if mode == KBogusComment {
            i = webmk_bogus_comment(line, i, mut state, mut spans, emit)
        } else if mode == KCdata {
            i = webmk_cdata(line, i, mut state, mut spans, emit)
        } else if mode == KMarkupTag {
            i = webmk_tag(line, i, mut state, mut spans, emit)
        } else if mode == KDeclaration {
            i = webmk_decl(line, i, mut state, mut spans, emit)
        } else if mode == KAttributeValue {
            i = webmk_attr_tail(line, i, mut state, mut spans, emit)
        } else {
            i = webmk_text(line, i, mut state, mut spans, dialect, emit)
        }
    }
    emit_span(mut spans, n, KPlain, emit)
}

// lex/web.blood
const WEB_TICK: i64 = 96
const WEB_BSLASH: i64 = 92
const WEB_DOLLAR: i64 = 36
const WEB_NEST_MAX: i64 = 4
const WEB_REGEX_PROBE_CAP: i64 = 1024
const WEB_BRACE_OVERFLOW: i64 = 0xFFFF
const WEB_NEST_OVERFLOW: i64 = 255

fn web_space_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n && (line[i] == 32 || line[i] == 9 || line[i] == 13) {
        i += 1
    }
    i
}

fn web_comment_star(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n {
        var hit: i64 = find_byte(line, i, n, 42)
        if hit >= n {
            emit_span(mut spans, n, KComment, emit)
            return n
        }
        if hit + 1 < n && line[hit + 1] == 47 {
            emit_span(mut spans, hit + 2, KComment, emit)
            state[0] = state[1]
            state[1] = KNormal
            return hit + 2
        }
        i = hit + 1
    }
    emit_span(mut spans, n, KComment, emit)
    n
}

fn web_nest_pack(extra: i64, slot: i64, depth: i64) -> i64 {
    var sh: i64 = slot * 8
    var d32: i64 = depth
    var d: i64 = if d32 >= WEB_NEST_OVERFLOW { WEB_NEST_OVERFLOW } else { d32 }
    (extra & ~(255 << sh)) | (d << sh)
}

fn web_nest_unpack(extra: i64, slot: i64) -> i64 {
    var sh: i64 = slot * 8
    var raw: i64 = (extra >> sh) & 255
    if raw == WEB_NEST_OVERFLOW { WEB_BRACE_OVERFLOW } else { raw }
}

fn webcss_ident_end(line: Bytes, at: i64) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    while i < n && (is_ident_cont(line[i]) || line[i] == 45) {
        i += 1
    }
    i
}

fn webcss_color_len(d: i64) -> bool {
    d == 3 || d == 4 || d == 6 || d == 8
}

fn webcss_number_end(line: Bytes, at: i64) -> i64 {
    var end: i64 = scan_number(line, at)
    if end < line.len() && line[end] == 37 { end + 1 } else { end }
}

fn webcss_hash(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at + 1
    while i < n && is_hex(line[i]) {
        i += 1
    }
    var bounded: bool = i >= n || (!is_ident_cont(line[i]) && line[i] != 45)
    if state[0] == KCssBlock && bounded && webcss_color_len(i - at - 1) {
        emit_span(mut spans, i, KConstant, emit)
        return i
    }
    var end: i64 = webcss_ident_end(line, at + 1)
    emit_span(mut spans, end, KTag, emit)
    end
}

fn webcss_line(line: Bytes, at: i64, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) -> i64 {
    var n: i64 = line.len()
    var i: i64 = at
    var paren: i64 = 0
    while i < n {
        var c: i64 = line[i]
        if c == 47 && i + 1 < n && line[i + 1] == 42 {
            emit_span(mut spans, i, KPlain, emit)
            state[1] = state[0]
            state[0] = KBlockComment
            return web_comment_star(line, i + 2, mut state, mut spans, emit)
        }
        if c == 32 || c == 9 || c == 13 {
            var ws: i64 = web_space_end(line, i)
            emit_span(mut spans, ws, KPlain, emit)
            i = ws
            continue
        }
        if c == 123 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            if state[2] < 65535 { state[2] = state[2] + 1 }
            state[0] = KCssBlock
            state[5] = 0
            i += 1
            continue
        }
        if c == 125 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            if state[2] > 0 { state[2] = state[2] - 1 }
            if state[2] == 0 { state[0] = KNormal }
            state[5] = 0
            i += 1
            continue
        }
        if c == 59 {
            emit_span(mut spans, i + 1, KPunctuation, emit)
            state[5] = 0
            i += 1
            continue
        }
        if c == 34 || c == 39 {
            emit_span(mut spans, i + 1, KStringLit, emit)
            i = lex_quoted_string(line, i, c, mut spans, emit)
            continue
        }
        if c == 33 {
            if slice_starts_b(line, i, "!important") {
                emit_span(mut spans, i + 10, KKeyword, emit)
                i += 10
            } else {
                emit_span(mut spans, i + 1, KOperator, emit)
                i += 1
            }
            continue
        }
        if c == 64 && i + 1 < n && is_ident_start(line[i + 1]) {
            var end: i64 = webcss_ident_end(line, i + 1)
            emit_span(mut spans, end, KAttribute, emit)
            i = end
            continue
        }
        if c == 45 && i + 1 < n && line[i + 1] == 45 {
            var end: i64 = webcss_ident_end(line, i)
            emit_span(mut spans, end, KVariable, emit)
            i = end
            continue
        }
        if c == 35 {
            i = webcss_hash(line, i, mut state, mut spans, emit)
            continue
        }
        if c == 46 && i + 1 < n && is_digit(line[i + 1]) {
            var end: i64 = webcss_number_end(line, i)
            emit_span(mut spans, end, KNumber, emit)
            i = end
            continue
        }
        if c == 46 && i + 1 < n && is_ident_start(line[i + 1]) && paren == 0 {
            var end: i64 = webcss_ident_end(line, i + 1)
            emit_span(mut spans, end, KFunction, emit)
            i = end
            continue
        }
        if c == 58 {
            if state[0] == KNormal {
                var colon_end: i64 = i + 1
                if colon_end < n && line[colon_end] == 58 { colon_end += 1 }
                var name_end: i64 = if colon_end < n && is_ident_start(line[colon_end]) { webcss_ident_end(line, colon_end) } else { colon_end }
                var kind: i64 = if slice_eq_b(line, colon_end, name_end, "root") { KVariable } else { KAttribute }
                emit_span(mut spans, name_end, kind, emit)
                i = name_end
            } else {
                emit_span(mut spans, i + 1, KPunctuation, emit)
                state[5] = 1
                i += 1
            }
            continue
        }
        if is_digit(c) {
            var end: i64 = webcss_number_end(line, i)
            emit_span(mut spans, end, KNumber, emit)
            i = end
            continue
        }
        if is_ident_start(c) {
            var end: i64 = webcss_ident_end(line, i)
            var after: i64 = scan_hspace(line, end)
            var kind: i64 = if after < n && line[after] == 40 {
                KFunction
            } else if paren > 0 || state[0] == KCssBlock {
                if after < n && line[after] == 58 {
                    KProperty
                } else if state[5]==1 {
                    KConstant
                } else {
                    KTag
                }
            } else {
                KTag
            }
            emit_span(mut spans, end, kind, emit)
            i = end
            continue
        }
        if c == 40 {
            paren += 1
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i += 1
            continue
        }
        if c == 41 {
            if paren > 0 { paren -= 1 }
            emit_span(mut spans, i + 1, KPunctuation, emit)
            i += 1
            continue
        }
        emit_span(mut spans, i + 1, KPunctuation, emit)
        i += 1
    }
    n
}

fn webcss_core(line: Bytes, mut state: Vec[i64], mut spans: Vec[i64], emit: bool) {
    var n: i64 = line.len()
    var i: i64 = 0
    while i < n {
        if state[0] == KBlockComment {
            i = web_comment_star(line, i, mut state, mut spans, emit)
        } else {
            i = webcss_line(line, i, mut state, mut spans, emit)
        }
    }
    emit_span(mut spans, n, KPlain, emit)
}
