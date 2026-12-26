//! The tables that headers can reach (`parse/doc.blood`, `parse/doc/tree.blood`).
//!
//! Tables form an arena, so a header can reopen one. While JSON is written, each table collects
//! the text of its members in `body`. A member that a later header may extend leaves a gap behind
//! its key, and its own text is put there at the end.
use super::value::Value;
use super::{MAX_DEPTH, Outcome};
use crate::json;
use crate::out::{put, put_all};
use crate::text::fault;
use std::borrow::Cow;

/// Tables with at least this many fields are looked up through an index.
pub const SMALL_TABLE: usize = 32;
pub const ROOT: usize = 0;

/// A key: a slice of the source, or a number in `Doc::decoded` when it held escapes.
#[derive(Clone, Copy)]
pub struct Key {
    pub from: usize,
    /// The end of the slice and two flags.
    to: usize,
}

const DECODED: usize = 1 << (usize::BITS - 1);
/// The slice needs no escaping in JSON.
const SAFE: usize = 1 << (usize::BITS - 2);

impl Key {
    #[inline(always)]
    pub fn safe(from: usize, to: usize) -> Key {
        Key {
            from,
            to: to | SAFE,
        }
    }
    pub fn slice(from: usize, to: usize) -> Key {
        Key { from, to }
    }
    pub fn decoded(number: usize) -> Key {
        Key {
            from: number,
            to: DECODED,
        }
    }
    #[inline(always)]
    pub fn end(self) -> usize {
        self.to & (SAFE - 1)
    }
    #[inline(always)]
    pub fn is_safe(self) -> bool {
        self.to & SAFE != 0
    }
    #[inline(always)]
    pub fn is_decoded(self) -> bool {
        self.to & DECODED != 0
    }
}

/// How a table came to be, which decides what may extend it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Origin {
    /// Only named as a parent in a header.
    Implicit,
    Explicit,
    /// By dotted keys in this section.
    Dotted(usize),
}

/// What is wanted from a table: a path is followed only through matching keys, but the rest is
/// still checked.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Focus {
    Skip,
    /// The table is where this step of the path is to be looked up.
    Seek(usize),
    Keep,
    Json,
}

/// One step of a path.
pub enum Seek {
    Key {
        name: String,
        /// The index that the name also stands for in an array.
        index: Option<usize>,
    },
    Index(usize),
    Last,
}

#[derive(Clone, Copy)]
pub enum Child {
    Table(usize),
    Array(usize),
}

/// What the path led to.
pub enum Selected<'a> {
    Open(Child),
    Closed(Value<'a>),
    /// In `Doc::selected_json`.
    Json,
}

/// The kind of a field, in the low three bits of `Field::end_tag`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Tag {
    /// A checked value that was not kept, or that is in the body.
    Scalar,
    Composite,
    /// A table or an array of tables that headers can still extend; `payload` is its number.
    Table,
    Array,
    /// A value in `Doc::values`; `payload` is its number.
    ClosedScalar,
    ClosedComposite,
    /// A string slice of the source, from `payload` to `end`.
    Span,
    /// The bits of a number or boolean in `payload`; `end` is the kind.
    Inline,
}

pub const INLINE_FALSE: usize = 0;
pub const INLINE_TRUE: usize = 1;
pub const INLINE_INT: usize = 2;
pub const INLINE_FLOAT: usize = 3;

/// 32 bytes without anything to drop.
#[derive(Clone, Copy)]
pub struct Field {
    key: Key,
    payload: u64,
    /// The length of the body behind the key, above the tag.
    end_tag: u64,
}

impl Field {
    #[inline(always)]
    pub fn new(key: Key, payload: u64, end: usize, tag: Tag) -> Field {
        Field {
            key,
            payload,
            end_tag: (end as u64) << 3 | tag as u64,
        }
    }
    #[inline(always)]
    pub fn tag(&self) -> Tag {
        match self.end_tag & 7 {
            0 => Tag::Scalar,
            1 => Tag::Composite,
            2 => Tag::Table,
            3 => Tag::Array,
            4 => Tag::ClosedScalar,
            5 => Tag::ClosedComposite,
            6 => Tag::Span,
            _ => Tag::Inline,
        }
    }
    fn end(&self) -> usize {
        (self.end_tag >> 3) as usize
    }
    pub fn number(&self) -> usize {
        self.payload as usize
    }
}

