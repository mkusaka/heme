//! `pkg/ui_tokens/dtcg.blood`.
use crate::*;

/// Maximum allowed nesting depth of DTCG token groups/tokens (root object is depth `0`).
pub const MAX_DTCG_DEPTH: u64 = 32;

/// Maximum alias hops resolved for a single token before reporting `DtcgError.AliasCycle`.
pub const MAX_ALIAS_HOPS: u64 = 128;

pub(crate) const DTCG_JSON_DEPTH_SLACK: u64 = 8;

pub(crate) const OKLCH_MAX_SRGB_CHROMA: f64 = 0.5;

pub(crate) const OKLCH_BISECT_ITERS: u64 = 24;

pub(crate) const DTCG_REM_PT: f64 = 16.0;

pub(crate) const SRGB_ENCODE_KNEE: f64 = 0.0031308;

pub(crate) const DTCG_KEY_VALUE: &str = r"$value";

pub(crate) const DTCG_KEY_TYPE: &str = r"$type";

pub(crate) const DTCG_KEY_DESCRIPTION: &str = r"$description";

pub(crate) const DTCG_KEY_EXTENSIONS: &str = r"$extensions";

pub(crate) const DTCG_STATE_UNVISITED: u8 = 0;

pub(crate) const DTCG_STATE_VISITING: u8 = 1;

pub(crate) const DTCG_STATE_VISITED: u8 = 2;

/// Canonical DTCG token value category supported by this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DtcgType {
Color,
Dimension,
Number,
FontFamily,
}
rt::shown_piece!(DtcgType);
impl std::fmt::Display for DtcgType {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
DtcgType::Color => f.write_str("DtcgType.Color"),
DtcgType::Dimension => f.write_str("DtcgType.Dimension"),
DtcgType::Number => f.write_str("DtcgType.Number"),
DtcgType::FontFamily => f.write_str("DtcgType.FontFamily"),
}
}
}
impl rt::Hash for DtcgType {
fn hash(&self) -> u64 {
match self {
DtcgType::Color => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
DtcgType::Dimension => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
DtcgType::Number => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
DtcgType::FontFamily => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Top-level token tier determined by the first `.`-delimited segment of a token's path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DtcgTier {
Primitive,
Semantic,
Component,
Other,
}
rt::shown_piece!(DtcgTier);
impl std::fmt::Display for DtcgTier {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
DtcgTier::Primitive => f.write_str("DtcgTier.Primitive"),
DtcgTier::Semantic => f.write_str("DtcgTier.Semantic"),
DtcgTier::Component => f.write_str("DtcgTier.Component"),
DtcgTier::Other => f.write_str("DtcgTier.Other"),
}
}
}
impl rt::Hash for DtcgTier {
fn hash(&self) -> u64 {
match self {
DtcgTier::Primitive => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
DtcgTier::Semantic => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
DtcgTier::Component => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
DtcgTier::Other => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Controls whether `resolve_dtcg_with` rejects tokens outside `primitive.*`, `semantic.*`, and
/// `component.*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TierPolicy {
Strict,
AllowOther,
}
rt::shown_piece!(TierPolicy);
impl std::fmt::Display for TierPolicy {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
TierPolicy::Strict => f.write_str("TierPolicy.Strict"),
TierPolicy::AllowOther => f.write_str("TierPolicy.AllowOther"),
}
}
}

/// Parsed (unresolved) value of a single DTCG token.
#[derive(Clone, Debug, PartialEq)]
pub enum DtcgValue {
/// Straight sRGB `0xRRGGBBAA`.
Color(u32),
/// Signed fixed-point 1/64 logical point.
Dimension(Pt64),
/// Finite IEEE-754 `f64`.
Number(f64),
/// Primary font family name (first entry when authored as a DTCG string array).
FontFamily(Str),
/// Unresolved alias reference `{target}` without the enclosing braces.
Alias(Str),
}
rt::shown_piece!(DtcgValue);
impl std::fmt::Display for DtcgValue {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
DtcgValue::Color(v0) => write!(f, "DtcgValue.Color {{ 0: {} }}", v0),
DtcgValue::Dimension(v0) => write!(f, "DtcgValue.Dimension {{ 0: {} }}", v0),
DtcgValue::Number(v0) => write!(f, "DtcgValue.Number {{ 0: {} }}", rt::Shown(v0)),
DtcgValue::FontFamily(v0) => write!(f, "DtcgValue.FontFamily {{ 0: {} }}", v0),
DtcgValue::Alias(v0) => write!(f, "DtcgValue.Alias {{ target: {} }}", v0),
}
}
}

/// One token entry extracted from a DTCG JSON document.
#[derive(Clone, Debug, PartialEq)]
pub struct DtcgToken {
pub path: Str,
pub declared_type: Option<DtcgType>,
pub value: DtcgValue,
}
rt::shown_piece!(DtcgToken);
impl std::fmt::Display for DtcgToken {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "DtcgToken {{ path: {}, declared_type: {}, value: {} }}", self.path, rt::Shown(&self.declared_type), self.value)
}
}

/// Parsed DTCG JSON document prior to alias resolution and tier enforcement.
#[derive(Clone, Debug, PartialEq)]
pub struct DtcgDoc {
pub tokens: Vec<DtcgToken>,
}
rt::shown_piece!(DtcgDoc);
impl std::fmt::Display for DtcgDoc {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "DtcgDoc {{ tokens: {} }}", rt::Shown(&self.tokens))
}
}

/// Concrete (alias-resolved) value of a DTCG token.
#[derive(Clone, Debug, PartialEq)]
pub enum ResolvedValue {
/// Straight sRGB `0xRRGGBBAA`.
Color(u32),
/// Signed fixed-point 1/64 logical point.
Dimension(Pt64),
/// Finite IEEE-754 `f64`.
Number(f64),
/// Primary font family name.
FontFamily(Str),
}
rt::shown_piece!(ResolvedValue);
impl std::fmt::Display for ResolvedValue {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ResolvedValue::Color(v0) => write!(f, "ResolvedValue.Color {{ 0: {} }}", v0),
ResolvedValue::Dimension(v0) => write!(f, "ResolvedValue.Dimension {{ 0: {} }}", v0),
ResolvedValue::Number(v0) => write!(f, "ResolvedValue.Number {{ 0: {} }}", rt::Shown(v0)),
ResolvedValue::FontFamily(v0) => write!(f, "ResolvedValue.FontFamily {{ 0: {} }}", v0),
}
}
}

/// One resolved token with its tier classification and visibility flag.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedToken {
pub path: Str,
pub tier: DtcgTier,
pub is_private: bool,
pub value: ResolvedValue,
}
rt::shown_piece!(ResolvedToken);
impl std::fmt::Display for ResolvedToken {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ResolvedToken {{ path: {}, tier: {}, is_private: {}, value: {} }}", self.path, self.tier, self.is_private, self.value)
}
}

/// Resolved, lexicographically sorted token table with O(1) lookup by canonical path.
#[derive(Clone, Debug)]
pub struct ResolvedTokens {
pub(crate) tokens: Vec<ResolvedToken>,
pub(crate) index: Map<Str, u64>,
}

/// Binding from a resolved color token path to a `TokColor` slot in `ThemeDraft`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DtcgColorBinding {
pub path: Str,
pub tok: TokColor,
}
rt::shown_piece!(DtcgColorBinding);
impl std::fmt::Display for DtcgColorBinding {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "DtcgColorBinding {{ path: {}, tok: {} }}", self.path, self.tok)
}
}

/// Binding from a resolved dimension token path to a `TokDim` slot in `ThemeDraft`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DtcgDimBinding {
pub path: Str,
pub tok: TokDim,
}
rt::shown_piece!(DtcgDimBinding);
impl std::fmt::Display for DtcgDimBinding {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "DtcgDimBinding {{ path: {}, tok: {} }}", self.path, self.tok)
}
}

