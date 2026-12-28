//! `pkg/toml/parse/doc.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeId {
    pub raw: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrayId {
    pub raw: u64,
}

pub const ROOT: NodeId = NodeId { raw: 0 };

/// Compact `Copy` key reference: either a byte slice `s[from..to & KEY_END_MASK]`
/// (with `KEY_JSON_SAFE` when already valid unescaped JSON), or an index into
/// `Doc.decoded` when `KEY_DECODED` is set.
pub const KEY_DECODED: u64 = 1u64 << 63;

pub const KEY_JSON_SAFE: u64 = 1u64 << 62;

pub const KEY_END_MASK: u64 = KEY_JSON_SAFE - 1;

#[derive(Clone, Copy, Debug)]
pub struct KeyRef {
    pub from: u64,
    pub to: u64,
}

#[inline(always)]
pub(crate) fn key_is_decoded(k: KeyRef) -> bool {
    (k.to & KEY_DECODED) != 0
}

#[inline(always)]
pub(crate) fn key_is_safe(k: KeyRef) -> bool {
    (k.to & KEY_JSON_SAFE) != 0
}

#[inline(always)]
pub fn key_end(k: KeyRef) -> u64 {
    k.to & KEY_END_MASK
}

/// Overlapping-word equality for short keys (avoids out-of-line `std.bytes.eq` up to 16 bytes).
#[inline(always)]
pub(crate) fn bytes_eq_short(a: &[u8], b: &[u8]) -> bool {
    let n: u64 = a.len() as u64;
    if n != b.len() as u64 {
        return false;
    }
    if n == 0 {
        return true;
    }
    if n >= 8 {
        if n <= 16 {
            return load_u64_le(a, 0) == load_u64_le(b, 0)
                && load_u64_le(a, n.wrapping_sub(8)) == load_u64_le(b, n.wrapping_sub(8));
        }
        return a[0] == b[0]
            && a[n.wrapping_sub(1) as usize] == b[n.wrapping_sub(1) as usize]
            && rt::bytes::eq(a, b);
    }
    if n >= 4 {
        return load_u32_le(a, 0) == load_u32_le(b, 0)
            && load_u32_le(a, n.wrapping_sub(4)) == load_u32_le(b, n.wrapping_sub(4));
    }
    a[0] == b[0]
        && a[n.wrapping_sub(1) as usize] == b[n.wrapping_sub(1) as usize]
        && a[(n >> 1u64) as usize] == b[(n >> 1u64) as usize]
}

#[inline]
pub fn key_bytes_eq(k: KeyRef, s: &[u8], decoded: &[Str], other: &[u8]) -> bool {
    if (k.to & KEY_DECODED) == 0 {
        bytes_eq_short(&s[k.from as usize..(k.to & KEY_END_MASK) as usize], other)
    } else {
        bytes_eq_short(decoded[k.from as usize].as_bytes(), other)
    }
}

#[inline]
pub fn key_same(a: KeyRef, b: KeyRef, s: &[u8], decoded: &[Str]) -> bool {
    if ((a.to | b.to) & KEY_DECODED) == 0 {
        bytes_eq_short(
            &s[a.from as usize..(a.to & KEY_END_MASK) as usize],
            &s[b.from as usize..(b.to & KEY_END_MASK) as usize],
        )
    } else if (b.to & KEY_DECODED) == 0 {
        bytes_eq_short(
            decoded[a.from as usize].as_bytes(),
            &s[b.from as usize..(b.to & KEY_END_MASK) as usize],
        )
    } else {
        key_bytes_eq(a, s, decoded, decoded[b.from as usize].as_bytes())
    }
}

/// Fast one-shot 64-bit hash for internal open-addressed key tables (never exposed externally).
#[inline(always)]
pub fn hash_bytes_fast(b: &[u8]) -> u64 {
    let n: u64 = b.len() as u64;
    let mut a: u64 = 0xa076_1d64_78bd_642f ^ n;
    if n >= 8 {
        if n <= 16 {
            let lo: u64 = load_u64_le(b, 0);
            let hi: u64 = load_u64_le(b, n.wrapping_sub(8));
            return rt::hash::wymix(lo ^ a, hi ^ 0xe703_7ed1_a0b4_28db);
        }
        let mut i: u64 = 0;
        while i.wrapping_add(8) <= n {
            a = rt::hash::wymix(load_u64_le(b, i) ^ 0xe703_7ed1_a0b4_28db, a);
            i = i.wrapping_add(8);
        }
        return rt::hash::wymix(load_u64_le(b, n.wrapping_sub(8)) ^ a, 0x8ebc_6af0_9c88_c6e3);
    }
    let w: u64 = if n >= 4 {
        load_u32_le(b, 0) as u64 | ((load_u32_le(b, n.wrapping_sub(4)) as u64) << 32u64)
    } else if n > 0 {
        b[0] as u64
            | ((b[(n >> 1u64) as usize] as u64) << 8u64)
            | ((b[n.wrapping_sub(1) as usize] as u64) << 16u64)
    } else {
        0
    };
    rt::hash::wymix(w ^ a, 0x5899_65cc_7537_4cc3)
}

