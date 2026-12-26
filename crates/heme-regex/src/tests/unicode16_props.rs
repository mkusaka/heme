//! Unicode 16.0.0 property completeness for `pkg/regex`: every binary property `rg 15.2.0`
//! accepts, each pinned by exact range count, scalar count and a content hash, plus the
//! UAX #44 alias that names it; `Script_Extensions` for `Common` and `Inherited` (so
//! `\p{scx=Common}` is the 8,585-scalar extension set, not the 9,053-scalar Script set); and
//! `Emoji` pinned to Unicode 16.0.0 with the Unicode 17.0 additions absent.
//!
//! Every count and hash below is what `rg 15.2.0` answers over `0..=0x10FFFF`.
use super::*;
use crate::*;

/// FNV-1a over a table's flat inclusive `[lo0, hi0, ...]` pairs, so a table cannot drift
/// while its range and scalar count stay equal.
pub(crate) fn u16_hash(rs: &[u32]) -> usize {
    let mut h: usize = 0xcbf2_9ce4_8422_2325;
    for i in 0..rs.len() {
        h ^= rs[i] as usize;
        h = h.wrapping_mul(1_099_511_628_211);
    }
    h
}

/// `pattern` compiled with runtime budgets (the shape `bgrep` compiles), or `None`.
pub(crate) fn u16_mat(pattern: &str) -> Option<Matcher> {
    match (|| {
        Ok(Some(Matcher::from_parsed(
            &parse_runtime(pattern)?,
            CompileOptions {
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            },
        )?))
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    }
}

/// Whether `pattern` matches all of `s`; `false` when it is refused.
pub(crate) fn u16_whole(pattern: &str, s: &str) -> bool {
    match u16_mat(pattern) {
        Some(m) => m.matches(s),
        None => false,
    }
}

/// Whether `pattern` matches anywhere in `s`; `false` when it is refused.
pub(crate) fn u16_any(pattern: &str, s: &str) -> bool {
    match u16_mat(pattern) {
        Some(m) => is_match(&m, s),
        None => false,
    }
}

/// A property's exact table shape: canonical name, inclusive range count, scalar count, and
/// FNV-1a content hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct U16Prop {
    pub(crate) name: &'static str,
    pub(crate) ranges: usize,
    pub(crate) scalars: usize,
    pub(crate) hash: usize,
}

/// One UAX #44 short alias and the canonical long property name it must resolve to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct U16Alias {
    pub(crate) alias: &'static str,
    pub(crate) of: &'static str,
}