/// Closed failure set returned by DTCG parsing, resolution, color conversion, and codegen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DtcgError {
InvalidJson { offset: u64, detail: Str },
RootNotObject,
DepthExceeded { path: Str, limit: u64 },
DuplicateToken(Str),
InvalidKey { path: Str, detail: Str },
MixedGroupAndToken(Str),
MissingType(Str),
UnknownType { path: Str, kind: Str },
InvalidTypeField(Str),
InvalidDescription(Str),
InvalidValue { path: Str, detail: Str },
UnknownTier(Str),
SemanticLiteral(Str),
MissingAlias { from: Str, target: Str },
AliasTypeMismatch { from: Str, target: Str },
AliasCycle(Str),
MissingToken(Str),
InvalidColor(Str),
IdentCollision { ident: Str, first: Str, second: Str },
InvalidNamespace { ns: Str, detail: Str },
}
rt::shown_piece!(DtcgError);
impl std::fmt::Display for DtcgError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
DtcgError::InvalidJson { offset: v0, detail: v1 } => write!(f, "DtcgError.InvalidJson {{ offset: {}, detail: {} }}", v0, v1),
DtcgError::RootNotObject => f.write_str("DtcgError.RootNotObject"),
DtcgError::DepthExceeded { path: v0, limit: v1 } => write!(f, "DtcgError.DepthExceeded {{ path: {}, limit: {} }}", v0, v1),
DtcgError::DuplicateToken(v0) => write!(f, "DtcgError.DuplicateToken {{ path: {} }}", v0),
DtcgError::InvalidKey { path: v0, detail: v1 } => write!(f, "DtcgError.InvalidKey {{ path: {}, detail: {} }}", v0, v1),
DtcgError::MixedGroupAndToken(v0) => write!(f, "DtcgError.MixedGroupAndToken {{ path: {} }}", v0),
DtcgError::MissingType(v0) => write!(f, "DtcgError.MissingType {{ path: {} }}", v0),
DtcgError::UnknownType { path: v0, kind: v1 } => write!(f, "DtcgError.UnknownType {{ path: {}, kind: {} }}", v0, v1),
DtcgError::InvalidTypeField(v0) => write!(f, "DtcgError.InvalidTypeField {{ path: {} }}", v0),
DtcgError::InvalidDescription(v0) => write!(f, "DtcgError.InvalidDescription {{ path: {} }}", v0),
DtcgError::InvalidValue { path: v0, detail: v1 } => write!(f, "DtcgError.InvalidValue {{ path: {}, detail: {} }}", v0, v1),
DtcgError::UnknownTier(v0) => write!(f, "DtcgError.UnknownTier {{ path: {} }}", v0),
DtcgError::SemanticLiteral(v0) => write!(f, "DtcgError.SemanticLiteral {{ path: {} }}", v0),
DtcgError::MissingAlias { from: v0, target: v1 } => write!(f, "DtcgError.MissingAlias {{ from: {}, target: {} }}", v0, v1),
DtcgError::AliasTypeMismatch { from: v0, target: v1 } => write!(f, "DtcgError.AliasTypeMismatch {{ from: {}, target: {} }}", v0, v1),
DtcgError::AliasCycle(v0) => write!(f, "DtcgError.AliasCycle {{ path: {} }}", v0),
DtcgError::MissingToken(v0) => write!(f, "DtcgError.MissingToken {{ path: {} }}", v0),
DtcgError::InvalidColor(v0) => write!(f, "DtcgError.InvalidColor {{ detail: {} }}", v0),
DtcgError::IdentCollision { ident: v0, first: v1, second: v2 } => write!(f, "DtcgError.IdentCollision {{ ident: {}, first: {}, second: {} }}", v0, v1, v2),
DtcgError::InvalidNamespace { ns: v0, detail: v1 } => write!(f, "DtcgError.InvalidNamespace {{ ns: {}, detail: {} }}", v0, v1),
}
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DtcgLinearRgb {
pub(crate) r: f64,
pub(crate) g: f64,
pub(crate) b: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DtcgColorObjSeen {
pub(crate) has_space: bool,
pub(crate) has_components: bool,
pub(crate) has_alpha: bool,
pub(crate) has_hex: bool,
}

impl DtcgTier {
// --- Public accessors ---
/// Classifies `path` by its leading `.`-delimited segment (`primitive`, `semantic`, `component`).
pub fn from_path(path: &str) -> DtcgTier {
if path == "primitive" || path.starts_with("primitive.") {
DtcgTier::Primitive
} else if path == "semantic" || path.starts_with("semantic.") {
DtcgTier::Semantic
} else if path == "component" || path.starts_with("component.") {
DtcgTier::Component
} else {
DtcgTier::Other
}
}
}

impl DtcgTier {
/// Whether `tier` is private (`primitive.*` only).
#[inline]
pub fn is_private(self) -> bool {
matches!(self, DtcgTier::Primitive)
}
}

impl ResolvedValue {
/// Returns the `DtcgType` of a resolved concrete value.
#[inline]
pub fn kind(&self) -> DtcgType {
match self {
ResolvedValue::Color(_) => DtcgType::Color,
ResolvedValue::Dimension(_) => DtcgType::Dimension,
ResolvedValue::Number(_) => DtcgType::Number,
ResolvedValue::FontFamily(_) => DtcgType::FontFamily,
}
}
}

impl DtcgDoc {
/// Number of tokens in `doc`.
#[inline]
pub fn len(&self) -> u64 {
self.tokens.len() as u64
}
}

impl DtcgDoc {
/// Whether `doc` contains no tokens.
#[inline]
pub fn is_empty(&self) -> bool {
self.tokens.is_empty()
}
}

impl ResolvedTokens {
/// Number of resolved tokens in `r`.
#[inline]
pub fn len(&self) -> u64 {
self.tokens.len() as u64
}
}

impl ResolvedTokens {
/// Whether `r` contains no resolved tokens.
#[inline]
pub fn is_empty(&self) -> bool {
self.tokens.is_empty()
}
}

impl ResolvedTokens {
/// Borrows the resolved tokens slice (sorted lexicographically by canonical path).
#[inline]
pub fn tokens(&self) -> &[ResolvedToken] {
&self.tokens
}
}

impl ResolvedTokens {
/// Borrows the resolved token at `path`, or `.None` if absent.
#[inline]
pub fn get_view<'a>(&'a self, path: &'a str) -> Option<&'a ResolvedToken> {
let Some(ix) = self.index.lookup_str(path) else {
return None;
};
self.tokens.get(ix as usize)
}
}

impl ResolvedTokens {
/// Looks up a resolved color token as straight sRGB `0xRRGGBBAA`, or `.None` if absent or another type.
pub fn color(&self, path: &str) -> Option<u32> {
let Some(ix) = self.index.lookup_str(path) else {
return None;
};
match &self.tokens[ix as usize].value {
ResolvedValue::Color(rgba) => Some(*rgba),
ResolvedValue::Dimension(_) | ResolvedValue::Number(_) | ResolvedValue::FontFamily(_) => None,
}
}
}

impl ResolvedTokens {
/// Looks up a resolved dimension token as `Pt64`, or `.None` if absent or another type.
pub fn dim(&self, path: &str) -> Option<Pt64> {
let Some(ix) = self.index.lookup_str(path) else {
return None;
};
match &self.tokens[ix as usize].value {
ResolvedValue::Dimension(pt) => Some(*pt),
ResolvedValue::Color(_) | ResolvedValue::Number(_) | ResolvedValue::FontFamily(_) => None,
}
}
}

impl ResolvedTokens {
/// Looks up a resolved finite `f64` number token, or `.None` if absent or another type.
pub fn number(&self, path: &str) -> Option<f64> {
let Some(ix) = self.index.lookup_str(path) else {
return None;
};
match &self.tokens[ix as usize].value {
ResolvedValue::Number(n) => Some(*n),
ResolvedValue::Color(_) | ResolvedValue::Dimension(_) | ResolvedValue::FontFamily(_) => None,
}
}
}

impl ResolvedTokens {
/// Borrows a resolved font-family string without cloning, or `.None` if absent or another type.
pub fn font_family<'a>(&'a self, path: &'a str) -> Option<&'a str> {
let Some(tok) = self.get_view(path) else {
return None;
};
match &tok.value {
ResolvedValue::FontFamily(name) => Some(name),
ResolvedValue::Color(_) | ResolvedValue::Dimension(_) | ResolvedValue::Number(_) => None,
}
}
}

impl ResolvedTokens {
/// Applies bound colors (straight sRGB `0xRRGGBBAA`) and dimensions (`Pt64`) from `r` into `draft`.
/// Validates every binding before writing so `draft` stays unchanged on failure.
pub fn apply_to_draft(&self, draft: &mut ThemeDraft, colors: &[DtcgColorBinding], dims: &[DtcgDimBinding]) -> Result<(), DtcgError> {
dtcg_apply_to_draft(self, draft, colors, dims)
}
}

pub(crate) fn dtcg_apply_to_draft(r: &ResolvedTokens, draft: &mut ThemeDraft, colors: &[DtcgColorBinding], dims: &[DtcgDimBinding]) -> Result<(), DtcgError> {
for i in 0..colors.len() as u64 {
let p = &colors[i as usize].path;
let Some(ix) = r.index.lookup_str(p) else {
return Err(DtcgError::MissingToken(rt::owned(&p)));
};
if !matches!(r.tokens[ix as usize].value, ResolvedValue::Color(_)) {
return Err(DtcgError::InvalidValue { path: rt::owned(&p), detail: Str::lit("expected color token for binding") });
}
if !colors[i as usize].tok.is_valid() {
return Err(DtcgError::InvalidValue { path: rt::owned(&p), detail: Str::lit("color token slot out of range") });
}
}
for i in 0..dims.len() as u64 {
let p = &dims[i as usize].path;
let Some(ix) = r.index.lookup_str(p) else {
return Err(DtcgError::MissingToken(rt::owned(&p)));
};
match &r.tokens[ix as usize].value {
ResolvedValue::Dimension(pt) => {
if pt.to_i32_checked().is_none() {
return Err(DtcgError::InvalidValue { path: rt::owned(&p), detail: Str::lit("dimension overflows ThemeDraft i32 storage") });
}
},
ResolvedValue::Color(_) | ResolvedValue::Number(_) | ResolvedValue::FontFamily(_) => {
return Err(DtcgError::InvalidValue { path: rt::owned(&p), detail: Str::lit("expected dimension token for binding") });
},
}
if !dims[i as usize].tok.is_valid() {
return Err(DtcgError::InvalidValue { path: rt::owned(&p), detail: Str::lit("dimension token slot out of range") });
}
}
for i in 0..colors.len() as u64 {
if let Some(rgba) = r.color(&colors[i as usize].path) {
let _ = draft.set_color_rgba(colors[i as usize].tok, rgba);
}
}
for i in 0..dims.len() as u64 {
if let Some(pt) = r.dim(&dims[i as usize].path) {
let _ = draft.set_dim(dims[i as usize].tok, pt);
}
}
Ok(())
}

// --- Public entrypoints ---
/// Converts an OKLCH color (`l` in `0..=1`, `c >= 0`, `h_deg` in degrees, `alpha` in `0..=1`)
/// to packed straight sRGB `0xRRGGBBAA` using Björn Ottosson's OKLab matrix, chroma-bisection
/// gamut mapping at fixed `L` and `H`, and the IEC 61966-2-1 linear -> sRGB transfer curve
/// rounded half-up to `0..=255`.
pub fn oklch_to_srgba8(l: f64, c: f64, h_deg: f64, alpha: f64) -> Result<u32, DtcgError> {
dtcg_oklch_to_srgba8(l, c, h_deg, alpha)
}

/// Parses a DTCG JSON document, enforcing group/token nesting depth (`MAX_DTCG_DEPTH = 32`),
/// `$type` inheritance from enclosing groups, and exact `{a.b.c}` alias syntax.
pub fn parse_dtcg(json_text: &str) -> Result<DtcgDoc, DtcgError> {
dtcg_parse_doc(json_text)
}

/// Resolves aliases and enforces strict tier rules (`primitive.*`, `semantic.*`, `component.*`;
/// `semantic.*` must be aliases; `primitive.*` is flagged `is_private = true`).
pub fn resolve_dtcg(doc: &DtcgDoc) -> Result<ResolvedTokens, DtcgError> {
dtcg_resolve(doc, TierPolicy::Strict)
}

/// Resolves aliases using `policy` (`TierPolicy.Strict` rejects unknown top-level tiers;
/// `TierPolicy.AllowOther` classifies them as `DtcgTier.Other`).
pub fn resolve_dtcg_with(doc: &DtcgDoc, policy: TierPolicy) -> Result<ResolvedTokens, DtcgError> {
dtcg_resolve(doc, policy)
}

/// Emits deterministic Blood source declaring `priv const` for `primitive.*` and `pub const` for
/// all other tiers, sorted lexicographically by canonical path and sanitized to `UPPER_SNAKE_CASE`.
/// Rejects invalid namespaces and generated identifier collisions.
pub fn emit_tokens_blood(resolved: &ResolvedTokens, ns: &str) -> Result<Str, DtcgError> {
dtcg_emit_blood(resolved, ns)
}

// --- OKLCH -> straight sRGB 0xRRGGBBAA ---
#[inline]
pub(crate) fn dtcg_oklab_to_linear_srgb(l: f64, a: f64, b: f64) -> DtcgLinearRgb {
let l1: f64 = l + 0.3963377774 * a + 0.2158037573 * b;
let m1: f64 = l - 0.1055613458 * a - 0.0638541728 * b;
let s1: f64 = l - 0.0894841775 * a - 1.2914855480 * b;
let l3: f64 = l1 * l1 * l1;
let m3: f64 = m1 * m1 * m1;
let s3: f64 = s1 * s1 * s1;
DtcgLinearRgb { r: 4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3, g: -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3, b: -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3 }
}

#[inline]
pub(crate) fn dtcg_in_srgb_gamut(rgb: DtcgLinearRgb) -> bool {
rgb.r >= 0.0 && rgb.r <= 1.0 && rgb.g >= 0.0 && rgb.g <= 1.0 && rgb.b >= 0.0 && rgb.b <= 1.0
}

#[inline]
pub(crate) fn dtcg_linear_to_srgb(x: f64) -> f64 {
if !(x > 0.0) {
0.0
} else if x >= 1.0 {
1.0
} else if x <= SRGB_ENCODE_KNEE {
12.92 * x
} else {
1.055 * rt::math::pow(x, 1.0 / 2.4) - 0.055
}
}

pub(crate) fn dtcg_bisect_oklch_chroma(l: f64, c_hi: f64, cos_h: f64, sin_h: f64) -> DtcgLinearRgb {
let mut lo: f64 = 0.0;
let mut hi: f64 = c_hi;
let mut best: DtcgLinearRgb = dtcg_oklab_to_linear_srgb(l, 0.0, 0.0);
for _ in 0..OKLCH_BISECT_ITERS {
let mid: f64 = 0.5 * (lo + hi);
let cand: DtcgLinearRgb = dtcg_oklab_to_linear_srgb(l, mid * cos_h, mid * sin_h);
if dtcg_in_srgb_gamut(cand) {
lo = mid;
best = cand;
} else {
hi = mid;
}
}
best
}

pub(crate) fn dtcg_oklch_to_srgba8(l: f64, c: f64, h_deg: f64, alpha: f64) -> Result<u32, DtcgError> {
if !l.is_finite() || !c.is_finite() || !h_deg.is_finite() || !alpha.is_finite() {
return Err(DtcgError::InvalidColor(Str::lit("oklch components must be finite")));
}
if l < 0.0 || l > 1.0 {
return Err(DtcgError::InvalidColor(Str::lit("oklch lightness must be in 0..=1")));
}
if c < 0.0 {
return Err(DtcgError::InvalidColor(Str::lit("oklch chroma must be non-negative")));
}
if alpha < 0.0 || alpha > 1.0 {
return Err(DtcgError::InvalidColor(Str::lit("oklch alpha must be in 0..=1")));
}
let a_byte: u32 = unit_f64_to_u8(alpha);
if l == 0.0 {
return Ok(a_byte);
}
if l == 1.0 {
return Ok(0xffff_ff00 | a_byte);
}
let h_norm: f64 = rt::f64_::rem_euclid(h_deg, 360.0);
let rad: f64 = h_norm * (std::f64::consts::PI / 180.0);
let (sin_h, cos_h) = rt::f64_::sin_cos(rad);
let rgb: DtcgLinearRgb = if c == 0.0 {
dtcg_oklab_to_linear_srgb(l, 0.0, 0.0)
} else if c > OKLCH_MAX_SRGB_CHROMA {
dtcg_bisect_oklch_chroma(l, OKLCH_MAX_SRGB_CHROMA, cos_h, sin_h)
} else {
let raw: DtcgLinearRgb = dtcg_oklab_to_linear_srgb(l, c * cos_h, c * sin_h);
if dtcg_in_srgb_gamut(raw) {
raw
} else {
dtcg_bisect_oklch_chroma(l, c, cos_h, sin_h)
}
};
let r_byte: u32 = unit_f64_to_u8(dtcg_linear_to_srgb(rgb.r));
let g_byte: u32 = unit_f64_to_u8(dtcg_linear_to_srgb(rgb.g));
let b_byte: u32 = unit_f64_to_u8(dtcg_linear_to_srgb(rgb.b));
Ok((r_byte << 24) | (g_byte << 16) | (b_byte << 8) | a_byte)
}

pub(crate) fn dtcg_oklch_for_token(path: &str, l: f64, c: f64, h_deg: f64, alpha: f64) -> Result<u32, DtcgError> {
Ok(match dtcg_oklch_to_srgba8(l, c, h_deg, alpha) { Ok(v) => v, Err(err) => match &err {
DtcgError::InvalidColor(detail) => return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: rt::owned(&detail) }),
other => return Err(other.clone()),
}, })
}