pub struct Node {
    origin: Origin,
    pub focus: Focus,
    /// Whether a field can still be extended by a header.
    pub has_open: bool,
    /// Once true, the fields stay out of the shared pool.
    pub private: bool,
    open_count: usize,
    pub fields: Vec<Field>,
    /// A slice of `Doc::field_pool`, if it is not empty.
    pub pool_start: usize,
    pub pool_len: usize,
    /// The hashes of the keys, once there is an index.
    hashes: Vec<u64>,
    /// An open-addressed index: zero is free, else the field number plus one.
    slots: Vec<u32>,
    pub body: Vec<u8>,
    /// A slice of `Doc::body_pool`, if it is not empty.
    pub body_start: usize,
    pub body_len: usize,
}

impl Node {
    fn new(origin: Origin, focus: Focus) -> Node {
        Node {
            origin,
            focus,
            has_open: false,
            private: false,
            open_count: 0,
            fields: Vec::new(),
            pool_start: 0,
            pool_len: 0,
            hashes: Vec::new(),
            slots: Vec::new(),
            body: Vec::new(),
            body_start: 0,
            body_len: 0,
        }
    }
    fn len(&self) -> usize {
        self.pool_len.max(self.fields.len())
    }
    /// Whether the table is as good as new, so that the flat scanners can fill it.
    pub fn is_fresh(&self) -> bool {
        self.len() == 0 && !self.has_open && self.slots.is_empty()
    }
}

pub struct TableArray {
    pub focus: Focus,
    /// Only the last item is stored when the others are not wanted.
    pub items: Vec<usize>,
    /// The number of all items.
    pub count: usize,
}

/// What a lookup learned, for the insertion that follows a miss.
#[derive(Default, Clone, Copy)]
pub struct Probe {
    hash: u64,
    slot: usize,
}

/// A dotted prefix that was resolved last, to skip it next time.
#[derive(Default, Clone, Copy)]
pub struct Prefix {
    pub section: usize,
    pub from: usize,
    pub len: usize,
    pub node: usize,
    pub depth: usize,
}

impl Prefix {
    /// Whether `s` at `at` starts with the prefix and a dot.
    #[inline(always)]
    pub fn is_at(&self, s: &[u8], at: usize) -> bool {
        self.len > 0
            && s.get(at + self.len) == Some(&b'.')
            && s[at..at + self.len] == s[self.from..self.from + self.len]
    }
}

pub struct Doc<'a, 'p> {
    pub nodes: Vec<Node>,
    pub arrays: Vec<TableArray>,
    pub field_pool: Vec<Field>,
    /// Whether the pool was given its size.
    pub pool_reserved: bool,
    /// The bodies of tables, as far as they are written in one go.
    pub body_pool: Vec<u8>,
    src_len: usize,
    pub decoded: Vec<Cow<'a, str>>,
    pub values: Vec<Value<'a>>,
    free_decoded: Vec<usize>,
    free_values: Vec<usize>,
    free_nodes: Vec<usize>,
    free_arrays: Vec<usize>,
    /// The table of the current section.
    pub section: usize,
    pub header_depth: usize,
    pub dotted: Prefix,
    pub header: Prefix,
    pub header_parent: Prefix,
    pub path: &'p [Seek],
    /// The focus of what the whole path leads to.
    pub hit: Focus,
    pub tagged: bool,
    pub selected: Option<Selected<'a>>,
    pub selected_json: Vec<u8>,
}

fn hash(b: &[u8]) -> u64 {
    fn mix(a: u64, b: u64) -> u64 {
        let w = u128::from(a) * u128::from(b);
        w as u64 ^ (w >> 64) as u64
    }
    let word = |at: usize| u64::from_le_bytes(b[at..at + 8].try_into().expect("eight bytes"));
    let half = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().expect("four bytes"));
    let n = b.len();
    let mut a = 0xa076_1d64_78bd_642f ^ n as u64;
    match n {
        0..=7 => {
            let w = match n {
                4.. => u64::from(half(0)) | u64::from(half(n - 4)) << 32,
                1.. => {
                    let [x, y, z] = [b[0], b[n / 2], b[n - 1]].map(u64::from);
                    x | y << 8 | z << 16
                }
                0 => 0,
            };
            mix(w ^ a, 0x5899_65cc_7537_4cc3)
        }
        8..=16 => mix(word(0) ^ a, word(n - 8) ^ 0xe703_7ed1_a0b4_28db),
        _ => {
            for at in (0..=n - 8).step_by(8) {
                a = mix(word(at) ^ 0xe703_7ed1_a0b4_28db, a);
            }
            mix(word(n - 8) ^ a, 0x8ebc_6af0_9c88_c6e3)
        }
    }
}