/// Every binary property this package pins, in `SCRIPT_NAMES` order.
pub(crate) static U16_PROPS: [U16Prop; 67] = [
    U16Prop {
        name: "ASCII",
        ranges: 1,
        scalars: 128,
        hash: 0x08324907b4eb04e0,
    },
    U16Prop {
        name: "ASCII_Hex_Digit",
        ranges: 3,
        scalars: 22,
        hash: 0x7d978e96bb097b86,
    },
    U16Prop {
        name: "Hex_Digit",
        ranges: 6,
        scalars: 44,
        hash: 0x475bc12f6c4ae41d,
    },
    U16Prop {
        name: "White_Space",
        ranges: 10,
        scalars: 25,
        hash: 0x4d22e8101fe8dd20,
    },
    U16Prop {
        name: "Alphabetic",
        ranges: 757,
        scalars: 142759,
        hash: 0x74d34f7211a0d58f,
    },
    U16Prop {
        name: "Lowercase",
        ranges: 675,
        scalars: 2569,
        hash: 0xbb3aed58ad8afcb7,
    },
    U16Prop {
        name: "Uppercase",
        ranges: 656,
        scalars: 1978,
        hash: 0x2668d7864704a877,
    },
    U16Prop {
        name: "Any",
        ranges: 2,
        scalars: 1112064,
        hash: 0x735b6ed215d2a8ed,
    },
    U16Prop {
        name: "Assigned",
        ranges: 731,
        scalars: 292531,
        hash: 0xbacffdc87e775445,
    },
    U16Prop {
        name: "Emoji",
        ranges: 150,
        scalars: 1431,
        hash: 0x53e6a6d75a8213e8,
    },
    U16Prop {
        name: "Emoji_Presentation",
        ranges: 80,
        scalars: 1212,
        hash: 0x574ae6fc5c198ccb,
    },
    U16Prop {
        name: "Emoji_Modifier",
        ranges: 1,
        scalars: 5,
        hash: 0xbac6c90c8a9b7cbf,
    },
    U16Prop {
        name: "Emoji_Modifier_Base",
        ranges: 40,
        scalars: 134,
        hash: 0x163b41c7f833b3b5,
    },
    U16Prop {
        name: "Emoji_Component",
        ranges: 10,
        scalars: 146,
        hash: 0xf7522256bc91e4f7,
    },
    U16Prop {
        name: "Extended_Pictographic",
        ranges: 78,
        scalars: 3537,
        hash: 0xd2ddc1542b103638,
    },
    U16Prop {
        name: "Bidi_Control",
        ranges: 4,
        scalars: 12,
        hash: 0x0bba7172bfc06427,
    },
    U16Prop {
        name: "Bidi_Mirrored",
        ranges: 114,
        scalars: 554,
        hash: 0x9b781988b158af47,
    },
    U16Prop {
        name: "Case_Ignorable",
        ranges: 452,
        scalars: 2749,
        hash: 0xb1ef5c990959b49c,
    },
    U16Prop {
        name: "Cased",
        ranges: 159,
        scalars: 4578,
        hash: 0x78153c565a6143ec,
    },
    U16Prop {
        name: "Changes_When_Casefolded",
        ranges: 626,
        scalars: 1533,
        hash: 0xe512ba4e3d4c0b46,
    },
    U16Prop {
        name: "Changes_When_Casemapped",
        ranges: 131,
        scalars: 2981,
        hash: 0xb2c710feead6818f,
    },
    U16Prop {
        name: "Changes_When_Lowercased",
        ranges: 614,
        scalars: 1460,
        hash: 0x63ead316775e4721,
    },
    U16Prop {
        name: "Changes_When_Titlecased",
        ranges: 629,
        scalars: 1479,
        hash: 0x5273381340a1e809,
    },
    U16Prop {
        name: "Changes_When_Uppercased",
        ranges: 630,
        scalars: 1552,
        hash: 0x0180bba552b87c3f,
    },
    U16Prop {
        name: "Dash",
        ranges: 24,
        scalars: 31,
        hash: 0x6aa2965ebf496e54,
    },
    U16Prop {
        name: "Default_Ignorable_Code_Point",
        ranges: 17,
        scalars: 4174,
        hash: 0xd68aeaba9869e4b6,
    },
    U16Prop {
        name: "Deprecated",
        ranges: 8,
        scalars: 15,
        hash: 0x2945826f4bd58b08,
    },
    U16Prop {
        name: "Diacritic",
        ranges: 214,
        scalars: 1178,
        hash: 0x8ffa00ed9d85f863,
    },
    U16Prop {
        name: "Extender",
        ranges: 41,
        scalars: 59,
        hash: 0xadaf254a1046a8ed,
    },
    U16Prop {
        name: "Grapheme_Base",
        ranges: 894,
        scalars: 152730,
        hash: 0xed2aa90e5371e7ab,
    },
    U16Prop {
        name: "Grapheme_Extend",
        ranges: 375,
        scalars: 2193,
        hash: 0xe1e62876b7c802ed,
    },
    U16Prop {
        name: "Grapheme_Link",
        ranges: 58,
        scalars: 69,
        hash: 0x1b23dc5ff09b1540,
    },
    U16Prop {
        name: "Hyphen",
        ranges: 10,
        scalars: 11,
        hash: 0x65a3a9cf2a1cd05c,
    },
    U16Prop {
        name: "IDS_Binary_Operator",
        ranges: 3,
        scalars: 13,
        hash: 0x7190579b55adcf73,
    },
    U16Prop {
        name: "IDS_Trinary_Operator",
        ranges: 1,
        scalars: 2,
        hash: 0xbc92c50774d1b412,
    },
    U16Prop {
        name: "IDS_Unary_Operator",
        ranges: 1,
        scalars: 2,
        hash: 0xbc92c90774c62e3a,
    },
    U16Prop {
        name: "ID_Compat_Math_Continue",
        ranges: 18,
        scalars: 43,
        hash: 0xde21357cd5a0783e,
    },
    U16Prop {
        name: "ID_Compat_Math_Start",
        ranges: 13,
        scalars: 13,
        hash: 0xabbd93125d4014fb,
    },
    U16Prop {
        name: "ID_Continue",
        ranges: 793,
        scalars: 144541,
        hash: 0xd7f05f9034ec8b87,
    },
    U16Prop {
        name: "ID_Start",
        ranges: 677,
        scalars: 141269,
        hash: 0xc093acf59b523935,
    },
    U16Prop {
        name: "Ideographic",
        ranges: 21,
        scalars: 106477,
        hash: 0x0d3c869f1d4aeb1f,
    },
    U16Prop {
        name: "Join_Control",
        ranges: 1,
        scalars: 2,
        hash: 0x9ba01b0758c83412,
    },
    U16Prop {
        name: "Logical_Order_Exception",
        ranges: 7,
        scalars: 19,
        hash: 0x42c04e2e4f14545f,
    },
    U16Prop {
        name: "Math",
        ranges: 139,
        scalars: 2312,
        hash: 0x896849c8910bde8c,
    },
    U16Prop {
        name: "Modifier_Combining_Mark",
        ranges: 9,
        scalars: 14,
        hash: 0x5fe4df5e8e154688,
    },
    U16Prop {
        name: "Noncharacter_Code_Point",
        ranges: 18,
        scalars: 66,
        hash: 0x595cedf9a9f70e9f,
    },
    U16Prop {
        name: "Other_Alphabetic",
        ranges: 250,
        scalars: 1495,
        hash: 0x53e4f83f5ed4f2b0,
    },
    U16Prop {
        name: "Other_Default_Ignorable_Code_Point",
        ranges: 11,
        scalars: 3776,
        hash: 0x3e82b18a6209fee2,
    },
    U16Prop {
        name: "Other_Grapheme_Extend",
        ranges: 49,
        scalars: 160,
        hash: 0x994f70d9836e539c,
    },
    U16Prop {
        name: "Other_ID_Continue",
        ranges: 7,
        scalars: 16,
        hash: 0xe297908097944c24,
    },
    U16Prop {
        name: "Other_ID_Start",
        ranges: 4,
        scalars: 6,
        hash: 0x4f4f8981f5010d89,
    },
    U16Prop {
        name: "Other_Lowercase",
        ranges: 28,
        scalars: 311,
        hash: 0x0f8b9f26881c4768,
    },
    U16Prop {
        name: "Other_Math",
        ranges: 134,
        scalars: 1362,
        hash: 0x2e7026cc2892a087,
    },
    U16Prop {
        name: "Other_Uppercase",
        ranges: 5,
        scalars: 120,
        hash: 0x31bdcfa10593d83c,
    },
    U16Prop {
        name: "Pattern_Syntax",
        ranges: 28,
        scalars: 2760,
        hash: 0x6642cd50f34297cf,
    },
    U16Prop {
        name: "Pattern_White_Space",
        ranges: 5,
        scalars: 11,
        hash: 0xfc6ae5717378519d,
    },
    U16Prop {
        name: "Prepended_Concatenation_Mark",
        ranges: 7,
        scalars: 13,
        hash: 0x799d805de0bcae41,
    },
    U16Prop {
        name: "Quotation_Mark",
        ranges: 13,
        scalars: 30,
        hash: 0x463192abc276e76c,
    },
    U16Prop {
        name: "Radical",
        ranges: 3,
        scalars: 329,
        hash: 0x80c3a460f320af17,
    },
    U16Prop {
        name: "Regional_Indicator",
        ranges: 1,
        scalars: 26,
        hash: 0xc2b4c90c929c8a12,
    },
    U16Prop {
        name: "Sentence_Terminal",
        ranges: 88,
        scalars: 170,
        hash: 0xb4e432f6188674dd,
    },
    U16Prop {
        name: "Soft_Dotted",
        ranges: 34,
        scalars: 50,
        hash: 0xf1415baf94971043,
    },
    U16Prop {
        name: "Terminal_Punctuation",
        ranges: 116,
        scalars: 291,
        hash: 0xd11af52b0d6059ae,
    },
    U16Prop {
        name: "Unified_Ideograph",
        ranges: 17,
        scalars: 97680,
        hash: 0x8e4cd394d9b327ca,
    },
    U16Prop {
        name: "Variation_Selector",
        ranges: 4,
        scalars: 260,
        hash: 0x22a9fc07d8fcc1ab,
    },
    U16Prop {
        name: "XID_Continue",
        ranges: 800,
        scalars: 144522,
        hash: 0x0f0acfeddaec688d,
    },
    U16Prop {
        name: "XID_Start",
        ranges: 684,
        scalars: 141246,
        hash: 0xaa97c9ee055f94b9,
    },
];