#[inline(always)]
pub fn key_hash(k: KeyRef, s: &[u8], decoded: &[Str]) -> u64 {
    if (k.to & KEY_DECODED) == 0 {
        hash_bytes_fast(&s[k.from as usize..(k.to & KEY_END_MASK) as usize])
    } else {
        hash_bytes_fast(decoded[k.from as usize].as_bytes())
    }
}

/// A dotted prefix may be shared by assignments in the same section, but
/// never redeclared as a header. Each section has a unique owning node.
#[derive(Clone, Copy, Debug)]
pub enum Definition {
    Implicit,
    Explicit,
    Dotted(NodeId),
}

/// Follow a query only through matching keys and array indices. Unrelated
/// branches still have to prove the same grammar and uniqueness rules.
#[derive(Clone, Copy, Debug)]
pub enum Focus {
    Skip,
    Seek(u64),
    Keep,
    Json,
}

/// Pre-classified query segment so dotted numeric keys avoid reparsing on every
/// array element and bracket indices stay strictly typed (never matching tables).
/// For `Key`, `index >= 0` holds its canonical decimal value fitting `i64`, else `-1`.
#[derive(Clone, Debug)]
pub enum SeekSeg {
    Key { name: Str, index: i64 },
    Index(i64),
}

#[derive(Clone, Debug)]
pub enum SeekPlan {
    Empty,
    Impossible,
    Stream(Vec<SeekSeg>),
    Materialize,
}

#[derive(Clone, Copy, Debug)]
pub enum Child {
    Table(NodeId),
    Array(ArrayId),
}

#[derive(Clone, Debug)]
pub enum Selected {
    Open(Child),
    Closed(Value),
    RawJson,
}

pub const TAG_SEALED_SCALAR: u64 = 0;

pub const TAG_SEALED_COMPOSITE: u64 = 1;

pub const TAG_TABLE: u64 = 2;

pub const TAG_ARRAY: u64 = 3;

pub const TAG_CLOSED_SCALAR: u64 = 4;

pub const TAG_CLOSED_COMPOSITE: u64 = 5;

/// Unescaped source string span (only used in `.Keep` mode where `body` is unused):
/// `payload = start`, `end_tag >> 3 = end`.
pub const TAG_SPAN_STR: u64 = 6;

/// Inline scalar packed directly in `Field` (only used in `.Keep` mode):
/// `end_tag >> 3` holds `INLINE_*`, `payload` holds the raw bits for int/float.
pub const TAG_INLINE_SCALAR: u64 = 7;

pub const TAG_MASK: u64 = 7;

pub const INLINE_FALSE: u64 = 0;

pub const INLINE_TRUE: u64 = 1;

pub const INLINE_INT: u64 = 2;

pub const INLINE_FLOAT: u64 = 3;

pub const SHAPE_SCALAR: u64 = 0;

pub const SHAPE_COMPOSITE: u64 = 1;

/// 32-byte `Copy` field descriptor (zero drop glue, zero padding).
/// `end_tag` packs `body` offset `<< 3` above the 3-bit `TAG_*` discriminant.
/// `payload` holds `NodeId.raw` for `TAG_TABLE`, `ArrayId.raw` for `TAG_ARRAY`,
/// an index into `Doc.values` for `TAG_CLOSED_*`, or `0` for `TAG_SEALED_*`.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub from: u64,
    pub to: u64,
    pub payload: u64,
    pub end_tag: u64,
}

#[inline(always)]
pub fn field_tag(f: Field) -> u64 {
    f.end_tag & TAG_MASK
}

#[inline(always)]
pub fn field_end(f: Field) -> u64 {
    f.end_tag >> 3
}

