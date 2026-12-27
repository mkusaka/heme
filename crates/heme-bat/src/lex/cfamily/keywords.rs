//! `apps/bbat/lex/cfamily/keywords.blood`.
use crate::*;

/// Classify an identifier: exact keyword table first, then the macro and function heuristics.
#[inline(always)]
pub(crate) fn cfam_classify_ident(kind: CFamKind, line: &[u8], from: u64, to: u64) -> TokenKind {
let slen: u64 = to.wrapping_sub(from);
if slen >= 2 && slen <= 16 {
let kw: TokenKind = match kind {
CFamKind::Rust => cfam_kw_rust(line, from, to),
CFamKind::Blood => cfam_kw_blood(line, from, to),
CFamKind::C => cfam_kw_c(line, from, to),
CFamKind::Cpp => cfam_kw_cpp(line, from, to),
CFamKind::Go => cfam_kw_go(line, from, to),
CFamKind::Zig => cfam_kw_zig(line, from, to),
CFamKind::Java => cfam_kw_java(line, from, to),
};
if !matches!(kw, TokenKind::Plain) {
return kw;
}
} else if slen == 1 && matches!(kind, CFamKind::Blood) && from < line.len() as u64 && line[from as usize] == b'_' {
return TokenKind::Keyword;
}
if matches!(kind, CFamKind::Rust) || matches!(kind, CFamKind::Blood) {
if to < line.len() as u64 && line[to as usize] == b'!' {
if to.wrapping_add(1) >= line.len() as u64 || line[to.wrapping_add(1) as usize] != b'=' {
return TokenKind::Function;
}
}
}
classify_ident_fallback(line, from, to)
}

pub(crate) fn cfam_kw_rust(line: &[u8], from: u64, to: u64) -> TokenKind {
if from >= line.len() as u64 {
return TokenKind::Plain;
}
let b0: u8 = line[from as usize];
let tag: u8 = match to.wrapping_sub(from) {
2 => if kw_has_b0(0x0010012100004000, b0) {
kw_tag_2(line, from, b"OkVasKfnKifCinKioTi8Tu8T")
} else {
0
},
3 => if kw_has_b0(0x001ED92E00200013, b0) {
kw_tag_3(line, from, b"ArcTBoxTErrVVecTboxKcmpTdynKforCfmtTf16Tf32Tf64Ti16Ti32Ti64TletKmodKmutKmemTopsTpubKptrTrefKstrTtryKuseKu16Tu32Tu64T")
} else {
0
},
4 => if kw_has_b0(0x001C19360004A00C, b0) {
kw_tag_4(line, from, b"CellTCopyTDropTNoneVPathTSelfTSomeVSendTSyncTboolTcharTelseCenumKf128TimplKi128TloopCmoveKselfStypeKtrueVu128T")
} else {
0
},
5 => if kw_has_b0(0x015C11270014500D, b0) {
kw_tag_n(line, from, 5, b"AsRefTAsMutTCloneTDebugTMutexTOsStrTSizedTUnpinTasyncKawaitCbreakCconstKcrateKfalseVisizeTmatchCsuperKtraitKunionKusizeTwhereKwhileCyieldC")
} else {
0
},
6 => if kw_has_b0(0x0016001000064000, b0) {
kw_tag_n(line, from, 6, b"OptionTResultTRwLockTStringTexternKreturnCstaticKstructKunsafeK")
} else {
0
},
7 => if kw_has_b0(0x00000008000A8088, b0) {
kw_tag_n(line, from, 7, b"DisplayTHashMapTHashSetTPathBufTRefCellTTryFromTTryIntoTdefaultK")
} else {
0
},
8 => if kw_has_b0(0x000000040028410A, b0) {
kw_tag_n(line, from, 8, b"BTreeMapTBTreeSetTDurationTIteratorTOsStringTOrderingTToStringTVecDequeTcontinueC")
} else {
0
},
9 => if slice_eq_b(line, from, to, b"PartialEq") {
b'T'
} else {
0
},
10 => kw_tag_n(line, from, 10, b"BinaryHeapTPartialOrdT"),
12 => if slice_eq_b(line, from, to, b"IntoIterator") {
b'T'
} else {
0
},
_ => 0,
};
kw_tag_kind(tag)
}