/// Every binary property alias `rg` accepts, paired with its canonical long name.
pub(crate) static U16_ALIASES: [U16Alias; 124] = [
    U16Alias {
        alias: "ahex",
        of: "ASCII_Hex_Digit",
    },
    U16Alias {
        alias: "alpha",
        of: "Alphabetic",
    },
    U16Alias {
        alias: "alphabetic",
        of: "Alphabetic",
    },
    U16Alias {
        alias: "any",
        of: "Any",
    },
    U16Alias {
        alias: "ascii",
        of: "ASCII",
    },
    U16Alias {
        alias: "asciihexdigit",
        of: "ASCII_Hex_Digit",
    },
    U16Alias {
        alias: "assigned",
        of: "Assigned",
    },
    U16Alias {
        alias: "bidic",
        of: "Bidi_Control",
    },
    U16Alias {
        alias: "bidicontrol",
        of: "Bidi_Control",
    },
    U16Alias {
        alias: "bidim",
        of: "Bidi_Mirrored",
    },
    U16Alias {
        alias: "bidimirrored",
        of: "Bidi_Mirrored",
    },
    U16Alias {
        alias: "cased",
        of: "Cased",
    },
    U16Alias {
        alias: "caseignorable",
        of: "Case_Ignorable",
    },
    U16Alias {
        alias: "changeswhencasefolded",
        of: "Changes_When_Casefolded",
    },
    U16Alias {
        alias: "changeswhencasemapped",
        of: "Changes_When_Casemapped",
    },
    U16Alias {
        alias: "changeswhenlowercased",
        of: "Changes_When_Lowercased",
    },
    U16Alias {
        alias: "changeswhentitlecased",
        of: "Changes_When_Titlecased",
    },
    U16Alias {
        alias: "changeswhenuppercased",
        of: "Changes_When_Uppercased",
    },
    U16Alias {
        alias: "ci",
        of: "Case_Ignorable",
    },
    U16Alias {
        alias: "cwcf",
        of: "Changes_When_Casefolded",
    },
    U16Alias {
        alias: "cwcm",
        of: "Changes_When_Casemapped",
    },
    U16Alias {
        alias: "cwl",
        of: "Changes_When_Lowercased",
    },
    U16Alias {
        alias: "cwt",
        of: "Changes_When_Titlecased",
    },
    U16Alias {
        alias: "cwu",
        of: "Changes_When_Uppercased",
    },
    U16Alias {
        alias: "dash",
        of: "Dash",
    },
    U16Alias {
        alias: "defaultignorablecodepoint",
        of: "Default_Ignorable_Code_Point",
    },
    U16Alias {
        alias: "dep",
        of: "Deprecated",
    },
    U16Alias {
        alias: "deprecated",
        of: "Deprecated",
    },
    U16Alias {
        alias: "di",
        of: "Default_Ignorable_Code_Point",
    },
    U16Alias {
        alias: "dia",
        of: "Diacritic",
    },
    U16Alias {
        alias: "diacritic",
        of: "Diacritic",
    },
    U16Alias {
        alias: "ebase",
        of: "Emoji_Modifier_Base",
    },
    U16Alias {
        alias: "ecomp",
        of: "Emoji_Component",
    },
    U16Alias {
        alias: "emod",
        of: "Emoji_Modifier",
    },
    U16Alias {
        alias: "emoji",
        of: "Emoji",
    },
    U16Alias {
        alias: "emojicomponent",
        of: "Emoji_Component",
    },
    U16Alias {
        alias: "emojimodifier",
        of: "Emoji_Modifier",
    },
    U16Alias {
        alias: "emojimodifierbase",
        of: "Emoji_Modifier_Base",
    },
    U16Alias {
        alias: "emojipresentation",
        of: "Emoji_Presentation",
    },
    U16Alias {
        alias: "epres",
        of: "Emoji_Presentation",
    },
    U16Alias {
        alias: "ext",
        of: "Extender",
    },
    U16Alias {
        alias: "extendedpictographic",
        of: "Extended_Pictographic",
    },
    U16Alias {
        alias: "extender",
        of: "Extender",
    },
    U16Alias {
        alias: "extpict",
        of: "Extended_Pictographic",
    },
    U16Alias {
        alias: "graphemebase",
        of: "Grapheme_Base",
    },
    U16Alias {
        alias: "graphemeextend",
        of: "Grapheme_Extend",
    },
    U16Alias {
        alias: "graphemelink",
        of: "Grapheme_Link",
    },
    U16Alias {
        alias: "grbase",
        of: "Grapheme_Base",
    },
    U16Alias {
        alias: "grext",
        of: "Grapheme_Extend",
    },
    U16Alias {
        alias: "grlink",
        of: "Grapheme_Link",
    },
    U16Alias {
        alias: "hex",
        of: "Hex_Digit",
    },
    U16Alias {
        alias: "hexdigit",
        of: "Hex_Digit",
    },
    U16Alias {
        alias: "hyphen",
        of: "Hyphen",
    },
    U16Alias {
        alias: "idc",
        of: "ID_Continue",
    },
    U16Alias {
        alias: "idcompatmathcontinue",
        of: "ID_Compat_Math_Continue",
    },
    U16Alias {
        alias: "idcompatmathstart",
        of: "ID_Compat_Math_Start",
    },
    U16Alias {
        alias: "idcontinue",
        of: "ID_Continue",
    },
    U16Alias {
        alias: "ideo",
        of: "Ideographic",
    },
    U16Alias {
        alias: "ideographic",
        of: "Ideographic",
    },
    U16Alias {
        alias: "ids",
        of: "ID_Start",
    },
    U16Alias {
        alias: "idsb",
        of: "IDS_Binary_Operator",
    },
    U16Alias {
        alias: "idsbinaryoperator",
        of: "IDS_Binary_Operator",
    },
    U16Alias {
        alias: "idst",
        of: "IDS_Trinary_Operator",
    },
    U16Alias {
        alias: "idstart",
        of: "ID_Start",
    },
    U16Alias {
        alias: "idstrinaryoperator",
        of: "IDS_Trinary_Operator",
    },
    U16Alias {
        alias: "idsu",
        of: "IDS_Unary_Operator",
    },
    U16Alias {
        alias: "idsunaryoperator",
        of: "IDS_Unary_Operator",
    },
    U16Alias {
        alias: "joinc",
        of: "Join_Control",
    },
    U16Alias {
        alias: "joincontrol",
        of: "Join_Control",
    },
    U16Alias {
        alias: "loe",
        of: "Logical_Order_Exception",
    },
    U16Alias {
        alias: "logicalorderexception",
        of: "Logical_Order_Exception",
    },
    U16Alias {
        alias: "lower",
        of: "Lowercase",
    },
    U16Alias {
        alias: "lowercase",
        of: "Lowercase",
    },
    U16Alias {
        alias: "math",
        of: "Math",
    },
    U16Alias {
        alias: "mcm",
        of: "Modifier_Combining_Mark",
    },
    U16Alias {
        alias: "modifiercombiningmark",
        of: "Modifier_Combining_Mark",
    },
    U16Alias {
        alias: "nchar",
        of: "Noncharacter_Code_Point",
    },
    U16Alias {
        alias: "noncharactercodepoint",
        of: "Noncharacter_Code_Point",
    },
    U16Alias {
        alias: "oalpha",
        of: "Other_Alphabetic",
    },
    U16Alias {
        alias: "odi",
        of: "Other_Default_Ignorable_Code_Point",
    },
    U16Alias {
        alias: "ogrext",
        of: "Other_Grapheme_Extend",
    },
    U16Alias {
        alias: "oidc",
        of: "Other_ID_Continue",
    },
    U16Alias {
        alias: "oids",
        of: "Other_ID_Start",
    },
    U16Alias {
        alias: "olower",
        of: "Other_Lowercase",
    },
    U16Alias {
        alias: "omath",
        of: "Other_Math",
    },
    U16Alias {
        alias: "otheralphabetic",
        of: "Other_Alphabetic",
    },
    U16Alias {
        alias: "otherdefaultignorablecodepoint",
        of: "Other_Default_Ignorable_Code_Point",
    },
    U16Alias {
        alias: "othergraphemeextend",
        of: "Other_Grapheme_Extend",
    },
    U16Alias {
        alias: "otheridcontinue",
        of: "Other_ID_Continue",
    },
    U16Alias {
        alias: "otheridstart",
        of: "Other_ID_Start",
    },
    U16Alias {
        alias: "otherlowercase",
        of: "Other_Lowercase",
    },
    U16Alias {
        alias: "othermath",
        of: "Other_Math",
    },
    U16Alias {
        alias: "otheruppercase",
        of: "Other_Uppercase",
    },
    U16Alias {
        alias: "oupper",
        of: "Other_Uppercase",
    },
    U16Alias {
        alias: "patsyn",
        of: "Pattern_Syntax",
    },
    U16Alias {
        alias: "patternsyntax",
        of: "Pattern_Syntax",
    },
    U16Alias {
        alias: "patternwhitespace",
        of: "Pattern_White_Space",
    },
    U16Alias {
        alias: "patws",
        of: "Pattern_White_Space",
    },
    U16Alias {
        alias: "pcm",
        of: "Prepended_Concatenation_Mark",
    },
    U16Alias {
        alias: "prependedconcatenationmark",
        of: "Prepended_Concatenation_Mark",
    },
    U16Alias {
        alias: "qmark",
        of: "Quotation_Mark",
    },
    U16Alias {
        alias: "quotationmark",
        of: "Quotation_Mark",
    },
    U16Alias {
        alias: "radical",
        of: "Radical",
    },
    U16Alias {
        alias: "regionalindicator",
        of: "Regional_Indicator",
    },
    U16Alias {
        alias: "ri",
        of: "Regional_Indicator",
    },
    U16Alias {
        alias: "sd",
        of: "Soft_Dotted",
    },
    U16Alias {
        alias: "sentenceterminal",
        of: "Sentence_Terminal",
    },
    U16Alias {
        alias: "softdotted",
        of: "Soft_Dotted",
    },
    U16Alias {
        alias: "space",
        of: "White_Space",
    },
    U16Alias {
        alias: "sterm",
        of: "Sentence_Terminal",
    },
    U16Alias {
        alias: "term",
        of: "Terminal_Punctuation",
    },
    U16Alias {
        alias: "terminalpunctuation",
        of: "Terminal_Punctuation",
    },
    U16Alias {
        alias: "uideo",
        of: "Unified_Ideograph",
    },
    U16Alias {
        alias: "unifiedideograph",
        of: "Unified_Ideograph",
    },
    U16Alias {
        alias: "upper",
        of: "Uppercase",
    },
    U16Alias {
        alias: "uppercase",
        of: "Uppercase",
    },
    U16Alias {
        alias: "variationselector",
        of: "Variation_Selector",
    },
    U16Alias {
        alias: "vs",
        of: "Variation_Selector",
    },
    U16Alias {
        alias: "whitespace",
        of: "White_Space",
    },
    U16Alias {
        alias: "wspace",
        of: "White_Space",
    },
    U16Alias {
        alias: "xidc",
        of: "XID_Continue",
    },
    U16Alias {
        alias: "xidcontinue",
        of: "XID_Continue",
    },
    U16Alias {
        alias: "xids",
        of: "XID_Start",
    },
    U16Alias {
        alias: "xidstart",
        of: "XID_Start",
    },
];

