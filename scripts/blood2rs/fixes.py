"""Corrections of what the translator writes for std, applied by genrt.py. Each has to match."""
import re
# (pattern, replacement, how often at least)
UNESCAPE='pub fn unescape_str_body_with(raw: &[u8], base_off: u64, ascii_ok: u64, first_esc: u64, surrogates: Surrogates) -> Result<Str, Bad> {\nlet n: u64 = raw.len() as u64;\nif n == 0 {\nreturn Ok(Str::new());\n}\nif first_esc < n && raw[first_esc as usize] != b\'\\\\\' {\nreturn Err(Bad { at: base_off.wrapping_add(first_esc), field: None, expected: Str::from("str"), found: rt::json::Token::Other });\n}\nlet Some(head) = rt::text_after_ascii(&raw[..first_esc as usize], ascii_ok) else {\nreturn Err(Bad { at: base_off, field: None, expected: Str::from("str"), found: rt::json::Token::Str });\n};\nif first_esc == n {\nreturn Ok(Str::from(head));\n}\nlet mut out: Str = Str::with_capacity(n as usize);\nout.push_str(head);\nrt::unescape_text(raw, &mut out, base_off, first_esc, surrogates)?;\nOk(if n > 23 && out.len() <= 23 {\nStr::from(&*out)\n} else {\nout\n})\n}\n\n// std/json.blood\n/// [`unescape_into`] with `check_utf8`, which adds each character and each checked run to a text.\n#[inline(always)]\npub fn unescape_text(raw: &[u8], out: &mut Str, base_off: u64, first_esc: u64, surrogates: Surrogates) -> Result<(), Bad> {\nlet n: u64 = raw.len() as u64;\nlet mut i: u64 = first_esc;\nwhile i < n {\nwhile i < n && raw[i as usize] == b\'\\\\\' {\nlet esc_at: u64 = i;\nlet cp: u32 = rt::decode_escape_with(raw, &mut i, n, surrogates);\nif cp == rt::UNESCAPE_BAD {\nreturn Err(Bad { at: base_off.wrapping_add(esc_at), field: None, expected: Str::from("str"), found: rt::json::Token::Str });\n}\n// As `put_utf8_scalar`, which writes nothing for what is no scalar value.\nif let Some(c) = char::from_u32(cp) {\nout.push(c);\n}\n}\nif i >= n {\nbreak;\n}\nlet s: u64 = rt::json::stop_at(raw, i);\nif s < n && raw[s as usize] >= 0x80 {\nlet ne: u64 = rt::json::find_escape(raw, s);\nif ne < n && raw[ne as usize] != b\'\\\\\' {\nreturn Err(Bad { at: base_off.wrapping_add(ne), field: None, expected: Str::from("str"), found: rt::json::Token::Other });\n}\nlet Some(run) = rt::text_after_ascii(&raw[i as usize..ne as usize], s.wrapping_sub(i)) else {\nreturn Err(Bad { at: base_off.wrapping_add(i), field: None, expected: Str::from("str"), found: rt::json::Token::Str });\n};\nout.push_str(run);\ni = ne;\n} else {\nif s < n && raw[s as usize] != b\'\\\\\' {\nreturn Err(Bad { at: base_off.wrapping_add(s), field: None, expected: Str::from("str"), found: rt::json::Token::Other });\n}\nout.push_str(rt::ascii_text(&raw[i as usize..s as usize]));\ni = s;\n}\n}\nOk(())\n}\n'
# Two loops of std.slice that copy one item at a time. A pattern is the whole function: it matches once, or not at all when upstream changes it.
def whole(text): return '^'+re.escape(text)
COPY_FROM='''pub fn copy_from<T: Copy>(dst: &mut [T], src: &[T]) -> u64 {
let n: u64 = if dst.len() < src.len() {
dst.len() as u64
} else {
src.len() as u64
};
let mut i: u64 = 0;
if n >= 4 {
let end4: u64 = n.wrapping_sub(4);
while i <= end4 {
dst[i as usize] = src[i as usize];
dst[i.wrapping_add(1) as usize] = src[i.wrapping_add(1) as usize];
dst[i.wrapping_add(2) as usize] = src[i.wrapping_add(2) as usize];
dst[i.wrapping_add(3) as usize] = src[i.wrapping_add(3) as usize];
i = i.wrapping_add(4);
}
}
while i < n {
dst[i as usize] = src[i as usize];
i = i.wrapping_add(1);
}
n
}
'''
C='xs[at.wrapping_add(i){0} as usize] = xs[from.wrapping_add(i){0} as usize].clone();\n'
A=lambda k:C.format(f'.wrapping_add({k})' if k else '')
COPY_WITHIN='''pub fn copy_within<T: Copy>(xs: &mut [T], at: u64, from: u64, count: u64) {
assert!(at <= xs.len() as u64 && count <= (xs.len() as u64).wrapping_sub(at) && from <= xs.len() as u64 && count <= (xs.len() as u64).wrapping_sub(from));
'''
LOOPS='''if count == 0 || at == from {
return;
}
if at < from {
let mut i: u64 = 0;
if count >= 4 {
let end4: u64 = count.wrapping_sub(4);
while i <= end4 {
'''+A(0)+A(1)+A(2)+A(3)+'''i = i.wrapping_add(4);
}
}
while i < count {
'''+A(0)+'''i = i.wrapping_add(1);
}
} else {
let mut i: u64 = count;
while i >= 4 {
i = i.wrapping_sub(4);
'''+A(3)+A(2)+A(1)+A(0)+'''}
while i > 0 {
i = i.wrapping_sub(1);
'''+A(0)+'''}
}
}
'''
FIXES=[
 # Blood's compiler puts it into the search. As a call it makes the search keep its two vectors in memory on x86-64.
 (r'^#\[inline\]\n(pub(?:\(crate\))? fn holds_at\()',r'#[inline(always)]\n\1',1),
 # `move place` of a `mut` parameter of any type.
 (r'let old = place;\n\*place = value;\nold\.clone\(\)',r'std::mem::replace(place, value)',0),
 (r'\bimpl CutSweepTarget for ',r'impl rt::sim::CutSweepTarget for ',0),
 (r'(?<![:\w])CUT_SWEEP_TARGET\.(provide(?:_fixed)?)\(',r'rt::sim::CUT_SWEEP_TARGET.\1(',0),
 (r'&dyn CutSweepTarget\b',r'&dyn rt::sim::CutSweepTarget',0),
 (r'pub const fn (?=os_errno\()',r'pub fn ',0),
 (r'rt::mk_raw_cpath\(rt::fd_stack_cpath_addr\((\w+)\)\)',r'rt::stack_cpath(&\1.bytes)',0),
 (r'(?:#\[[^\n]*\]\n)*pub fn mk_raw_cpath\(addr: u64\) -> RawCPath \{\nRawCPath \{ addr \}\n\}\n',r'',0),
 # The error of a closure is a type parameter of its own, which the call does not name.
 (r'&todo_ref!\(\)',r'"."',0),
 (r'rt::Fd::borrow\(file\)',r'*file',0),
 (r'names: &\[Str; 2\]',r'names: &[&str; 2]',0),
 (r'rt::slice::new::<u8>\((.*?), 0\);',r'&mut vec![0u8; (\1) as usize][..];',0),
 (r'(rt::os::F_\w+)\.to_u64\(\)',r'(\1 as u64)',0),
 (r'(?<!sync::)\bMutex<DirPinInner>',r'rt::sync::Mutex<DirPinInner>',0),
 (r'rt::Mutex::(new|into_inner)::<DirPinInner>',r'rt::sync::Mutex::\1',0),
 (r'rt::fork_errno_buf_addr\(msg\)',r'rt::fork_errno_buf_addr(&msg)',0),
 (r'match wait_step\(step\) \{',r'match wait_step(step)? {',0),
 (r'pub fn below\(n: Bound\)',r'pub fn below(n: u64)',0),
 (r'rt::Fd::borrow\(&self\.fd\)',r'self.fd',0),
 (r'rt::Shared::new\(rt::Mutex::new\(',r'std::sync::Arc::new(rt::sync::Mutex::new(',0),
 (r'rt::mem::align_of::<(\w+)>\(\)',r'(std::mem::align_of::<\1>() as u64)',0),
 (r'Mutex<SimFs>',r'Mutex<rt::made::types::SimFs>',0),
 (r'&mut SimFs\|',r'&mut rt::made::types::SimFs|',0),
 (r'\bimpl Disk for (?!SimDisk)',r'impl rt::sim::Disk for ',0),
 (r'(?<![:\w])DISK\.(provide(?:_fixed)?)\(',r'rt::sim::DISK.\1(',0),
 (r'<T: Portable \+ Shareable>',r'<T: Send + Sync>',0),
 (r'<T: Portable \+ PartialEq>',r'<T: Send + PartialEq>',0),
 (r'<T: Portable>',r'<T: Send>',0),
 # `nopad` asks Blood to refuse a type with padding. The layout is the same without it.
 (r'#\[repr\(C\s*,\s*nopad\)\]',r'#[repr(C)]',0),
 # The type parameter is that of the type.
 (r'\brt::(Sink|Receiver|Channel)::(share|release|close)::<[^()\n]*?>\(',r'rt::\1::\2(',0),
 (r'\brt::(MemFs|SimFs)::(?!provide)',r'rt::made::types::\1::',0),
 (r'(: |-> )(MemFs|SimFs)( = | \{\n)',r'\1rt::made::types::\2\3',0),
 (r'let (\w+) = (rt::sys::decode_utf8_lossy\(&\w+\))\.trim_ascii\(\);',r'let \1 = \2;\nlet \1 = \1.trim_ascii();',0),
 (r'Err\(rt::OneOf2::A\(Errno \{ \.\. \}\)\) => false, \}',r'Err(_) => false, }',0),
 (r'rt::Fd::borrow\(&(\w+)\)',r'\1',0),
 (r"(match sibling_res \{ Ok\(v\) => v, Err\(e\) => break 'defer_\d+ Err\()e\)",r'\1e.into())',0),
 (r'Ok\(rt::clone_vec\(&out\)\)(\n\};\nrt::bytes::bytes_::zeroize\(&mut chunk\);)',r'Ok(std::mem::take(&mut out))\1',0),
 (r'&mut vec!\[(\w+); \((.*?)\) as usize\]\[\.\.\]',r'&mut rt::arena_slice(\1, \2)[..]',0),
 (r'rt::sys::sig_raw_tid\(\)',r'rt::sig_raw_tid()',0),
 # `std.SecureMap`: a text or a list finds an owned key, as `view str` does in Blood.
 (r'fn (sm_seek|sm_find_slot|sm_slot_entry)<K: PartialEq(?: \+ SipHash)?, V>\(m: &SecureMap<K, V>, (.*?)k: &K\b',r'fn \1<K: std::borrow::Borrow<Q>, V, Q: ?Sized + PartialEq + SipHash>(m: &SecureMap<K, V>, \2k: &Q',0),
 (r'fn sm_seek_small<K: PartialEq>\(keys: &Vec<K>, k: &K\)',r'fn sm_seek_small<K: std::borrow::Borrow<Q>, Q: ?Sized + PartialEq>(keys: &Vec<K>, k: &Q)',0),
 (r'(rt::(?:sm_seek|sm_find_slot|sm_slot_entry))::<(?:K|Str), V>',r'\1',0),
 (r'rt::Eq::eq\((&(?:m\.)?keys\[[ei] as usize\]), k\)',r'std::borrow::Borrow::<Q>::borrow(\1) == k',0),
 (r'(fn sm_remove_small<(?:.|\n)*?)std::borrow::Borrow::<Q>::borrow\((&m\.keys\[[ei] as usize\])\) == k',r'\1\2 == k',0),
 (r'rt::Eq::eq\((&m\.keys\[[ei] as usize\]), &k\)',r'\1 == &k',0),
 (r'^impl SipHash for Str \{',r'impl SipHash for str {\n#[inline]\nfn sip_hash(&self, key: SipKey) -> u64 {\nrt::sm_hash_bytes(self.as_bytes(), key)\n}\n}\n\nimpl SipHash for Str {',0),
 # `std.bind.Reader` holds numbers; a type of a test with the same name holds a view.
 (r'pub struct Reader<\'a> \{\npub at: u64,',r'pub struct Reader {\npub at: u64,',0),
 (r'fn packed<T: Pack>',r'fn packed<T: rt::bind::Pack>',0),
 # Programs call the one of `rt::host`, which is `unsafe`.
 (r'^pub fn actions_dir\(',r'pub(crate) fn actions_dir(',0),
 # The derive of a type without fields reads the place and writes it back.
 (r'^let (v\d+): u64 = \*(v\d+);\n\*\2 = \1;\n',r'',0),
 # The text stands before the impl that it is about.
 (r'((?:^///.*\n)+)(rt::shown_piece!\(\w+\);\n)(?=impl )',r'\2\1',0),
 # An overflow on purpose, which rustc does not let through.
 (r'let _: u64 = 0xffff_ffff_ffff_ffff \+ 1;',r'panic!("attempt to add with overflow");',0),
 # `read` fills it, so its address has to come from a place that may change.
 (r'let eb: \[u8; 4\] = \[0u8; 4\];',r'let mut eb: [u8; 4] = [0u8; 4];',0),
 (r'rt::fork_u8_slice_ptr\(&eb\)',r'rt::fork_u8_slice_mut_ptr(&mut eb)',0),
 # The sorts write through the address of these arrays, and only read `ka`.
 (r'let (stk|tmp): \[u64; (64|32|8)\] = \[0u64; \2\];\n(let \w+(?:: u64)? = rt::sort_slice_ptr::<u64>\()&\1',r'let mut \1: [u64; \2] = [0u64; \2];\n\3&mut \1',0),
 (r'rt::sort_slice_ptr::<K>\(&ka\[',r'rt::sort_slice_read_ptr::<K>(&ka[',0),
 (r'(let xs_ptr: u64 = if vbytes != 0 \{\n)rt::sort_slice_ptr::<T>',r'\1rt::sort_slice_read_ptr::<T>',0),
 # Only tests wipe a key.
 (r'^((?:pub(?:\(crate\))? )?fn sipkey_volatile_zero\()',r'#[cfg(test)]\n\1',0),
 # A literal is a `&str` already.
 (r'("(?:[^"\\\n]|\\.)*")\.as_str\(\)',r'\1',0),
 # An `Arc` goes away by itself.
 (r'rt::Shared::release_mutex',r'drop',0),
 # `Bytes.len` is a field in Blood.
 (r'\b(buf|again|raw|seq|row|bounded)\.len\b(?!\()',r'\1.len()',0),
 # The guards of a layer with two services go away in the reverse order, or the first one stays.
 (r'^\(([\w:]+\.provide\(layer\.clone\(\)\)), ([\w:]+\.provide\(layer\))\)$',r'let guard_0 = \1;\nlet guard_1 = \2;\n(guard_1, guard_0)',0),
 # Blood walks over a copy, so the body may change what it walks over.
 (r'^for (\w) in (fs\.live\.\w+)\.(items|keys)_view\(\)\.iter\(\) \{$',r'for \1 in \2.\3().iter() {',5),
 # A `Vec` is its items.
 (r'&(b|bytes)\.items\[',r'&\1[',0),
 (r'&mut v\.items\b(?!\[)',r'v',0),
 (r'\bv\.items\b',r'v',0),
 (r'rt::Eq::eq\((\w+)\[(\w+) as usize\], x\)',r'\1[\2 as usize] == *x',0),
 (r'fs\.files\.insert\(t, data\)',r'fs.files.insert(t.clone(), data)',0),
 (r'todo_simd!\(\) \+ todo_simd!\(\)',r'I16x16::from_array(std::array::from_fn(|i| i16::from(a[i]) + i16::from(a[i + 16])))',0),
 (r'sum\.reduce_add\(\) as u64',r'sum.to_array().iter().sum::<i16>() as u64',0),
 (r'rt::path::ROOTS\[(\d)\]\.clone\(\)',r'rt::path::ROOTS[\1].into()',0),
 # An owned value that is taken apart is not copied first.
# (moved by the rule for match)
 (r'let MemoryVolume \{ state \} = v;\n\*v = MemoryVolume \{ state: mounted\.clone\(\) \};\n\*mounted = state\.clone\(\);',r'std::mem::swap(mounted, &mut v.state);',1),
 (r'binary_search_by<T>\(xs: &\[T\], mut cmp: impl FnMut\(&T\) -> Result<Ordering, E>\) -> Result<u64, AnyError>',r'binary_search_by<T>(xs: &[T], mut cmp: impl FnMut(&T) -> Result<Ordering, AnyError>) -> Result<u64, AnyError>',0),
 # Text that a function has just checked. The place says why; `raw_str_view` checks again everywhere else.
 (r'(let end: u64 = rt::scan_number_end\(bytes, start\);\nif end != 0 && rt::json_at_value_end\(bytes, end\) \{\n\*at = end;\n)return Ok\(Number \{ text: Str::from\(rt::raw_str_view\(&bytes\[start as usize\.\.end as usize\]\)\) \}\);',r'\1// SAFETY: `scan_number_end` only goes past digits, signs, `.`, `e`, and `E`.\nlet text = unsafe { rt::raw_str_view_unchecked(&bytes[start as usize..end as usize]) };\nreturn Ok(Number { text: Str::from(text) });',0),
 (r'if !rt::json_is_valid_utf8\(&bytes\[first_stop as usize\.\.end as usize\]\) \{\n(.*\n)\}\nreturn Ok\(if end == from \{\nStr::new\(\)\n\} else \{\nStr::from\(rt::raw_str_view\(&bytes\[from as usize\.\.end as usize\]\)\)\n\}\);',r'if !rt::json_is_valid_utf8(&bytes[first_stop as usize..end as usize]) {\n\1}\nassert!(bytes[from as usize..first_stop as usize].is_ascii());\n// SAFETY: everything before `first_stop` is ASCII, and the rest has just been checked.\nreturn Ok(Str::from(unsafe { rt::raw_str_view_unchecked(&bytes[from as usize..end as usize]) }));',0),

 # The scan of a JSON text asks for a step at each character that is not ASCII, and there the call costs much. Everywhere else, as for the length of a text,
 # the step in place costs more than the call. So the function stays as it is in Blood, and one more is for that place.
 (r'^((?:///[^\n]*\n)*)((?:#\[[^\n]*\]\n)*)pub fn utf8_step\(bytes: &\[u8\], i: u64\)([^\n]*\n(?:(?!\}\n)[^\n]*\n)*\}\n)',r'\1\2pub fn utf8_step(bytes: &[u8], i: u64) -> Result<u64, Malformed> {\nutf8_step_here(bytes, i)\n}\n\n/// `utf8_step` in place of the call.\n#[inline(always)]\npub fn utf8_step_here(bytes: &[u8], i: u64)\3',0),

 (r'let step: u64 = match rt::bytes::utf8_step\(data, j\) \{',r'let step: u64 = match rt::bytes::utf8_step_here(data, j) {',0),
 # unit38: unescaped JSON text is put together from checked pieces.
 (r'^pub fn unescape_str_body_with\(raw: &\[u8\], (?:(?!// std/|\n\n).*\n)*',lambda m:UNESCAPE+'\n',0),
 (r'^if !rt::json_is_valid_utf8\(&bytes\[first_stop as usize\.\.end as usize\]\) \{\n(.*\n)\}\nassert!\(bytes\[from as usize\.\.first_stop as usize\]\.is_ascii\(\)\);\n// SAFETY: .*\nreturn Ok\(Str::from\(unsafe \{ rt::raw_str_view_unchecked\(&bytes\[from as usize\.\.end as usize\]\) \}\)\);',r'return match rt::text_after_ascii(&bytes[from as usize..end as usize], first_stop.wrapping_sub(from)) {\nSome(text) => Ok(Str::from(text)),\nNone => {\n\1}\n};',0),
 (r'^// SAFETY: `scan_number_end` only goes past .*\nlet text = unsafe \{ rt::raw_str_view_unchecked\((&bytes\[start as usize\.\.end as usize\])\) \};',r'let text = rt::ascii_text(\1);',0),

 # unit38: text in another case of ASCII.
 (r'^(pub fn ascii_case_str\(s: &str, upper: bool\) -> Str \{\n(?:(?!// std/).*\n)*?)return Str::from\(rt::raw_str_view\(&tmp\[\.\.n as usize\]\)\);\n((?:(?!// std/).*\n)*?)rt::text_into_str\(out, n\)\n',r'\1// SAFETY: `s` is a `&str`. Every byte up to `n` is written and comes from the same place in `s`, and only letters of\n// ASCII change: `fold_case16`, `fold_case32`, and `u8::to_ascii_uppercase` or `to_ascii_lowercase` leave all other bytes.\n// Tests: `fold_case_changes_the_letters_of_ascii_and_no_other_byte`, `ascii_case_str_writes_every_byte_at_every_length`.\nreturn Str::from(unsafe { rt::raw_str_view_unchecked(&tmp[..n as usize]) });\n\2// SAFETY: `s` is a `&str`. Every byte up to `n` is written and comes from the same place in `s`, and only letters of\n// ASCII change: `fold_case16`, `fold_case32`, and `u8::to_ascii_uppercase` or `to_ascii_lowercase` leave all other bytes.\n// Tests: `fold_case_changes_the_letters_of_ascii_and_no_other_byte`, `ascii_case_str_writes_every_byte_at_every_length`.\nunsafe { rt::text_into_str_unchecked(out, n) }\n',0),
 (r'^(#\[inline\(always\)\]\npub fn fold_case16\()',r'/// Changes no byte but the letters of ASCII. The `unsafe` in `ascii_case_str` relies on it.\n\1',0),
 (r'^(#\[inline\(always\)\]\npub fn fold_case32\()',r'/// Changes no byte but the letters of ASCII. The `unsafe` in `ascii_case_str` relies on it.\n\1',0),
 # Bytes that are written behind a text: the token and the address of `StrSpare` are one loan here.
 (r'let (\w+)(?:: StrSpare)? = rt::rt::str_spare_begin\(s, (\w+), 0\);\nif rt::rt::str_spare_len\(\1\) == \2 \{\nlet slot(?:: StrSpareSlot)? = rt::rt::str_spare_slot\(\1\);\nlet dst = rt::rt::rt_slice_mut_at::<u8>\(rt::rt::str_spare_slot_addr\(&slot\)\);\n((?:(?!rt::rt::str_spare_).*\n)*?)let _ = rt::rt::str_spare_slot_len\(&slot\);\n((?:(?!rt::rt::str_spare_).*\n)*?)rt::rt::str_spare_commit\(s, \1, (\w+), 0\);\nreturn;\n\}',r'if s.push_with(\2, |dst| {\n\3\4\5\n}) {\nreturn;\n}',0),
 # A word of a command that is not UTF-8 is a marked text (`rt::os_word`). Its bytes go to the system, and no error shows the mark.
 (r'^(pub fn fork_push_cstr\(buf: &mut Bytes, s: &)str(\) -> u64 \{\n)((?:(?!^\}\n).*\n)*)',lambda m:m[1]+'str'+m[2]+'let s = &*rt::os_bytes(s);\n'+m[3].replace('s.as_bytes()[','s['),0),
 (r'^(pub fn linux_append_path_candidates\([\s\S]*?)^(let fallback: [\s\S]*)',lambda m:m[1]+'let program = &*rt::os_bytes(program);\n'+m[2].replace('program.as_bytes()[','program['),0),
 (r'^(pub fn io(?:_of)?\(\w+: \w+, path: &str\) -> IoError \{\nIoError \{ .*path: )rt::owned\(&path\) \}',r'\1rt::os_shown(path) }',1),
 # Blood's compiler makes one bulk copy of this loop. Rust does so only where the function stands alone, not inside a caller that gives it parts of slices.
 (whole(COPY_FROM),lambda m:'''pub fn copy_from<T: Copy>(dst: &mut [T], src: &[T]) -> u64 {
let n = dst.len().min(src.len());
dst[..n].copy_from_slice(&src[..n]);
n as u64
}
''',1),
 # The two directions of the loops are what `memmove` does.
 (whole(COPY_WITHIN+LOOPS),lambda m:COPY_WITHIN+'''xs.copy_within(from as usize..from.wrapping_add(count) as usize, at as usize);
}
''',1),
]
def cut(c):
    # Text that is part of a `&str` is cut from it, which checks both ends, and not made from its bytes.
    lets={};sig='';out=[]
    for l in c.split('\n'):
        if re.match(r'\s*(?:pub(?:\(crate\))? )?(?:unsafe )?fn \w+',l): sig=l;lets={}
        m=re.match(r'\s*let (?:mut )?(\w+)\b',l)
        if m: lets={k:v for k,v in lets.items() if m[1] not in(k,v)}
        m=re.match(r'\s*let (\w+)(?:: &\[u8\])? = (\w+)\.as_bytes\(\);',l)
        if m and re.search(r'\b%s: &(?:str|Str)\b'%m[2],sig): lets[m[1]]=m[2]
        out.append(re.sub(r'rt::raw_str_view\(&(\w+)\[([^\]]*)\]\)',lambda m:f'&{lets[m[1]]}[{m[2]}]' if m[1] in lets else m[0],l))
    return '\n'.join(out)