// --- Parsing helpers ---
pub(crate) fn dtcg_join_path(prefix: &str, seg: &str) -> Str {
if prefix.is_empty() {
let mut out: Str = Str::new();
out.push_str(seg);
return out;
}
let mut out: Str = Str::with_capacity(prefix.len() + 1 + seg.len());
out.push_str(prefix);
out.push_str(".");
out.push_str(seg);
out
}

pub(crate) fn dtcg_is_css_ws(b: u8) -> bool {
b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' || b == 12
}

pub(crate) fn dtcg_trim_ascii(s: &str) -> &str {
let bytes = s.as_bytes();
let n: u64 = bytes.len() as u64;
let mut lo: u64 = 0;
while lo < n && dtcg_is_css_ws(bytes[lo as usize]) {
lo += 1;
}
let mut hi: u64 = n;
while hi > lo && dtcg_is_css_ws(bytes[(hi - 1) as usize]) {
hi -= 1;
}
&s[lo as usize..hi as usize]
}

pub(crate) fn dtcg_parse_finite_f64(s: &str, path: &str, detail: &str) -> Result<f64, DtcgError> {
let bytes = s.as_bytes();
let n: u64 = bytes.len() as u64;
if n == 0 || bytes[(n - 1) as usize] == b'.' {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: rt::owned(&detail) });
}
let v: f64 = match rt::num::parse_f64(s) { Ok(v) => v, Err(Malformed { .. }) => return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: rt::owned(&detail) }), };
if !v.is_finite() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: rt::owned(&detail) });
}
if v == 0.0 {
Ok(0.0)
} else {
Ok(v)
}
}

