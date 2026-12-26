use super::kit::*;

/// CommonMark and GFM can read the same text with different extensions
#[test]
fn commonmark_and_gfm_can_read_the_same_text_with_different_extensions() {
    let src = "~~gone~~ www.example.org\n\n- [x] done";
    assert!(common(src) == "<p>~~gone~~ www.example.org</p>\n<ul>\n<li>[x] done</li>\n</ul>\n");
    assert!(
        github(src)
            == "<p><del>gone</del> <a href=\"http://www.example.org\">www.example.org</a></p>\n<ul>\n<li><input checked=\"\" disabled=\"\" type=\"checkbox\"> done</li>\n</ul>\n"
    );
    assert!(
        github("x <title>ok</title> <b>hi</b>") == "<p>x &lt;title>ok&lt;/title> <b>hi</b></p>\n"
    );
    assert!(
        github("<div>\n<script\x0c>alert(1)</script\x0c>\n")
            == "<div>\n&lt;script\x0c>alert(1)&lt;/script\x0c>\n"
    );
    assert!(
        github("<div>\n<SCRIPT\x0csrc=x></SCRIPT\x0c>\n")
            == "<div>\n&lt;SCRIPT\x0csrc=x>&lt;/SCRIPT\x0c>\n"
    );
    assert!(github("<div>\n<scriptx></scriptx>\n") == "<div>\n<scriptx></scriptx>\n");
    assert!(
        common("<div>\n<script\x0c>alert(1)</script\x0c>\n")
            == "<div>\n<script\x0c>alert(1)</script\x0c>\n"
    );
    assert!(
        to_html_with("<div>\n<script\x0c>x</script\x0c>\n", Options::gfm())
            == "<p>&lt;div&gt;\n&lt;script\x0c&gt;x&lt;/script\x0c&gt;</p>\n"
    );
    assert!(
        github("<script\x0c>alert(1)</script\x0c>")
            == "<p>&lt;script\x0c&gt;alert(1)&lt;/script\x0c&gt;</p>\n"
    )
}

/// GFM autolinks exclude alphanumeric entity-like suffixes only
#[test]
fn gfm_autolinks_exclude_alphanumeric_entity_like_suffixes_only() {
    assert!(
        github("www.example.org/x&sup2;")
            == "<p><a href=\"http://www.example.org/x\">www.example.org/x</a>²</p>\n"
    );
    assert!(
        github("https://example.org/x&sup2;")
            == "<p><a href=\"https://example.org/x\">https://example.org/x</a>²</p>\n"
    );
    assert!(
        github("www.example.org/a&123;")
            == "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;123;</p>\n"
    );
    assert!(
        github("www.example.org/a&A1;.")
            == "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;A1;.</p>\n"
    );
    assert!(
        github("www.example.org/a&;")
            == "<p><a href=\"http://www.example.org/a&amp;;\">www.example.org/a&amp;;</a></p>\n"
    );
    assert!(
        github("www.example.org/a&1_2;")
            == "<p><a href=\"http://www.example.org/a&amp;1_2;\">www.example.org/a&amp;1_2;</a></p>\n"
    );
    assert!(
        github("www.example.org/a&#123;")
            == "<p><a href=\"http://www.example.org/a&amp;#123;\">www.example.org/a&amp;#123;</a></p>\n"
    );
    assert!(
        github("www.example.org/?a=1&b=2;")
            == "<p><a href=\"http://www.example.org/?a=1&amp;b=2;\">www.example.org/?a=1&amp;b=2;</a></p>\n"
    );
    assert!(
        github("www.example.org;")
            == "<p><a href=\"http://www.example.org;\">www.example.org;</a></p>\n"
    );
    assert!(
        github("www.example.org/x&frac12;")
            == "<p><a href=\"http://www.example.org/x\">www.example.org/x</a>½</p>\n"
    );
    assert!(
        github("www.example.org/a&AMP;")
            == "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;</p>\n"
    )
}