impl<'a, 'p> Doc<'a, 'p> {
    pub fn new(
        src_len: usize,
        focus: Focus,
        hit: Focus,
        path: &'p [Seek],
        tagged: bool,
    ) -> Doc<'a, 'p> {
        let keep = focus == Focus::Keep && src_len > 0;
        let mut nodes = Vec::with_capacity(match (src_len, keep) {
            (0, _) => 1,
            (_, true) => (src_len >> 7) + 1,
            (_, false) => 16,
        });
        nodes.push(Node::new(Origin::Implicit, focus));
        Doc {
            nodes,
            arrays: Vec::new(),
            field_pool: Vec::with_capacity(if keep { (src_len >> 5) + 16 } else { 0 }),
            pool_reserved: keep,
            body_pool: Vec::new(),
            src_len,
            decoded: Vec::new(),
            values: Vec::new(),
            free_decoded: Vec::new(),
            free_values: Vec::new(),
            free_nodes: Vec::new(),
            free_arrays: Vec::new(),
            section: ROOT,
            header_depth: 0,
            dotted: Prefix::default(),
            header: Prefix::default(),
            header_parent: Prefix::default(),
            path,
            hit,
            tagged,
            selected: None,
            selected_json: Vec::new(),
        }
    }

    // Fields.

    pub fn len(&self, node: usize) -> usize {
        self.nodes[node].len()
    }

    pub fn open_count(&self, node: usize) -> usize {
        self.nodes[node].open_count
    }

    fn field(&self, node: usize, i: usize) -> Field {
        let n = &self.nodes[node];
        if n.pool_len > 0 {
            self.field_pool[n.pool_start + i]
        } else {
            n.fields[i]
        }
    }

    /// Whether the shared bodies and fields are in use: only when the whole document is written.
    #[inline(always)]
    fn pools_on(&self) -> bool {
        self.nodes[ROOT].focus == Focus::Json
    }

    /// Moves the fields of a table out of the pool.
    #[cold]
    fn unpool(&mut self, node: usize, extra: usize) {
        let n = &mut self.nodes[node];
        if n.pool_len == 0 {
            return;
        }
        let range = n.pool_start..n.pool_start + n.pool_len;
        n.fields = Vec::with_capacity(n.pool_len + extra);
        n.fields.extend_from_slice(&self.field_pool[range.clone()]);
        n.private = true;
        n.pool_len = 0;
        if range.end == self.field_pool.len() {
            self.field_pool.truncate(range.start);
        }
    }

    /// Whether field number `count` of a table can go to the pool.
    fn can_pool(&self, node: usize, count: usize) -> bool {
        let n = &self.nodes[node];
        if node == ROOT || n.focus != Focus::Json || count >= SMALL_TABLE || !self.pools_on() {
            return false;
        }
        if n.pool_len > 0 {
            return n.slots.is_empty() && n.pool_start + n.pool_len == self.field_pool.len();
        }
        n.fields.is_empty() && !n.private && n.slots.is_empty()
    }

    fn push_pooled(&mut self, node: usize, field: Field, count: usize) {
        if self.nodes[node].pool_len == 0 {
            if !self.pool_reserved {
                let want = if self.src_len > 0 {
                    (self.src_len >> 5) + 16
                } else {
                    32
                };
                self.field_pool.reserve(want.max(count));
                self.pool_reserved = true;
            }
            self.nodes[node].pool_start = self.field_pool.len();
        }
        self.field_pool.push(field);
        self.nodes[node].pool_len += 1;
    }

    /// Adds the plain keys that a flat scanner collected.
    pub fn add_flat(&mut self, s: &[u8], node: usize, flat: &super::flat::Keys, count: usize) {
        if count == 0 {
            return;
        }
        let end = self.body_of(node).len();
        let field = |j: usize| {
            let (from, len) = (flat.starts[j], flat.lens[j]);
            let tag = if flat.composite[j] {
                Tag::Composite
            } else {
                Tag::Scalar
            };
            Field::new(Key::safe(from, from + len), 0, end, tag)
        };
        if self.nodes[node].pool_len == 0 && self.can_pool(node, count) {
            for j in 0..count {
                self.push_pooled(node, field(j), count);
            }
            return;
        }
        self.unpool(node, 4);
        let n = &mut self.nodes[node];
        n.fields.reserve(count);
        n.fields.extend((0..count).map(field));
        let total = n.fields.len();
        if total >= SMALL_TABLE {
            self.index(s, node, total);
        }
    }