pub(crate) fn dtcg_hex_nibble(b: u8, path: &str) -> Result<u32, DtcgError> {
let d: u8 = rt::num::digit_value(b);
if d >= 16 {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("invalid hex digit in color") });
}
Ok(d as u32)
}

pub(crate) fn dtcg_parse_hex_color(s: &str, path: &str) -> Result<u32, DtcgError> {
let bytes = s.as_bytes();
let n: u64 = bytes.len() as u64;
if n == 4 || n == 5 {
let r: u32 = dtcg_hex_nibble(bytes[1], path)? * 17;
let g: u32 = dtcg_hex_nibble(bytes[2], path)? * 17;
let b: u32 = dtcg_hex_nibble(bytes[3], path)? * 17;
let a: u32 = if n == 5 {
dtcg_hex_nibble(bytes[4], path)? * 17
} else {
255
};
return Ok((r << 24) | (g << 16) | (b << 8) | a);
}
if n == 7 || n == 9 {
let r: u32 = (dtcg_hex_nibble(bytes[1], path)? << 4) | dtcg_hex_nibble(bytes[2], path)?;
let g: u32 = (dtcg_hex_nibble(bytes[3], path)? << 4) | dtcg_hex_nibble(bytes[4], path)?;
let b: u32 = (dtcg_hex_nibble(bytes[5], path)? << 4) | dtcg_hex_nibble(bytes[6], path)?;
let a: u32 = if n == 9 {
(dtcg_hex_nibble(bytes[7], path)? << 4) | dtcg_hex_nibble(bytes[8], path)?
} else {
255
};
return Ok((r << 24) | (g << 16) | (b << 8) | a);
}
Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("hex color must be #RGB, #RGBA, #RRGGBB, or #RRGGBBAA") })
}

pub(crate) fn dtcg_parse_unit_or_pct(s: &str, path: &str, detail: &str) -> Result<f64, DtcgError> {
if s.ends_with("%") {
let raw: f64 = dtcg_parse_finite_f64(&s[..s.len() - 1], path, detail)?;
Ok(raw / 100.0)
} else {
dtcg_parse_finite_f64(s, path, detail)
}
}

pub(crate) fn dtcg_parse_oklch_hue(s: &str, path: &str) -> Result<f64, DtcgError> {
let n: u64 = s.len() as u64;
let deg: f64 = if n > 4 && (&s[(n - 4) as usize..n as usize]).eq_ignore_ascii_case("turn") {
dtcg_parse_finite_f64(&s[..(n - 4) as usize], path, "invalid oklch hue")? * 360.0
} else if n > 3 && (&s[(n - 3) as usize..n as usize]).eq_ignore_ascii_case("deg") {
dtcg_parse_finite_f64(&s[..(n - 3) as usize], path, "invalid oklch hue")?
} else if n > 3 && (&s[(n - 3) as usize..n as usize]).eq_ignore_ascii_case("rad") {
dtcg_parse_finite_f64(&s[..(n - 3) as usize], path, "invalid oklch hue")? * (180.0 / std::f64::consts::PI)
} else {
dtcg_parse_finite_f64(s, path, "invalid oklch hue")?
};
if !deg.is_finite() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("oklch hue overflows finite degrees") });
}
Ok(deg)
}