def body(c,name,edit):
    m=re.search(r'^pub(?:\(crate\))? fn '+name+r'\b.*$',c,re.M)
    return c[:m.start()]+edit(c[m.start():]) if m else c
def run_of(b):
    # Neighbours as pairs, without a bounds check for `i - 1`, and no `Ordering` made only to be told apart again.
    for p,q in [(r'for i in 1\.\.xs\.len\(\) as u64 \{','for (a, b) in xs.iter().zip(xs.iter().skip(1)) {'),(r'\(ord, &xs\[i\.wrapping_sub\(1\) as usize\], &xs\[i as usize\], &mut cmp\)','(ord, a, b, &mut cmp)'),
                (r'if matches!\(o, Ordering::Greater\) \{','if o.is_gt() {'),(r'else if matches!\(o, Ordering::Less\) \{','else if o.is_lt() {')]:
        b,k=re.subn(p,q,b)
        if k!=1: print(f'FIX found {k} times in run_of: {p}')
    return b
def fix(mods):
    n=[0]*len(FIXES)
    for m in mods:
        for k,c in enumerate(mods[m]):
            for i,(a,b,_) in enumerate(FIXES):
                c,x=re.subn(a,b,c,flags=re.M);n[i]+=x
            c=body(c,'run_of',run_of)
            # The same swaps from both ends inward, which the compiler does many at a time.
            c=body(c,'reverse_items',lambda b:b[:b.index('{\n')+2]+'xs.reverse();\n}\n')
            mods[m][k]=cut(c)
    for (a,_,want),got in zip(FIXES,n):
        if got<want: print(f'FIX found {got} times, not {want}: {a}')