/// The `Script_Extensions` sets that differ from `Scripts.txt` among the two shared scripts.
pub(crate) static U16_SCX: [U16Prop; 2] = [
    U16Prop {
        name: "Common",
        ranges: 159,
        scalars: 8585,
        hash: 0x880c24c41da47e4b,
    },
    U16Prop {
        name: "Inherited",
        ranges: 28,
        scalars: 558,
        hash: 0x0c0fdfb37589899b,
    },
];

/// The seven scalars the Unicode 17.0 `emoji-data.txt` adds to `Emoji`; all absent here.
pub(crate) static U16_EMOJI_17: [u32; 7] = [128728, 129674, 129678, 129736, 129741, 129770, 129775];

/// Half-open `Chars` ranges as flat inclusive `[lo0, hi0, ...]` pairs.
pub(crate) fn u16_flat(cs: &[Chars]) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for i in 0..cs.len() {
        let c = cs[i];
        out.push(c.lo as u32);
        out.push((c.hi - 1) as u32);
    }
    out
}

/// Scalars in a flat inclusive `[lo0, hi0, ...]` table.
pub(crate) fn u16_scalars(rs: &[u32]) -> usize {
    let mut total: usize = 0;
    for i in 0..rs.len() / 2 {
        total += (rs[i * 2 + 1] as usize - rs[i * 2] as usize + 1);
    }
    total
}

