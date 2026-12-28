use crate::*;

// FTS5 virtual tables (SQLite FTS5 v4 shadow-table format, including V2
// `contentless_delete=1` tombstones).
//
// Supported DDL:
//   CREATE VIRTUAL TABLE [IF NOT EXISTS] [main.]name USING fts5(
//       col1, col2, ...
//       [, content='' | content='base_table']
//       [, content_rowid='id_col']
//       [, contentless_delete=0 | 1]
//       [, tokenize='[porter] [unicode61 [remove_diacritics 0|1|2]]']
//       [, columnsize=1]
//       [, detail=full]
//   )
//
// Shadow tables follow SQLite's exact FTS5 v4 schema (`<t>_data`, `<t>_idx`,
// `<t>_docsize`, `<t>_config`, plus `<t>_content` for default content-bearing
// tables), and all shadow-table edits flow through `change_cell` so
// transactions, savepoints, rollback, and WAL stay atomic.
pub const FTS_VERSION: i64 = 4;

pub const FTS_DEFAULT_PGSZ: u64 = 4050;

pub const FTS_MIN_PGSZ: u64 = 32;

pub const FTS_MAX_PGSZ: u64 = 65_500;

pub const FTS_MAX_COLS: u64 = 1024;

pub const FTS_MAX_SEGID: u64 = 65_535;

pub const FTS_MAX_SEGMENTS: u64 = 2000;

pub const FTS_MERGE_FANIN: u64 = 16;

pub const FTS_TERM_PREFIX: u8 = 0x30;

pub const FTS_AVG_ROWID: i64 = 1;

pub const FTS_STRUCT_ROWID: i64 = 10;

pub const FTS_MAX_TOKEN_BYTES: u64 = 32_768;

#[derive(Clone, Debug)]
pub enum FtsContent {
    Normal,
    Contentless,
    ContentlessDelete,
    External(Str),
}

#[derive(Clone, Debug)]
pub struct FtsTable {
    pub name: Str,
    pub cols: Vec<Str>,
    pub content: FtsContent,
    pub content_rowid: Str,
    pub tokenizer: FtsTokenizer,
    pub sql: Str,
    /// Binding shape for DML: declared columns `0..k`, hidden command column
    /// `k` (named `name`), and hidden `rank` column `k + 1`.
    pub shape: Table,
}

#[derive(Clone, Copy, Debug)]
pub struct FtsConstraint {
    pub col_filter: Option<u32>,
    pub query_idx: u64,
    /// Multiplicity of identical AND-joined MATCH terms for BM25 scoring.
    pub repeats: u64,
}

/// Pre-reduced constant RHS for comparisons against an integer FTS5 `rowid`
/// (no TEXT/BLOB bytes retained, so repeated huge bound parameters never copy).
#[derive(Clone, Copy, Debug)]
pub enum FtsRowidKey {
    Null,
    Int(i64),
    Real(f64),
    AboveInt,
}

#[derive(Debug)]
pub enum FtsRowidPred {
    Cmp(u8, FtsRowidKey),
    Between(FtsRowidKey, FtsRowidKey, bool),
    InVals(Vec<FtsRowidKey>, bool),
    AlwaysFalse,
}

#[derive(Debug)]
pub struct FtsSourcePlan {
    pub source_idx: u64,
    pub constraints: Vec<FtsConstraint>,
    /// Shared deduplicated MATCH query bytes for this query (stored on `plans[0]`).
    pub queries: Vec<Vec<u8>>,
    /// Bytes charged to `Scope.retained` for `queries` (stored on `plans[0]`, refunded in `run_query`).
    pub query_retained: u64,
    pub need_cols: Vec<bool>,
    pub rowid_preds: Vec<FtsRowidPred>,
    /// Pushed single-source `(offset, limit, desc)` slice in `rowid` order;
    /// when set, `q.offset` is cleared to `0` so skipped rows are not projected.
    pub rowid_slice: Option<(u64, Option<u64>, bool)>,
    /// First-argument expression nodes of lowered `CoreFn.FtsBm25` calls targeting this source.
    pub bm25_args: Vec<ExprId>,
    /// First-argument expression nodes of unlowered `bm25(tbl COLLATE ...)` calls
    /// bound to this source's `.Rowid` slot without allocating a stats column.
    pub bm25_collated_args: Vec<ExprId>,
}