    /// Makes the fields that a flat scanner kept the fields of a table. `closed` says that
    /// nothing will be added to it.
    pub fn add_kept(&mut self, node: usize, fields: &[Field], closed: bool) {
        if fields.is_empty() {
            return;
        }
        let pooled = closed && self.nodes[ROOT].focus == Focus::Keep;
        let n = &mut self.nodes[node];
        if pooled && fields.len() < SMALL_TABLE && n.len() == 0 {
            n.pool_start = self.field_pool.len();
            n.pool_len = fields.len();
            self.field_pool.extend_from_slice(fields);
            return;
        }
        let spare = match fields.len() {
            _ if closed => 0,
            8.. => 4,
            _ => 1,
        };
        n.fields = Vec::with_capacity(fields.len() + spare);
        n.fields.extend_from_slice(fields);
    }

    #[inline(always)]
    fn key_bytes<'k>(&'k self, s: &'k [u8], key: Key) -> &'k [u8] {
        if key.is_decoded() {
            self.decoded[key.from].as_bytes()
        } else {
            &s[key.from..key.end()]
        }
    }

    /// The number of the field with this key.
    #[inline]
    pub fn find(&self, s: &[u8], node: usize, key: Key) -> Result<usize, Probe> {
        let n = &self.nodes[node];
        let want = self.key_bytes(s, key);
        if !n.slots.is_empty() {
            let hash = hash(want);
            let mask = n.slots.len() - 1;
            let mut slot = hash as usize & mask;
            loop {
                let Some(i) = (n.slots[slot] as usize).checked_sub(1) else {
                    return Err(Probe { hash, slot });
                };
                if n.hashes[i] == hash && self.key_bytes(s, n.fields[i].key) == want {
                    return Ok(i);
                }
                slot = (slot + 1) & mask;
            }
        }
        let fields = if n.pool_len > 0 {
            &self.field_pool[n.pool_start..n.pool_start + n.pool_len]
        } else {
            &n.fields[..]
        };
        let same = |f: &Field| {
            let other = self.key_bytes(s, f.key);
            other.len() == want.len() && other.last() == want.last() && other == want
        };
        fields.iter().position(same).ok_or(Probe::default())
    }

    /// Brings the index up to date after a push that made `count` fields.
    #[cold]
    fn index(&mut self, s: &[u8], node: usize, count: usize) {
        let have = self.nodes[node].hashes.len();
        for i in have..count {
            let key = self.nodes[node].fields[i].key;
            let hash = hash(self.key_bytes(s, key));
            self.nodes[node].hashes.push(hash);
        }
        let n = &mut self.nodes[node];
        let mut from = have;
        if 2 * count > n.slots.len() {
            let size = (n.slots.len() * 2)
                .max(64)
                .max((2 * count).next_power_of_two());
            n.slots.clear();
            n.slots.resize(size, 0);
            from = 0;
        }
        let mask = n.slots.len() - 1;
        for i in from..count {
            let mut slot = n.hashes[i] as usize & mask;
            while n.slots[slot] != 0 {
                slot = (slot + 1) & mask;
            }
            n.slots[slot] = i as u32 + 1;
        }
    }

    pub fn push(&mut self, s: &[u8], node: usize, field: Field, probe: Probe) {
        let count = self.len(node) + 1;
        if self.can_pool(node, count) {
            self.push_pooled(node, field, count);
            return;
        }
        self.unpool(node, 4);
        let n = &mut self.nodes[node];
        n.fields.push(field);
        if count < SMALL_TABLE {
            return;
        }
        if !n.slots.is_empty() && 2 * count <= n.slots.len() {
            n.hashes.push(probe.hash);
            n.slots[probe.slot] = count as u32;
        } else {
            self.index(s, node, count);
        }
    }

    /// Adds a field for a value that is in the body, or that was only checked.
    pub fn push_sealed(&mut self, s: &[u8], node: usize, key: Key, composite: bool, probe: Probe) {
        let tag = if composite {
            Tag::Composite
        } else {
            Tag::Scalar
        };
        let end = self.body_of(node).len();
        self.push(s, node, Field::new(key, 0, end, tag), probe);
    }