/// Scalars in a flat inclusive table minus U+0000: the count a line-based `rg` sweep reports,
/// because a file of one scalar per line cannot carry NUL as content.
pub(crate) fn u16_scalars_line(rs: &[u32]) -> usize {
    let total = u16_scalars(rs);
    if rs.len() >= 2 && rs[0] == 0 {
        total - 1
    } else {
        total
    }
}

/// Whether flat inclusive table `rs` contains scalar `c`.
pub(crate) fn u16_contains(rs: &[u32], c: u32) -> bool {
    let mut lo: usize = 0;
    let mut hi = rs.len() / 2;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let a = rs[mid * 2];
        let b = rs[mid * 2 + 1];
        if c < a {
            hi = mid;
        } else if c > b {
            lo = mid + 1;
        } else {
            return true;
        }
    }
    false
}

#[test]
fn every_binary_property_table_is_exactly_what_rg_15_2_0_answers() {
    assert_eq!(U16_PROPS.len(), 67);
    for k in 0..U16_PROPS.len() {
        let oracle = &U16_PROPS[k];
        let norm = normalize_prop_name(oracle.name);
        assert!(has_script(&norm));
        let Some(flat) = lookup_script(&norm) else {
            unreachable!();
            return;
        };
        assert_eq!(flat.len() % 2, 0);
        assert_eq!(flat.len() / 2, oracle.ranges);
        assert_eq!(u16_scalars(&flat[..]), oracle.scalars);
        assert_eq!(u16_hash(&flat[..]), oracle.hash);
        // Sorted, strictly disjoint, surrogate-free.
        let mut prev_hi: u32 = 0;
        for i in 0..flat.len() / 2 {
            let lo = flat[i * 2];
            let hi = flat[i * 2 + 1];
            assert!(lo <= hi && hi <= 0x10FFFF);
            assert!(hi < 0xD800 || lo > 0xDFFF);
            if i > 0 {
                assert!(prev_hi as usize + 1 < lo as usize);
            }
            prev_hi = hi;
        }
    }
}