pub(crate) fn dtcg_parse_oklch_css(s: &str, path: &str) -> Result<u32, DtcgError> {
let inner = dtcg_trim_ascii(&s[6..s.len() - 1]);
let ib = inner.as_bytes();
let in_len: u64 = ib.len() as u64;
let mut slash_pos: Option<u64> = None;
for i in 0..in_len {
if ib[i as usize] == b'/' {
if slash_pos.is_some() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("oklch() allows at most one '/' alpha separator") });
}
slash_pos = Some(i);
}
}
let lhs: &str = match slash_pos {
Some(pos) => dtcg_trim_ascii(&inner[..pos as usize]),
None => inner,
};
let alpha: f64 = match slash_pos {
Some(pos) => {
let rhs = dtcg_trim_ascii(&inner[(pos + 1) as usize..in_len as usize]);
if rhs.is_empty() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("oklch() missing alpha after '/'") });
}
dtcg_parse_unit_or_pct(rhs, path, "invalid oklch alpha")?
},
None => 1.0,
};
// Split lhs into exactly 3 ASCII-whitespace-separated slices (L, C, H).
let lb = lhs.as_bytes();
let ln: u64 = lb.len() as u64;
let mut starts: [u64; 3] = [0u64; 3];
let mut ends: [u64; 3] = [0u64; 3];
let mut count: u64 = 0;
let mut pos: u64 = 0;
while pos < ln {
while pos < ln && dtcg_is_css_ws(lb[pos as usize]) {
pos += 1;
}
if pos >= ln {
break;
}
if count >= 3 {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("oklch() expects exactly three channels (L C H)") });
}
let st: u64 = pos;
while pos < ln && !dtcg_is_css_ws(lb[pos as usize]) {
pos += 1;
}
starts[count as usize] = st;
ends[count as usize] = pos;
count += 1;
}
if count != 3 {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("oklch() expects exactly three channels (L C H)") });
}
let l: f64 = dtcg_parse_unit_or_pct(&lhs[starts[0] as usize..ends[0] as usize], path, "invalid oklch lightness")?;
let c: f64 = dtcg_parse_finite_f64(&lhs[starts[1] as usize..ends[1] as usize], path, "invalid oklch chroma")?;
let h: f64 = dtcg_parse_oklch_hue(&lhs[starts[2] as usize..ends[2] as usize], path)?;
dtcg_oklch_for_token(path, l, c, h, alpha)
}

pub(crate) fn dtcg_parse_color_components(v: &Value, path: &str) -> Result<[f64; 3], DtcgError> {
match v {
Value::List(items) => {
if items.len() != 3 {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("color components must have length 3") });
}
let mut out: [f64; 3] = [0.0; 3];
for i in 0u64..3 {
let Some(num) = items[i as usize].as_f64() else {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("color component must be a finite number") });
};
if !num.is_finite() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("color component must be finite") });
}
out[i as usize] = num;
}
Ok(out)
},
Value::Null | Value::Bool(..) | Value::Number(..) | Value::Str(..) | Value::Object { .. } => {
Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("color components must be an array of 3 numbers") })
},
}
}

pub(crate) fn dtcg_parse_color_object(keys: &[Str], values: &[Value], path: &str) -> Result<u32, DtcgError> {
let n: u64 = (keys.len() as u64).min(values.len() as u64);
let mut seen = DtcgColorObjSeen { has_space: false, has_components: false, has_alpha: false, has_hex: false };
let mut is_oklch: bool = false;
let mut comps: [f64; 3] = [0.0; 3];
let mut alpha: f64 = 1.0;
for i in 0..n {
let k = &keys[i as usize];
if k == "colorSpace" {
if seen.has_space {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("duplicate colorSpace field") });
}
let Some(sp) = values[i as usize].as_str_view() else {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("colorSpace must be a string") });
};
if sp == "oklch" {
is_oklch = true;
} else if sp == "srgb" {
is_oklch = false;
} else {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("unsupported colorSpace (expected oklch or srgb)") });
}
seen.has_space = true;
} else if k == "components" {
if seen.has_components {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("duplicate components field") });
}
comps = dtcg_parse_color_components(&values[i as usize], path)?;
seen.has_components = true;
} else if k == "alpha" {
if seen.has_alpha {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("duplicate alpha field") });
}
let Some(a) = values[i as usize].as_f64() else {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("color alpha must be a finite number") });
};
if !a.is_finite() || a < 0.0 || a > 1.0 {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("color alpha must be in 0..=1") });
}
alpha = a;
seen.has_alpha = true;
} else if k == "hex" {
if seen.has_hex {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("duplicate hex field") });
}
if !values[i as usize].is_str() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("color hex fallback must be a string") });
}
seen.has_hex = true;
} else {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("unknown field in color object") });
}
}
if !seen.has_space {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("color object missing colorSpace") });
}
if !seen.has_components {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("color object missing components") });
}
if is_oklch {
return dtcg_oklch_for_token(path, comps[0], comps[1], comps[2], alpha);
}
if comps[0] < 0.0 || comps[0] > 1.0 || comps[1] < 0.0 || comps[1] > 1.0 || comps[2] < 0.0 || comps[2] > 1.0 {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("srgb components must be in 0..=1") });
}
let r: u32 = unit_f64_to_u8(comps[0]);
let g: u32 = unit_f64_to_u8(comps[1]);
let b: u32 = unit_f64_to_u8(comps[2]);
let a: u32 = unit_f64_to_u8(alpha);
Ok((r << 24) | (g << 16) | (b << 8) | a)
}

pub(crate) fn dtcg_parse_color(v: &Value, path: &str) -> Result<u32, DtcgError> {
match v {
Value::Str(value) => {
let trimmed = dtcg_trim_ascii(value);
if trimmed.starts_with("#") {
dtcg_parse_hex_color(trimmed, path)
} else if trimmed.len() >= 7 && (&trimmed[..6]).eq_ignore_ascii_case("oklch(") && trimmed.ends_with(")") {
dtcg_parse_oklch_css(trimmed, path)
} else {
Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("expected #hex or oklch(...) color string") })
}
},
Value::Object { keys, values } => {
dtcg_parse_color_object(keys, values, path)
},
Value::Null | Value::Bool(..) | Value::Number(..) | Value::List(..) => {
Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("color value must be a string or DTCG color object") })
},
}
}

pub(crate) fn dtcg_parse_dimension(v: &Value, path: &str) -> Result<Pt64, DtcgError> {
let Some(raw) = v.as_str_view() else {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("dimension value must be a string with unit") });
};
let trimmed = dtcg_trim_ascii(raw);
let n: u64 = trimmed.len() as u64;
let (num_str, factor) = if n > 3 && trimmed.ends_with("rem") {
(&trimmed[..(n - 3) as usize], DTCG_REM_PT)
} else if n > 2 && trimmed.ends_with("px") {
(&trimmed[..(n - 2) as usize], 1.0)
} else if n > 2 && trimmed.ends_with("pt") {
(&trimmed[..(n - 2) as usize], 1.0)
} else if n > 2 && trimmed.ends_with("dp") {
(&trimmed[..(n - 2) as usize], 1.0)
} else {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("dimension must end with px, pt, rem, or dp") });
};
let num: f64 = dtcg_parse_finite_f64(num_str, path, "invalid dimension number")?;
let pt: f64 = num * factor;
let scaled: f64 = pt * 64.0;
if !scaled.is_finite() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("dimension overflows Pt64 range") });
}
let rounded: f64 = if scaled < 0.0 {
scaled - 0.5
} else {
scaled + 0.5
};
if rounded <= PT64_F64_MIN_BOUND || rounded >= PT64_F64_MAX_BOUND {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("dimension overflows Pt64 range") });
}
Ok(Pt64 { raw: rounded as i64 })
}

pub(crate) fn dtcg_parse_number(v: &Value, path: &str) -> Result<f64, DtcgError> {
let Some(x) = v.as_f64() else {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("number token must be a finite JSON number") });
};
if !x.is_finite() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("number token must be finite") });
}
if x == 0.0 {
Ok(0.0)
} else {
Ok(x)
}
}

pub(crate) fn dtcg_parse_font_family(v: &Value, path: &str) -> Result<Str, DtcgError> {
match v {
Value::Str(value) => {
if value.is_empty() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("fontFamily cannot be empty") });
}
Ok(rt::owned(&value))
},
Value::List(items) => {
if items.is_empty() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("fontFamily array cannot be empty") });
}
for i in 0..items.len() as u64 {
let Some(entry) = items[i as usize].as_str_view() else {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("fontFamily array entries must be strings") });
};
if entry.is_empty() {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("fontFamily array entries cannot be empty") });
}
}
let Some(first) = items[0].as_str() else {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("fontFamily array entries must be strings") });
};
Ok(first)
},
Value::Null | Value::Bool(..) | Value::Number(..) | Value::Object { .. } => {
Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("fontFamily must be a string or array of strings") })
},
}
}