#[inline(always)]
pub fn field_key(f: Field) -> KeyRef {
    KeyRef {
        from: f.from,
        to: f.to,
    }
}

#[derive(Clone, Debug)]
pub struct Node {
    pub definition: Definition,
    pub focus: Focus,
    pub has_open: bool,
    /// Sticky: once true, `fields` is pinned to private heap storage and must not be re-pooled.
    /// Set by `unpack_node_fields` (copying a pooled slice into a fresh non-empty `Vec<Field>`)
    /// and by `release_node_storage` (clearing a non-empty `fields` vector).
    pub fields_private: bool,
    pub open_count: u64,
    pub fields: Vec<Field>,
    /// Contiguous slice in `Doc.field_pool` when `pool_len > 0` (`fields` and `slots` stay empty).
    pub pool_start: u64,
    pub pool_len: u64,
    /// Cached key hashes aligned with `fields`; populated only once `slots` is allocated.
    pub hashes: Vec<u64>,
    pub body: Bytes,
    /// Contiguous slice in `Doc.body_pool` when `body_len > 0` (`body` stays empty).
    pub body_start: u64,
    pub body_len: u64,
    /// Open-addressed index: `0` = empty, `idx + 1` = `fields[idx]`.
    pub slots: Vec<u64>,
}

#[derive(Clone, Debug)]
pub struct TableArray {
    pub focus: Focus,
    pub items: Vec<NodeId>,
    pub count: u64,
}

#[derive(Clone, Debug)]
pub struct Doc {
    pub nodes: Vec<Node>,
    pub arrays: Vec<TableArray>,
    pub field_pool: Vec<Field>,
    /// Shared JSON body slab for `AMODE_JSON_NODE` / `.Json` node bodies.
    pub body_pool: Bytes,
    pub src_len: u64,
    pub decoded: Vec<Str>,
    pub values: Vec<Value>,
    pub free_decoded: Vec<u64>,
    pub free_values: Vec<u64>,
    pub free_nodes: Vec<u64>,
    pub free_arrays: Vec<u64>,
    pub header_node: NodeId,
    pub header_depth: u64,
    pub dot_sec: u64,
    pub dot_from: u64,
    pub dot_len: u64,
    pub dot_node: u64,
    pub dot_depth: u64,
    pub hdr_from: u64,
    pub hdr_len: u64,
    pub hdr_node: u64,
    pub hdr_depth: u64,
    pub hdr_pfrom: u64,
    pub hdr_plen: u64,
    pub hdr_pnode: u64,
    pub hdr_pdepth: u64,
    pub hit_focus: Focus,
    pub tagged: bool,
    /// True once `field_pool` capacity has been reserved (avoids pure-hostile `Vec.cap`).
    pub field_pool_reserved: bool,
    pub selected: Option<Selected>,
    pub selected_json: Bytes,
}

pub const TAG_STR_PFX: &[u8] = b"{\"type\":\"string\",\"value\":";

pub const TAG_INT_PFX: &[u8] = b"{\"type\":\"integer\",\"value\":\"";

pub const TAG_FLT_PFX: &[u8] = b"{\"type\":\"float\",\"value\":\"";

pub const TAG_TRUE: &[u8] = b"{\"type\":\"bool\",\"value\":\"true\"}";

pub const TAG_FALSE: &[u8] = b"{\"type\":\"bool\",\"value\":\"false\"}";

#[inline(always)]
pub fn emit_tagged_str_raw(out: &mut Bytes, quoted: &[u8]) {
    let _ = write_spare(
        out,
        TAG_STR_PFX.len() as u64 + quoted.len() as u64 + 1,
        |w: &mut SpareWriter| {
            w.push_bytes(TAG_STR_PFX);
            w.push_bytes(quoted);
            w.push(b'}');
        },
    );
}

#[inline(always)]
pub fn emit_tagged_val(out: &mut Bytes, pfx: &[u8], val: &[u8]) {
    let _ = write_spare(
        out,
        pfx.len() as u64 + val.len() as u64 + 2,
        |w: &mut SpareWriter| {
            w.push_bytes(pfx);
            w.push_bytes(val);
            w.push_bytes(b"\"}");
        },
    );
}

#[inline]
pub fn read_doc(
    s: &[u8],
    src: &str,
    focus: Focus,
    hit_focus: Focus,
    segs: &[SeekSeg],
    spec: Spec,
    out: &mut Bytes,
) -> Result<Option<Value>, Error> {
    read_doc_ex(s, src, focus, hit_focus, segs, spec, false, out)
}

