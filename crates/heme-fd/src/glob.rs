//! The syntax errors that fd refuses in a `-g` or `-E` glob. The matching is `heme_walk`'s.

pub(crate) fn glob_class_end(t: &[u8], open: usize) -> Result<usize, String> {
    let n = t.len();
    let mut j = open + 1;
    if j < n && matches!(t[j], b'!' | b'^') {
        j += 1;
    }
    let mut first = true;
    while j < n {
        let c = t[j];
        if !first && c == b']' {
            return Ok(j + 1);
        }
        if c == b'['
            && t.get(j + 1) == Some(&b':')
            && let Some(k) = memchr::memmem::find(&t[j + 2..], b":]")
        {
            let close = j + 2 + k + 2;
            if close >= n {
                return Ok(n);
            }
            j = close;
            first = false;
            continue;
        }
        let esc = c == b'\\' && j + 1 < n;
        let lo = t[j + usize::from(esc)];
        j += 1 + usize::from(esc);
        first = false;
        if j + 1 < n && t[j] == b'-' && t[j + 1] != b']' {
            j += 1;
            let esc = t[j] == b'\\' && j + 1 < n;
            let hi = t[j + usize::from(esc)];
            j += 1 + usize::from(esc);
            if hi < lo {
                let show = |b: u8| String::from_utf8_lossy(&[b]).into_owned();
                return Err(format!("invalid range; '{}' > '{}'", show(lo), show(hi)));
            }
        }
    }
    Err("unclosed character class; missing ']'".into())
}

/// Refuses the malformed globs fd refuses.
pub fn check_syntax(text: &str) -> Result<(), String> {
    let t = text.as_bytes();
    let (mut depth, mut i) = (0u32, 0);
    while i < t.len() {
        match t[i] {
            b'\\' => i += 1,
            b'{' => depth += 1,
            b'}' if depth == 0 => {
                return Err("unopened alternate group; missing '{' (escape it with '[}]')".into());
            }
            b'}' => depth -= 1,
            b'[' => {
                i = glob_class_end(t, i)?;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    if depth > 0 {
        return Err("unclosed alternate group; missing '}' (escape it with '[{]')".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::check_syntax;

    #[test]
    fn arbitrary_patterns_never_panic() {
        let alphabet = b"ab*?[]!^-\\{},/:.";
        let mut seed = 1u64;
        for _ in 0..200_000 {
            let mut step = || {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed
            };
            let len = step() % 9;
            let pat: Vec<u8> = (0..len)
                .map(|_| alphabet[(step() % alphabet.len() as u64) as usize])
                .collect();
            let _ = check_syntax(std::str::from_utf8(&pat).unwrap());
        }
    }
}