    /// Adds a field that later headers can extend.
    fn push_open(
        &mut self,
        s: &[u8],
        node: usize,
        key: Key,
        (tag, number): (Tag, usize),
        p: Probe,
    ) {
        let first = self.len(node) == 0;
        let n = &mut self.nodes[node];
        n.has_open = true;
        n.open_count += 1;
        if n.focus == Focus::Json {
            self.write_body(node, |doc, body| {
                write_key(body, !first, s, &doc.decoded, key);
            });
        }
        let end = self.body_of(node).len();
        self.push(s, node, Field::new(key, number as u64, end, tag), p);
    }

    // Bodies.

    pub fn body_of(&self, node: usize) -> &[u8] {
        let n = &self.nodes[node];
        if n.body_len > 0 {
            &self.body_pool[n.body_start..n.body_start + n.body_len]
        } else {
            &n.body
        }
    }

    /// Gives the pool room for all of the document.
    pub fn reserve_bodies(&mut self) {
        if self.pools_on() {
            let want = self.src_len * if self.tagged { 3 } else { 1 } + 64;
            let have = self.body_pool.len();
            self.body_pool.reserve_exact(want.saturating_sub(have));
        }
    }

    /// Takes the text of a table to append to it. It is the whole pool when the text is, or can
    /// be, at the end of the pool; then the text starts at the returned offset.
    pub fn take_body(&mut self, node: usize) -> (Vec<u8>, Option<usize>) {
        let pools_on = self.pools_on();
        let pool_len = self.body_pool.len();
        let n = &mut self.nodes[node];
        if !pools_on || !n.body.is_empty() {
            return (std::mem::take(&mut n.body), None);
        }
        let (start, len) = (n.body_start, n.body_len);
        n.body_start = 0;
        n.body_len = 0;
        if len == 0 || start + len == pool_len {
            let start = if len == 0 { pool_len } else { start };
            return (std::mem::take(&mut self.body_pool), Some(start));
        }
        // Moved out once, after which the table owns its text.
        (self.body_pool[start..start + len].to_vec(), None)
    }

    /// Puts back what `take_body` returned.
    pub fn put_body(&mut self, node: usize, body: Vec<u8>, start: Option<usize>) {
        let n = &mut self.nodes[node];
        let Some(start) = start else {
            n.body = body;
            return;
        };
        n.body_len = body.len() - start;
        n.body_start = if n.body_len > 0 { start } else { 0 };
        self.body_pool = body;
    }

    pub fn write_body<T>(
        &mut self,
        node: usize,
        write: impl FnOnce(&Doc<'a, 'p>, &mut Vec<u8>) -> T,
    ) -> T {
        let (mut body, start) = self.take_body(node);
        let result = write(self, &mut body);
        self.put_body(node, body, start);
        result
    }

    // Reuse. Elements of an array that are not wanted share their storage.

    fn keep_value(&mut self, value: Value<'a>) -> usize {
        if let Some(i) = self.free_values.pop() {
            self.values[i] = value;
            return i;
        }
        self.values.push(value);
        self.values.len() - 1
    }

    pub fn keep_decoded(&mut self, text: Cow<'a, str>) -> Key {
        if let Some(i) = self.free_decoded.pop() {
            self.decoded[i] = text;
            return Key::decoded(i);
        }
        self.decoded.push(text);
        Key::decoded(self.decoded.len() - 1)
    }

    fn free_key(&mut self, key: Key) {
        if key.is_decoded() {
            self.decoded[key.from] = "".into();
            self.free_decoded.push(key.from);
        }
    }

    pub fn new_table(&mut self, origin: Origin, focus: Focus) -> usize {
        if let Some(i) = self.free_nodes.pop() {
            let n = &mut self.nodes[i];
            n.origin = origin;
            n.focus = focus;
            return i;
        }
        self.nodes.push(Node::new(origin, focus));
        self.nodes.len() - 1
    }

    fn new_array(&mut self, focus: Focus, first: usize) -> usize {
        if let Some(i) = self.free_arrays.pop() {
            let a = &mut self.arrays[i];
            a.focus = focus;
            a.items.push(first);
            a.count = 1;
            return i;
        }
        let items = vec![first];
        let count = 1;
        self.arrays.push(TableArray {
            focus,
            items,
            count,
        });
        self.arrays.len() - 1
    }