/// GFM links trim punctuation, not balanced parentheses, and skip markup
#[test]
fn gfm_links_trim_punctuation_not_balanced_parentheses_and_skip_markup() {
    assert!(
        github("(www.example.org/a(b)).")
            == "<p>(<a href=\"http://www.example.org/a(b)\">www.example.org/a(b)</a>).</p>\n"
    );
    assert!(
        github("www.example.org/a&name;")
            == "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;name;</p>\n"
    );
    assert!(
        github("`www.example.org` [x](https://example.org)")
            == "<p><code>www.example.org</code> <a href=\"https://example.org\">x</a></p>\n"
    );
    assert!(github("a.b-c_d@a.b.") == "<p><a href=\"mailto:a.b-c_d@a.b\">a.b-c_d@a.b</a>.</p>\n");
    assert!(
        github("xmpp:scyther@pokemon.com/message.")
            == "<p><a href=\"xmpp:scyther@pokemon.com/message\">xmpp:scyther@pokemon.com/message</a>.</p>\n"
    );
    assert!(github("xmpp:a@b.c/a.b") == "<p><a href=\"xmpp:a@b.c/a.b\">xmpp:a@b.c/a.b</a></p>\n");
    assert!(!has(
        github("xwww.example.org www.bad_name.org a.b@a.b- http://"),
        "<a "
    ));
    assert!(!has(common("<a@b.> <a@-b> <a@b->"), "<a "));
    assert!(github("ftp://foo.bar") == "<p><a href=\"ftp://foo.bar\">ftp://foo.bar</a></p>\n")
}

/// GFM tables accept a single-cell body line until another block starts
#[test]
fn gfm_tables_accept_a_single_cell_body_line_until_another_block_starts() {
    let h = github("| a | b |\n| :- | -: |\nbar\n> baz");
    assert!(has(
        &h,
        "<th align=\"left\">a</th>\n<th align=\"right\">b</th>"
    ));
    assert!(has(
        &h,
        "<td align=\"left\">bar</td>\n<td align=\"right\"></td>"
    ));
    assert!(has(&h, "</table>\n<blockquote>\n<p>baz</p>"));
    assert!(!has(common("a | b\n- | -\n1 | 2"), "<table>"))
}

/// a bare URL probe inside adjacent link destinations never scans the remaining path
#[test]
fn a_bare_url_probe_inside_adjacent_link_destinations_never_scans_the_remaining_path() {
    let doc = repeat("[x](https://a.b)", 12000);
    assert!(count(github(&doc), "<a href=\"https://a.b\">x</a>") == 12000)
}

/// GFM auto-links respect bracket scope, matched markers and email protocols
#[test]
fn gfm_auto_links_respect_bracket_scope_matched_markers_and_email_protocols() {
    assert!(github("[see www.a.b](url)") == "<p><a href=\"url\">see www.a.b</a></p>\n");
    assert!(github("~a~ ~~b~~ ~~~c~~~") == "<p><del>a</del> <del>b</del> ~~~c~~~</p>\n");
    assert!(
        github("_www.foo.bar_")
            == "<p><em><a href=\"http://www.foo.bar\">www.foo.bar</a></em></p>\n"
    );
    assert!(github("mailto:abc@a.b.") == "<p><a href=\"mailto:abc@a.b\">mailto:abc@a.b</a>.</p>\n");
    assert!(
        github("xmpp:a@b.c/message")
            == "<p><a href=\"xmpp:a@b.c/message\">xmpp:a@b.c/message</a></p>\n"
    );
    assert!(
        github("xmpp:a@b.c/chat@d.e/next")
            == "<p><a href=\"xmpp:a@b.c/chat@d.e\">xmpp:a@b.c/chat@d.e</a>/next</p>\n"
    );
    assert!(!has(
        to_html_with("xmpp:a@b.c/message", Options::gfm()),
        "href="
    ))
}

/// the last line of prose can become the header; failed splits leave it intact
#[test]
fn the_last_line_of_prose_can_become_the_header_failed_splits_leave_it_intact() {
    let prose = "first\nsecond\na | b\n";
    let html = github(format!("{}--- | ---\nx | y", prose));
    assert!(has(
        &html,
        "<p>first\nsecond</p>\n<table>\n<thead>\n<tr>\n<th>a</th>\n<th>b</th>"
    ));
    assert!(github(format!("{}--- | nope", prose)) == "<p>first\nsecond\na | b\n--- | nope</p>\n")
}

/// GFM suppresses only directly nested strong tags
#[test]
fn gfm_suppresses_only_directly_nested_strong_tags() {
    assert!(common("****x****") == "<p><strong><strong>x</strong></strong></p>\n");
    assert!(github("**a **b** c**") == "<p><strong>a b c</strong></p>\n");
    assert!(github("****x****") == "<p><strong>x</strong></p>\n");
    assert!(
        github("**a [**b**](u) c**")
            == "<p><strong>a <a href=\"u\"><strong>b</strong></a> c</strong></p>\n"
    )
}