#[test]
fn every_ucd_16_0_0_binary_property_alias_names_its_long_name_s_table() {
    assert_eq!(U16_ALIASES.len(), 124);
    for k in 0..U16_ALIASES.len() {
        let row = &U16_ALIASES[k];
        let Some(short) = lookup_script(row.alias) else {
            unreachable!();
            return;
        };
        let Some(long) = lookup_script(row.of) else {
            unreachable!();
            return;
        };
        assert_eq!(short.len(), long.len());
        assert_eq!(u16_hash(&short[..]), u16_hash(&long[..]));
    }
}

#[test]
fn scx_common_is_the_script_extensions_set_not_the_script_set() {
    let Some(scx_chars) = lookup_script_ext_chars("scx=Common") else {
        unreachable!();
        return;
    };
    let Some(sc_chars) = lookup_script_chars("Common") else {
        unreachable!();
        return;
    };
    let scx = u16_flat(&scx_chars);
    let sc = u16_flat(&sc_chars);
    // Scripts.txt keeps 9,053 scalars in 174 ranges; 468 of them name explicit scripts in
    // ScriptExtensions.txt, so the extension set is 8,585 scalars in 159 ranges (8,584 for a
    // NUL-free line-based sweep).
    assert_eq!(u16_scalars(&sc[..]), 9053);
    assert_eq!(sc.len() / 2, 174);
    assert_eq!(u16_scalars(&scx[..]), 8585);
    assert_eq!(u16_scalars_line(&scx[..]), 8584);
    assert_eq!(scx.len() / 2, 159);
    assert_eq!(u16_hash(&scx[..]), 0x880c_24c4_1da4_7e4b);
    // U+00B7 MIDDLE DOT is Common by Script, but Latin/Greek/Han/... by Script_Extensions.
    assert!(u16_contains(&sc[..], 0x00B7));
    assert!(!u16_contains(&scx[..], 0x00B7));
    assert!(u16_contains(&scx[..], 0x0000));
    assert!(u16_contains(&scx[..], 0x1F600));
}

