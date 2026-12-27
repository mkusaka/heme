//! Backslash escape and Unicode property-name parsing (`pat_property_name`, `pat_escape`,
//! `pat_check_scalar`, `pat_hex`, and `pat_escape_scalar`) for `pkg/regex/parse.blood`.
use crate::*;

/// A property name in extended mode may include comments between its letters.
pub(crate) fn pat_property_name(p: &mut Parser, from: usize) -> Result<String, Refused> {
    pat_token_gap(p);
    let b = pat_peek(p);
    if b < 128 && is_ascii_alpha(b) {
        p.at += 1;
        return Ok(p.text[p.at - 1..p.at].to_string());
    }
    if b != b'{' {
        return Err(Refused {
            from,
            to: p.at,
            why: "a property is a single letter or `{name}`".to_string(),
        });
    }
    p.at += 1;
    let mut start = p.at;
    let mut name = String::new();
    while p.at < p.text.len() {
        let before = p.at;
        pat_token_gap(p);
        if p.at > before {
            name.push_str(&p.text[start..before]);
            start = p.at;
            continue;
        }
        if p.text.as_bytes()[p.at] == b'}' {
            p.at += 1;
            if name.is_empty() {
                return Ok(p.text[start..p.at - 1].to_string());
            }
            name.push_str(&p.text[start..p.at - 1]);
            return Ok(name);
        }
        p.at += scalar_len(p.text.as_bytes()[p.at]);
    }
    Err(Refused {
        from,
        to: p.at,
        why: "a property needs `}`".to_string(),
    })
}