/// a www host can start at the end of either SIMD lane
#[test]
fn a_www_host_can_start_at_the_end_of_either_simd_lane() {
    let short = repeat("x", 14);
    let long = repeat("x", 62);
    let link = "<a href=\"http://www.a.b\">www.a.b</a>";
    assert!(github(format!("{} www.a.b", short)) == format!("<p>{} {}</p>\n", short, link));
    assert!(github(format!("{} www.a.b", long)) == format!("<p>{} {}</p>\n", long, link))
}
/// lazy autolink probe, raw scan sentinel, table cell fast paths, and LF/CRLF span coalescing
#[test]
fn lazy_autolink_probe_raw_scan_sentinel_table_cell_fast_paths_and_lf_crlf_span_coalescing() {
    // Lazy autolink probe suppresses autolinks inside link targets, images, and code spans,
    // while still resolving bare URLs, mailto, and www after skipped or non-matching probes.
    assert!(
        github("[x](https://a.b) and [y](https://c.d)")
            == "<p><a href=\"https://a.b\">x</a> and <a href=\"https://c.d\">y</a></p>\n"
    );
    assert!(
        github("![i](https://a.b/i.png) https://c.d")
            == "<p><img src=\"https://a.b/i.png\" alt=\"i\" /> <a href=\"https://c.d\">https://c.d</a></p>\n"
    );
    assert!(
        github("`https://a.b` &notmailto: mailto:u@e.co www.x.y")
            == "<p><code>https://a.b</code> &amp;notmailto: <a href=\"mailto:u@e.co\">mailto:u@e.co</a> <a href=\"http://www.x.y\">www.x.y</a></p>\n"
    );
    assert!(
        github("[unclosed https://a.b and word with w")
            == "<p>[unclosed https://a.b and word with w</p>\n"
    );
    assert!(
        github("[closed] https://a.b")
            == "<p>[closed] <a href=\"https://a.b\">https://a.b</a></p>\n"
    );
    assert!(
        github("[a][r] https://a.b\n\n[r]: https://r.io")
            == "<p><a href=\"https://r.io\">a</a> <a href=\"https://a.b\">https://a.b</a></p>\n"
    );

    // RawScan u64 sentinel handles repeated unclosed comments, PIs, CDATA, and quoted attributes.
    let raw_in = "x <!-- a <!-- b <? c <? d <![CDATA[ e <a x=\"y <b z='w";
    assert!(!has(common(raw_in), "<!--") && has(common(raw_in), "&lt;!--"));
    assert!(has(common("x <!-- ok --> after"), "<!-- ok -->"));

    // Strong and code cell fast paths (including single 'w' non-www, edge widths, and unicode flank).
    let tbl = "| a | b | c | d |\n|---|---|---|---|\n| word | `x` | **bold** | **(p)** |\n| ** a ** | **a_b** | `a<b` | w |\n";
    let th = github(tbl);
    assert!(has(
        &th,
        "<td>word</td>\n<td><code>x</code></td>\n<td><strong>bold</strong></td>\n<td><strong>(p)</strong></td>\n"
    ));
    assert!(has(&th, "<td>** a **</td>\n<td><strong>a_b</strong></td>"));
    assert!(has(&th, "<td><code>a&lt;b</code></td>\n<td>w</td>\n"));

    // Unicode flanking fast paths across CJK, Cyrillic, Latin-1 letters vs punctuation (guillemets,
    // CJK brackets, en/em dashes, multiplication/division signs, NBSP).
    assert!(common("a*中*b") == "<p>a<em>中</em>b</p>\n");
    assert!(common("a_中_b") == "<p>a_中_b</p>\n");
    assert!(common("中_a_中") == "<p>中_a_中</p>\n");
    assert!(common("×_a_×") == "<p>×<em>a</em>×</p>\n");
    assert!(common("÷_a_÷") == "<p>÷<em>a</em>÷</p>\n");
    assert!(common("«_a_»") == "<p>«<em>a</em>»</p>\n");
    assert!(common("「_a_」") == "<p>「<em>a</em>」</p>\n");
    assert!(common("—_a_—") == "<p>—<em>a</em>—</p>\n");
    assert!(common("a\u{00a0}_b_\u{00a0}c") == "<p>a\u{00a0}<em>b</em>\u{00a0}c</p>\n");

    // Staged inline HTML output across >256-byte buffer boundary matches exact markup.
    let rep = repeat("*e* `c` [l](/u) **s** ", 20);
    let rh = github(&rep);
    assert!(count(&rh, "<em>e</em>") == 20usize && count(&rh, "<code>c</code>") == 20usize);
    assert!(
        count(&rh, "<a href=\"/u\">l</a>") == 20usize
            && count(&rh, "<strong>s</strong>") == 20usize
    );

    // EventStream source spans stay exact under LF coalescing and CRLF fallback.
    parse_events("alpha\nbeta\n", Flavor::Gfm, |batch, _| {
        assert!(matches!(&batch.events[0usize], Block::Para { text, .. }
                if batch.source_span(text.clone()) == (0..10)))
    });
    parse_events("- alpha\r\n  beta\r\n", Flavor::Gfm, |batch, _| {
        let mut found: bool = false;
        for ev in batch.events {
            if let Block::Para { text, .. } = ev {
                assert!(
                    batch.source_span(text.clone())
                        == Span {
                            start: 2usize,
                            end: 15usize
                        }
                );
                found = true
            }
        }
        assert!(found)
    })
}