    fn release(&mut self, node: usize, clear_body: bool) {
        for i in (0..self.len(node)).rev() {
            let f = self.field(node, i);
            self.free_key(f.key);
            match f.tag() {
                Tag::ClosedScalar | Tag::ClosedComposite => {
                    self.values[f.number()] = Value::Bool(false);
                    self.free_values.push(f.number());
                }
                Tag::Table => {
                    self.release(f.number(), true);
                    self.free_nodes.push(f.number());
                }
                Tag::Array => {
                    let mut items = std::mem::take(&mut self.arrays[f.number()].items);
                    for item in items.drain(..).rev() {
                        self.release(item, true);
                        self.free_nodes.push(item);
                    }
                    self.arrays[f.number()].items = items;
                    self.free_arrays.push(f.number());
                }
                _ => {}
            }
        }
        let n = &mut self.nodes[node];
        n.private |= !n.fields.is_empty();
        n.fields.clear();
        let pool = n.pool_start..n.pool_start + n.pool_len;
        n.pool_len = 0;
        if !pool.is_empty() && pool.end == self.field_pool.len() {
            self.field_pool.truncate(pool.start);
        }
        n.hashes.clear();
        n.slots = Vec::new();
        if clear_body {
            n.body.clear();
            let body = n.body_start..n.body_start + n.body_len;
            n.body_len = 0;
            if !body.is_empty() && body.end == self.body_pool.len() {
                self.body_pool.truncate(body.start);
            }
        }
        n.has_open = false;
        n.open_count = 0;
        self.dotted.len = 0;
        self.header.len = 0;
        self.header_parent.len = 0;
    }

    // Following the path.

    fn next_step(&self, i: usize) -> Focus {
        if i + 1 == self.path.len() {
            self.hit
        } else {
            Focus::Seek(i + 1)
        }
    }

    #[inline(always)]
    pub fn key_focus(&self, parent: Focus, s: &[u8], key: Key) -> Focus {
        let Focus::Seek(i) = parent else {
            return parent;
        };
        match &self.path[i] {
            Seek::Key { name, .. } if self.key_bytes(s, key) == name.as_bytes() => {
                self.next_step(i)
            }
            _ => Focus::Skip,
        }
    }

    /// The focus of element `index` of an array.
    fn item_focus(&self, parent: Focus, index: usize) -> Focus {
        let Focus::Seek(i) = parent else {
            return parent;
        };
        match &self.path[i] {
            Seek::Key { index: Some(n), .. } | Seek::Index(n) if *n == index => self.next_step(i),
            Seek::Last => self.next_step(i),
            _ => Focus::Skip,
        }
    }

    /// Whether the path goes to the last element, whichever that will be.
    pub fn wants_last(&self, parent: Focus) -> bool {
        matches!(parent, Focus::Seek(i) if matches!(self.path[i], Seek::Last))
    }

    /// The element that the path goes to, if its number is known.
    pub fn wanted_item(&self, parent: Focus) -> Option<usize> {
        let Focus::Seek(i) = parent else { return None };
        match &self.path[i] {
            Seek::Key { index, .. } => *index,
            Seek::Index(n) => Some(*n),
            Seek::Last => None,
        }
    }

    fn select(&mut self, parent: Focus, focus: Focus, child: Child) {
        if matches!(parent, Focus::Seek(_)) && matches!(focus, Focus::Keep | Focus::Json) {
            self.selected = Some(Selected::Open(child));
        }
    }

    // Steps of headers and dotted keys.

    fn open_child(&self, f: Field, at: usize) -> Outcome<Child> {
        match f.tag() {
            Tag::Table => Ok(Child::Table(f.number())),
            Tag::Array => Ok(Child::Array(f.number())),
            Tag::Composite | Tag::ClosedComposite => {
                fault(at, "cannot extend an inline table or array")
            }
            _ => fault(at, "cannot open a table under a plain value"),
        }
    }

    fn add_table(&mut self, s: &[u8], node: usize, key: Key, origin: Origin, p: Probe) -> usize {
        let parent = self.nodes[node].focus;
        let focus = self.key_focus(parent, s, key);
        let child = self.new_table(origin, focus);
        self.select(parent, focus, Child::Table(child));
        self.push_open(s, node, key, (Tag::Table, child), p);
        child
    }