pub fn read_doc_ex(
    s: &[u8],
    src: &str,
    focus: Focus,
    hit_focus: Focus,
    segs: &[SeekSeg],
    spec: Spec,
    tagged: bool,
    out: &mut Bytes,
) -> Result<Option<Value>, Error> {
    let mut p = Parser {
        spec,
        at: 0,
        mode: Mode::Parse,
        eol: EolMode::Lf,
    };
    let saved_out: u64 = out.len() as u64;
    let mut stream_active: bool = false;
    let mut d: Doc = match parser_document(
        &mut p,
        s,
        src,
        focus,
        hit_focus,
        segs,
        tagged,
        out,
        &mut stream_active,
    ) {
        Ok(v) => v,
        Err(e) => {
            if out.len() as u64 > saved_out {
                out.truncate(saved_out as usize);
            }
            return Err(e);
        }
    };
    match focus {
        Focus::Keep => {
            if src.len() == s.len() {
                Ok(Some(materialize_node_str(&mut d, src, ROOT)))
            } else {
                Ok(Some(materialize_node(&mut d, s, ROOT)?))
            }
        }
        Focus::Skip => Ok(None),
        Focus::Seek(..) => {
            let selected = std::mem::replace(&mut d.selected, None);
            let Some(sel) = selected else {
                return Ok(None);
            };
            if matches!(hit_focus, Focus::Json) {
                match sel {
                    Selected::Open(child) => match child {
                        Child::Table(table) => {
                            bytes_reserve(out, node_body_len(&d, table.raw) + 4);
                            node_json(&d, table, out);
                        }
                        Child::Array(array) => {
                            if d.arrays[array.raw as usize].items.len() == 1 {
                                let head = d.arrays[array.raw as usize].items[0];
                                bytes_reserve(out, node_body_len(&d, head.raw) + 6);
                            }
                            array_json(&d, array, out);
                        }
                    },
                    Selected::Closed(value) => encode_json_into(&value, tagged, out),
                    Selected::RawJson => rt::push_bytes(out, &d.selected_json),
                }
                return Ok(None);
            }
            match sel {
                Selected::Open(child) => Ok(Some(materialize_child(&mut d, s, child)?)),
                Selected::Closed(value) => Ok(Some(value)),
                Selected::RawJson => Err(err_at(s, 0, "cannot materialize a discarded field")),
            }
        }
        Focus::Json => {
            if !stream_active {
                bytes_reserve(
                    out,
                    if tagged {
                        s.len() as u64 * 3
                    } else {
                        s.len() as u64
                    },
                );
                node_json(&d, ROOT, out);
            }
            Ok(None)
        }
    }
}

#[cold]
pub(crate) fn read_doc_normalized(
    text: &[u8],
    focus: Focus,
    hit_focus: Focus,
    segs: &[SeekSeg],
    spec: Spec,
    out: &mut Bytes,
) -> Result<Option<Value>, Error> {
    let norm = normalize(text);
    Ok(
        match 'try_2: {
            Ok(if matches!(focus, Focus::Keep) {
                let norm_src: Str = match decode_bytes_owned(norm) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                let nb = norm_src.as_bytes();
                match read_doc(nb, &norm_src, focus, hit_focus, segs, spec, out) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }
            } else {
                match read_doc(&norm, "", focus, hit_focus, segs, spec, out) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }
            })
        } {
            Ok(v) => v,
            Err(Error {
                line,
                col,
                offset,
                msg,
            }) => {
                return Err(Error {
                    line,
                    col,
                    offset: raw_offset(text, offset),
                    msg,
                });
            }
        },
    )
}

#[inline]
pub fn parse_doc_checked(
    text: &[u8],
    src: &str,
    has_cr: bool,
    focus: Focus,
    hit_focus: Focus,
    segs: &[SeekSeg],
    spec: Spec,
    out: &mut Bytes,
) -> Result<Option<Value>, Error> {
    if !has_cr {
        return read_doc(text, src, focus, hit_focus, segs, spec, out);
    }
    read_doc_normalized(text, focus, hit_focus, segs, spec, out)
}