fn feed_gfm_bytes(bs: &[u8]) -> String {
    let mut opts = Options::gfm();
    opts.unsafe_html = true;
    let mut r = Renderer::html(opts);
    let mut o = Out::new(bs.len() + 16usize);
    r.feed(bs, &mut o);
    r.finish_into(&mut o);
    o.finish()
}

/// deferred w-probe email autolinks and malformed UTF-8 md_scalar parity
#[test]
fn deferred_w_probe_email_autolinks_and_malformed_utf_8_md_scalar_parity() {
    assert!(
        github("[x](y) powwow@b.com")
            == "<p><a href=\"y\">x</a> <a href=\"mailto:powwow@b.com\">powwow@b.com</a></p>\n"
    );
    assert!(
        github("`x` aww@b.co")
            == "<p><code>x</code> <a href=\"mailto:aww@b.co\">aww@b.co</a></p>\n"
    );
    assert!(
        github("[x](y) a.www.b@c.com")
            == "<p><a href=\"y\">x</a> <a href=\"mailto:a.www.b@c.com\">a.www.b@c.com</a></p>\n"
    );
    assert!(
        github("[x] andrew@b.c") == "<p>[x] <a href=\"mailto:andrew@b.c\">andrew@b.c</a></p>\n"
    );
    assert!(
        github("[x](y) aaaaaaaaw@b.com")
            == "<p><a href=\"y\">x</a> <a href=\"mailto:aaaaaaaaw@b.com\">aaaaaaaaw@b.com</a></p>\n"
    );
    assert!(
        github("![i](y) powwow@b.com")
            == "<p><img src=\"y\" alt=\"i\" /> <a href=\"mailto:powwow@b.com\">powwow@b.com</a></p>\n"
    );
    assert!(
        github("| h |\n|---|\n| `a` powwow@b.com |\n")
            == "<table>\n<thead>\n<tr>\n<th>h</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td><code>a</code> <a href=\"mailto:powwow@b.com\">powwow@b.com</a></td>\n</tr>\n</tbody>\n</table>\n"
    );

    // Malformed UTF-8 bytes stop before non-continuation bytes in md_scalar.
    let f1: [u8; 5] = [95u8, 97u8, 95u8, 0xc2u8, 0x20u8];
    assert!(feed_gfm_bytes(&f1) == "<p>_a_\u{fffd}</p>\n");
    let f2: [u8; 13] = [
        91u8, 0xe2u8, 93u8, 58u8, 32u8, 117u8, 114u8, 108u8, 10u8, 10u8, 91u8, 0xe2u8, 93u8,
    ];
    assert!(feed_gfm_bytes(&f2) == "<p><a href=\"url\">\u{fffd}</a></p>\n");
    let f3: [u8; 14] = [
        91u8, 0xe2u8, 93u8, 58u8, 32u8, 117u8, 114u8, 108u8, 10u8, 10u8, 91u8, 0xe2u8, 93u8, 0x20u8,
    ];
    assert!(feed_gfm_bytes(&f3) == "<p><a href=\"url\">\u{fffd}</a></p>\n");
    let f4: [u8; 14] = [
        91u8, 0xc2u8, 0xa1u8, 93u8, 58u8, 32u8, 47u8, 117u8, 10u8, 10u8, 91u8, 0xc2u8, 97u8, 93u8,
    ];
    assert!(feed_gfm_bytes(&f4) == "<p>[\u{fffd}a]</p>\n")
}