    /// Steps into a table that a header names as a parent.
    pub fn step_parent(
        &mut self,
        s: &[u8],
        at: usize,
        node: usize,
        key: Key,
        depth: &mut usize,
    ) -> Outcome<usize> {
        *depth += 1;
        if *depth > MAX_DEPTH {
            return fault(at, "document nests deeper than 64 levels");
        }
        match self.find(s, node, key) {
            Err(p) => Ok(self.add_table(s, node, key, Origin::Implicit, p)),
            Ok(i) => {
                self.free_key(key);
                match self.open_child(self.field(node, i), at)? {
                    Child::Table(t) => Ok(t),
                    Child::Array(a) => {
                        *depth += 1;
                        let items = &self.arrays[a].items;
                        Ok(items[items.len() - 1])
                    }
                }
            }
        }
    }

    /// Steps into a table for a dotted key of the current section.
    pub fn step_dotted(&mut self, s: &[u8], at: usize, node: usize, key: Key) -> Outcome<usize> {
        let here = Origin::Dotted(self.section);
        let i = match self.find(s, node, key) {
            Err(p) => return Ok(self.add_table(s, node, key, here, p)),
            Ok(i) => i,
        };
        self.free_key(key);
        let Child::Table(t) = self.open_child(self.field(node, i), at)? else {
            return fault(at, "cannot extend an array of tables with a dotted key");
        };
        let origin = &mut self.nodes[t].origin;
        if *origin != Origin::Implicit && *origin != here {
            return fault(
                at,
                "cannot extend an already-defined table with a dotted key",
            );
        }
        *origin = here;
        Ok(t)
    }

    /// Adds an element. The one before cannot be reopened, so its storage is used again when it
    /// is not wanted, or when its JSON is complete.
    fn append_item(&mut self, array: usize) -> usize {
        let a = &mut self.arrays[array];
        let (parent, index) = (a.focus, a.count);
        a.count += 1;
        let previous = a.items[a.items.len() - 1];
        let focus = self.item_focus(parent, index);
        let last = self.wants_last(parent);
        let node = &self.nodes[previous];
        let pack = !last && parent == Focus::Json && !node.has_open;
        if pack || last || node.focus == Focus::Skip {
            if last {
                self.selected = None;
            }
            self.release(previous, !pack);
            if pack {
                self.write_body(previous, |_, body| put(body, b"},{"));
            }
            self.nodes[previous].focus = focus;
            self.select(parent, focus, Child::Table(previous));
            return previous;
        }
        let item = self.new_table(Origin::Explicit, focus);
        self.arrays[array].items.push(item);
        self.select(parent, focus, Child::Table(item));
        item
    }

    /// Opens the table that a header names. Returns the array it is an element of.
    pub fn finish_header(
        &mut self,
        s: &[u8],
        at: usize,
        node: usize,
        depth: usize,
        key: Key,
        array: bool,
    ) -> Outcome<Option<usize>> {
        let level = depth + if array { 2 } else { 1 };
        if level > MAX_DEPTH {
            return fault(at, "document nests deeper than 64 levels");
        }
        let mut of = None;
        let table = match self.find(s, node, key) {
            Ok(i) => {
                self.free_key(key);
                match self.open_child(self.field(node, i), at)? {
                    Child::Array(_) if !array => {
                        return fault(at, "cannot redefine an array of tables as a table");
                    }
                    Child::Array(a) => {
                        of = Some(a);
                        self.append_item(a)
                    }
                    Child::Table(t) => {
                        if array || self.nodes[t].origin != Origin::Implicit {
                            return fault(at, "table is defined more than once");
                        }
                        self.nodes[t].origin = Origin::Explicit;
                        t
                    }
                }
            }
            Err(p) if array => {
                let parent = self.nodes[node].focus;
                let focus = self.key_focus(parent, s, key);
                let first = self.item_focus(focus, 0);
                let item = self.new_table(Origin::Explicit, first);
                let a = self.new_array(focus, item);
                self.select(parent, focus, Child::Array(a));
                self.select(focus, first, Child::Table(item));
                self.push_open(s, node, key, (Tag::Array, a), p);
                of = Some(a);
                item
            }
            Err(p) => self.add_table(s, node, key, Origin::Explicit, p),
        };
        self.section = table;
        self.header_depth = level;
        self.dotted.len = 0;
        Ok(of)
    }

    // Results.

    /// Adds an entry that was read before the table needed a document.
    pub fn adopt(&mut self, s: &[u8], name: Cow<'a, str>, value: Value<'a>) {
        let key = self.keep_decoded(name);
        self.push_value(s, ROOT, key, value, Probe::default());
    }