/// An escape at the cursor, as the scalars it matches. Every general category comes from the
/// pinned `DerivedGeneralCategory.txt`, so an unknown one is refused instead of guessed.
/// `\p{...}`/`\P{...}` fold before negation under `(?i)` (matching standalone and `[...]`).
/// Single-scalar escapes such as `\x6A` fold when `fold_scalar` is true (or per-item/range
/// inside `pat_class`), while `\d`, `\w`, and `\s` stay exact. Inside a class under `-P`
/// (`fold_scalar` false), `\0`..`\7` read up to three octal digits and `\8`/`\9` are digits.
pub(crate) fn pat_escape(
    p: &mut Parser,
    u: &Unicode,
    fold_scalar: bool,
) -> Result<ClassItem, Refused> {
    let from = p.at;
    p.at += 1;
    let b = pat_peek(p);
    if b == PAT_END {
        return Err(Refused {
            from,
            to: p.text.len(),
            why: "an unknown escape".to_string(),
        });
    }
    p.at += 1;
    if b == 112 || b == 80 {
        let pcre_mode = p.pcre_mode;
        // `\p{L}` and the unbraced single-letter form rg shares with PCRE2 (`\pL`, `\PN`).
        let raw_name = pat_property_name(p, from)?;
        let inner_neg = !raw_name.is_empty() && raw_name.as_bytes()[0] == 94;
        let trimmed = if inner_neg {
            raw_name[1..].to_string()
        } else {
            raw_name
        };
        let mut neq_at = trimmed.len();
        if trimmed.len() >= 2 {
            for i in 0..trimmed.len() - 1 {
                if trimmed.as_bytes()[i] == b'!' && trimmed.as_bytes()[i + 1] == b'=' {
                    neq_at = i;
                    break;
                }
            }
        }
        let name = if neq_at < trimmed.len() {
            let mut fixed = trimmed[..neq_at].to_string();
            fixed.push(61 as char);
            fixed.push_str(&trimmed[neq_at + 2..]);
            fixed
        } else {
            trimmed.clone()
        };
        // `\p{IsGreek}`, `\p{IsLatin}`, `\p{IsAlphabetic}`: rg drops a leading loose `Is`
        // (UAX #44 property-name prefix) while `\p{Is}` alone stays unknown. PCRE2 has no `Is`
        // prefix, so `-P` refuses `\p{Is_Lu}` and `\p{IsGreek}`.
        let is_at: usize = if pcre_mode { 0 } else { is_prefix_len(&name) };
        let prop = if is_at > 0 {
            name[is_at..].to_string()
        } else {
            name.clone()
        };
        let neg = ((b == 80) != inner_neg) != (neq_at < trimmed.len());
        if !p.flags.unicode {
            return Err(Refused {
                from,
                to: p.at,
                why: "Unicode property escape is not allowed under `(?-u)`".to_string(),
            });
        }
        // `Cs` names only UTF-16 surrogates, which no UTF-8 text can spell: Rust `regex-syntax`
        // refuses the name in either polarity (`\p{Cs}`, `\P{Cs}`, `\p{^Cs}`), while PCRE2
        // accepts the code.
        if !p.pcre_mode && pat_gc_mask(p, &prop) == GC_CS {
            return Err(Refused {
                from,
                to: p.at,
                why: "no Unicode property or script is called that".to_string(),
            });
        }
        let mut s = pat_general(p, &prop, u)?;
        let mut from_script = false;
        if s.ranges.is_empty() {
            if p.builtin {
                let (found, scripted) = pat_builtin_prop(&prop, p.pcre_mode);
                s = found;
                from_script = scripted;
            } else {
                s = pat_property(p, &prop, u)?;
                // A pinned `Unicode` carries general categories, `PropList` rows and folding only,
                // so scripts, binary properties and `\p{Age=}`/`\p{scx=}` always come from the
                // builtin UCD 16.0.0 tables: `\p{Greek}` works under `ascii()` too instead of
                // reading as an unknown property.
                if s.ranges.is_empty() {
                    let (found, scripted) = pat_builtin_prop(&prop, p.pcre_mode);
                    s = found;
                    from_script = scripted;
                }
            }
        }
        if s.ranges.is_empty() {
            return Err(Refused {
                from,
                to: p.at,
                why: "no Unicode property or script is called that".to_string(),
            });
        }
        p.ascii_fast = false;
        if !p.flags.icase {
            // Smart case follows the resolved category, so `\p{Uppercase_Letter}`, `\p{lu}`,
            // `\p{gc=Lu}` and `\p{Is_Lu}` all count exactly as `\p{Lu}` does.
            let gc = pat_gc_mask(p, &prop);
            if gc == GC_LU || gc == GC_LT {
                p.has_upper = true;
            } else if from_script {
                let norm = normalize_prop_name(&prop);
                if norm == "uppercase" || norm == "upper" {
                    p.has_upper = true;
                }
            }
        }
        let folded = pat_folded(p, &s, u)?;
        Ok(ClassItem {
            set: if neg { pat_complement(&folded) } else { folded },
            is_scalar: false,
        })
    } else if p.pcre_mode && (b == 104 || b == 72 || b == 118 || b == 86) {
        if p.flags.unicode {
            p.ascii_fast = false;
        }
        let s = if b == 104 || b == 72 {
            pat_pcre_hspace(p.flags.unicode)
        } else {
            pat_pcre_vspace(p.flags.unicode)
        };
        let out = if b == 72 || b == 86 {
            // A byte-mode `\H`/`\V` is every byte the class does not name, exactly as `\W`/`\D`
            // read it; a scalar complement would name bytes no single `(?-u)` atom can match.
            if pat_runtime_bytes(p) {
                pat_byte_complement(&s)
            } else {
                pat_complement(&s)
            }
        } else {
            s
        };
        Ok(ClassItem {
            set: out,
            is_scalar: false,
        })
    } else if b == 115 || b == 83 || b == 100 || b == 68 {
        let s = if b == 115 || b == 83 {
            pat_space(p, u)?
        } else {
            pat_digit(p, u)?
        };
        if s.ranges.is_empty() {
            return Err(Refused {
                from,
                to: p.at,
                why: "the pinned Unicode rows name no scalar for this class".to_string(),
            });
        }
        let out_s = if b == 83 || b == 68 {
            if pat_runtime_bytes(p) {
                pat_byte_complement(&s)
            } else {
                pat_complement(&s)
            }
        } else {
            s
        };
        Ok(ClassItem {
            set: out_s,
            is_scalar: false,
        })
    } else if b == 119 || b == 87 {
        let s = pat_word(p, u)?;
        if s.ranges.is_empty() {
            return Err(Refused {
                from,
                to: p.at,
                why: "the pinned Unicode rows name no scalar for this class".to_string(),
            });
        }
        let out_w = if b == 87 {
            if pat_runtime_bytes(p) {
                pat_byte_complement(&s)
            } else {
                pat_complement(&s)
            }
        } else {
            s
        };
        Ok(ClassItem {
            set: out_w,
            is_scalar: false,
        })
    } else if b == 98
        || b == 66
        || b == 65
        || b == 122
        || b == 90
        || b == 121
        || b == 89
        || (!p.pcre_mode && (b == 60 || b == 62))
    {
        Err(Refused {
            from,
            to: p.at,
            why: "this escape is refused; only classes, `$` and `(?!X)` are read".to_string(),
        })
    } else if p.pcre_mode && !fold_scalar && (48..=57).contains(&b) {
        // PCRE2 inside `[...]` (`fold_scalar` is false on the class path alone): `\0`..`\7` take up
        // to two more octal digits, and `\8`/`\9` are the literal digits `8`/`9`.
        let mut v = b as usize;
        if b <= b'7' {
            let (next, octal) = pcre_octal(&p.text, from + 1);
            p.at = next;
            v = octal;
        }
        if !p.flags.unicode && v > 255 {
            return Err(Refused {
                from,
                to: p.at,
                why: "octal escape value is greater than 0xFF".to_string(),
            });
        }
        // A byte-mode octal escape names the raw byte, exactly as `\xff` does.
        let c: usize = if pat_runtime_bytes(p) {
            pat_byte_to_raw_code(v)
        } else {
            v
        };
        pat_note_scalar(p, c);
        if !p.in_neg_class {
            pat_note_nl(p, from, v);
            pat_note_cr(p, from, v);
            pat_note_nul(p, from, v);
        }
        Ok(ClassItem {
            set: pat_one(c),
            is_scalar: true,
        })
    } else {
        let c = pat_escape_scalar(p, b)?;
        pat_note_scalar(p, c);
        if !p.in_neg_class {
            pat_note_nl(p, from, c);
            pat_note_cr(p, from, c);
            pat_note_nul(p, from, c);
        }
        Ok(ClassItem {
            set: if fold_scalar {
                pat_folded(p, &pat_one(c), u)?
            } else {
                pat_one(c)
            },
            is_scalar: true,
        })
    }
}