pub fn parse_doc(
    text: &str,
    focus: Focus,
    hit_focus: Focus,
    segs: &[SeekSeg],
    spec: Spec,
    out: &mut Bytes,
) -> Result<Option<Value>, Error> {
    let tb = text.as_bytes();
    let has_cr: bool = rt::bytes::find_byte(tb, 0, tb.len() as u64, b'\r') < tb.len() as u64;
    parse_doc_checked(tb, text, has_cr, focus, hit_focus, segs, spec, out)
}

pub fn validate_and_parse_doc(
    bytes: &[u8],
    focus: Focus,
    hit_focus: Focus,
    segs: &[SeekSeg],
    spec: Spec,
    out: &mut Bytes,
) -> Result<Option<Value>, Error> {
    if matches!(focus, Focus::Keep) {
        let has_cr: bool =
            rt::bytes::find_byte(bytes, 0, bytes.len() as u64, b'\r') < bytes.len() as u64;
        if !has_cr {
            let src: Str = decode_utf8(bytes)?;
            return read_doc(bytes, &src, focus, hit_focus, segs, spec, out);
        }
        validate_input(bytes)?;
        return read_doc_normalized(bytes, focus, hit_focus, segs, spec, out);
    }
    let flags: u8 = scan_ascii_and_cr(bytes);
    if (flags & 1) != 0 {
        validate_input(bytes)?;
    }
    parse_doc_checked(
        bytes,
        "",
        (flags & 2) != 0,
        focus,
        hit_focus,
        segs,
        spec,
        out,
    )
}

pub fn validate_input(bytes: &[u8]) -> Result<(), Error> {
    match rt::bytes::validate_utf8(bytes) {
        Ok(()) => {}
        Err(Malformed { at }) => return Err(err_at(bytes, at, "input is not valid UTF-8")),
    };
    Ok(())
}

pub fn read_values(
    text: &str,
    focus: Focus,
    segs: &[SeekSeg],
    spec: Spec,
) -> Result<Option<Value>, Error> {
    let mut out = Bytes::new();
    parse_doc(text, focus, Focus::Keep, segs, spec, &mut out)
}

pub(crate) fn canonical_key_index(key: &str) -> i64 {
    if let Some(n) = array_index(key)
        && n <= 9223372036854775807
    {
        n as i64
    } else {
        -1
    }
}

pub(crate) fn plan_segments(segs: &[PathSeg]) -> SeekPlan {
    if segs.is_empty() {
        return SeekPlan::Empty;
    }
    let mut neg_count: u64 = 0;
    let mut need_materialize: bool = false;
    for seg in segs.iter() {
        if let PathSeg::Index(index) = seg
            && *index < 0
        {
            if *index == i64::MIN {
                return SeekPlan::Impossible;
            }
            neg_count += 1;
            if *index != -1 || neg_count > 1 {
                need_materialize = true;
            }
        }
    }
    if need_materialize {
        return SeekPlan::Materialize;
    }
    let mut out: Vec<SeekSeg> = Vec::with_capacity(segs.len());
    for seg in segs.iter() {
        match seg {
            PathSeg::Key(name) => out.push_grown(SeekSeg::Key {
                name: rt::owned(&name),
                index: canonical_key_index(name),
            }),
            PathSeg::Index(index) => out.push_grown(SeekSeg::Index(*index)),
        }
    }
    SeekPlan::Stream(out)
}

/// Validate a whole TOML document under `spec` without retaining sealed values.
pub fn check_with(text: &str, spec: Spec) -> Result<(), Error> {
    let _ = read_values(text, Focus::Skip, &[], spec)?;
    Ok(())
}

/// Validate a whole TOML 1.1 document without retaining sealed values.
pub fn check(text: &str) -> Result<(), Error> {
    check_with(text, Spec::V1_1)
}

pub fn whole_document(text: &str, spec: Spec) -> Result<Value, Error> {
    let Some(root) = read_values(text, Focus::Keep, &[], spec)? else {
        return Err(err_at(text.as_bytes(), 0, "missing document root"));
    };
    Ok(root)
}

/// Parses a whole TOML document under `spec`. Byte offsets refer to the original input.
pub fn parse_with(text: &str, spec: Spec) -> Result<Value, Error> {
    whole_document(text, spec)
}

/// Parses a whole TOML 1.1 document. Byte offsets refer to the original input.
pub fn parse(text: &str) -> Result<Value, Error> {
    parse_with(text, Spec::V1_1)
}