pub(crate) fn dtcg_validate_segment(seg: &str, path: &str) -> Result<(), DtcgError> {
let bytes = seg.as_bytes();
let n: u64 = bytes.len() as u64;
if n == 0 {
return Err(DtcgError::InvalidKey { path: rt::owned(&path), detail: Str::lit("token or group name cannot be empty") });
}
for i in 0..n {
let b: u8 = bytes[i as usize];
if b == b'.' || b == b'{' || b == b'}' {
return Err(DtcgError::InvalidKey { path: rt::owned(&path), detail: Str::lit("token or group name cannot contain '.', '{', or '}'") });
}
if b < 32 || b == 127 {
return Err(DtcgError::InvalidKey { path: rt::owned(&path), detail: Str::lit("token or group name cannot contain control bytes") });
}
}
Ok(())
}

pub(crate) fn dtcg_parse_alias_target(s: &str, path: &str) -> Result<Option<Str>, DtcgError> {
if !(s.starts_with("{") && s.ends_with("}")) {
return Ok(None);
}
let inner = &s[1..s.len() - 1];
let bytes = inner.as_bytes();
let n: u64 = bytes.len() as u64;
if n == 0 {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("alias reference cannot be empty") });
}
let mut seg_start: u64 = 0;
for i in 0..n {
let b: u8 = bytes[i as usize];
if b == b'{' || b == b'}' || b < 32 || b == 127 {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("malformed alias reference") });
}
if b == b'.' {
if i == seg_start {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("alias reference contains an empty segment") });
}
seg_start = i + 1;
}
}
if seg_start == n {
return Err(DtcgError::InvalidValue { path: rt::owned(&path), detail: Str::lit("alias reference ends with '.'") });
}
let mut owned: Str = Str::new();
owned.push_str(inner);
Ok(Some(owned))
}

pub(crate) fn dtcg_parse_type_name(v: &Value, path: &str) -> Result<DtcgType, DtcgError> {
let Some(kind) = v.as_str_view() else {
return Err(DtcgError::InvalidTypeField(rt::owned(&path)));
};
if kind == "color" {
Ok(DtcgType::Color)
} else if kind == "dimension" {
Ok(DtcgType::Dimension)
} else if kind == "number" {
Ok(DtcgType::Number)
} else if kind == "fontFamily" {
Ok(DtcgType::FontFamily)
} else {
Err(DtcgError::UnknownType { path: rt::owned(&path), kind: rt::owned(&kind) })
}
}

pub(crate) fn dtcg_check_duplicate_keys(keys: &[Str], prefix: &str) -> Result<(), DtcgError> {
let n: u64 = keys.len() as u64;
if n <= 16 {
for i in 0..n {
for j in (i + 1)..n {
if keys[i as usize] == keys[j as usize] {
if keys[i as usize].starts_with("$") {
return Err(DtcgError::InvalidKey { path: rt::owned(&prefix), detail: Str::lit("duplicate metadata key") });
}
return Err(DtcgError::DuplicateToken(dtcg_join_path(prefix, &keys[i as usize])));
}
}
}
return Ok(());
}
let mut seen: Map<Str, u8> = rt::Map::<Str, u8>::with_capacity(n);
for i in 0..n {
if seen.contains_str(&keys[i as usize]) {
if keys[i as usize].starts_with("$") {
return Err(DtcgError::InvalidKey { path: rt::owned(&prefix), detail: Str::lit("duplicate metadata key") });
}
return Err(DtcgError::DuplicateToken(dtcg_join_path(prefix, &keys[i as usize])));
}
seen.insert_str_view(&keys[i as usize], 1);
}
Ok(())
}

pub(crate) fn dtcg_walk_object(keys: &[Str], values: &[Value], prefix: &str, depth: u64, inherited: Option<DtcgType>, out: &mut Vec<DtcgToken>) -> Result<(), DtcgError> {
let n: u64 = (keys.len() as u64).min(values.len() as u64);
dtcg_check_duplicate_keys(&keys[..n as usize], prefix)?;
let mut val_idx: Option<u64> = None;
let mut own_type: Option<DtcgType> = None;
let mut has_child: bool = false;
for i in 0..n {
let k = &keys[i as usize];
if k.starts_with("$") {
if k == DTCG_KEY_VALUE {
val_idx = Some(i);
} else if k == DTCG_KEY_TYPE {
own_type = Some(dtcg_parse_type_name(&values[i as usize], prefix)?);
} else if k == DTCG_KEY_DESCRIPTION {
if !values[i as usize].is_str() {
return Err(DtcgError::InvalidDescription(rt::owned(&prefix)));
}
} else if k == DTCG_KEY_EXTENSIONS {
if !values[i as usize].is_object() {
return Err(DtcgError::InvalidKey { path: rt::owned(&prefix), detail: Str::lit("extensions metadata must be a JSON object") });
}
} else {
return Err(DtcgError::InvalidKey { path: rt::owned(&prefix), detail: Str::lit("unknown reserved '$' metadata key") });
}
} else {
has_child = true;
}
}
let eff_type: Option<DtcgType> = match own_type {
Some(t) => Some(t),
None => inherited,
};
if let Some(vi) = val_idx {
if depth == 0 {
return Err(DtcgError::InvalidKey { path: Str::new(), detail: Str::lit("root object cannot be a token") });
}
if has_child {
return Err(DtcgError::MixedGroupAndToken(rt::owned(&prefix)));
}
let raw_val = &values[vi as usize];
let parsed: DtcgValue = match raw_val.as_str_view() {
Some(sv) => match dtcg_parse_alias_target(sv, prefix)? {
Some(target) => DtcgValue::Alias(target),
None => dtcg_parse_typed_literal(raw_val, eff_type, prefix)?,
},
None => dtcg_parse_typed_literal(raw_val, eff_type, prefix)?,
};
out.push(DtcgToken { path: rt::owned(&prefix), declared_type: eff_type, value: parsed });
return Ok(());
}
for i in 0..n {
let k = &keys[i as usize];
if k.starts_with("$") {
continue;
}
dtcg_validate_segment(k, prefix)?;
let child_path: Str = dtcg_join_path(prefix, k);
let next_depth: u64 = depth + 1;
if next_depth > MAX_DTCG_DEPTH {
return Err(DtcgError::DepthExceeded { path: child_path, limit: MAX_DTCG_DEPTH });
}
match &values[i as usize] {
Value::Object { keys: ck, values: cv } => {
dtcg_walk_object(ck, cv, &child_path, next_depth, eff_type, out)?;
},
Value::Null | Value::Bool(..) | Value::Number(..) | Value::Str(..) | Value::List(..) => {
return Err(DtcgError::InvalidValue { path: child_path, detail: Str::lit("token or group must be a JSON object") });
},
}
}
Ok(())
}

pub(crate) fn dtcg_parse_typed_literal(raw_val: &Value, eff_type: Option<DtcgType>, path: &str) -> Result<DtcgValue, DtcgError> {
let Some(ty) = eff_type else {
return Err(DtcgError::MissingType(rt::owned(&path)));
};
match ty {
DtcgType::Color => Ok(DtcgValue::Color(dtcg_parse_color(raw_val, path)?)),
DtcgType::Dimension => Ok(DtcgValue::Dimension(dtcg_parse_dimension(raw_val, path)?)),
DtcgType::Number => Ok(DtcgValue::Number(dtcg_parse_number(raw_val, path)?)),
DtcgType::FontFamily => Ok(DtcgValue::FontFamily(dtcg_parse_font_family(raw_val, path)?)),
}
}