/// Validate a decoded hexadecimal code point is a Unicode scalar value (not surrogate or > U+10FFFF).
pub(crate) fn pat_check_scalar(from: usize, to: usize, value: usize) -> Result<usize, Refused> {
    if value > 1114111 {
        return Err(Refused {
            from,
            to,
            why: "hex escape names a scalar past U+10FFFF".to_string(),
        });
    }
    if (55296..=57343).contains(&value) {
        return Err(Refused {
            from,
            to,
            why: "hex escape names a UTF-16 surrogate".to_string(),
        });
    }
    Ok(value)
}

/// One or more braced digits, or exactly `width` unbraced digits. Braces denote a scalar, except
/// that a PCRE `(?-u)` byte-mode `\x{FF}` names the raw byte too; the two unbraced `\xHH` digits
/// name a raw byte in byte mode.
pub(crate) fn pat_hex(p: &mut Parser, kind: u8) -> Result<usize, Refused> {
    pat_token_gap(p);
    let braced = pat_peek(p) == b'{' && (kind != b'U' || !p.pcre_mode);
    let width: usize = if kind == b'x' {
        2
    } else if kind == b'u' {
        4
    } else {
        8
    };
    if braced {
        p.at += 1;
    }
    let start = p.at;
    let mut n: usize = 0;
    let mut value: usize = 0;
    while braced || n < width {
        pat_token_gap(p);
        let digit = pat_peek(p);
        let Some(hv) = hex_nibble(digit) else {
            break;
        };
        if value > 0x10ffff / 16 {
            return Err(Refused {
                from: start,
                to: p.at + 1,
                why: "hex escape names a scalar past U+10FFFF".to_string(),
            });
        }
        value = value * 16 + hv as usize;
        n += 1;
        p.at += 1;
    }
    if braced {
        if n == 0 || pat_peek(p) != b'}' {
            return Err(Refused {
                from: start,
                to: p.at + 1,
                why: "braced hex escape needs one or more hexadecimal digits".to_string(),
            });
        }
        p.at += 1;
    } else if n != width {
        return Err(Refused {
            from: start,
            to: p.at + 1,
            why: format!("hex escape needs {width} hexadecimal digits"),
        });
    }
    if kind == b'x' && pat_runtime_bytes(p) && (p.pcre_mode || !braced) {
        // Unbraced `\xHH` names a raw byte in byte mode. Braces name a scalar, except in PCRE,
        // whose 8-bit non-UTF mode reads a braced `\x{FF}` as the byte 0xFF too.
        if value >= 256 {
            return Err(Refused {
                from: start,
                to: p.at,
                why: "a byte-mode `\\x` escape names a value past 0xFF".to_string(),
            });
        }
        return Ok(pat_byte_to_raw_code(value));
    }
    if p.raw_ill && (0xdc80..=0xdcff).contains(&value) {
        return Ok(value);
    }
    pat_check_scalar(start, p.at, value)
}

/// The scalar an escape names: `\a \n \r \t \f \v \0`, `\xHH`, `\x{H..H}`, `\uHHHH`,
/// `\u{H..H}`, `\UHHHHHHHH`, `\U{H..H}`, or ASCII punctuation/whitespace itself.
pub(crate) fn pat_escape_scalar(p: &mut Parser, b: u8) -> Result<usize, Refused> {
    if b == 97 {
        Ok(7)
    } else if b == 110 {
        Ok(10)
    } else if b == 114 {
        Ok(13)
    } else if b == 116 {
        Ok(9)
    } else if b == 102 {
        Ok(12)
    } else if b == 118 {
        Ok(11)
    } else if b == 48 {
        Ok(0)
    } else if b == b'x' || b == b'u' || b == b'U' {
        pat_hex(p, b)
    } else if b < 128 && !is_ascii_alpha(b) && !is_ascii_digit(b) {
        Ok(b as usize)
    } else {
        Err(Refused {
            from: p.at - 2,
            to: p.at,
            why: "an unknown escape".to_string(),
        })
    }
}