/// Decode a byte slice with the same source coordinates as a grammar error.
#[cold]
pub(crate) fn fail_utf8(bytes: &[u8], at: u64) -> Error {
    err_at(bytes, at, "input is not valid UTF-8")
}

#[inline]
pub fn decode_utf8(bytes: &[u8]) -> Result<Str, Error> {
    Ok(match bytes_to_str(bytes) {
        Ok(v) => v,
        Err(Malformed { at }) => return Err(fail_utf8(bytes, at)),
    })
}

/// Transfer an owned UTF-8 buffer (> 23 B) directly into a `str` without copying; keep short strings SSO.
#[inline]
pub(crate) fn decode_bytes_owned(buf: Bytes) -> Result<Str, Error> {
    if buf.len() <= 23 {
        return decode_utf8(&buf);
    }
    Ok(match rt::bytes_into_str(buf) {
        Ok(v) => v,
        Err(Malformed { at }) => {
            return Err(Error {
                line: 1,
                col: at + 1,
                offset: at,
                msg: Str::lit("input is not valid UTF-8"),
            });
        }
    })
}

pub fn parse_bytes_with(bytes: &[u8], spec: Spec) -> Result<Value, Error> {
    let mut out = Bytes::new();
    let Some(root) = validate_and_parse_doc(bytes, Focus::Keep, Focus::Keep, &[], spec, &mut out)?
    else {
        return Err(err_at(bytes, 0, "missing document root"));
    };
    Ok(root)
}

pub fn parse_bytes(bytes: &[u8]) -> Result<Value, Error> {
    parse_bytes_with(bytes, Spec::V1_1)
}

/// Validate `bytes` under `spec` and return whether the input contained any `'\r'` byte.
pub fn check_bytes_with_cr(bytes: &[u8], spec: Spec) -> Result<bool, Error> {
    let flags: u8 = scan_ascii_and_cr(bytes);
    if (flags & 1) != 0 {
        validate_input(bytes)?;
    }
    let has_cr: bool = (flags & 2) != 0;
    let mut out = Bytes::new();
    let _ = parse_doc_checked(
        bytes,
        "",
        has_cr,
        Focus::Skip,
        Focus::Keep,
        &[],
        spec,
        &mut out,
    )?;
    Ok(has_cr)
}

pub fn check_bytes_with(bytes: &[u8], spec: Spec) -> Result<(), Error> {
    let mut out = Bytes::new();
    let _ = validate_and_parse_doc(bytes, Focus::Skip, Focus::Keep, &[], spec, &mut out)?;
    Ok(())
}

pub fn check_bytes(bytes: &[u8]) -> Result<(), Error> {
    check_bytes_with(bytes, Spec::V1_1)
}

/// Validate all of the input under `spec` but materialize only the requested subtree.
/// An empty path selects the document root.
pub fn select_bytes_with(bytes: &[u8], parts: &[Str], spec: Spec) -> Result<Option<Value>, Error> {
    let mut out = Bytes::new();
    if parts.is_empty() {
        return validate_and_parse_doc(bytes, Focus::Keep, Focus::Keep, &[], spec, &mut out);
    }
    let mut segs: Vec<SeekSeg> = Vec::with_capacity(parts.len());
    for part in parts.iter() {
        segs.push_grown(SeekSeg::Key {
            name: rt::owned(&part),
            index: canonical_key_index(part),
        });
    }
    validate_and_parse_doc(bytes, Focus::Seek(0), Focus::Keep, &segs, spec, &mut out)
}

/// Validate all of the input under TOML 1.1 but materialize only the requested subtree.
/// An empty path selects the document root.
pub fn select_bytes(bytes: &[u8], parts: &[Str]) -> Result<Option<Value>, Error> {
    select_bytes_with(bytes, parts, Spec::V1_1)
}

/// Validate all of the input under `spec` and materialize only the subtree named by `segs`,
/// supporting dotted keys and typed bracket indices (including negative indices).
/// An empty path selects the document root.
pub fn select_segments_bytes_with(
    bytes: &[u8],
    segs: &[PathSeg],
    spec: Spec,
) -> Result<Option<Value>, Error> {
    let mut out = Bytes::new();
    match plan_segments(segs) {
        SeekPlan::Empty => {
            validate_and_parse_doc(bytes, Focus::Keep, Focus::Keep, &[], spec, &mut out)
        }
        SeekPlan::Impossible => {
            let _ = validate_and_parse_doc(bytes, Focus::Skip, Focus::Keep, &[], spec, &mut out)?;
            Ok(None)
        }
        SeekPlan::Stream(planned) => {
            validate_and_parse_doc(bytes, Focus::Seek(0), Focus::Keep, &planned, spec, &mut out)
        }
        SeekPlan::Materialize => {
            let root = parse_bytes_with(bytes, spec)?;
            Ok(Value::select_segments(root, segs))
        }
    }
}