#[test]
fn scx_inherited_is_the_script_extensions_set_not_the_script_set() {
    let Some(scx_chars) = lookup_script_ext_chars("scx=Inherited") else {
        unreachable!();
        return;
    };
    let Some(sc_chars) = lookup_script_chars("Inherited") else {
        unreachable!();
        return;
    };
    let scx = u16_flat(&scx_chars);
    let sc = u16_flat(&sc_chars);
    // Scripts.txt keeps 657 scalars in 29 ranges; 99 of them name explicit scripts, so the
    // extension set is 558 scalars in 28 ranges.
    assert_eq!(u16_scalars(&sc[..]), 657);
    assert_eq!(sc.len() / 2, 29);
    assert_eq!(u16_scalars(&scx[..]), 558);
    assert_eq!(scx.len() / 2, 28);
    assert_eq!(u16_hash(&scx[..]), 0x0c0f_dfb3_7589_899b);
    // U+0342 COMBINING GREEK PERISPOMENI is Inherited by Script and Greek by Script_Extensions.
    assert!(u16_contains(&sc[..], 0x0342));
    assert!(!u16_contains(&scx[..], 0x0342));
    assert!(u16_contains(&scx[..], 0x030F));
}

#[test]
fn emoji_is_unicode_16_0_0_the_seven_unicode_17_0_additions_are_absent() {
    let Some(emoji) = lookup_script("Emoji") else {
        unreachable!();
        return;
    };
    assert_eq!(emoji.len() / 2, 150);
    assert_eq!(u16_scalars(&emoji[..]), 1431);
    for k in 0..U16_EMOJI_17.len() {
        assert!(!u16_contains(&emoji[..], U16_EMOJI_17[k]));
    }
    // U+1FA8A is the first Unicode 17.0 addition; U+1F600 and U+263A are Unicode 16.0.0 emoji.
    assert!(!u16_contains(&emoji[..], 0x1FA8A));
    assert!(u16_contains(&emoji[..], 0x1F600));
    assert!(u16_contains(&emoji[..], 0x263A));
    assert!(u16_contains(&emoji[..], 0x1FAE9));
    // Unicode 16.0.0 addition
}