pub(crate) fn dtcg_parse_doc(json_text: &str) -> Result<DtcgDoc, DtcgError> {
let root: Value = match rt::json::decode_value_bytes(json_text.as_bytes(), MAX_DTCG_DEPTH + DTCG_JSON_DEPTH_SLACK) { Ok(v) => v, Err(bad) => {
if bad.expected.contains("levels of nesting") {
return Err(DtcgError::DepthExceeded { path: Str::new(), limit: MAX_DTCG_DEPTH });
}
return Err(DtcgError::InvalidJson { offset: bad.at, detail: bad.format() });
}, };
let mut tokens: Vec<DtcgToken> = Vec::new();
match &root {
Value::Object { keys, values } => {
dtcg_walk_object(keys, values, "", 0, None, &mut tokens)?;
},
Value::Null | Value::Bool(..) | Value::Number(..) | Value::Str(..) | Value::List(..) => {
return Err(DtcgError::RootNotObject);
},
}
Ok(DtcgDoc { tokens })
}

// --- Resolution & tier validation ---
pub(crate) fn dtcg_own_str(s: &str) -> Str {
let mut out: Str = Str::new();
out.push_str(s);
out
}

pub(crate) fn dtcg_literal_kind(v: &DtcgValue, path: &str) -> Result<DtcgType, DtcgError> {
match v {
DtcgValue::Color(_) => Ok(DtcgType::Color),
DtcgValue::Dimension(_) => Ok(DtcgType::Dimension),
DtcgValue::Number(x) => {
if !(*x).is_finite() {
return Err(DtcgError::InvalidValue { path: dtcg_own_str(path), detail: Str::lit("number token must be finite") });
}
Ok(DtcgType::Number)
},
DtcgValue::FontFamily(_) => Ok(DtcgType::FontFamily),
DtcgValue::Alias(..) => Err(DtcgError::InvalidValue { path: dtcg_own_str(path), detail: Str::lit("unexpected alias") }),
}
}

pub(crate) fn dtcg_materialize_literal(v: &DtcgValue) -> Result<ResolvedValue, DtcgError> {
match v {
DtcgValue::Color(rgba) => Ok(ResolvedValue::Color(*rgba)),
DtcgValue::Dimension(pt) => Ok(ResolvedValue::Dimension(*pt)),
DtcgValue::Number(x) => Ok(ResolvedValue::Number(if *x == 0.0 {
0.0
} else {
*x
})),
DtcgValue::FontFamily(name) => Ok(ResolvedValue::FontFamily(dtcg_own_str(name))),
DtcgValue::Alias(target) => Err(DtcgError::AliasCycle(dtcg_own_str(target))),
}
}

#[derive(Clone, Debug)]
pub(crate) struct DtcgResolveScratch {
pub(crate) state: Vec<u8>,
pub(crate) origin: Vec<u64>,
pub(crate) origin_kind: Vec<DtcgType>,
pub(crate) hop_depth: Vec<u64>,
pub(crate) chain: Vec<u64>,
}

pub(crate) fn dtcg_resolve_chain(doc: &DtcgDoc, index: &Map<Str, u64>, start: u64, sc: &mut DtcgResolveScratch) -> Result<(), DtcgError> {
sc.chain.clear();
let mut cur: u64 = start;
let mut terminal_idx: u64 = 0;
let mut terminal_kind: DtcgType = DtcgType::Color;
let mut base_hops: u64 = 0;
loop {
if sc.state[cur as usize] == DTCG_STATE_VISITING {
return Err(DtcgError::AliasCycle(dtcg_own_str(&doc.tokens[cur as usize].path)));
}
if sc.state[cur as usize] == DTCG_STATE_VISITED {
terminal_idx = sc.origin[cur as usize];
terminal_kind = sc.origin_kind[cur as usize];
base_hops = sc.hop_depth[cur as usize];
break;
}
sc.state[cur as usize] = DTCG_STATE_VISITING;
match &doc.tokens[cur as usize].value {
DtcgValue::Alias(target) => {
sc.chain.push(cur);
if sc.chain.len() as u64 > MAX_ALIAS_HOPS {
return Err(DtcgError::AliasCycle(dtcg_own_str(&doc.tokens[cur as usize].path)));
}
let Some(next) = index.lookup_str(target) else {
return Err(DtcgError::MissingAlias { from: dtcg_own_str(&doc.tokens[cur as usize].path), target: dtcg_own_str(target) });
};
cur = next;
},
DtcgValue::Color(_) | DtcgValue::Dimension(_) | DtcgValue::Number(_) | DtcgValue::FontFamily(_) => {
let lit_kind = dtcg_literal_kind(&doc.tokens[cur as usize].value, &doc.tokens[cur as usize].path)?;
if let Some(decl) = doc.tokens[cur as usize].declared_type {
if decl != lit_kind {
return Err(DtcgError::InvalidValue { path: dtcg_own_str(&doc.tokens[cur as usize].path), detail: Str::lit("token value does not match declared type") });
}
}
sc.origin[cur as usize] = cur;
sc.origin_kind[cur as usize] = lit_kind;
sc.hop_depth[cur as usize] = 0;
sc.state[cur as usize] = DTCG_STATE_VISITED;
terminal_idx = cur;
terminal_kind = lit_kind;
base_hops = 0;
break;
},
}
}
let mut hops: u64 = base_hops;
let mut rem: u64 = sc.chain.len() as u64;
while rem > 0 {
rem -= 1;
let idx: u64 = sc.chain[rem as usize];
hops += 1;
if hops > MAX_ALIAS_HOPS {
return Err(DtcgError::AliasCycle(dtcg_own_str(&doc.tokens[idx as usize].path)));
}
if let Some(expected) = doc.tokens[idx as usize].declared_type {
if expected != terminal_kind {
let target_path: Str = match &doc.tokens[idx as usize].value {
DtcgValue::Alias(target) => dtcg_own_str(target),
DtcgValue::Color(_) | DtcgValue::Dimension(_) | DtcgValue::Number(_) | DtcgValue::FontFamily(_) => dtcg_own_str(&doc.tokens[terminal_idx as usize].path),
};
return Err(DtcgError::AliasTypeMismatch { from: dtcg_own_str(&doc.tokens[idx as usize].path), target: target_path });
}
}
sc.origin[idx as usize] = terminal_idx;
sc.origin_kind[idx as usize] = terminal_kind;
sc.hop_depth[idx as usize] = hops;
sc.state[idx as usize] = DTCG_STATE_VISITED;
}
Ok(())
}

pub(crate) fn dtcg_resolve(doc: &DtcgDoc, policy: TierPolicy) -> Result<ResolvedTokens, DtcgError> {
let n: u64 = doc.tokens.len() as u64;
let mut order: Vec<u64> = Vec::with_capacity(n as usize);
for i in 0..n {
order.push(i);
}
rt::sure(rt::vec_::sort_by(&mut order, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(rt::text::cmp(&doc.tokens[a as usize].path, &doc.tokens[b as usize].path)) }));
let mut raw_index: Map<Str, u64> = rt::Map::<Str, u64>::with_capacity(n);
for pos in 0..n {
let i: u64 = order[pos as usize];
let p = &doc.tokens[i as usize].path;
if p.is_empty() {
return Err(DtcgError::InvalidKey { path: Str::new(), detail: Str::lit("token path cannot be empty") });
}
if raw_index.contains_str(p) {
return Err(DtcgError::DuplicateToken(dtcg_own_str(p)));
}
let tier = DtcgTier::from_path(p);
if matches!(policy, TierPolicy::Strict) {
if matches!(tier, DtcgTier::Other) {
return Err(DtcgError::UnknownTier(dtcg_own_str(p)));
}
}
if matches!(tier, DtcgTier::Semantic) {
if !matches!(doc.tokens[i as usize].value, DtcgValue::Alias(..)) {
return Err(DtcgError::SemanticLiteral(dtcg_own_str(p)));
}
}
raw_index.insert_str_view(p, i);
}
let mut state: Vec<u8> = Vec::with_capacity(n as usize);
let mut origin: Vec<u64> = Vec::with_capacity(n as usize);
let mut origin_kind: Vec<DtcgType> = Vec::with_capacity(n as usize);
let mut hop_depth: Vec<u64> = Vec::with_capacity(n as usize);
for _ in 0..n {
state.push(DTCG_STATE_UNVISITED);
origin.push(0);
origin_kind.push(DtcgType::Color);
hop_depth.push(0);
}
let mut sc = DtcgResolveScratch { state, origin, origin_kind, hop_depth, chain: Vec::new() };
for pos in 0..n {
let i: u64 = order[pos as usize];
if sc.state[i as usize] == DTCG_STATE_VISITED {
continue;
}
dtcg_resolve_chain(doc, &raw_index, i, &mut sc)?;
}
let mut out_tokens: Vec<ResolvedToken> = Vec::with_capacity(n as usize);
let mut out_index: Map<Str, u64> = rt::Map::<Str, u64>::with_capacity(n);
for pos in 0..n {
let src_i: u64 = order[pos as usize];
let p = &doc.tokens[src_i as usize].path;
let tier = DtcgTier::from_path(p);
let val = dtcg_materialize_literal(&doc.tokens[sc.origin[src_i as usize] as usize].value)?;
out_index.insert_str_view(p, pos);
out_tokens.push(ResolvedToken { path: dtcg_own_str(p), tier, is_private: tier.is_private(), value: val });
}
Ok(ResolvedTokens { tokens: out_tokens, index: out_index })
}