/// Validate all of the input under TOML 1.1 and materialize only the subtree named by `segs`.
pub fn select_segments_bytes(bytes: &[u8], segs: &[PathSeg]) -> Result<Option<Value>, Error> {
    select_segments_bytes_with(bytes, segs, Spec::V1_1)
}

/// Whether `select_json_into` or `select_json_into_with` wrote a value for the requested path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectResult {
    Found,
    Missing,
}

/// Validate all of the input under `spec` and append the compact JSON of `segs` to `out`.
/// Returns `SelectResult.Found` when a value was written, or `SelectResult.Missing` (leaving
/// `out` intact) when absent. Leaves `out` intact on syntax or UTF-8 errors.
pub fn select_json_into_with(
    bytes: &[u8],
    segs: &[PathSeg],
    out: &mut Bytes,
    spec: Spec,
) -> Result<SelectResult, Error> {
    match plan_segments(segs) {
        SeekPlan::Empty => {
            let _ = validate_and_parse_doc(bytes, Focus::Json, Focus::Json, &[], spec, out)?;
            Ok(SelectResult::Found)
        }
        SeekPlan::Impossible => {
            let _ = validate_and_parse_doc(bytes, Focus::Skip, Focus::Json, &[], spec, out)?;
            Ok(SelectResult::Missing)
        }
        SeekPlan::Stream(planned) => {
            let before = out.len() as u64;
            let _ =
                validate_and_parse_doc(bytes, Focus::Seek(0), Focus::Json, &planned, spec, out)?;
            if out.len() as u64 > before {
                Ok(SelectResult::Found)
            } else {
                Ok(SelectResult::Missing)
            }
        }
        SeekPlan::Materialize => {
            let root = parse_bytes_with(bytes, spec)?;
            let Some(hit) = Value::select_segments(root, segs) else {
                return Ok(SelectResult::Missing);
            };
            encode_json_into(&hit, false, out);
            Ok(SelectResult::Found)
        }
    }
}

/// Validate all of the input under TOML 1.1 and append the compact JSON of `segs` to `out`.
/// Returns `SelectResult.Found` when a value was written, or `SelectResult.Missing` when absent.
pub fn select_json_into(
    bytes: &[u8],
    segs: &[PathSeg],
    out: &mut Bytes,
) -> Result<SelectResult, Error> {
    select_json_into_with(bytes, segs, out, Spec::V1_1)
}

/// Append the compact JSON projection under `spec`, leaving the prefix intact on syntax errors.
pub fn json_into_with(bytes: &[u8], out: &mut Bytes, spec: Spec) -> Result<(), Error> {
    let _ = validate_and_parse_doc(bytes, Focus::Json, Focus::Json, &[], spec, out)?;
    Ok(())
}

/// Append the compact JSON projection under TOML 1.1, leaving the prefix intact on syntax errors.
pub fn json_into(bytes: &[u8], out: &mut Bytes) -> Result<(), Error> {
    json_into_with(bytes, out, Spec::V1_1)
}

/// Append the `toml-test` tagged JSON projection under `spec`, leaving the prefix intact on errors.
pub fn tagged_json_into_with(bytes: &[u8], spec: Spec, out: &mut Bytes) -> Result<(), Error> {
    let flags: u8 = scan_ascii_and_cr(bytes);
    if (flags & 1) != 0 {
        validate_input(bytes)?;
    }
    if (flags & 2) == 0 {
        let _ = read_doc_ex(bytes, "", Focus::Json, Focus::Json, &[], spec, true, out)?;
        return Ok(());
    }
    let norm = normalize(bytes);
    let _ = match read_doc_ex(&norm, "", Focus::Json, Focus::Json, &[], spec, true, out) {
        Ok(v) => v,
        Err(Error {
            line,
            col,
            offset,
            msg,
        }) => {
            return Err(Error {
                line,
                col,
                offset: raw_offset(bytes, offset),
                msg,
            });
        }
    };
    Ok(())
}