#[derive(Debug)]
pub struct FtsShadows {
    pub data: TreeSpec,
    pub idx: TreeSpec,
    pub docsize: TreeSpec,
    pub config: TreeSpec,
    pub content: Option<TreeSpec>,
    pub data_ti: u64,
    pub idx_ti: u64,
    pub docsize_ti: u64,
    pub config_ti: u64,
    pub content_ti: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct FtsConfig {
    pub version: i64,
    pub pgsz: u64,
    pub has_version: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct FtsSeg {
    pub segid: u64,
    pub pgno_first: u64,
    pub pgno_last: u64,
    pub origin1: u64,
    pub origin2: u64,
    pub n_pg_tombstone: u64,
    pub n_entry_tombstone: u64,
    pub n_entry: u64,
}

#[derive(Debug)]
pub struct FtsLevel {
    pub n_merge: u64,
    pub segs: Vec<FtsSeg>,
}

#[derive(Debug)]
pub struct FtsStruct {
    pub cookie: u32,
    pub n_write: u64,
    pub is_v2: bool,
    pub origin_cntr: u64,
    pub levels: Vec<FtsLevel>,
}

#[derive(Clone, Debug)]
pub struct FtsAvg {
    pub n_row: u64,
    pub sums: Vec<u64>,
}

#[derive(Debug)]
pub struct FtsPhrase {
    pub tokens: Vec<Vec<u8>>,
    pub prefix: bool,
}

#[derive(Debug)]
pub struct FtsRawPosting {
    pub term: Vec<u8>,
    pub rowid: i64,
    pub seg_rank: u32,
    pub delete: bool,
    pub has_pos: bool,
    pub poslist: Vec<u8>,
}

/// One posting per distinct (term, rowid). The previous posting's end
/// is this posting's start in the append-only position buffer. Both
/// indices fit in u32: a batch plus one document is below 2^32 bytes.
#[derive(Clone, Copy, Debug)]
pub struct FtsPosting {
    pub rowid: i64,
    pub term: u32,
    pub end: u32,
}

#[derive(Debug)]
pub struct FtsTerms {
    pub ids: SecureMap<Vec<u8>, u8>,
    pub posts: Vec<FtsPosting>,
    pub positions: Bytes,
    pub delete: bool,
}

#[derive(Debug)]
pub struct FtsTokenHit {
    pub rowid: i64,
    /// Packed `(col << 32) | pos` when phrase/column filtering needs positions.
    pub positions: Vec<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct FtsDocTok {
    pub term: u32,
    pub col: u32,
    pub pos: u32,
}

#[derive(Debug)]
pub struct FtsLeafPage {
    pub bytes: Vec<u8>,
    pub roff: u64,
    pub sz: u64,
    pub offs: Vec<u64>,
}

#[derive(Debug)]
pub struct FtsDocReader {
    pub segid: u64,
    pub pgno_last: u64,
    pub pg: u64,
    pub page: FtsLeafPage,
    pub pos: u64,
    pub end: u64,
    pub can_continue: bool,
    pub on_cont: bool,
    pub cont_roff: u64,
}

#[derive(Debug)]
pub struct FtsSegCursor {
    pub dr: FtsDocReader,
    pub tomb: FtsTombCache,
    pub ti: u64,
    pub cur_term: Vec<u8>,
    pub in_term: bool,
    pub start_pg: u64,
    pub first_row: bool,
    pub prev_rowid: i64,
    pub rank: u32,
    pub done: bool,
    pub rowid: i64,
    pub delete: bool,
    pub has_pos: bool,
    pub poslist: Vec<u8>,
}

#[derive(Debug)]
pub struct FtsPageBuilder {
    pub segid: u64,
    pub pgsz: u64,
    pub pgno: u64,
    pub buf: Bytes,
    pub term_offs: Vec<u64>,
    pub first_term: Vec<u8>,
    pub prev_term: Vec<u8>,
    pub roff: u64,
    pub footer_bytes: u64,
    pub last_term_off: u64,
    pub on_cont_page: bool,
    pub cont_rowid_written: bool,
}

// Generated from SQLite unicode61 (remove_diacritics=1), verified across all 1,112,063
// non-surrogate non-NUL Unicode scalar values (identical in SQLite 3.45.1 and 3.55.0).
// Packed as (lo << 12) | (hi - lo).
pub const FTS_SEP_RANGES: [u32; 407] = [
    0x00080029, 0x000ab006, 0x000b4000, 0x000b6002, 0x000bb000, 0x000bf000, 0x000d7000, 0x000f7000,
    0x002c2003, 0x002d200d, 0x002e5006, 0x002ed000, 0x002ef010, 0x00305000, 0x0030d001, 0x00310000,
    0x00312008, 0x0031c006, 0x00329003, 0x0032f000, 0x0033203d, 0x00375000, 0x0037e000, 0x00384001,
    0x00387000, 0x003f6000, 0x00482007, 0x0055a005, 0x00589001, 0x0058f000, 0x00591036, 0x005f3001,
    0x00600004, 0x00606015, 0x0061e001, 0x0064b014, 0x0066a003, 0x00670000, 0x006d4000, 0x006d600e,
    0x006e7006, 0x006fd001, 0x0070000d, 0x0070f000, 0x00711000, 0x0073001a, 0x007a600a, 0x007eb008,
    0x007f6003, 0x00816003, 0x0081b008, 0x00825002, 0x00829004, 0x0083000e, 0x00859002, 0x0085e000,
    0x008e401a, 0x00900003, 0x0093a002, 0x0093e011, 0x00951006, 0x00962003, 0x00970000, 0x00981002,
    0x009bc000, 0x009be006, 0x009c7001, 0x009cb002, 0x009d7000, 0x009e2001, 0x009f2001, 0x009fa001,
    0x00a01002, 0x00a3c000, 0x00a3e004, 0x00a47001, 0x00a4b002, 0x00a51000, 0x00a70001, 0x00a75000,
    0x00a81002, 0x00abc000, 0x00abe007, 0x00ac7002, 0x00acb002, 0x00ae2001, 0x00af0001, 0x00b01002,
    0x00b3c000, 0x00b3e006, 0x00b47001, 0x00b4b002, 0x00b56001, 0x00b62001, 0x00b70000, 0x00b82000,
    0x00bbe004, 0x00bc6002, 0x00bca003, 0x00bd7000, 0x00bf3007, 0x00c01002, 0x00c3e006, 0x00c46002,
    0x00c4a003, 0x00c55001, 0x00c62001, 0x00c7f000, 0x00c82001, 0x00cbc000, 0x00cbe006, 0x00cc6002,
    0x00cca003, 0x00cd5001, 0x00ce2001, 0x00d02001, 0x00d3e006, 0x00d46002, 0x00d4a003, 0x00d57000,
    0x00d62001, 0x00d79000, 0x00d82001, 0x00dca000, 0x00dcf005, 0x00dd6000, 0x00dd8007, 0x00df2002,
    0x00e31000, 0x00e34006, 0x00e3f000, 0x00e47008, 0x00e5a001, 0x00eb1000, 0x00eb4005, 0x00ebb001,
    0x00ec8005, 0x00f0101e, 0x00f3400b, 0x00f71016, 0x00f8d00a, 0x00f99023, 0x00fbe00e, 0x00fce00c,
    0x0102b013, 0x0104a005, 0x01056003, 0x0105e002, 0x01062002, 0x01067006, 0x01071003, 0x0108200b,
    0x0108f000, 0x0109a005, 0x010fb000, 0x0135d00b, 0x01390009, 0x01400000, 0x0166d001, 0x01680000,
    0x0169b001, 0x016eb002, 0x01712002, 0x01732004, 0x01752001, 0x01772001, 0x017b4022, 0x017d8003,
    0x017dd000, 0x0180000e, 0x018a9000, 0x0192000b, 0x0193000b, 0x01940000, 0x01944001, 0x019b0010,
    0x019c8001, 0x019de021, 0x01a17004, 0x01a1e001, 0x01a55009, 0x01a6001c, 0x01a7f000, 0x01aa0006,
    0x01aa8005, 0x01b00004, 0x01b34010, 0x01b5a022, 0x01b80002, 0x01ba100c, 0x01be600d, 0x01bfc003,
    0x01c24013, 0x01c3b004, 0x01c7e001, 0x01cc0007, 0x01cd0018, 0x01ced000, 0x01cf2002, 0x01dc0026,
    0x01dfc003, 0x01fbd000, 0x01fbf002, 0x01fcd002, 0x01fdd002, 0x01fed002, 0x01ffd001, 0x02000064,
    0x0206a005, 0x0207a004, 0x0208a004, 0x020a0019, 0x020d0020, 0x02100001, 0x02103003, 0x02108001,
    0x02114000, 0x02116002, 0x0211e005, 0x02125000, 0x02127000, 0x02129000, 0x0212e000, 0x0213a001,
    0x02140004, 0x0214a003, 0x0214f000, 0x02190263, 0x02400026, 0x0244000a, 0x0249c04d, 0x025001ff,
    0x02701074, 0x027943b8, 0x02b50009, 0x02ce5005, 0x02cef002, 0x02cf9003, 0x02cfe001, 0x02d70000,
    0x02d7f000, 0x02de004e, 0x02e3000b, 0x02e80019, 0x02e9b058, 0x02f000d5, 0x02ff000b, 0x03000004,
    0x03008018, 0x0302a006, 0x03036001, 0x0303d002, 0x03099003, 0x030a0000, 0x030fb000, 0x03190001,
    0x03196009, 0x031c0023, 0x0320001e, 0x0322a01d, 0x03250000, 0x0326001f, 0x0328a026, 0x032c003e,
    0x033000ff, 0x04dc003f, 0x0a490036, 0x0a4fe001, 0x0a60d002, 0x0a66f00f, 0x0a69f000, 0x0a6f0007,
    0x0a700016, 0x0a720001, 0x0a789001, 0x0a802000, 0x0a806000, 0x0a80b000, 0x0a823008, 0x0a836003,
    0x0a874003, 0x0a880001, 0x0a8b4010, 0x0a8ce001, 0x0a8e0011, 0x0a8f8002, 0x0a926009, 0x0a94700c,
    0x0a95f000, 0x0a980003, 0x0a9b301a, 0x0a9de001, 0x0aa2900d, 0x0aa43000, 0x0aa4c001, 0x0aa5c003,
    0x0aa77002, 0x0aa7b000, 0x0aab0000, 0x0aab2002, 0x0aab7001, 0x0aabe001, 0x0aac1000, 0x0aade001,
    0x0aaeb006, 0x0aaf5001, 0x0abe300a, 0x0fb1e000, 0x0fb29000, 0x0fbb200f, 0x0fd3e001, 0x0fdfc001,
    0x0fe00019, 0x0fe20006, 0x0fe30022, 0x0fe54012, 0x0fe68003, 0x0feff000, 0x0ff0100e, 0x0ff1a006,
    0x0ff3b005, 0x0ff5b00a, 0x0ffe0006, 0x0ffe8006, 0x0fff9006, 0x10100002, 0x10137008, 0x10179010,
    0x1019000b, 0x101d002d, 0x1039f000, 0x103d0000, 0x10857000, 0x1091f000, 0x1093f000, 0x10a01002,
    0x10a05001, 0x10a0c003, 0x10a38002, 0x10a3f000, 0x10a50008, 0x10a7f000, 0x10b39006, 0x11000002,
    0x11038015, 0x11080002, 0x110b0011, 0x11100002, 0x1112700d, 0x11140003, 0x11180002, 0x111b300d,
    0x111c5003, 0x116ab00c, 0x12470003, 0x16f5102d, 0x16f8f003, 0x1d0000f5, 0x1d100026, 0x1d1290b4,
    0x1d200045, 0x1d300056, 0x1d6c1000, 0x1d6db000, 0x1d6fb000, 0x1d715000, 0x1d735000, 0x1d74f000,
    0x1d76f000, 0x1d789000, 0x1d7a9000, 0x1d7c3000, 0x1eef0001, 0x1f00002b, 0x1f030063, 0x1f0a000e,
    0x1f0b100d, 0x1f0c100e, 0x1f0d100e, 0x1f11001e, 0x1f13003b, 0x1f17002a, 0x1f1e601c, 0x1f21002a,
    0x1f240008, 0x1f250001, 0x1f300020, 0x1f330005, 0x1f337045, 0x1f380013, 0x1f3a0024, 0x1f3c6004,
    0x1f3e0010, 0x1f40003e, 0x1f440000, 0x1f4420b5, 0x1f4f9003, 0x1f50003d, 0x1f540003, 0x1f550017,
    0x1f5fb045, 0x1f64500a, 0x1f680045, 0x1f700073, 0xe0001000, 0xe002005f, 0xe01000ef,
];

// Packed as (start << 36) | (span << 26) | (kind << 24) | val:
//   kind 0: constant target `val` for start..=start+span
//   kind 1: stride-1 signed 24-bit delta `val` for start..=start+span
//   kind 2: stride-2 signed 24-bit delta `val` for start, start+2, ..., start+2*span
pub const FTS_MAP_RUNS: [u64; 271] = [
    0x00000b50000003bc,
    0x00000c0014000061,
    0x00000c60000000e6,
    0x00000c7000000063,
    0x00000c800c000065,
    0x00000cc00c000069,
    0x00000d00000000f0,
    0x00000d1005ffff9d,
    0x00000d300c00006f,
    0x00000d80000000f8,
    0x00000d900c000075,
    0x00000dd000000079,
    0x00000de0000000fe,
    0x00000e0014000061,
    0x00000e7000000063,
    0x00000e800c000065,
    0x00000ec00c000069,
    0x00000f1005ffff7d,
    0x00000f300c00006f,
    0x00000f900c000075,
    0x00000fd000000079,
    0x00000ff000000079,
    0x0000100014000061,
    0x000010601c000063,
    0x000010e004000064,
    0x0000110000000111,
    0x0000112024000065,
    0x000011c01c000067,
    0x0000124004000068,
    0x0000126000000127,
    0x0000128020000069,
    0x0000132000000133,
    0x000013400400006a,
    0x000013600400006b,
    0x000013901400006c,
    0x000013f006000001,
    0x000014301400006e,
    0x000014a00000014b,
    0x000014c01400006f,
    0x0000152000000153,
    0x0000154014000072,
    0x000015a01c000073,
    0x000016200c000074,
    0x0000166000000167,
    0x000016802c000075,
    0x0000174004000077,
    0x0000176008000079,
    0x000017901400007a,
    0x000017f000000073,
    0x0000181000000253,
    0x0000182006000001,
    0x0000186000000254,
    0x0000187000000188,
    0x00001890050000cd,
    0x000018b00000018c,
    0x000018e0000001dd,
    0x000018f000000259,
    0x000019000000025b,
    0x0000191000000192,
    0x0000193000000260,
    0x0000194000000263,
    0x0000196000000269,
    0x0000197000000268,
    0x0000198000000199,
    0x000019c00000026f,
    0x000019d000000272,
    0x000019f000000275,
    0x00001a000400006f,
    0x00001a2006000001,
    0x00001a6000000280,
    0x00001a70000001a8,
    0x00001a9000000283,
    0x00001ac0000001ad,
    0x00001ae000000288,
    0x00001af004000075,
    0x00001b10050000d9,
    0x00001b3006000001,
    0x00001b7000000292,
    0x00001b80000001b9,
    0x00001bc0000001bd,
    0x00001c40040001c6,
    0x00001c70040001c9,
    0x00001ca0040001cc,
    0x00001cd004000061,
    0x00001cf004000069,
    0x00001d100400006f,
    0x00001d3004000075,
    0x00001d500e000001,
    0x00001de00e000001,
    0x00001e6004000067,
    0x00001e800400006b,
    0x00001ea00400006f,
    0x00001ec006000001,
    0x00001f000000006a,
    0x00001f10040001f3,
    0x00001f4004000067,
    0x00001f6000000195,
    0x00001f70000001bf,
    0x00001f800400006e,
    0x00001fa00a000001,
    0x000020000c000061,
    0x000020400c000065,
    0x000020800c000069,
    0x000020c00c00006f,
    0x000021000c000072,
    0x000021400c000075,
    0x0000218004000073,
    0x000021a004000074,
    0x000021c00000021d,
    0x000021e004000068,
    0x000022000000019e,
    0x0000222006000001,
    0x0000226004000061,
    0x0000228004000065,
    0x000022a006000001,
    0x000022e00400006f,
    0x0000230000000231,
    0x0000232004000079,
    0x000023a000002c65,
    0x000023b00000023c,
    0x000023d00000019a,
    0x000023e000002c66,
    0x0000241000000242,
    0x0000243000000180,
    0x0000244000000289,
    0x000024500000028c,
    0x0000246012000001,
    0x0000370006000001,
    0x0000376000000377,
    0x00003860000003ac,
    0x0000388009000025,
    0x000038c0000003cc,
    0x000038e00500003f,
    0x0000391041000020,
    0x00003a3021000020,
    0x00003c20000003c3,
    0x00003cf0000003d7,
    0x00003d00000003b2,
    0x00003d10000003b8,
    0x00003d50000003c6,
    0x00003d60000003c0,
    0x00003d802e000001,
    0x00003f00000003ba,
    0x00003f10000003c1,
    0x00003f40000003b8,
    0x00003f50000003b5,
    0x00003f70000003f8,
    0x00003f90000003f2,
    0x00003fa0000003fb,
    0x00003fd009ffff7e,
    0x000040003d000050,
    0x000041007d000020,
    0x0000460042000001,
    0x000048a06a000001,
    0x00004c00000004cf,
    0x00004c101a000001,
    0x00004d00ae000001,
    0x0000531095000030,
    0x00010a0095001c60,
    0x00010c7000002d27,
    0x00010cd000002d2d,
    0x0001e00004000061,
    0x0001e02014000062,
    0x0001e08000001e09,
    0x0001e0a024000064,
    0x0001e14006000001,
    0x0001e1800c000065,
    0x0001e1c000001e1d,
    0x0001e1e004000066,
    0x0001e20004000067,
    0x0001e22024000068,
    0x0001e2c004000069,
    0x0001e2e000001e2f,
    0x0001e3001400006b,
    0x0001e3600400006c,
    0x0001e38000001e39,
    0x0001e3a00c00006c,
    0x0001e3e01400006d,
    0x0001e4401c00006e,
    0x0001e4c00e000001,
    0x0001e5400c000070,
    0x0001e5800c000072,
    0x0001e5c000001e5d,
    0x0001e5e004000072,
    0x0001e6000c000073,
    0x0001e6400a000001,
    0x0001e6a01c000074,
    0x0001e72014000075,
    0x0001e78006000001,
    0x0001e7c00c000076,
    0x0001e80024000077,
    0x0001e8a00c000078,
    0x0001e8e004000079,
    0x0001e9001400007a,
    0x0001e96000000068,
    0x0001e97000000074,
    0x0001e98000000077,
    0x0001e99000000079,
    0x0001e9b000000073,
    0x0001e9e0000000df,
    0x0001ea000c000061,
    0x0001ea4026000001,
    0x0001eb8014000065,
    0x0001ebe012000001,
    0x0001ec800c000069,
    0x0001ecc00c00006f,
    0x0001ed0026000001,
    0x0001ee400c000075,
    0x0001ee8012000001,
    0x0001ef201c000079,
    0x0001efa00a000001,
    0x0001f0801dfffff8,
    0x0001f18015fffff8,
    0x0001f2801dfffff8,
    0x0001f3801dfffff8,
    0x0001f48015fffff8,
    0x0001f5900efffff8,
    0x0001f6801dfffff8,
    0x0001f8801dfffff8,
    0x0001f9801dfffff8,
    0x0001fa801dfffff8,
    0x0001fb8005fffff8,
    0x0001fba005ffffb6,
    0x0001fbc000001fb3,
    0x0001fbe0000003b9,
    0x0001fc800dffffaa,
    0x0001fcc000001fc3,
    0x0001fd8005fffff8,
    0x0001fda005ffff9c,
    0x0001fe8005fffff8,
    0x0001fea005ffff90,
    0x0001fec000001fe5,
    0x0001ff8005ffff80,
    0x0001ffa005ffff82,
    0x0001ffc000001ff3,
    0x00021260000003c9,
    0x000212a00000006b,
    0x000212b000000061,
    0x000213200000214e,
    0x000216003d000010,
    0x0002183000002184,
    0x0002c000b9000030,
    0x0002c60000002c61,
    0x0002c6200000026b,
    0x0002c63000001d7d,
    0x0002c6400000027d,
    0x0002c6700a000001,
    0x0002c6d000000251,
    0x0002c6e000000271,
    0x0002c6f000000250,
    0x0002c70000000252,
    0x0002c72000002c73,
    0x0002c75000002c76,
    0x0002c7e005ffd5c1,
    0x0002c800c6000001,
    0x0002ceb006000001,
    0x0002cf2000002cf3,
    0x000a64005a000001,
    0x000a68002e000001,
    0x000a72201a000001,
    0x000a73207a000001,
    0x000a779006000001,
    0x000a77d000001d79,
    0x000a77e012000001,
    0x000a78b00000a78c,
    0x000a78d000000265,
    0x000a790006000001,
    0x000a7a0012000001,
    0x000a7aa000000266,
    0x000ff21065000020,
    0x001040009d000028,
];

// ---- unicode61 tokenizer ------------------------------------------------------
#[inline]
pub fn fts_is_diacritic(cp: u32) -> bool {
    if cp < 0x300 || cp > 0x331 {
        return false;
    }
    (cp <= 0x304)
        || (cp >= 0x306 && cp <= 0x30c)
        || cp == 0x30f
        || cp == 0x311
        || cp == 0x31b
        || (cp >= 0x323 && cp <= 0x328)
        || cp == 0x32d
        || cp == 0x32e
        || cp >= 0x330
}

pub fn fts_is_sep(cp: u32) -> bool {
    if cp < 0x80 {
        return !((cp >= 48 && cp <= 57) || (cp >= 65 && cp <= 90) || (cp >= 97 && cp <= 122));
    }
    let mut lo: u64 = 0;
    let mut hi = FTS_SEP_RANGES.len() as u64;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let entry = FTS_SEP_RANGES[mid as usize];
        let start = entry >> 12u32;
        if start <= cp {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo == 0 {
        return false;
    }
    let entry = FTS_SEP_RANGES[(lo - 1) as usize];
    let start = entry >> 12u32;
    let span = entry & 0xfff;
    cp <= start + span
}

pub fn fts_fold_cp(cp: u32) -> u32 {
    if cp < 0x80 {
        return if cp >= 65 && cp <= 90 { cp + 32 } else { cp };
    }
    let mut lo: u64 = 0;
    let mut hi = FTS_MAP_RUNS.len() as u64;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let start = (FTS_MAP_RUNS[mid as usize] >> 36u64) as u32;
        if start <= cp {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo == 0 {
        return cp;
    }
    let entry = FTS_MAP_RUNS[(lo - 1) as usize];
    let start = (entry >> 36u64) as u32;
    let span = ((entry >> 26u64) & 0x3ff) as u32;
    let kind = ((entry >> 24u64) & 0x3) as u32;
    let val = (entry & 0xff_ffff) as i64;
    if kind == 0 {
        return if cp <= start + span { val as u32 } else { cp };
    }
    let delta = if val >= 0x80_0000 {
        val - 0x100_0000
    } else {
        val
    };
    if kind == 1 {
        return if cp <= start + span {
            (cp as i64 + delta) as u32
        } else {
            cp
        };
    }
    if cp <= start + span * 2 && ((cp - start) & 1) == 0 {
        return (cp as i64 + delta) as u32;
    }
    cp
}

pub const FTS_UTF8_TRANS1: [u8; 64] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f,
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x00, 0x01, 0x02, 0x03, 0x00, 0x01, 0x00, 0x00,
];

/// Decode one codepoint matching SQLite FTS5's `READ_UTF8` macro so invalid or
/// truncated UTF-8 produces identical tokens across both engines.
pub fn fts_decode_utf8(b: &[u8], at: u64) -> (u32, u64) {
    let mut i = at;
    let mut c = b[i as usize] as u32;
    i += 1;
    if c >= 0xc0 {
        c = FTS_UTF8_TRANS1[(c - 0xc0) as u64 as usize] as u32;
        while i < b.len() as u64 && (b[i as usize] & 0xc0) == 0x80 {
            c = ((c & 0x03ff_ffff) << 6u32) | (b[i as usize] & 0x3f) as u32;
            i += 1;
        }
        if c < 0x80 || (c & 0xffff_f800) == 0xd800 || (c & 0xffff_fffe) == 0xfffe {
            c = 0xfffd;
        }
    }
    (c, i)
}

pub fn fts_push_utf8_trunc(out: &mut Vec<u8>, cp: u32) {
    // `out[0]` is `FTS_TERM_PREFIX` (0x30); SQLite truncates the folded token at
    // `FTS_MAX_TOKEN_BYTES` (32,768) raw UTF-8 bytes, matching `WRITE_UTF8`.
    let lim = FTS_MAX_TOKEN_BYTES + 1;
    if out.len() as u64 >= lim {
        return;
    }
    let mut tmp: [u8; 4] = [0, 0, 0, 0];
    let n: u64 = if cp < 0x80 {
        tmp[0] = cp as u8;
        1
    } else if cp < 0x800 {
        tmp[0] = (0xc0 | (cp >> 6u32)) as u8;
        tmp[1] = (0x80 | (cp & 0x3f)) as u8;
        2
    } else if cp < 0x1_0000 {
        tmp[0] = (0xe0 | (cp >> 12u32)) as u8;
        tmp[1] = (0x80 | ((cp >> 6u32) & 0x3f)) as u8;
        tmp[2] = (0x80 | (cp & 0x3f)) as u8;
        3
    } else {
        tmp[0] = (0xf0 | ((cp >> 18u32) & 0x07)) as u8;
        tmp[1] = (0x80 | ((cp >> 12u32) & 0x3f)) as u8;
        tmp[2] = (0x80 | ((cp >> 6u32) & 0x3f)) as u8;
        tmp[3] = (0x80 | (cp & 0x3f)) as u8;
        4
    };
    let mut k: u64 = 0;
    while k < n && (out.len() as u64) < lim {
        out.push(tmp[k as usize]);
        k += 1;
    }
}

/// Tokenize UTF-8 bytes using SQLite `unicode61` (`remove_diacritics` 0/1/2)
/// with optional `porter` stemming. Each emitted token is prefixed with `0x30`
/// ('0') and truncated to 32,768 payload bytes before stemming.
pub fn fts_tokenize_with(
    cfg: FtsTokenizer,
    bytes: &[u8],
    out: &mut Vec<Vec<u8>>,
    retained: &mut u64,
) -> Result<(), Error> {
    let mut cur: Vec<u8> = Vec::new();
    let mut i: u64 = 0;
    while fts_next_token(cfg, bytes, &mut i, &mut cur, retained)? {
        out.push(cur);
        cur = Vec::new();
    }
    Ok(())
}

// The indexer reuses one buffer across tokens; query tokens keep their own.
pub fn fts_next_token(
    cfg: FtsTokenizer,
    bytes: &[u8],
    i: &mut u64,
    cur: &mut Vec<u8>,
    retained: &mut u64,
) -> Result<bool, Error> {
    let strip_marks = cfg.remove_diacritics != 0;
    cur.clear();
    cur.push(FTS_TERM_PREFIX);
    while *i < bytes.len() as u64 {
        let b0 = bytes[*i as usize];
        if b0 < 0x80 {
            if (b0 >= b'a' && b0 <= b'z') || (b0 >= b'0' && b0 <= b'9') {
                if (cur.len() as u64) <= FTS_MAX_TOKEN_BYTES {
                    cur.push(b0);
                }
            } else if b0 >= b'A' && b0 <= b'Z' {
                if (cur.len() as u64) <= FTS_MAX_TOKEN_BYTES {
                    cur.push(b0 + 32);
                }
            } else if cur.len() > 1 {
                *i += 1;
                break;
            }
            *i += 1;
        } else {
            let (cp, next) = fts_decode_utf8(bytes, *i);
            *i = next;
            if fts_is_diacritic(cp) && (strip_marks || cur.len() == 1) {
                continue;
            }
            if fts_is_sep(cp) {
                if cur.len() > 1 {
                    break;
                }
            } else {
                let folded = fts_fold_cp_mode(cp, cfg.remove_diacritics);
                fts_push_utf8_trunc(cur, folded);
            }
        }
    }
    if cur.len() == 1 {
        return Ok(false);
    }
    if cfg.porter {
        fts_porter_stem(cur);
    }
    charge(retained, 32 + cur.len() as u64)?;
    Ok(true)
}

// ---- DDL parsing & shadow names -----------------------------------------------
pub fn fts_parse_tokenizer(val: &str, at: u64) -> Result<FtsTokenizer, Error> {
    let b = val.as_bytes();
    let mut words: Vec<Str> = Vec::new();
    let mut i: u64 = 0;
    while i < b.len() as u64 {
        while i < b.len() as u64 && is_space(b[i as usize]) {
            i += 1;
        }
        if i >= b.len() as u64 {
            break;
        }
        if b[i as usize] == b'\'' {
            i += 1;
            let mut buf: Vec<u8> = Vec::new();
            let mut closed = false;
            while i < b.len() as u64 {
                if b[i as usize] == b'\'' {
                    if i + 1 < b.len() as u64 && b[(i + 1) as usize] == b'\'' {
                        buf.push(b'\'');
                        i += 2;
                    } else {
                        i += 1;
                        closed = true;
                        break;
                    }
                } else {
                    if b[i as usize] == 0 {
                        return Err(Error::Unsupported);
                    }
                    buf.push(b[i as usize]);
                    i += 1;
                }
            }
            if !closed || (i < b.len() as u64 && !is_space(b[i as usize])) {
                return Err(Error::Sql(at));
            }
            let Ok(s) = bytes_to_str(&buf) else {
                return Err(Error::Unsupported);
            };
            words.push(s);
        } else if b[i as usize] == b'"' {
            return Err(Error::Unsupported);
        } else {
            let start = i;
            while i < b.len() as u64 && !is_space(b[i as usize]) {
                let c = b[i as usize];
                let ok = (c >= b'a' && c <= b'z')
                    || (c >= b'A' && c <= b'Z')
                    || (c >= b'0' && c <= b'9')
                    || c == b'_';
                if !ok {
                    return Err(Error::Unsupported);
                }
                i += 1;
            }
            let Ok(s) = bytes_to_str(&b[start as usize..i as usize]) else {
                return Err(Error::Unsupported);
            };
            words.push(s);
        }
        if words.len() > 16 {
            return Err(Error::Unsupported);
        }
    }
    if words.is_empty() {
        return Err(Error::Sql(at));
    }
    let mut wi: u64 = 0;
    let mut porter = false;
    if name_eq(&words[wi as usize], "porter") {
        porter = true;
        wi += 1;
    }
    if wi == words.len() as u64 {
        return Ok(FtsTokenizer {
            porter,
            remove_diacritics: 1,
        });
    }
    if !name_eq(&words[wi as usize], "unicode61") {
        return Err(Error::Unsupported);
    }
    wi += 1;
    let mut rd: u8 = 1;
    while wi < words.len() as u64 {
        if !name_eq(&words[wi as usize], "remove_diacritics") {
            return Err(Error::Unsupported);
        }
        if wi + 1 >= words.len() as u64 {
            return Err(Error::Sql(at));
        }
        let arg = &words[(wi + 1) as usize];
        if arg == "0" {
            rd = 0;
        } else if arg == "1" {
            rd = 1;
        } else if arg == "2" {
            rd = 2;
        } else {
            return Err(Error::Sql(at));
        }
        wi += 2;
    }
    Ok(FtsTokenizer {
        porter,
        remove_diacritics: rd,
    })
}

pub fn fts_build_shape(name: &str, cols: &[Str]) -> Table {
    let mut specs = Vec::with_capacity(cols.len() + 2);
    let mut i: u64 = 0;
    while i < cols.len() as u64 {
        specs.push(result_column(
            Str::from(&*cols[i as usize]),
            Affinity::None,
            Collation::Binary,
            i,
        ));
        i += 1;
    }
    specs.push(result_column(
        Str::from(name),
        Affinity::None,
        Collation::Binary,
        cols.len() as u64,
    ));
    specs.push(result_column(
        "rank".into(),
        Affinity::None,
        Collation::Binary,
        cols.len() as u64 + 1,
    ));
    Table {
        name: name.to_text(),
        root: 0,
        sql: Str::new(),
        cols: specs,
        rowid_alias: None,
        without_rowid: false,
        cluster: None,
        generated: Vec::new(),
        generated_order: Vec::new(),
        autoincrement: None,
    }
}

/// Parse and validate a `CREATE VIRTUAL TABLE ... USING fts5(...)` statement.
/// Returns `(table, if_not_exists)`. Non-FTS5 modules and unsupported options
/// fail `Unsupported`.
pub fn fts_parse_ddl_if(sql: &str) -> Result<(FtsTable, bool), Error> {
    let b = sql.as_bytes();
    if sql.is_empty() {
        return Err(Error::Sql(0));
    }
    if sql.len() as u64 > MAX_SQL_BYTES {
        return Err(Error::Unsupported);
    }
    let mut d = Ddl { b, at: 0 };
    d.expect("CREATE")?;
    if !d.accept("VIRTUAL") {
        return Err(Error::Sql(d.peek().off));
    }
    d.expect("TABLE")?;
    let optional = d.is_word("IF");
    ddl_if_clause(&mut d, true)?;
    let q = ddl_qualified(&mut d)?;
    if let Some(sc) = q.schema
        && !name_eq(&span_text(b, sc), "main")
    {
        return Err(Error::Unsupported);
    }
    let name = span_text(b, q.name);
    if name.is_empty() || name_eq(&name, "rank") {
        return Err(Error::Sql(q.name.off));
    }
    ddl_reserved(&name, q.name.off)?;
    d.expect("USING")?;
    let mod_tok = d.take();
    if !tok_is(b, mod_tok, "fts5") {
        return Err(Error::Unsupported);
    }
    let open = d.peek();
    if !tok_punct(b, open, b'(') {
        return Err(Error::Unsupported);
    }
    let close = find_close_paren(b, open.off);
    if close >= b.len() as u64 || !tok_punct(b, lex_at(b, close), b')') {
        return Err(Error::Sql(open.off));
    }
    ddl_finish(b, close + 1)?;
    let items = split_items(b, open.off + 1, close);
    if items.is_empty() {
        return Err(Error::Unsupported);
    }
    let mut cols: Vec<Str> = Vec::new();
    let mut content = Str::new();
    let mut has_content = false;
    let mut content_rowid = Str::lit("rowid");
    let mut has_rowid = false;
    let mut has_tok = false;
    let mut tokenizer = FtsTokenizer {
        porter: false,
        remove_diacritics: 1,
    };
    let mut has_cd = false;
    let mut contentless_delete = false;
    for &item in items.iter() {
        let mut id = Ddl { b, at: item.0 };
        let t0 = id.take();
        if t0.kind == TK_END || t0.kind == TK_BAD || tok_after(t0) > item.1 {
            return Err(Error::Sql(item.0));
        }
        if !(is_ident_token(t0) || t0.kind == TK_STR) {
            return Err(Error::Sql(t0.off));
        }
        let t1 = id.peek();
        if tok_after(t1) <= item.1 && tok_punct(b, t1, b'=') {
            if t0.kind != TK_IDENT {
                return Err(Error::Unsupported);
            }
            let key = span_text(b, t0);
            let _ = id.take();
            let vt = id.take();
            if vt.kind == TK_END || vt.kind == TK_BAD || tok_after(vt) > item.1 {
                return Err(Error::Sql(t1.off));
            }
            if !(is_ident_token(vt) || vt.kind == TK_STR || vt.kind == TK_NUM) {
                return Err(Error::Unsupported);
            }
            let extra = id.peek();
            if extra.kind != TK_END && extra.off < item.1 {
                return Err(Error::Unsupported);
            }
            let val = span_text(b, vt);
            if name_eq(&key, "content") {
                if has_content {
                    return Err(Error::Sql(t0.off));
                }
                content = val;
                has_content = true;
            } else if name_eq(&key, "content_rowid") {
                if has_rowid {
                    return Err(Error::Sql(t0.off));
                }
                content_rowid = val;
                has_rowid = true;
            } else if name_eq(&key, "contentless_delete") {
                if has_cd {
                    return Err(Error::Sql(t0.off));
                }
                if val == "1" {
                    contentless_delete = true;
                } else if val == "0" {
                    contentless_delete = false;
                } else {
                    return Err(Error::Sql(vt.off));
                }
                has_cd = true;
            } else if name_eq(&key, "tokenize") {
                if has_tok {
                    return Err(Error::Sql(t0.off));
                }
                tokenizer = fts_parse_tokenizer(&val, vt.off)?;
                has_tok = true;
            } else if name_eq(&key, "columnsize") {
                if val != "1" {
                    return Err(Error::Unsupported);
                }
            } else if name_eq(&key, "detail") {
                if !name_eq(&val, "full") {
                    return Err(Error::Unsupported);
                }
            } else {
                return Err(Error::Unsupported);
            }
        } else {
            if t1.kind != TK_END && t1.off < item.1 {
                return Err(Error::Unsupported);
            }
            let col = span_text(b, t0);
            if col.is_empty()
                || name_eq(&col, &name)
                || name_eq(&col, "rank")
                || name_eq(&col, "rowid")
                || name_eq(&col, "_rowid_")
                || name_eq(&col, "oid")
            {
                return Err(Error::Sql(t0.off));
            }
            for prior in cols.iter() {
                if name_eq(prior, &col) {
                    return Err(Error::Sql(t0.off));
                }
            }
            if cols.len() as u64 >= FTS_MAX_COLS {
                return Err(Error::Unsupported);
            }
            cols.push(col);
        }
    }
    if cols.is_empty() {
        return Err(Error::Sql(open.off));
    }
    if contentless_delete && (!has_content || !content.is_empty()) {
        return Err(Error::Sql(open.off));
    }
    let mode = if !has_content {
        FtsContent::Normal
    } else if content.is_empty() {
        if contentless_delete {
            FtsContent::ContentlessDelete
        } else {
            FtsContent::Contentless
        }
    } else {
        FtsContent::External(content)
    };
    if has_rowid
        && !matches!(mode, FtsContent::External(_))
        && (content_rowid.is_empty()
            || (!name_eq(&content_rowid, "id") && !is_rowid_alias(&content_rowid)))
    {
        return Err(Error::Unsupported);
    }
    if content_rowid.is_empty() {
        content_rowid = Str::lit("rowid");
    }
    let canonical = ddl_canonical(
        "CREATE VIRTUAL TABLE ",
        &raw_text(b, q.name),
        &b[tok_after(q.name) as usize..(close + 1) as usize],
    )?;
    let shape = fts_build_shape(&name, &cols);
    Ok((
        FtsTable {
            name,
            cols,
            content: mode,
            content_rowid,
            tokenizer,
            sql: canonical,
            shape,
        },
        optional,
    ))
}

pub fn fts_parse_ddl(sql: &str) -> Result<FtsTable, Error> {
    let (ft, _) = fts_parse_ddl_if(sql)?;
    Ok(ft)
}

pub fn fts_shadow_name(base: &str, suffix: &str) -> Str {
    let mut out = Str::with_capacity(base.len() + suffix.len());
    out.push_str(base);
    out.push_str(suffix);
    out
}

pub fn fts_sq_quote(name: &str) -> Str {
    let esc = heme_rt::text::replace(name, "'", "''");
    heme_rt::text(&[&"'", &esc, &"'"])
}

pub fn fts_shadow_count(ft: &FtsTable) -> u32 {
    if matches!(ft.content, FtsContent::Normal) {
        5
    } else {
        4
    }
}

pub fn fts_shadow_sql(ft: &FtsTable, which: u32) -> (Str, Str, u8) {
    let base = &ft.name;
    if which == 0 {
        let n = fts_shadow_name(base, "_data");
        let q = fts_sq_quote(&n);
        (
            n,
            heme_rt::text(&[
                &"CREATE TABLE ",
                &q,
                &"(id INTEGER PRIMARY KEY, block BLOB)",
            ]),
            PAGE_LEAF_TABLE,
        )
    } else if which == 1 {
        let n = fts_shadow_name(base, "_idx");
        let q = fts_sq_quote(&n);
        (
            n,
            heme_rt::text(&[
                &"CREATE TABLE ",
                &q,
                &"(segid, term, pgno, PRIMARY KEY(segid, term)) WITHOUT ROWID",
            ]),
            PAGE_LEAF_INDEX,
        )
    } else if which == 2 && matches!(ft.content, FtsContent::Normal) {
        let n = fts_shadow_name(base, "_content");
        let q = fts_sq_quote(&n);
        let mut buf =
            Bytes::with_capacity((48 + q.len() as u64 + ft.cols.len() as u64 * 6) as usize);
        buf.push_bytes("CREATE TABLE ".as_bytes());
        buf.push_bytes(q.as_bytes());
        buf.push_bytes("(id INTEGER PRIMARY KEY".as_bytes());
        let mut i: u64 = 0;
        while i < ft.cols.len() as u64 {
            buf.push_bytes(", c".as_bytes());
            push_u64_text(&mut buf, i);
            i += 1;
        }
        buf.push_byte(b')');
        let sql = bytes_to_str(&buf).ok().unwrap_or_default();
        (n, sql, PAGE_LEAF_TABLE)
    } else if (which == 2 && !matches!(ft.content, FtsContent::Normal))
        || (which == 3 && matches!(ft.content, FtsContent::Normal))
    {
        let n = fts_shadow_name(base, "_docsize");
        let q = fts_sq_quote(&n);
        if matches!(ft.content, FtsContent::ContentlessDelete) {
            (
                n,
                heme_rt::text(&[
                    &"CREATE TABLE ",
                    &q,
                    &"(id INTEGER PRIMARY KEY, sz BLOB, origin INTEGER)",
                ]),
                PAGE_LEAF_TABLE,
            )
        } else {
            (
                n,
                heme_rt::text(&[&"CREATE TABLE ", &q, &"(id INTEGER PRIMARY KEY, sz BLOB)"]),
                PAGE_LEAF_TABLE,
            )
        }
    } else {
        let n = fts_shadow_name(base, "_config");
        let q = fts_sq_quote(&n);
        (
            n,
            heme_rt::text(&[&"CREATE TABLE ", &q, &"(k PRIMARY KEY, v) WITHOUT ROWID"]),
            PAGE_LEAF_INDEX,
        )
    }
}

pub fn fts_is_shadow(s: &Schema, name: &str) -> bool {
    for ft in s.fts.iter() {
        if name_eq(name, &fts_shadow_name(&ft.name, "_data"))
            || name_eq(name, &fts_shadow_name(&ft.name, "_idx"))
            || name_eq(name, &fts_shadow_name(&ft.name, "_docsize"))
            || name_eq(name, &fts_shadow_name(&ft.name, "_config"))
            || (matches!(ft.content, FtsContent::Normal)
                && name_eq(name, &fts_shadow_name(&ft.name, "_content")))
        {
            return true;
        }
    }
    false
}

pub fn fts_validate_shadows(s: &Schema, ft: &FtsTable) -> Result<(), Error> {
    let Some(di) = s.table_index(&fts_shadow_name(&ft.name, "_data")) else {
        return Err(Error::Corrupt);
    };
    let Some(ii) = s.table_index(&fts_shadow_name(&ft.name, "_idx")) else {
        return Err(Error::Corrupt);
    };
    let Some(si) = s.table_index(&fts_shadow_name(&ft.name, "_docsize")) else {
        return Err(Error::Corrupt);
    };
    let Some(ci) = s.table_index(&fts_shadow_name(&ft.name, "_config")) else {
        return Err(Error::Corrupt);
    };
    let td = &s.tables[di as usize];
    let ti = &s.tables[ii as usize];
    let ts = &s.tables[si as usize];
    let tc = &s.tables[ci as usize];
    let want_ds_cols: u64 = if matches!(ft.content, FtsContent::ContentlessDelete) {
        3
    } else {
        2
    };
    if td.without_rowid
        || td.cols.len() != 2
        || td.rowid_alias != Some(0)
        || !td.generated.is_empty()
    {
        return Err(Error::Corrupt);
    }
    if ts.without_rowid
        || ts.cols.len() as u64 != want_ds_cols
        || ts.rowid_alias != Some(0)
        || !ts.generated.is_empty()
    {
        return Err(Error::Corrupt);
    }
    if !ti.without_rowid || ti.cols.len() != 3 || !ti.generated.is_empty() {
        return Err(Error::Corrupt);
    }
    let Some(icl) = &ti.cluster else {
        return Err(Error::Corrupt);
    };
    if icl.terms.len() != 2
        || icl.terms[0].column != 0
        || icl.terms[1].column != 1
        || icl.terms[0].desc
        || icl.terms[1].desc
        || !matches!(icl.terms[0].coll, Collation::Binary)
        || !matches!(icl.terms[1].coll, Collation::Binary)
    {
        return Err(Error::Corrupt);
    }
    if !tc.without_rowid || tc.cols.len() != 2 || !tc.generated.is_empty() {
        return Err(Error::Corrupt);
    }
    let Some(ccl) = &tc.cluster else {
        return Err(Error::Corrupt);
    };
    if ccl.terms.len() != 1
        || ccl.terms[0].column != 0
        || ccl.terms[0].desc
        || !matches!(ccl.terms[0].coll, Collation::Binary)
    {
        return Err(Error::Corrupt);
    }
    if matches!(ft.content, FtsContent::Normal) {
        let Some(ni) = s.table_index(&fts_shadow_name(&ft.name, "_content")) else {
            return Err(Error::Corrupt);
        };
        let tn = &s.tables[ni as usize];
        if tn.without_rowid
            || tn.cols.len() != 1 + ft.cols.len()
            || tn.rowid_alias != Some(0)
            || !tn.generated.is_empty()
        {
            return Err(Error::Corrupt);
        }
    };
    Ok(())
}

/// Refuse writer admission when any FTS5 shadow table carries secondary indexes,
/// triggers, CHECK/STRICT rules, or foreign-key references that direct `change_cell`
/// shadow writes would bypass.
pub fn fts_validate_write_catalog(cat: &Catalog) -> Result<(), Error> {
    if cat.schema.fts.is_empty() {
        return Ok(());
    }
    for ti in 0..cat.schema.tables.len() as u64 {
        if !fts_is_shadow(&cat.schema, &cat.schema.tables[ti as usize].name) {
            continue;
        }
        if ti >= cat.tables.len() as u64 {
            return Err(Error::Corrupt);
        }
        let rules = &cat.tables[ti as usize];
        if !rules.secondaries.is_empty() || !rules.checks.is_empty() || !rules.strict.is_empty() {
            return Err(Error::Unsupported);
        }
    }
    if let Some(obj) = &cat.objects {
        for r in obj.references.iter() {
            if r.owner.raw as u64 >= cat.schema.tables.len() as u64 {
                return Err(Error::Corrupt);
            }
            if fts_is_shadow(&cat.schema, &cat.schema.tables[r.owner.raw as usize].name)
                || fts_is_shadow(&cat.schema, &r.parent_name)
            {
                return Err(Error::Unsupported);
            }
        }
        for tr in obj.triggers.iter() {
            if fts_is_shadow(&cat.schema, &tr.owner) {
                return Err(Error::Unsupported);
            }
        }
    };
    Ok(())
}

pub fn fts_shadow_indices(s: &Schema, ft: &FtsTable) -> Result<(u64, u64, u64, u64), Error> {
    fts_validate_shadows(s, ft)?;
    let Some(di) = s.table_index(&fts_shadow_name(&ft.name, "_data")) else {
        return Err(Error::Corrupt);
    };
    let Some(ii) = s.table_index(&fts_shadow_name(&ft.name, "_idx")) else {
        return Err(Error::Corrupt);
    };
    let Some(si) = s.table_index(&fts_shadow_name(&ft.name, "_docsize")) else {
        return Err(Error::Corrupt);
    };
    let Some(ci) = s.table_index(&fts_shadow_name(&ft.name, "_config")) else {
        return Err(Error::Corrupt);
    };
    Ok((di, ii, si, ci))
}

pub fn fts_open_shadows_cat(cat: &Catalog, ft: &FtsTable) -> Result<FtsShadows, Error> {
    let (di, ii, si, ci) = fts_shadow_indices(&cat.schema, ft)?;
    if di >= cat.tables.len() as u64
        || ii >= cat.tables.len() as u64
        || si >= cat.tables.len() as u64
        || ci >= cat.tables.len() as u64
    {
        return Err(Error::Corrupt);
    }
    let mut content: Option<TreeSpec> = None;
    let mut content_ti: Option<u64> = None;
    if matches!(ft.content, FtsContent::Normal) {
        let Some(ni) = cat
            .schema
            .table_index(&fts_shadow_name(&ft.name, "_content"))
        else {
            return Err(Error::Corrupt);
        };
        if ni >= cat.tables.len() as u64 {
            return Err(Error::Corrupt);
        }
        content = Some(cat.trees[cat.tables[ni as usize].primary.raw as usize].clone());
        content_ti = Some(ni);
    }
    Ok(FtsShadows {
        data: cat.trees[cat.tables[di as usize].primary.raw as usize].clone(),
        idx: cat.trees[cat.tables[ii as usize].primary.raw as usize].clone(),
        docsize: cat.trees[cat.tables[si as usize].primary.raw as usize].clone(),
        config: cat.trees[cat.tables[ci as usize].primary.raw as usize].clone(),
        content,
        data_ti: di,
        idx_ti: ii,
        docsize_ti: si,
        config_ti: ci,
        content_ti,
    })
}

pub fn fts_open_shadows_read(p: &Pager, s: &Schema, ft: &FtsTable) -> Result<FtsShadows, Error> {
    let (di, ii, si, ci) = fts_shadow_indices(s, ft)?;
    let td = &s.tables[di as usize];
    let ti = &s.tables[ii as usize];
    let ts = &s.tables[si as usize];
    let tc = &s.tables[ci as usize];
    let d_spec = reader_primary(
        td,
        TableId { raw: di as u32 },
        TreeId { raw: 1 },
        catalog_root(p, td.root)?,
    )?;
    let i_spec = reader_primary(
        ti,
        TableId { raw: ii as u32 },
        TreeId { raw: 2 },
        catalog_root(p, ti.root)?,
    )?;
    let s_spec = reader_primary(
        ts,
        TableId { raw: si as u32 },
        TreeId { raw: 3 },
        catalog_root(p, ts.root)?,
    )?;
    let c_spec = reader_primary(
        tc,
        TableId { raw: ci as u32 },
        TreeId { raw: 4 },
        catalog_root(p, tc.root)?,
    )?;
    let mut content: Option<TreeSpec> = None;
    let mut content_ti: Option<u64> = None;
    if matches!(ft.content, FtsContent::Normal) {
        let Some(ni) = s.table_index(&fts_shadow_name(&ft.name, "_content")) else {
            return Err(Error::Corrupt);
        };
        let tn = &s.tables[ni as usize];
        content = Some(reader_primary(
            tn,
            TableId { raw: ni as u32 },
            TreeId { raw: 5 },
            catalog_root(p, tn.root)?,
        )?);
        content_ti = Some(ni);
    }
    Ok(FtsShadows {
        data: d_spec,
        idx: i_spec,
        docsize: s_spec,
        config: c_spec,
        content,
        data_ti: di,
        idx_ti: ii,
        docsize_ti: si,
        config_ti: ci,
        content_ti,
    })
}

// ---- Low-level shadow B-tree helpers ------------------------------------------
pub fn fts_get_blob(
    p: &mut Pager,
    spec: &TreeSpec,
    rowid: i64,
    d: &mut Decode,
) -> Result<Option<Vec<u8>>, Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
    let Some(pos) = seek(p, spec, &mut c, Key::Rowid(rowid), BoundKind::Lower, d)? else {
        return Ok(None);
    };
    if place_rowid(p, spec, &c, pos)? != rowid {
        return Ok(None);
    }
    let data = payload_at(p, spec, &c, pos)?;
    load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
    rec_fill(&d.bytes, 2, &mut d.left)?;
    let v = rec_val(&d.bytes, &d.left, 1)?;
    let buf = Buf {
        row: &d.bytes,
        lits: b"",
        agg: b"",
    };
    match v {
        Val::Blob { .. } | Val::LitBlob { .. } | Val::Text { .. } | Val::LitText { .. } => {
            Ok(Some(own_bytes(val_bytes(v, buf))))
        }
        _ => Err(Error::Corrupt),
    }
}

pub fn fts_rowid_exists(
    p: &mut Pager,
    spec: &TreeSpec,
    rowid: i64,
    d: &mut Decode,
) -> Result<bool, Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
    let Some(pos) = seek(p, spec, &mut c, Key::Rowid(rowid), BoundKind::Lower, d)? else {
        return Ok(false);
    };
    Ok(place_rowid(p, spec, &c, pos)? == rowid)
}

pub fn fts_add_blob(
    p: &mut Pager,
    spec: &TreeSpec,
    rowid: i64,
    blob: &[u8],
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let vals: Vec<OwnedVal> = vec![OwnedVal::Null, OwnedVal::Blob(own_bytes(blob))];
    let mut rec = Bytes::new();
    put_record(&vals, rowid, &[], &mut rec)?;
    change_cell(p, spec, Change::Add(Key::Rowid(rowid), &rec), tmp)
}

pub fn fts_put_blob(
    p: &mut Pager,
    spec: &TreeSpec,
    rowid: i64,
    blob: &[u8],
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let vals: Vec<OwnedVal> = vec![OwnedVal::Null, OwnedVal::Blob(own_bytes(blob))];
    let mut rec = Bytes::new();
    put_record(&vals, rowid, &[], &mut rec)?;
    let exists = fts_rowid_exists(p, spec, rowid, &mut tmp.decode)?;
    if exists {
        change_cell(p, spec, Change::Replace(Key::Rowid(rowid), &rec), tmp)
    } else {
        change_cell(p, spec, Change::Add(Key::Rowid(rowid), &rec), tmp)
    }
}

pub fn fts_del_rowid(
    p: &mut Pager,
    spec: &TreeSpec,
    rowid: i64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    if fts_rowid_exists(p, spec, rowid, &mut tmp.decode)? {
        change_cell(p, spec, Change::Remove(Key::Rowid(rowid)), tmp)?;
    };
    Ok(())
}

pub fn fts_put_idx(
    p: &mut Pager,
    spec: &TreeSpec,
    segid: u64,
    term: &[u8],
    pgno_enc: i64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let vals: Vec<OwnedVal> = vec![
        OwnedVal::Int(segid as i64),
        OwnedVal::Blob(own_bytes(term)),
        OwnedVal::Int(pgno_enc),
    ];
    let mut rec = Bytes::new();
    put_record(&vals, 0, &[], &mut rec)?;
    change_cell(p, spec, Change::Add(Key::Record(&rec, 2), &rec), tmp)
}

pub fn fts_add_docsize_cd(
    p: &mut Pager,
    spec: &TreeSpec,
    rowid: i64,
    sz: &[u8],
    origin: i64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let vals: Vec<OwnedVal> = vec![
        OwnedVal::Null,
        OwnedVal::Blob(own_bytes(sz)),
        OwnedVal::Int(origin),
    ];
    let mut rec = Bytes::new();
    put_record(&vals, rowid, &[], &mut rec)?;
    change_cell(p, spec, Change::Add(Key::Rowid(rowid), &rec), tmp)
}

pub fn fts_get_docsize_cd(
    p: &mut Pager,
    spec: &TreeSpec,
    rowid: i64,
    d: &mut Decode,
) -> Result<Option<(Vec<u8>, i64)>, Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
    let Some(pos) = seek(p, spec, &mut c, Key::Rowid(rowid), BoundKind::Lower, d)? else {
        return Ok(None);
    };
    if place_rowid(p, spec, &c, pos)? != rowid {
        return Ok(None);
    }
    let data = payload_at(p, spec, &c, pos)?;
    load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
    rec_fill(&d.bytes, 3, &mut d.left)?;
    let vs = rec_val(&d.bytes, &d.left, 1)?;
    let vo = rec_val(&d.bytes, &d.left, 2)?;
    let buf = Buf {
        row: &d.bytes,
        lits: b"",
        agg: b"",
    };
    let sz = match vs {
        Val::Blob { .. } | Val::LitBlob { .. } | Val::Text { .. } | Val::LitText { .. } => {
            own_bytes(val_bytes(vs, buf))
        }
        _ => return Err(Error::Corrupt),
    };
    let origin: i64 = match vo {
        Val::Int(o) => o,
        Val::Null => 0,
        _ => return Err(Error::Corrupt),
    };
    Ok(Some((sz, origin)))
}

pub fn fts_add_content_row(
    p: &mut Pager,
    spec: &TreeSpec,
    rowid: i64,
    vals: &[OwnedVal],
    ncols: u64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let mut rec_vals = Vec::with_capacity((ncols + 1) as usize);
    rec_vals.push(OwnedVal::Null);
    let mut ci: u64 = 0;
    while ci < ncols {
        if ci < vals.len() as u64 {
            rec_vals.push(vals[ci as usize].clone());
        } else {
            rec_vals.push(OwnedVal::Null);
        }
        ci += 1;
    }
    let mut rec = Bytes::new();
    put_record(&rec_vals, rowid, &[], &mut rec)?;
    change_cell(p, spec, Change::Add(Key::Rowid(rowid), &rec), tmp)
}

/// Load and decode a `<t>_content` row payload into `decoded`, checking that at
/// least `ncols` content columns follow the leading `id` slot.
pub fn fts_decode_content_payload(
    p: &mut Pager,
    data: Payload,
    ncols: u64,
    d: &mut Decode,
    decoded: &mut Vec<OwnedVal>,
) -> Result<(), Error> {
    decoded.clear();
    load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
    decoded.reserve((ncols + 1) as usize);
    decode_owned(&d.bytes, ncols + 2, decoded)?;
    if (decoded.len() as u64) < ncols + 1 {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn fts_get_content_row(
    p: &mut Pager,
    spec: &TreeSpec,
    rowid: i64,
    ncols: u64,
    d: &mut Decode,
) -> Result<Option<Vec<OwnedVal>>, Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
    let Some(pos) = seek(p, spec, &mut c, Key::Rowid(rowid), BoundKind::Lower, d)? else {
        return Ok(None);
    };
    if place_rowid(p, spec, &c, pos)? != rowid {
        return Ok(None);
    }
    let data = payload_at(p, spec, &c, pos)?;
    let mut decoded: Vec<OwnedVal> = Vec::new();
    fts_decode_content_payload(p, data, ncols, d, &mut decoded)?;
    let mut cols = Vec::with_capacity(ncols as usize);
    let mut ci: u64 = 0;
    while ci < ncols {
        cols.push(decoded[(ci + 1) as usize].clone());
        ci += 1;
    }
    Ok(Some(cols))
}

pub fn fts_del_data_range(
    p: &mut Pager,
    spec: &TreeSpec,
    lo: i64,
    hi: i64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    loop {
        let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
        let Some(pos) = seek(
            p,
            spec,
            &mut c,
            Key::Rowid(lo),
            BoundKind::Lower,
            &mut tmp.decode,
        )?
        else {
            break;
        };
        let rid = place_rowid(p, spec, &c, pos)?;
        if rid < lo || rid >= hi {
            break;
        }
        change_cell(p, spec, Change::Remove(Key::Rowid(rid)), tmp)?;
    }
    Ok(())
}

pub fn fts_del_seg_data(
    p: &mut Pager,
    sh: &FtsShadows,
    seg: FtsSeg,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let segid = seg.segid;
    fts_del_data_range(
        p,
        &sh.data,
        (segid << 37u64) as i64,
        ((segid + 1) << 37u64) as i64,
        tmp,
    )?;
    if seg.n_pg_tombstone > 0 {
        fts_del_data_range(
            p,
            &sh.data,
            fts_tomb_rowid(segid, 0),
            fts_tomb_rowid(segid, seg.n_pg_tombstone),
            tmp,
        )?;
    }
    let key_vals: Vec<OwnedVal> = vec![OwnedVal::Int(segid as i64)];
    let mut kbuf = Bytes::new();
    put_record(&key_vals, 0, &[], &mut kbuf)?;
    loop {
        let mut c = open_cursor(p, &sh.idx, VisibilityAt::Current, Direction::Asc);
        let Some(pos) = seek(
            p,
            &sh.idx,
            &mut c,
            Key::Record(&kbuf, 1),
            BoundKind::Lower,
            &mut tmp.decode,
        )?
        else {
            break;
        };
        let data = payload_at(p, &sh.idx, &c, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut tmp.decode.bytes)?;
        rec_fill(&tmp.decode.bytes, 3, &mut tmp.decode.left)?;
        let sv = rec_val(&tmp.decode.bytes, &tmp.decode.left, 0)?;
        let Val::Int(got) = sv else {
            break;
        };
        if got != segid as i64 {
            break;
        }
        let raw = own_bytes(&tmp.decode.bytes);
        change_cell(p, &sh.idx, Change::Remove(Key::Record(&raw, 2)), tmp)?;
    }
    Ok(())
}

/// Write initial FTS5 v4 metadata rows into freshly created shadow tables.
pub fn fts_init_rows(
    p: &mut Pager,
    cat: &Catalog,
    ft: &FtsTable,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let sh = fts_open_shadows_cat(cat, ft)?;
    fts_put_blob(p, &sh.data, FTS_AVG_ROWID, b"", tmp)?;
    if matches!(ft.content, FtsContent::ContentlessDelete) {
        let empty_v2: [u8; 11] = [0, 0, 0, 0, 0xff, 0, 0, 1, 0, 0, 0];
        fts_put_blob(p, &sh.data, FTS_STRUCT_ROWID, &empty_v2, tmp)?;
    } else {
        let empty_struct: [u8; 7] = [0, 0, 0, 0, 0, 0, 0];
        fts_put_blob(p, &sh.data, FTS_STRUCT_ROWID, &empty_struct, tmp)?;
    }
    let cfg_vals: Vec<OwnedVal> = vec![ss_text("version"), OwnedVal::Int(FTS_VERSION)];
    let mut rec = Bytes::new();
    put_record(&cfg_vals, 0, &[], &mut rec)?;
    change_cell(p, &sh.config, Change::Add(Key::Record(&rec, 1), &rec), tmp)
}