/// Keep aligned with `compiler/syntax/parse/token/kinds.blood` and
/// `compiler/codec/type/derive.blood`.
pub(crate) fn cfam_kw_blood(line: &[u8], from: u64, to: u64) -> TokenKind {
if from >= line.len() as u64 {
return TokenKind::Plain;
}
let b0: u8 = line[from as usize];
let tag: u8 = match to.wrapping_sub(from) {
1 => if b0 == b'_' {
b'K'
} else {
0
},
2 => if kw_has_b0(0x0010012000004000, b0) {
kw_tag_2(line, from, b"OkVfnKifCinKisOi8Tu8T")
} else {
0
},
3 => if kw_has_b0(0x001C992B00241010, b0) {
kw_tag_3(line, from, b"ErrVMapTSetTVecTallCbufTdynKforCf16Tf32Tf64Ti16Ti32Ti64TletKmutKpubKstrTtryCu16Tu32Tu64T")
} else {
0
},
4 => if kw_has_b0(0x002E993600042000, b0) {
kw_tag_4(line, from, b"NoneVSelfTSomeVboolTcopyKenumKelseCfromKfailCforkCimplKloopCmoveKprivKraceCselfSsimdTtypeKtestKtrueVviewK")
} else {
0
},
5 => if kw_has_b0(0x004F382E00000002, b0) {
kw_tag_n(line, from, 5, b"BytesTbreakCconstKcatchCdeferCfailsKfalseVlayerKmatchCneedsKquoteKrecurCscopeCtraitKwhereKwhileC")
} else {
0
},
6 => if kw_has_b0(0x0006081300024000, b0) {
kw_tag_n(line, from, 6, b"OptionTResultTassertKbundleKexternKlinearKreturnCstructK")
} else {
0
},
7 => if kw_has_b0(0x0004801800000000, b0) {
kw_tag_n(line, from, 7, b"defaultKensuresKprovideKserviceK")
} else {
0
},
8 => if kw_has_b0(0x0002001400000000, b0) {
kw_tag_n(line, from, 8, b"continueCerrdeferCrequiresK")
} else {
0
},
9 => if kw_has_b0(0x0004200000000000, b0) {
kw_tag_n(line, from, 9, b"namespaceKshareableK")
} else {
0
},
_ => 0,
};
kw_tag_kind(tag)
}

pub(crate) fn cfam_kw_c(line: &[u8], from: u64, to: u64) -> TokenKind {
let tag: u8 = match to.wrapping_sub(from) {
2 => kw_tag_2(line, from, b"doCifC"),
3 => kw_tag_3(line, from, b"forCintT"),
4 => kw_tag_4(line, from, b"FILETNULLVautoKboolTcaseCcharTelseCenumKgotoClongTtrueVvoidT"),
5 => kw_tag_n(line, from, 5, b"_BoolTbreakCconstKfalseVfloatTshortTunionKwhileC"),
6 => kw_tag_n(line, from, 6, b"doubleTexternKinlineKint8_tTreturnCsignedKsize_tTsizeofOstaticKstructKswitchC"),
7 => kw_tag_n(line, from, 7, b"defaultCint16_tTint32_tTint64_tTssize_tTtypedefKuint8_tTva_listTwchar_tT"),
8 => kw_tag_n(line, from, 8, b"SEEK_CURVSEEK_ENDVSEEK_SETV_AlignasK_AlignofK_GenericKcontinueCintmax_tTintptr_tTregisterKrestrictKuint16_tTuint32_tTuint64_tTunsignedKvolatileK"),
9 => kw_tag_n(line, from, 9, b"_NoreturnKptrdiff_tTuintptr_tT"),
12 => kw_tag_n(line, from, 12, b"EXIT_FAILUREVEXIT_SUCCESSV"),
13 => if slice_eq_b(line, from, to, b"_Thread_local") {
b'K'
} else {
0
},
14 => if slice_eq_b(line, from, to, b"_Static_assert") {
b'K'
} else {
0
},
_ => 0,
};
kw_tag_kind(tag)
}

pub(crate) fn cfam_kw_cpp(line: &[u8], from: u64, to: u64) -> TokenKind {
let ck: TokenKind = cfam_kw_c(line, from, to);
if ck != TokenKind::Plain {
return ck;
}
let tag: u8 = match to.wrapping_sub(from) {
3 => kw_tag_3(line, from, b"cinSnewOstdT"),
4 => kw_tag_4(line, from, b"cerrScoutSendlVpairTthisS"),
5 => kw_tag_n(line, from, 5, b"catchCclassKfinalKmutexTthrowCusingK"),
6 => kw_tag_n(line, from, 6, b"deleteOexportKfriendKimportKmoduleKpublicKstringTvectorT"),
7 => kw_tag_n(line, from, 7, b"alignasKconceptKmutableKnullptrVprivateKvariantTvirtualK"),
8 => kw_tag_n(line, from, 8, b"co_awaitCco_yieldCdecltypeKexplicitKnoexceptKoperatorKoptionalToverrideKrequiresKtemplateKtypenameK"),
9 => kw_tag_n(line, from, 9, b"co_returnCconstevalKconstexprKconstinitKnamespaceKprotectedK"),
10 => kw_tag_n(line, from, 10, b"shared_ptrTunique_ptrT"),
11 => if slice_eq_b(line, from, to, b"static_cast") {
b'O'
} else {
0
},
12 => kw_tag_n(line, from, 12, b"dynamic_castOthread_localK"),
13 => kw_tag_n(line, from, 13, b"static_assertKunordered_mapTunordered_setT"),
16 => if slice_eq_b(line, from, to, b"reinterpret_cast") {
b'O'
} else {
0
},
_ => 0,
};
kw_tag_kind(tag)
}