#[test]
fn the_parser_resolves_every_unicode_16_0_0_binary_property_escape() {
    assert!(u16_whole("\\p{ID_Start}+", "Aα"));
    assert!(!u16_whole("\\p{ID_Start}", "1"));
    assert!(u16_whole("\\p{XID_Continue}+", "a_1"));
    assert!(u16_whole("\\p{Math}", "+"));
    assert!(u16_whole("\\p{Cased}", "A") && u16_whole("\\p{Cased}", "a"));
    assert!(!u16_whole("\\p{Cased}", "1"));
    assert!(u16_whole("\\p{Changes_When_Casemapped}", "a"));
    assert!(u16_whole("\\p{Default_Ignorable_Code_Point}", "︀"));
    assert!(!u16_whole("\\p{Default_Ignorable_Code_Point}", "a"));
    assert!(u16_whole("\\p{Grapheme_Extend}", "́"));
    assert!(u16_whole("\\p{Radical}", "⼀"));
    assert!(u16_whole("\\p{Regional_Indicator}", "🇦"));
    assert!(u16_whole("\\p{Unified_Ideograph}", "中"));
    assert!(u16_whole("\\p{White_Space}", " ") && !u16_whole("\\p{White_Space}", "\u{200b}"));
    assert!(u16_any("\\p{Emoji}", "😀"));
    assert!(!u16_any("\\p{Emoji}", "🪊"));
    assert!(u16_any("\\P{Emoji}", "🪊"));
    assert!(!u16_any("\\P{Emoji}", "😀"));
    // Short aliases reach the same sets, and `scx=` keeps the extension semantics.
    assert!(u16_any("\\p{alpha}", "α") && u16_any("\\p{Alpha}", "α"));
    assert!(u16_any("\\p{IDS}", "α"));
    assert!(!u16_any("\\p{scx=Common}", "·"));
    assert!(u16_any("\\P{scx=Common}", "·"));
    assert!(u16_any("\\p{scx=Inherited}", "̏"));
    assert!(!u16_any("\\p{scx=Inherited}", "͂"));
    // Unknown and non-binary names are still refused.
    assert!(!u16_any("\\p{NoSuchProperty}", "a"));
    assert!(!u16_any("\\p{InCB}", "a"));
}

#[test]
fn gc_mask_long_resolves_cs_and_surrogate_to_bit_27() {
    assert_eq!(gc_mask_long("Cs"), (1 << 27));
    assert_eq!(gc_mask_long("Surrogate"), (1 << 27));
    assert_eq!(gc_mask_long("gc=Cs"), (1 << 27));
    assert_eq!(gc_mask_long("General_Category=Surrogate"), (1 << 27));
}