// --- Deterministic Blood codegen ---
pub(crate) fn dtcg_is_ident_start(b: u8) -> bool {
b == b'_' || (b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z')
}

pub(crate) fn dtcg_is_ident_cont(b: u8) -> bool {
dtcg_is_ident_start(b) || (b >= b'0' && b <= b'9')
}

pub(crate) fn dtcg_validate_namespace(ns: &str) -> Result<(), DtcgError> {
let bytes = ns.as_bytes();
let n: u64 = bytes.len() as u64;
if n == 0 {
return Err(DtcgError::InvalidNamespace { ns: dtcg_own_str(ns), detail: Str::lit("namespace cannot be empty") });
}
let mut seg_start: u64 = 0;
for i in 0..=n {
let at_end: bool = i == n;
if at_end || bytes[i as usize] == b'.' {
let seg_len: u64 = i - seg_start;
if seg_len == 0 {
return Err(DtcgError::InvalidNamespace { ns: dtcg_own_str(ns), detail: Str::lit("namespace contains an empty segment") });
}
if seg_len == 1 && bytes[seg_start as usize] == b'_' {
return Err(DtcgError::InvalidNamespace { ns: dtcg_own_str(ns), detail: Str::lit("namespace segment cannot be '_'") });
}
if !dtcg_is_ident_start(bytes[seg_start as usize]) {
return Err(DtcgError::InvalidNamespace { ns: dtcg_own_str(ns), detail: Str::lit("namespace segment must start with a letter or '_'") });
}
for j in (seg_start + 1)..i {
if !dtcg_is_ident_cont(bytes[j as usize]) {
return Err(DtcgError::InvalidNamespace { ns: dtcg_own_str(ns), detail: Str::lit("namespace contains invalid identifier byte") });
}
}
seg_start = i + 1;
}
}
Ok(())
}

pub(crate) fn dtcg_push_ascii(out: &mut Str, b: u8) {
if b < 128 {
rt::text::push_byte(out, b);
} else {
out.push_str("_");
}
}

pub(crate) fn dtcg_sanitize_ident_into(path: &str, ident: &mut Str) {
ident.clear();
let bytes = path.as_bytes();
let n: u64 = bytes.len() as u64;
if n == 0 {
ident.push_str("__");
return;
}
if bytes[0] >= b'0' && bytes[0] <= b'9' {
ident.push_str("_");
}
for i in 0..n {
let b: u8 = bytes[i as usize];
if b >= b'a' && b <= b'z' {
dtcg_push_ascii(ident, b - 32);
} else if (b >= b'A' && b <= b'Z') || (b >= b'0' && b <= b'9') {
dtcg_push_ascii(ident, b);
} else {
ident.push_str("_");
}
}
if ident == "_" {
ident.push_str("_");
}
}

pub(crate) fn dtcg_push_blood_str(out: &mut Str, s: &str) {
out.push_str("\"");
let bytes = s.as_bytes();
let n: u64 = bytes.len() as u64;
let mut run: u64 = 0;
for i in 0..n {
let b: u8 = bytes[i as usize];
let needs_esc: bool = b == b'\\' || b == b'"' || b == b'$' || b < 32 || b == 127;
if !needs_esc {
continue;
}
if i > run {
out.push_str(&s[run as usize..i as usize]);
}
if b == b'\\' {
out.push_str(r"\\");
} else if b == b'"' {
out.push_str(r#"\""#);
} else if b == b'$' {
out.push_str(r"$$");
} else if b == b'\n' {
out.push_str(r"\n");
} else if b == b'\r' {
out.push_str(r"\r");
} else if b == b'\t' {
out.push_str(r"\t");
} else if b == 0 {
out.push_str(r"\0");
} else {
out.push_str(r"\x");
rt::text::push_hex_u64(out, b as u64, 2);
}
run = i + 1;
}
if run < n {
out.push_str(&s[run as usize..n as usize]);
}
out.push_str("\"");
}

pub(crate) fn dtcg_emit_blood(resolved: &ResolvedTokens, ns: &str) -> Result<Str, DtcgError> {
dtcg_validate_namespace(ns)?;
let n: u64 = resolved.tokens.len() as u64;
let mut order: Vec<u64> = Vec::with_capacity(n as usize);
for i in 0..n {
order.push(i);
}
rt::sure(rt::vec_::sort_by(&mut order, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(rt::text::cmp(&resolved.tokens[a as usize].path, &resolved.tokens[b as usize].path)) }));
let mut out: Str = Str::with_capacity((96 + n * 64) as usize);
out.push_str("/// Generated by ui_tokens.dtcg — do not edit by hand.\nnamespace ");
out.push_str(ns);
out.push_str("\n");
if n > 0 {
out.push_str("\n");
}
let mut seen_idents: Map<Str, u64> = rt::Map::<Str, u64>::with_capacity(n);
let mut ident: Str = Str::new();
for pos in 0..n {
let idx: u64 = order[pos as usize];
let p = &resolved.tokens[idx as usize].path;
dtcg_sanitize_ident_into(p, &mut ident);
if let Some(prev_idx) = seen_idents.lookup_str(&ident) {
return Err(DtcgError::IdentCollision { ident: dtcg_own_str(&ident), first: dtcg_own_str(&resolved.tokens[prev_idx as usize].path), second: dtcg_own_str(p) });
}
seen_idents.insert_str_view(&ident, idx);
if resolved.tokens[idx as usize].is_private {
out.push_str("priv const ");
} else {
out.push_str("pub const ");
}
out.push_str(&ident);
match &resolved.tokens[idx as usize].value {
ResolvedValue::Color(rgba) => {
out.push_str(": u32 = 0x");
rt::text::push_hex_u64(&mut out, *rgba as u64, 8);
out.push_str("u32\n");
},
ResolvedValue::Dimension(pt) => {
out.push_str(": ui.tokens.Pt64 = ui.tokens.Pt64 { raw: ");
rt::text::push_i64(&mut out, pt.raw);
out.push_str("i64 }\n");
},
ResolvedValue::Number(num) => {
if !(*num).is_finite() {
return Err(DtcgError::InvalidValue { path: dtcg_own_str(p), detail: Str::lit("number token must be finite") });
}
let norm: f64 = if *num == 0.0 {
0.0
} else {
*num
};
out.push_str(": f64 = ");
rt::text::push_f64_shortest(&mut out, norm);
out.push_str("\n");
},
ResolvedValue::FontFamily(name) => {
out.push_str(": str = ");
dtcg_push_blood_str(&mut out, name);
out.push_str("\n");
},
}
}
Ok(out)
}