    /// A field that holds `value`.
    pub fn field_for(&mut self, key: Key, value: Value<'a>) -> Field {
        let bits = match value {
            Value::Int(v) => Some((v as u64, INLINE_INT)),
            Value::Float(x) => Some((x.to_bits(), INLINE_FLOAT)),
            Value::Bool(b) => Some((0, if b { INLINE_TRUE } else { INLINE_FALSE })),
            _ => None,
        };
        if let Some((payload, kind)) = bits {
            return Field::new(key, payload, kind, Tag::Inline);
        }
        let tag = if value.is_composite() {
            Tag::ClosedComposite
        } else {
            Tag::ClosedScalar
        };
        Field::new(key, self.keep_value(value) as u64, 0, tag)
    }

    pub fn push_value(&mut self, s: &[u8], node: usize, key: Key, value: Value<'a>, p: Probe) {
        let field = self.field_for(key, value);
        self.push(s, node, field, p);
    }

    fn materialize_field(&mut self, text: &'a str, f: Field) -> Value<'a> {
        match f.tag() {
            Tag::Span => Value::Str(text[f.number()..f.end()].into()),
            Tag::Inline => match f.end() {
                INLINE_FALSE => Value::Bool(false),
                INLINE_TRUE => Value::Bool(true),
                INLINE_INT => Value::Int(f.payload as i64),
                _ => Value::Float(f64::from_bits(f.payload)),
            },
            Tag::Table => self.materialize(text, f.number()),
            Tag::Array => self.materialize_child(text, Child::Array(f.number())),
            _ => std::mem::replace(&mut self.values[f.number()], Value::Bool(false)),
        }
    }

    pub fn materialize_child(&mut self, text: &'a str, child: Child) -> Value<'a> {
        match child {
            Child::Table(t) => self.materialize(text, t),
            Child::Array(a) => {
                let items = std::mem::take(&mut self.arrays[a].items);
                Value::Array(
                    items
                        .into_iter()
                        .map(|t| self.materialize(text, t))
                        .collect(),
                )
            }
        }
    }

    pub fn materialize(&mut self, text: &'a str, node: usize) -> Value<'a> {
        let count = self.len(node);
        let entry = |i| {
            let f = self.field(node, i);
            let key = if f.key.is_decoded() {
                std::mem::take(&mut self.decoded[f.key.from])
            } else {
                text[f.key.from..f.key.end()].into()
            };
            (key, self.materialize_field(text, f))
        };
        Value::Table((0..count).map(entry).collect())
    }

    pub fn array_json(&self, array: usize, out: &mut Vec<u8>) {
        out.push(b'[');
        for (i, item) in self.arrays[array].items.iter().enumerate() {
            if i > 0 {
                out.push(b',');
            }
            self.node_json(*item, out);
        }
        out.push(b']');
    }

    /// The members, with those that headers extended put into their gaps.
    pub fn members_json(&self, node: usize, out: &mut Vec<u8>) {
        let body = self.body_of(node);
        let mut from = 0;
        if self.nodes[node].has_open {
            for i in 0..self.len(node) {
                let f = self.field(node, i);
                let tag = f.tag();
                if !matches!(tag, Tag::Table | Tag::Array) {
                    continue;
                }
                out.extend_from_slice(&body[from..f.end()]);
                from = f.end();
                if tag == Tag::Table {
                    self.node_json(f.number(), out);
                } else {
                    self.array_json(f.number(), out);
                }
            }
        }
        out.extend_from_slice(&body[from..]);
    }

    pub fn node_json(&self, node: usize, out: &mut Vec<u8>) {
        out.push(b'{');
        self.members_json(node, out);
        out.push(b'}');
    }
}

/// `"key":`, after a comma unless it is the first.
#[inline]
pub fn write_key(out: &mut Vec<u8>, comma: bool, s: &[u8], decoded: &[Cow<str>], key: Key) {
    if key.is_safe() {
        write_safe_key(out, comma, &s[key.from..key.end()]);
        return;
    }
    if comma {
        out.push(b',');
    }
    if key.is_decoded() {
        json::string(out, decoded[key.from].as_bytes());
    } else {
        json::string(out, &s[key.from..key.end()]);
    }
    out.push(b':');
}

#[inline(always)]
pub fn write_safe_key(out: &mut Vec<u8>, comma: bool, key: &[u8]) {
    put_all(out, [if comma { b",\"" } else { b"\"" }, key, b"\":"]);
}