/// wave-2 HTML escaping, code info, bare links, autolink colons, refs, and deferred fences
#[test]
fn wave_2_html_escaping_code_info_bare_links_autolink_colons_refs_and_deferred_fences() {
    // rh_escape_slow / stage_html_entity across all 6 bytes, HTML vs XHTML, prefix/flush/tail boundaries.
    let all6: [u8; 6] = [60u8, 62u8, 38u8, 34u8, 39u8, 0u8];
    let mut out_h = Out::new(64usize);
    rh_escape_html(&mut out_h, all6);
    assert!(out_h.finish() == "&lt;&gt;&amp;&quot;&#39;\u{fffd}");
    let mut out_x = Out::new(64usize);
    rh_escape_xhtml(&mut out_x, all6);
    assert!(out_x.finish() == "&lt;&gt;&amp;&quot;'\u{fffd}");
    for pfx in [
        0usize, 1usize, 31usize, 32usize, 33usize, 255usize, 256usize, 257usize,
    ] {
        let p = repeat("a", pfx);
        assert!(
            to_html(format!("\x60\x60\x60\n{}<'\n\x60\x60\x60", p))
                == format!("<pre><code>{}&lt;&#39;</code></pre>\n", p)
        );
        assert!(
            to_html_with(
                format!("\x60\x60\x60\n{}<'\n\x60\x60\x60", p),
                Options::commonmark()
            ) == format!("<pre><code>{}&lt;'\n</code></pre>\n", p)
        )
    }
    let q100 = repeat("\"", 100);
    assert!(
        to_html(format!("\x60\x60\x60\n{}\n\x60\x60\x60", q100))
            == format!("<pre><code>{}</code></pre>\n", repeat("&quot;", 100))
    );
    assert!(
        to_html(format!("\x60\x60\x60\n{}x\n\x60\x60\x60", repeat("<", 33)))
            == format!("<pre><code>{}x</code></pre>\n", repeat("&lt;", 33))
    );
    // html_code short info fast path across 0/1/32/33, spaces, entities, backslash, and quotes.
    let i32 = repeat("z", 32);
    let i33 = repeat("z", 33);
    assert!(to_html("\x60\x60\x60   \nx\n\x60\x60\x60") == "<pre><code>x</code></pre>\n");
    assert!(
        to_html(format!("\x60\x60\x60  {}  \nx\n\x60\x60\x60", i32))
            == format!("<pre><code class=\"language-{}\">x</code></pre>\n", i32)
    );
    assert!(
        to_html(format!("\x60\x60\x60{}\nx\n\x60\x60\x60", i33))
            == format!("<pre><code class=\"language-{}\">x</code></pre>\n", i33)
    );
    assert!(
        to_html("\x60\x60\x60a'b\nx\n\x60\x60\x60")
            == "<pre><code class=\"language-a&#39;b\">x</code></pre>\n"
    );
    assert!(
        to_html_with("\x60\x60\x60a'b\nx\n\x60\x60\x60", Options::commonmark())
            == "<pre><code class=\"language-a'b\">x\n</code></pre>\n"
    );
    assert!(
        to_html("\x60\x60\x60a\\+b\nx\n\x60\x60\x60")
            == "<pre><code class=\"language-a+b\">x</code></pre>\n"
    );
    // close_bracket SIMD bare-link fast path + url_safe cache across exact URL lengths
    // 13, 31, 32, 33, 64, 128, 191, 192, 193, 200 (13-byte "https://e.co/" prefix).
    for k in [
        0usize, 18usize, 19usize, 20usize, 51usize, 115usize, 178usize, 179usize, 180usize,
        187usize,
    ] {
        let u = format!("https://e.co/{}", repeat("a", k));
        assert!(u.len() == 13usize + k);
        assert!(github(format!("[x]({})", u)) == format!("<p><a href=\"{}\">x</a></p>\n", u));
        assert!(to_html(format!("[x]({})", u)) == format!("<p><a href=\"{}\">x</a></p>\n", u))
    }
    assert!(
        github("[x]() [x](<https://e.co>) [x](a(b)c) [x](a\\)b)")
            == "<p><a href=\"\">x</a> <a href=\"https://e.co\">x</a> <a href=\"a(b)c\">x</a> <a href=\"a)b\">x</a></p>\n"
    );
    // Scalar-tail and 32-byte SIMD URL_BAD_* / stop-mask guards inside 41-byte bare links (offsets 5 and 31).
    assert!(
        github(format!("[x](https://e.co/{}'b)", repeat("a", 20)))
            == format!(
                "<p><a href=\"https://e.co/{}&#x27;b\">x</a></p>\n",
                repeat("a", 20)
            )
    );
    assert!(
        to_html(format!("[x](https://e.co/{}'b)", repeat("a", 20)))
            == format!(
                "<p><a href=\"https://e.co/{}&#39;b\">x</a></p>\n",
                repeat("a", 20)
            )
    );
    assert!(
        github(format!("[x](https://e.co/{}\"b)", repeat("a", 20)))
            == format!(
                "<p><a href=\"https://e.co/{}%22b\">x</a></p>\n",
                repeat("a", 20)
            )
    );
    assert!(
        github(format!("[x](https://e.co/{}&amp;b)", repeat("a", 20)))
            == format!(
                "<p><a href=\"https://e.co/{}&amp;b\">x</a></p>\n",
                repeat("a", 20)
            )
    );
    for off in [5usize, 31usize] {
        let pre = repeat("a", off);
        let suf = repeat("b", 40usize - off);
        assert!(
            github(format!("[x]({}\"{})", pre, suf))
                == format!("<p><a href=\"{}%22{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            to_html(format!("[x]({}\"{})", pre, suf))
                == format!("<p><a href=\"{}&quot;{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            github(format!("[x]({}'{})", pre, suf))
                == format!("<p><a href=\"{}&#x27;{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            to_html(format!("[x]({}'{})", pre, suf))
                == format!("<p><a href=\"{}&#39;{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            github(format!("[x]({}<{})", pre, suf))
                == format!("<p><a href=\"{}%3C{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            to_html(format!("[x]({}<{})", pre, suf))
                == format!("<p><a href=\"{}&lt;{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            github(format!("[x]({}>{})", pre, suf))
                == format!("<p><a href=\"{}%3E{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            to_html(format!("[x]({}>{})", pre, suf))
                == format!("<p><a href=\"{}&gt;{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            github(format!("[x]({}&{})", pre, suf))
                == format!("<p><a href=\"{}&amp;{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            to_html(format!("[x]({}&{})", pre, suf))
                == format!("<p><a href=\"{}&amp;{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            github(format!("[x]({}\\{})", pre, suf))
                == format!("<p><a href=\"{}%5C{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            to_html(format!("[x]({}\\{})", pre, suf))
                == format!("<p><a href=\"{}\\{}\">x</a></p>\n", pre, suf)
        );
        assert!(
            github(format!("[x]({} {})", pre, suf)) == format!("<p>[x]({} {})</p>\n", pre, suf)
        );
        assert!(
            to_html(format!("[x]({} {})", pre, suf)) == format!("<p>[x]({} {})</p>\n", pre, suf)
        );
        for ctl in ["\x01", "\x1f", "\x7f"] {
            assert!(
                github(format!("[x]({}{}{})", pre, ctl, suf))
                    == format!("<p>[x]({}{}{})</p>\n", pre, ctl, suf)
            );
            assert!(
                to_html(format!("[x]({}{}{})", pre, ctl, suf))
                    == format!("<p>[x]({}{}{})</p>\n", pre, ctl, suf)
            )
        }
    }
    // Same 32-byte SIMD block containing both a URL_BAD byte and closing ')' (exercises bad_u & mask_below(tz)).
    let tail40 = repeat("z", 40);
    assert!(
        github(format!("[x](a\"b) {}", tail40))
            == format!("<p><a href=\"a%22b\">x</a> {}</p>\n", tail40)
    );
    assert!(
        to_html(format!("[x](a\"b) {}", tail40))
            == format!("<p><a href=\"a&quot;b\">x</a> {}</p>\n", tail40)
    );
    assert!(
        github(format!("[x](a'b) {}", tail40))
            == format!("<p><a href=\"a&#x27;b\">x</a> {}</p>\n", tail40)
    );
    assert!(
        to_html(format!("[x](a'b) {}", tail40))
            == format!("<p><a href=\"a&#39;b\">x</a> {}</p>\n", tail40)
    );
    assert!(
        github(format!("[x](a<b) {}", tail40))
            == format!("<p><a href=\"a%3Cb\">x</a> {}</p>\n", tail40)
    );
    assert!(
        to_html(format!("[x](a<b) {}", tail40))
            == format!("<p><a href=\"a&lt;b\">x</a> {}</p>\n", tail40)
    );
    assert!(
        github(format!("[x](a>b) {}", tail40))
            == format!("<p><a href=\"a%3Eb\">x</a> {}</p>\n", tail40)
    );
    assert!(
        to_html(format!("[x](a>b) {}", tail40))
            == format!("<p><a href=\"a&gt;b\">x</a> {}</p>\n", tail40)
    );
    assert!(
        github(format!("[x](\"b) {}", tail40))
            == format!("<p><a href=\"%22b\">x</a> {}</p>\n", tail40)
    );
    assert!(
        to_html(format!("[x](\"b) {}", tail40))
            == format!("<p><a href=\"&quot;b\">x</a> {}</p>\n", tail40)
    );
    let p29 = repeat("a", 29);
    assert!(
        github(format!("[x]({}\"b) {}", p29, tail40))
            == format!("<p><a href=\"{}%22b\">x</a> {}</p>\n", p29, tail40)
    );
    assert!(
        to_html(format!("[x]({}\"b) {}", p29, tail40))
            == format!("<p><a href=\"{}&quot;b\">x</a> {}</p>\n", p29, tail40)
    );
    // auto_probe ':' filter & lane 15/31 boundaries plus mailto/xmpp (with ww) and table cell guards.
    assert!(
        github(": no-url") == "<p>: no-url</p>\n"
            && github("http://e.co") == "<p><a href=\"http://e.co\">http://e.co</a></p>\n"
    );
    assert!(auto_probe_min_start(b"w", 0usize, 0usize) == 0usize);
    assert!(auto_probe_min_start(b":w", 0usize, 1usize) == 0usize);
    assert!(auto_probe_min_start(b"mailto:ww@b.co", 3usize, 7usize) == 3usize);
    assert!(auto_probe_min_start(b"xx mailto:ww@b.co", 1usize, 10usize) == 3usize);
    assert!(auto_probe_min_start(b"mailto:ww@b.co", 0usize, 14usize) == 14usize);
    assert!(
        github("`a` mailto:ww@b.co")
            == "<p><code>a</code> <a href=\"mailto:ww@b.co\">mailto:ww@b.co</a></p>\n"
    );
    assert!(
        to_html_with("`a` mailto:ww@b.co", Options::gfm())
            == "<p><code>a</code> <a href=\"mailto:ww@b.co\">mailto:ww@b.co</a></p>\n"
    );
    assert!(
        github("`a` xmpp:ww@b.co/r")
            == "<p><code>a</code> <a href=\"xmpp:ww@b.co/r\">xmpp:ww@b.co/r</a></p>\n"
    );
    assert!(
        to_html_with("`a` xmpp:ww@b.co/r", Options::gfm())
            == "<p><code>a</code> xmpp:ww@b.co/r</p>\n"
    );
    assert!(
        github("[x] mailto:www.a@b.co")
            == "<p>[x] <a href=\"mailto:www.a@b.co\">mailto:www.a@b.co</a></p>\n"
    );
    assert!(
        github("[x](u) mailto:a_ww@b.co")
            == "<p><a href=\"u\">x</a> <a href=\"mailto:a_ww@b.co\">mailto:a_ww@b.co</a></p>\n"
    );
    assert!(
        github("![x](u) mailto:ww@b.co")
            == "<p><img src=\"u\" alt=\"x\" /> <a href=\"mailto:ww@b.co\">mailto:ww@b.co</a></p>\n"
    );
    assert!(
        github("`a` MAILTO:ww@b.co")
            == "<p><code>a</code> MAILTO:<a href=\"mailto:ww@b.co\">ww@b.co</a></p>\n"
    );
    assert!(
        github("`mailto:`ww@b.co")
            == "<p><code>mailto:</code><a href=\"mailto:ww@b.co\">ww@b.co</a></p>\n"
    );
    for pad in [
        0usize, 3usize, 4usize, 5usize, 6usize, 7usize, 19usize, 20usize, 21usize, 22usize, 23usize,
    ] {
        // "`a` " is 4B: pad 5/21 puts mailto's ':' at cell lane 15/31 (3/19 at row lane 15/31);
        // pad 7/23 puts xmpp's ':' at cell lane 15/31 (5/21 at row lane 15/31).
        let sp = if pad == 0usize {
            String::new()
        } else {
            format!("{} ", repeat("x", pad - 1usize))
        };
        let para_m = format!("`a` {}mailto:ww@b.co", sp);
        let para_x = format!("`a` {}xmpp:ww@b.co/r", sp);
        assert!(
            github(&para_m)
                == format!(
                    "<p><code>a</code> {}<a href=\"mailto:ww@b.co\">mailto:ww@b.co</a></p>\n",
                    sp
                )
        );
        assert!(
            to_html_with(&para_x, Options::gfm())
                == format!("<p><code>a</code> {}xmpp:ww@b.co/r</p>\n", sp)
        );
        let tbl_m = format!("| h |\n|---|\n| ok |\n| `a` {}mailto:ww@b.co |\n", sp);
        let tbl_x = format!("| h |\n|---|\n| ok |\n| `a` {}xmpp:ww@b.co/r |\n", sp);
        let want_m = format!(
            "<table>\n<thead>\n<tr>\n<th>h</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>ok</td>\n</tr>\n<tr>\n<td><code>a</code> {}<a href=\"mailto:ww@b.co\">mailto:ww@b.co</a></td>\n</tr>\n</tbody>\n</table>\n",
            sp
        );
        let want_x_g = format!(
            "<table>\n<thead>\n<tr>\n<th>h</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>ok</td>\n</tr>\n<tr>\n<td><code>a</code> {}<a href=\"xmpp:ww@b.co/r\">xmpp:ww@b.co/r</a></td>\n</tr>\n</tbody>\n</table>\n",
            sp
        );
        let want_x_s = format!(
            "<table>\n<thead>\n<tr>\n<th>h</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>ok</td>\n</tr>\n<tr>\n<td><code>a</code> {}xmpp:ww@b.co/r</td>\n</tr>\n</tbody>\n</table>\n",
            sp
        );
        assert!(github(&tbl_m) == want_m && to_html_with(&tbl_m, Options::gfm()) == want_m);
        assert!(github(&tbl_x) == want_x_g && to_html_with(&tbl_x, Options::gfm()) == want_x_s)
    }
    for pad in [
        1usize, 10usize, 11usize, 12usize, 15usize, 26usize, 27usize, 28usize, 31usize, 32usize,
    ] {
        let p = repeat("a", pad);
        assert!(github(format!("{}: no-url", p)) == format!("<p>{}: no-url</p>\n", p));
        assert!(
            github(format!("{} http://e.co", p))
                == format!("<p>{} <a href=\"http://e.co\">http://e.co</a></p>\n", p)
        );
        assert!(github(format!("{} http:/no", p)) == format!("<p>{} http:/no</p>\n", p));
        assert!(
            github(format!("{} www.e.co", p))
                == format!("<p>{} <a href=\"http://www.e.co\">www.e.co</a></p>\n", p)
        )
    }
    assert!(
        github("see mailto:a@b.co and xmpp:c@d.co")
            == "<p>see <a href=\"mailto:a@b.co\">mailto:a@b.co</a> and <a href=\"xmpp:c@d.co\">xmpp:c@d.co</a></p>\n"
    );
    assert!(
        github("| h |\n|---|\n| a: b |\n| http://e.co |\n")
            == "<table>\n<thead>\n<tr>\n<th>h</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>a: b</td>\n</tr>\n<tr>\n<td><a href=\"http://e.co\">http://e.co</a></td>\n</tr>\n</tbody>\n</table>\n"
    );
    // ref_is_folded_ascii + finish_para guard (inline link, escaped ], escaped \, isolated uppercase, space, non-ASCII).
    assert!(
        !ref_is_folded_ascii(b"Foo", 0usize, 3usize) && ref_is_folded_ascii(b"foo", 0usize, 3usize)
    );
    assert!(
        github(
            "- [#1](https://e.co/1)\n\n[a\\]b]: https://e.co/2\n[a\\\\]: https://e.co/3\n[FOO  BAR]: https://e.co/4\n[ß]: https://e.co/5\n[FOO]: https://e.co/6\n[bar]: https://e.co/7\n\n[a\\]b] [a\\\\] [foo bar] [ss] [foo] [Bar]\n"
        ) == "<ul>\n<li><a href=\"https://e.co/1\">#1</a></li>\n</ul>\n<p><a href=\"https://e.co/2\">a]b</a> <a href=\"https://e.co/3\">a\\</a> <a href=\"https://e.co/4\">foo bar</a> <a href=\"https://e.co/5\">ss</a> <a href=\"https://e.co/6\">foo</a> <a href=\"https://e.co/7\">Bar</a></p>\n"
    );
    // parse_line .Deferred transitions: heading, blank lines, fences (``` and ~~~, 3 vs 4 spaces, backtick info).
    let def_doc = "[later]\n\n## Title\n\n\x60\x60\x60\n   \x60\x60\n\x60\x60\x60 trail\n    \x60\x60\x60\n   \x60\x60\x60\n\n~~~\nbody\n~~~~\n\n\x60\x60\x60bad \x60tick\x60\n\n[later]: https://e.co/l\n";
    assert!(
        github(def_doc)
            == "<p><a href=\"https://e.co/l\">later</a></p>\n<h2>Title</h2>\n<pre><code>   \x60\x60\n\x60\x60\x60 trail\n    \x60\x60\x60\n</code></pre>\n<pre><code>body\n</code></pre>\n<p>\x60\x60\x60bad <code>tick</code></p>\n"
    )
}