pub(crate) fn cfam_kw_go(line: &[u8], from: u64, to: u64) -> TokenKind {
let tag: u8 = match to.wrapping_sub(from) {
2 => kw_tag_2(line, from, b"goCifC"),
3 => kw_tag_3(line, from, b"anyTforCintTmapTnilVvarK"),
4 => kw_tag_4(line, from, b"boolTbyteTcaseCchanTelseCfuncKgotoCint8TruneTtrueVtypeKuintT"),
5 => kw_tag_n(line, from, 5, b"breakCconstKdeferCerrorTfalseVint16Tint32Tint64TrangeCuint8T"),
6 => kw_tag_n(line, from, 6, b"importKreturnCselectCstringTstructKswitchCuint16Tuint32Tuint64T"),
7 => kw_tag_n(line, from, 7, b"defaultCfloat32Tfloat64TpackageKuintptrT"),
8 => if slice_eq_b(line, from, to, b"continue") {
b'C'
} else {
0
},
9 => kw_tag_n(line, from, 9, b"complex64TinterfaceK"),
10 => if slice_eq_b(line, from, to, b"complex128") {
b'T'
} else {
0
},
11 => if slice_eq_b(line, from, to, b"fallthrough") {
b'C'
} else {
0
},
_ => 0,
};
kw_tag_kind(tag)
}

pub(crate) fn cfam_kw_zig(line: &[u8], from: u64, to: u64) -> TokenKind {
let tag: u8 = match to.wrapping_sub(from) {
2 => kw_tag_2(line, from, b"fnKi8TifCorOu8T"),
3 => kw_tag_3(line, from, b"andOasmKf16Tf32Tf64TforCi16Ti32Ti64TpubKtryCu16Tu32Tu64TvarK"),
4 => kw_tag_4(line, from, b"boolTelseCenumKf128TnullVtestKtrueVtypeTvoidT"),
5 => kw_tag_n(line, from, 5, b"asyncKbreakCc_intTcatchCconstKdeferCerrorTfalseVisizeTunionKusizeTwhileC"),
6 => kw_tag_n(line, from, 6, b"c_longTc_uintTexportKexternKinlineKopaqueKorelseOpackedKresumeCreturnCstructKswitchC"),
7 => kw_tag_n(line, from, 7, b"anytypeKc_shortTc_ulongTnoaliasKsuspendC"),
8 => kw_tag_n(line, from, 8, b"anyerrorTanyframeTc_ushortTcallconvKcomptimeKcontinueCerrdeferCnoinlineKnoreturnTvolatileK"),
9 => kw_tag_n(line, from, 9, b"addrspaceKallowzeroKnosuspendKundefinedV"),
10 => if slice_eq_b(line, from, to, b"c_longlong") {
b'T'
} else {
0
},
11 => kw_tag_n(line, from, 11, b"c_ulonglongTlinksectionKthreadlocalKunreachableC"),
12 => if slice_eq_b(line, from, to, b"comptime_int") {
b'T'
} else {
0
},
14 => kw_tag_n(line, from, 14, b"comptime_floatTusingnamespaceK"),
_ => 0,
};
kw_tag_kind(tag)
}

pub(crate) fn cfam_kw_java(line: &[u8], from: u64, to: u64) -> TokenKind {
let tag: u8 = match to.wrapping_sub(from) {
2 => kw_tag_2(line, from, b"doCifC"),
3 => kw_tag_3(line, from, b"forCintTnewOtryCvarK"),
4 => kw_tag_4(line, from, b"ByteTLongTMathTbyteTcaseCcharTelseCenumKgotoClongTnullVthisStrueVusesKvoidT"),
5 => kw_tag_n(line, from, 5, b"ClassTFloatTShortTbreakCcatchCclassKconstKfalseVfinalKfloatTshortTsuperSthrowCwhileCyieldC"),
6 => kw_tag_n(line, from, 6, b"ObjectTStreamTStringTSystemTThreadTassertCdoubleTimportKmoduleKnativeKpublicKrecordKreturnCsealedKstaticKswitchCthrowsK"),
7 => kw_tag_n(line, from, 7, b"BooleanTHashMapTHashSetTIntegerTbooleanTdefaultCexportsKextendsKfinallyCpackageKpermitsKprivateK"),
8 => kw_tag_n(line, from, 8, b"OptionalTabstractKcontinueCprovidesKstrictfpKvolatileK"),
9 => kw_tag_n(line, from, 9, b"ArrayListTCharacterTExceptionTinterfaceKprotectedKtransientK"),
10 => kw_tag_n(line, from, 10, b"implementsKinstanceofO"),
11 => if slice_eq_b(line, from, to, b"IOException") {
b'T'
} else {
0
},
12 => if slice_eq_b(line, from, to, b"synchronized") {
b'K'
} else {
0
},
13 => if slice_eq_b(line, from, to, b"StringBuilder") {
b'T'
} else {
0
},
16 => if slice_eq_b(line, from, to, b"RuntimeException") {
b'T'
} else {
0
},
_ => 0,
};
kw_tag_kind(tag)
}
