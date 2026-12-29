use std.str
use md
use render_html
use render_ansi
use raw
use autolink

fn has(s: str, sub: str) -> bool { str.contains(s,sub) }
fn count(s: str, sub: str) -> i64 {
    (str.len(s)-str.len(str.replace_all(s,sub,"")))/str.len(sub)
}
fn lf(s: str) -> str { str.replace_all(str.replace_all(s,"\r\n","\n"),"\r","\n") }
fn to_html(s: str) -> str { md.renderer(lf(s),0,true,false,80).to_str() }
fn common(s: str) -> str { md.renderer(lf(s),1,true,true,80).to_str() }
fn github(s: str) -> str { md.renderer(lf(s),2,true,true,80).to_str() }
fn to_html_with(s: str, opt: i64) -> str { md.renderer(lf(s),opt%3,true,opt >= 3,80).to_str() }
fn to_ansi(s: str, w: i64) -> str {
    let width = if w == 0 { 80 } else { w }
    md.renderer(render_ansi.strip_into(lf(s)),0,false,false,width).to_str()
}
fn is_angle_autolink(s: str) -> bool { !str.contains(s,">") && autolink.angle(s,1) > 0 }
fn tag_end(s: str) -> i64 { raw.inline_end(s,0) }
fn gfm_disallowed_tag(s: str) -> bool { raw.trusted(s,2) != s }
fn main() -> i64 { 0 }

// md_tests.blood:30
test "a paragraph escapes text and closes" {
    assert(to_html("a < b & c") == "<p>a &lt; b &amp; c</p>\n")
    assert(to_html("a \"quoted\" 'x'") == "<p>a &quot;quoted&quot; &#39;x&#39;</p>\n")
}

// md_tests.blood:35
test "ATX headings carry a slug id and drop closing hashes" {
    assert(to_html("# Hello, World ##") == "<h1 id=\"hello-world\">Hello, World</h1>\n")
    assert(to_html("###### six") == "<h6 id=\"six\">six</h6>\n")
    assert(!has(to_html("#"), "id="))
}

// md_tests.blood:41
test "heading ids are optional" {
    assert(to_html_with("# Hi", 1) == "<h1>Hi</h1>\n")
}

// md_tests.blood:46
test "continuation belongs to a live leaf, not the last nonblank line" {
    assert(to_html("> * *\n> a") == "<blockquote>\n<ul>\n<li><ul>\n<li></li>\n</ul>\n</li>\n</ul>\n<p>a</p>\n</blockquote>\n")
    assert(to_html("> ~~~\n> text\nout") == "<blockquote>\n<pre><code>text</code></pre>\n</blockquote>\n<p>out</p>\n")
    assert(to_html("> -\tfoo\n>   bar") == "<blockquote>\n<ul>\n<li>foo\nbar</li>\n</ul>\n</blockquote>\n")
}
test "blank between nested peers loosens only their list" {
    assert(to_html("- a\n  - b\n\n  - c") == "<ul>\n<li>a\n<ul>\n<li><p>b</p>\n</li>\n<li><p>c</p>\n</li>\n</ul>\n</li>\n</ul>\n")
}
test "blank reference suffix permits shortcut; empty scheme is case insensitive" {
    assert(to_html("[a][ ]\n\n[a]: /ok") == "<p><a href=\"/ok\">a</a>[ ]</p>\n")
    assert(to_html("<HTTP://>") == "<p>&lt;HTTP://&gt;</p>\n")
}
test "lazy underline cannot head a quoted list item" {
    assert(to_html(">- x\n=") == "<blockquote>\n<ul>\n<li>x\n=</li>\n</ul>\n</blockquote>\n")
}

test "a setext underline makes the paragraph above it a heading" {
    assert(to_html("Title\n=====") == "<h1 id=\"title\">Title</h1>\n")
    assert(to_html("Sub\n---") == "<h2 id=\"sub\">Sub</h2>\n")
}

// md_tests.blood:51
test "a thematic break is an hr for each of the three markers" {
    assert(to_html("---") == "<hr>\n")
    assert(to_html("* * *") == "<hr>\n")
    assert(to_html("_ _ _") == "<hr>\n")
    assert(!has(to_html("--"), "<hr>"))
}

// md_tests.blood:58
test "a fenced block keeps its language and its text escaped" {
    assert(to_html("~~~rust\nfn main() { 1 < 2 }\n~~~") == "<pre><code class=\"language-rust\">fn main() { 1 &lt; 2 }</code></pre>\n")
    assert(to_html("~~~~\n~~~\n~~~~") == "<pre><code>~~~</code></pre>\n")
    assert(has(to_html("\x60\x60\x60\na\n\x60\x60\x60\nb"), "<p>b</p>"))
}

// md_tests.blood:64
test "an unclosed fence runs to the end of the document" {
    assert(to_html("\x60\x60\x60\na\nb") == "<pre><code>a\nb</code></pre>\n")
}

// md_tests.blood:68
test "a blockquote nests paragraphs and quotes" {
    assert(to_html("> a\n> b") == "<blockquote>\n<p>a\nb</p>\n</blockquote>\n")
    assert(to_html("> > x") == "<blockquote>\n<blockquote>\n<p>x</p>\n</blockquote>\n</blockquote>\n")
}

// md_tests.blood:73
test "lists keep their markers, order and checkboxes" {
    assert(to_html("- a\n- b") == "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n")
    assert(has(to_html("3. a\n4. b"), "<ol start=\"3\">"))
    assert(has(to_html("1) a"), "<li>a</li>"))
    assert(has(to_html("- [x] done"), "<input type=\"checkbox\" disabled checked> done"))
    assert(has(to_html("- [ ] todo"), "<input type=\"checkbox\" disabled> todo"))
}

// md_tests.blood:81
test "a nested list stays inside its item" {
    assert(to_html("- a\n  - b\n- c") == "<ul>\n<li>a\n<ul>\n<li>b</li>\n</ul>\n</li>\n<li>c</li>\n</ul>\n")
}

// md_tests.blood:85
test "a blank line between items makes a loose list" {
    let h: str = to_html("- a\n\n- b")
    assert(has(h, "<li><p>a</p>"))
    assert(has(h, "<li><p>b</p>"))
}

// md_tests.blood:91
test "a pipe table aligns its columns" {
    let h: str = to_html("| a | b |\n|:--|--:|\n| 1 | 2 |")
    assert(has(h, "<table>"))
    assert(has(h, "<th style=\"text-align: left\">a</th>"))
    assert(has(h, "<th style=\"text-align: right\">b</th>"))
    assert(has(h, "<td style=\"text-align: right\">2</td>"))
    assert(has(to_html("|a|b|\n|:-:|:-:|\n|x|y|"), "text-align: center"))
}

// md_tests.blood:100
test "a table keeps an escaped pipe inside a cell" {
    assert(has(to_html("| a |\n|---|\n| x \\| y |"), "<td>x | y</td>"))
}

// md_tests.blood:104
test "inline emphasis, code and strikethrough" {
    assert(to_html("*a* _b_ **c** __d__") == "<p><em>a</em> <em>b</em> <strong>c</strong> <strong>d</strong></p>\n")
    assert(to_html("***a***") == "<p><em><strong>a</strong></em></p>\n")
    assert(to_html("~~c~~ and ~one~") == "<p><del>c</del> and ~one~</p>\n")
    assert(to_html("snake_case_name") == "<p>snake_case_name</p>\n")
}

// md_tests.blood:111
test "a code span matches its backtick run and strips one space" {
    assert(to_html("\x60a  b\x60") == "<p><code>a  b</code></p>\n")
    assert(to_html("\x60\x60 a \x60 b \x60\x60") == "<p><code>a \x60 b</code></p>\n")
    assert(to_html("\x60\x60 a \x60\x60") == "<p><code>a</code></p>\n")
    assert(to_html("\x60a\nb\x60") == "<p><code>a b</code></p>\n")
}

// md_tests.blood:118
test "links and images keep a title and escape it" {
    assert(to_html("[x](https://e.test \"t&\")") == "<p><a href=\"https://e.test\" title=\"t&amp;\">x</a></p>\n")
    assert(to_html("![a](/i.png)") == "<p><img src=\"/i.png\" alt=\"a\"></p>\n")
    assert(to_html("[x](<a b>)") == "<p><a href=\"a b\">x</a></p>\n")
    assert(to_html("[x](/a(b)c)") == "<p><a href=\"/a(b)c\">x</a></p>\n")
}

// md_tests.blood:125
test "an autolink becomes an anchor and a tag is escaped" {
    assert(to_html("<https://e.test>") == "<p><a href=\"https://e.test\">https://e.test</a></p>\n")
    assert(to_html("<mailto:a@b.c>") == "<p><a href=\"mailto:a@b.c\">mailto:a@b.c</a></p>\n")
    assert(to_html("<script>alert(1)</script>") == "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n")
}

// md_tests.blood:131
test "raw HTML passes only when asked" {
    assert(to_html_with("<b>hi</b>", 3) == "<p><b>hi</b></p>\n")
    assert(to_html("<b>hi</b>") == "<p>&lt;b&gt;hi&lt;/b&gt;</p>\n")
}

// md_tests.blood:137
test "a dangerous scheme renders its text without a link" {
    assert(to_html("[x](javascript:alert(1))") == "<p>x</p>\n")
    assert(to_html("[x](JaVaScRiPt:alert(1))") == "<p>x</p>\n")
    assert(to_html("[x](<java\tscript:alert(1)>)") == "<p>x</p>\n")
    assert(to_html("[x](<\t javascript:alert(1)>)") == "<p>x</p>\n")
    assert(!has(to_html("[x](<\n javascript:alert(1)>)"), "<a "))
    assert(to_html("![x](data:text/html,hi)") == "<p>x</p>\n")
    assert(to_html("[x](vbscript:msgbox)") == "<p>x</p>\n")
    assert(to_html("[x](httpx:foo)") == "<p>x</p>\n")
    assert(has(to_html("[x](https://e.test/?a=1&b=2)"), "a=1&amp;b=2"))
}

// md_tests.blood:149
test "a malformed target is text, not half a link" {
    assert(to_html("[x](java\tscript:alert(1))") == "<p>[x](java\tscript:alert(1))</p>\n")
    assert(to_html("[x](a b)") == "<p>[x](a b)</p>\n")
}

// md_tests.blood:154
test "a relative path, fragment and query are safe targets" {
    assert(has(to_html("[x](../a/b.md#c)"), "href=\"../a/b.md#c\""))
    assert(has(to_html("[x](#top)"), "href=\"#top\""))
    assert(has(to_html("[x](//e.test/a)"), "href=\"//e.test/a\""))
}

// md_tests.blood:160
test "a hard break is a br and a soft one a newline" {
    assert(to_html("a  \nb") == "<p>a<br>\nb</p>\n")
    assert(to_html("a\\\nb") == "<p>a<br>\nb</p>\n")
    assert(to_html("a\nb") == "<p>a\nb</p>\n")
}

// md_tests.blood:166
test "backslash escapes punctuation" {
    assert(to_html("\\*a\\* \\_b\\_") == "<p>*a* _b_</p>\n")
}

// md_tests.blood:170
test "500 deep quotes render their text and do not overflow" {
    let deep: str = str.concat(str.repeat("> ", 500), "x")
    let h: str = to_html(deep)
    assert(has(h, "x"))
    assert(count(h, "<blockquote>") == 500)
}

// md_tests.blood:177
test "adversarial inputs render without overflow" {
    let opens: str = str.repeat("[", 20000)
    assert(has(to_html(opens), "[["))
    let stars: str = str.concat("a", str.repeat("*", 20000))
    assert(has(to_html(stars), "***"))
    let ticks: str = str.concat("a", str.repeat("\x60", 20000))
    assert(str.len(to_html(ticks)) > 20000)
    let closers: str = str.repeat("a](", 10000)
    assert(str.len(to_html(closers)) > 30000)
    let pipes: str = str.repeat("|a", 10000)
    assert(str.len(to_html(pipes)) > 20000)
}

// md_tests.blood:190
test "ANSI output styles, indents and strips control bytes" {
    let a: str = to_ansi("# T\n\n- *a*\n\n\x60x\x60", 40)
    assert(has(a, "\x1b[1m"))
    assert(has(a, "• "))
    assert(has(a, "\x1b[3m"))
    assert(has(a, "\x1b[36m"))
    let evil: str = to_ansi("before \x1b[31mred\x1b]0;t\x07 after", 80)
    assert(!has(evil, "\x1b[31m"))
    assert(!has(evil, "\x1b]"))
}

// md_tests.blood:201
test "ANSI shows a quote, a rule and a fence dimmed" {
    let q: str = to_ansi("> a", 40)
    assert(has(q, "│"))
    assert(has(q, "a"))
    assert(has(to_ansi("---", 40), "───"))
    assert(has(to_ansi("\x60\x60\x60\nx\n\x60\x60\x60", 40), "\x1b[2m  x"))
}

// md_tests.blood:209
test "ANSI aligns a table and wraps long prose" {
    let t: str = to_ansi("| a | b |\n|:--|--:|\n| xx | 1 |", 40)
    assert(has(t, "│"))
    assert(has(t, "xx │ 1"))
    let long: str = str.repeat("word ", 20)
    let w: str = to_ansi(long, 20)
    assert(count(w, "\n") > 3)
}

// md_tests.blood:219
test "ANSI fits a wide table cell without splitting a scalar" {
    let t: str = to_ansi("| 日本語のとても長い見出し | b |\n|---|---|\n| 値 | 1 |", 12)
    let lines = str.lines(t)
    assert(lines.len() == 3)
    assert(has(lines.get(0), "日本語の\x1b[0m") && !has(lines.get(0), "と") && has(lines.get(0), " │ ") && has(lines.get(0), "b"))
    assert(has(lines.get(1), "─┼─"))
    assert(has(lines.get(2), "値") && has(lines.get(2), " │ ") && has(lines.get(2), "1"))
    for ix in 0..lines.len() {
        let ln = lines.get(ix)
        assert(render_ansi.width(ln) == 12)
    }
}

// md_tests.blood:231
test "a scheme with RFC 3986 characters cannot slip past the allowlist" {
    assert(to_html("[x](ms-msdt:foo)") == "<p>x</p>\n")
    assert(to_html("[x](view-source:https://e.test)") == "<p>x</p>\n")
    assert(to_html("[x](web+evil:payload)") == "<p>x</p>\n")
    assert(to_html("[x](a.b+c-d:foo)") == "<p>x</p>\n")
    assert(has(to_html("[x](a.b/c)"), "href=\"a.b/c\""))
    assert(has(to_html("[x](a-b_c?q)"), "href=\"a-b_c?q\""))
}

// md_tests.blood:240
test "an image inside a link label keeps the outer link" {
    assert(to_html("[![alt](img.png)](https://e.test)") == "<p><a href=\"https://e.test\"><img src=\"img.png\" alt=\"alt\"></a></p>\n")
    assert(to_html("[a [b] c](/u)") == "<p><a href=\"/u\">a [b] c</a></p>\n")
    assert(to_html("[![a](i)](/u)") == "<p><a href=\"/u\"><img src=\"i\" alt=\"a\"></a></p>\n")
}

// md_tests.blood:246
test "ANSI drops the C1 controls and keeps a fenced block's newlines" {
    let c1: str = to_ansi("a \xc2\x9b31mred \xc2\x9d0;t\x07 b", 80)
    assert(!has(c1, "\xc2\x9b"))
    assert(!has(c1, "\xc2\x9d"))
    assert(has(c1, "red"))
}

// md_tests.blood:273
test "triple and odd tilde runs do not underflow" {
    assert(to_html("x ~~~a~~~") == "<p>x ~<del>a</del>~</p>\n")
    assert(to_html("x ~~~a~~ b ~~") == "<p>x ~<del>a</del> b ~~</p>\n")
    assert(to_html("x ~~a~~~b~~") == "<p>x <del>a</del>~b~~</p>\n")
    assert(to_html("x ~~y ~~~a~~ b~~") == "<p>x <del>y ~<del>a</del> b</del></p>\n")
    assert(to_html("x ~~~~a~~~~") == "<p>x <del><del>a</del></del></p>\n")
    assert(has(to_html("| ~~~a~~~ |\n|---|\n| ~~~b~~ c ~~ |"), "<th>~<del>a</del>~</th>"))
}

// md_tests.blood:282
test "nested malformed link destinations stay linear" {
    let k: i64 = 2000
    let s1: str = str.concat(str.concat(str.repeat("[", k), str.repeat("](", k)), str.concat(" a b", str.repeat(")", k)))
    let s2: str = str.concat(str.concat(str.repeat("[", k), str.repeat("](<", k)), str.concat("x", str.repeat(")", k)))
    let s3: str = str.concat(str.concat(str.repeat("[", k), str.repeat("](<", k)), str.concat("x> b", str.repeat(")", k)))
    let s4: str = str.concat(str.concat(str.repeat("[", k), str.repeat("]( ", k)), str.concat("a b", str.repeat(")", k)))
    assert(to_html(s1).len() > str.len(s1))
    assert(to_html(s2).len() > str.len(s2))
    assert(to_html(s3).len() > str.len(s3))
    assert(to_html(s4).len() > str.len(s4))
    assert(to_html("[bad](a b) [ok](  https://e.test  \"hi\"  ) [ang](  <a b>  't'  ) [empty]()") == "<p>[bad](a b) <a href=\"https://e.test\" title=\"hi\">ok</a> <a href=\"a b\" title=\"t\">ang</a> <a href=\"\">empty</a></p>\n")
}

// md_tests.blood:316
test "wide ragged GFM pipe tables stay bounded in steps and output size (no quadratic padding bomb)" {
    let hdr: str = str.concat(str.repeat("|a", 2000), "|\n")
    let sep: str = str.concat(str.repeat("|-", 2000), "|\n")
    let rows: str = str.repeat("|x|\n", 2000)
    let bomb: str = str.concat(str.concat(hdr, sep), rows)
    let h: str = to_html(bomb)
    let a: str = to_ansi(bomb, 80)
    assert(str.len(h) < str.len(bomb) * 12u64)
    assert(str.len(a) < str.len(bomb) * 12u64)
    assert(has(h, "<td>x</td>"))
    assert(has(a, "x"))
    let small: str = to_html("| a | b | c |\n|---|---|---|\n| 1 |")
    assert(count(small, "<td>") == 3)
}

// md_tests.blood:334
test "URL allowlist blocks DEL (0x7f) scheme obfuscation" {
    assert(!autolink.safe_url("\x7fjavascript:alert(1)"))
    assert(!autolink.safe_url("java\x7fscript:alert(1)"))
    assert(to_html("[x](<\x7fjavascript:alert(1)>)") == "<p>x</p>\n")
    assert(to_html("[x](<java\x7fscript:alert(1)>)") == "<p>x</p>\n")
    assert(to_html("![x](<\x7fdata:text/html,1>)") == "<p>x</p>\n")
}

// md_tests.blood:342
test "CommonMark 6.3 angle destinations and link titles validate after malformed targets" {
    assert(!has(to_html("[x](https://e.test \"abc\\\")"), "<a "))
    assert(!has(to_html("[x](https://e.test \"a\" \"b\")"), "<a "))
    assert(!has(to_html("[x](https://e.test 'a' 'b')"), "<a "))
    assert(!has(to_html("[x](https://e.test (a(b)c))"), "<a "))
    assert(to_html("[x](https://e.test (a\\(b\\)c))") == "<p><a href=\"https://e.test\" title=\"a(b)c\">x</a></p>\n")
    assert(to_html("[x](https://e.test \"a\\\\\")") == "<p><a href=\"https://e.test\" title=\"a\\\">x</a></p>\n")
    assert(to_html("[x](<a\\>b>)") == "<p><a href=\"a&gt;b\">x</a></p>\n")
    assert(to_html("[x](<a\\<b>)") == "<p><a href=\"a&lt;b\">x</a></p>\n")
    assert(to_html("[x](<https://e.test/a)b>)") == "<p><a href=\"https://e.test/a)b\">x</a></p>\n")
    assert(!has(to_html("[x](<a<b>)"), "<a "))
    assert(!has(to_html("[x](<a\nb>)"), "<a "))
    assert(!has(to_html("[x](<https://e.test>\"t\")"), "title="))
    let mixed: str = "[bad](a b) [b2](https://e.test \"a\" \"b\") [b3](https://e.test \"abc\\\") [ok1](<a\\>b>) [ok2](<https://e.test/a)b>) [ok3](https://e.test \"a\\\\\") [b4](<a<b>) [b5](<x>\"t\")"
    let mh: str = to_html(mixed)
    assert(has(mh, "<a href=\"a&gt;b\">ok1</a>"))
    assert(has(mh, "<a href=\"https://e.test/a)b\">ok2</a>"))
    assert(has(mh, "<a href=\"https://e.test\" title=\"a\\\">ok3</a>"))
    assert(!has(mh, ">b2</a>") && !has(mh, ">b3</a>") && !has(mh, ">b4</a>") && !has(mh, ">b5</a>"))
    let k: i64 = 2000
    let adv_t: str = str.concat(str.concat(str.repeat("[", k), str.repeat("](", k)), str.concat("x \"a\" \"b\"", str.repeat(")", k)))
    let adv_e: str = str.concat(str.concat(str.repeat("[", k), str.repeat("](<", k)), str.concat("x\\>", str.repeat(")", k)))
    assert(to_html(adv_t).len() > str.len(adv_t))
    assert(to_html(adv_e).len() > str.len(adv_e))
}

// md_tests.blood:434
test "breaks, code spans and fence language use the correct source boundary" {
    assert(common("x &#32;&#32;\ny") == "<p>x   \ny</p>\n")
    assert(common("a\t  \nb\t\nc") == "<p>a<br />\nb\nc</p>\n")
    assert(common("x ````z \\``code`") == "<p>x ````z `<code>code</code></p>\n")
    assert(common("~~~&#32;md&#32;foo\nx\n~~~") == "<pre><code class=\"language-md\">x\n</code></pre>\n")
    assert(common("<http://a.b/\xff>") == "<p><a href=\"http://a.b/%EF%BF%BD\">http://a.b/\xef\xbf\xbd</a></p>\n")
}

// md_tests.blood:462
test "a line may keep only a prefix of a quote run around a list" {
    let doc = "> > > x\n> >\n> > - a\n> > - b\n>\n> y"
    assert(common(doc) == "<blockquote>\n<blockquote>\n<blockquote>\n<p>x</p>\n</blockquote>\n<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n</blockquote>\n<p>y</p>\n</blockquote>\n")
}

// md_tests.blood:467
test "code before and after emphasis preserves escaping and hard breaks" {
    assert(common("word ` <&> `\n*then* `a\nb`  \n**done**") == "<p>word <code>&lt;&amp;&gt;</code>\n<em>then</em> <code>a b</code><br />\n<strong>done</strong></p>\n")
    assert(common("`a`_b_ `c` *d* `x\xffy`") == "<p><code>a</code><em>b</em> <code>c</code> <em>d</em> <code>x\xef\xbf\xbdy</code></p>\n")
}

// md_tests.blood:472
test "emphasis commits only complete matching runs and rolls back a partial pair" {
    assert(common("*one **two** *three* end*") == "<p><em>one <strong>two</strong> <em>three</em> end</em></p>\n")
    assert(common("*one **two** end") == "<p>*one <strong>two</strong> end</p>\n")
    assert(common("*x y_ z_") == "<p>*x y_ z_</p>\n")
}

// md_tests.blood:1511
test "is_angle_autolink matches CommonMark 6.5 URI and email bodies" {
    assert(is_angle_autolink("https://example.com/a\x24b\x24"))
    assert(is_angle_autolink("HTTP://EXAMPLE.COM"))
    assert(is_angle_autolink("mailto:a@b.c"))
    assert(is_angle_autolink("user@example.com"))
    assert(is_angle_autolink("user\x24x\x24@localhost"))
    assert(is_angle_autolink("a\x24x\x24@b"))
    assert(is_angle_autolink("first.last+tag\x241@sub-1.example.org"))
    assert(!is_angle_autolink(""))
    assert(!is_angle_autolink("a:b"))
    assert(!is_angle_autolink("http://a b"))
    assert(!is_angle_autolink("https://a>b"))
    assert(!is_angle_autolink("https://a<b"))
    assert(!is_angle_autolink("a>b@c.d"))
    assert(!is_angle_autolink("a@b>c.d"))
    assert(!is_angle_autolink("x@y.z](dest)"))
    assert(!is_angle_autolink("a b@c.d"))
    assert(!is_angle_autolink("a@b..c"))
    assert(!is_angle_autolink("a@-b.c"))
    assert(!is_angle_autolink("a@b-.c"))
    assert(!is_angle_autolink("@localhost"))
    assert(!is_angle_autolink("user@"))
    assert(!is_angle_autolink("a@b@c"))
    assert(!is_angle_autolink("\"quoted\"@example.com"))
    let long_lbl = "a@"+str.repeat("b",64)
    assert(!is_angle_autolink(long_lbl))
}

// block_tests.blood:3
test "empty and whitespace-only documents render empty" {
    assert(to_html("") == "")
    assert(to_html("   ") == "")
    assert(to_html("\t  \n\n  \t\n") == "")
    assert(to_html("\r\n\r\n  \r") == "")
    assert(to_ansi("", 80) == "")
    assert(to_ansi("  \n\t\n\r\n", 80) == "")
}

// block_tests.blood:12
test "ATX headings cover levels 1..6, indents, tabs and closing hash rules" {
    assert(to_html("# one") == "<h1 id=\"one\">one</h1>\n")
    assert(to_html("## two") == "<h2 id=\"two\">two</h2>\n")
    assert(to_html("### three") == "<h3 id=\"three\">three</h3>\n")
    assert(to_html("#### four") == "<h4 id=\"four\">four</h4>\n")
    assert(to_html("##### five") == "<h5 id=\"five\">five</h5>\n")
    assert(to_html("###### six") == "<h6 id=\"six\">six</h6>\n")
    assert(to_html("####### seven") == "<p>####### seven</p>\n")
    assert(to_html("#nospace") == "<p>#nospace</p>\n")
    assert(to_html("   # indented") == "<h1 id=\"indented\">indented</h1>\n")
    assert(to_html("    # four") == "<pre><code># four</code></pre>\n")
    assert(to_html("#\ttabbed") == "<h1 id=\"tabbed\">tabbed</h1>\n")
    assert(to_html("# ") == "<h1></h1>\n")
    assert(to_html("# ###") == "<h1></h1>\n")
    assert(to_html("# foo#") == "<h1 id=\"foo\">foo#</h1>\n")
    assert(to_html("# foo ###   ") == "<h1 id=\"foo\">foo</h1>\n")
    assert(to_html("# foo \\###") == "<h1 id=\"foo\">foo ###</h1>\n")
    assert(to_html("# foo ### bar") == "<h1 id=\"foo-bar\">foo ### bar</h1>\n")
}

// block_tests.blood:32
test "heading slugs keep underscores, collapse dashes and omit empty ids" {
    assert(render_html.slug("Hello, World!") == "hello-world")
    assert(render_html.slug("snake_case_id") == "snake_case_id")
    assert(render_html.slug("a - b --- c") == "a-b-c")
    assert(render_html.slug("  --trim me--  ") == "trim-me")
    assert(render_html.slug("Line 1\nLine 2") == "line-1-line-2")
    assert(render_html.slug("日本語") == "")
    assert(to_html("# 日本語") == "<h1>日本語</h1>\n")
    assert(to_html("# snake_case_fn") == "<h1 id=\"snake_case_fn\">snake_case_fn</h1>\n")
    assert(to_html_with("## no id", 1) == "<h2>no id</h2>\n")
}

// block_tests.blood:44
test "setext headings handle single markers, indents, multiline text and non-matches" {
    assert(to_html("One\n=") == "<h1 id=\"one\">One</h1>\n")
    assert(to_html("Two\n-") == "<h2 id=\"two\">Two</h2>\n")
    assert(to_html("Indented\n   ===   ") == "<h1 id=\"indented\">Indented</h1>\n")
    assert(to_html("Not setext\n    ===") == "<p>Not setext\n===</p>\n")
    assert(to_html("Mixed\n=-=") == "<p>Mixed\n=-=</p>\n")
    assert(to_html("Line 1\nLine 2\n======") == "<h1 id=\"line-1-line-2\">Line 1\nLine 2</h1>\n")
    assert(to_html("foo \\| bar\n---") == "<h2 id=\"foo-bar\">foo | bar</h2>\n")
    assert(to_html("Para\n\n---") == "<p>Para</p>\n<hr>\n")
}

// block_tests.blood:55
test "thematic breaks validate counts, spacing, indents and mixed markers" {
    assert(to_html("***") == "<hr>\n")
    assert(to_html("___") == "<hr>\n")
    assert(to_html("   -  -  -  ") == "<hr>\n")
    assert(to_html("----------") == "<hr>\n")
    assert(to_html("    ---") == "<pre><code>---</code></pre>\n")
    assert(to_html("**") == "<p>**</p>\n")
    assert(to_html("*-*") == "<p><em>-</em></p>\n")
    assert(to_html("-*-") == "<p>-*-</p>\n")
    assert(to_html("---a") == "<p>---a</p>\n")
    assert(to_html("para\n***\nafter") == "<p>para</p>\n<hr>\n<p>after</p>\n")
}

// block_tests.blood:68
test "fenced code blocks handle 4+ runs, info strings, indents, escapes and EOF" {
    assert(to_html("````\n```\n~~~\n````") == "<pre><code>```\n~~~</code></pre>\n")
    assert(to_html("~~~~~\n~~~~\n```\n~~~~~") == "<pre><code>~~~~\n```</code></pre>\n")
    assert(to_html("```\nhi\n`````") == "<pre><code>hi</code></pre>\n")
    assert(to_html("```\n``` not close\n```") == "<pre><code>``` not close</code></pre>\n")
    assert(to_html("```rust title=\"main.rs\"\nlet x = 1\n```") == "<pre><code class=\"language-rust\">let x = 1</code></pre>\n")
    assert(to_html("```c\\+\\+ extra\nx\n```") == "<pre><code class=\"language-c++\">x</code></pre>\n")
    assert(to_html("```a\"b\nx\n```") == "<pre><code class=\"language-a&quot;b\">x</code></pre>\n")
    assert(!has(to_html("```a`b\nx"), "<pre>"))
    assert(to_html("~~~a`b\nx\n~~~") == "<pre><code class=\"language-a`b\">x</code></pre>\n")
    assert(to_html("  ```\n  a\n    b\n\n  c\n  ```") == "<pre><code>a\n  b\n\nc</code></pre>\n")
    assert(to_html("   ~~~\n x\n   y\n   ~~~") == "<pre><code>x\ny</code></pre>\n")
    assert(to_html("    ```\nx\n    ```") == "<pre><code>```</code></pre>\n<p>x\n```</p>\n")
    assert(to_html("```\n```") == "<pre><code></code></pre>\n")
    assert(to_html("```") == "<pre><code></code></pre>\n")
    assert(to_html("```\na\n\n```") == "<pre><code>a\n</code></pre>\n")
    assert(to_html("~~~py\nprint(1)\nprint(2)") == "<pre><code class=\"language-py\">print(1)\nprint(2)</code></pre>\n")
}

// block_tests.blood:95
test "blockquotes handle blank separation, empty quotes, nested blocks and deep nesting" {
    assert(to_html(">a") == "<blockquote>\n<p>a</p>\n</blockquote>\n")
    assert(to_html(">\ta") == "<blockquote>\n<p>a</p>\n</blockquote>\n")
    assert(to_html(">") == "<blockquote>\n</blockquote>\n")
    assert(to_html("> first\n\n> second") == "<blockquote>\n<p>first</p>\n</blockquote>\n<blockquote>\n<p>second</p>\n</blockquote>\n")
    assert(to_html("> first\n>\n> second") == "<blockquote>\n<p>first</p>\n<p>second</p>\n</blockquote>\n")
    let nested: str = to_html("> # Head\n>\n> - one\n> - two\n>\n> ~~~\n> code\n> ~~~")
    assert(has(nested, "<blockquote>"))
    assert(has(nested, "<h1 id=\"head\">Head</h1>"))
    assert(has(nested, "<ul>\n<li>one</li>\n<li>two</li>\n</ul>"))
    assert(has(nested, "<pre><code>code</code></pre>"))
    let empty_deep: str = str.repeat("> ", 32)
    assert(count(to_html(empty_deep), "<blockquote>") == 32)
    assert(!has(to_html(empty_deep), "<p>"))
}

// block_tests.blood:115
test "lists separate distinct markers, end at thematic breaks and support tabs" {
    assert(to_html("- a\n* b\n+ c") == "<ul>\n<li>a</li>\n</ul>\n<ul>\n<li>b</li>\n</ul>\n<ul>\n<li>c</li>\n</ul>\n")
    assert(to_html("1. a\n2) b") == "<ol>\n<li>a</li>\n</ol>\n<ol start=\"2\">\n<li>b</li>\n</ol>\n")
    assert(to_html("- a\n- - -") == "<ul>\n<li>a</li>\n</ul>\n<hr>\n")
    assert(to_html("* a\n* * *") == "<ul>\n<li>a</li>\n</ul>\n<hr>\n")
    assert(to_html("-\ta\n-\tb") == "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n")
    assert(has(to_html("-\t[x] done"), "<input type=\"checkbox\" disabled checked> done"))
    assert(has(to_html("- [X]\tdone"), "<input type=\"checkbox\" disabled checked> done"))
    assert(!has(to_html("- [y] nope"), "checkbox"))
    assert(has(to_html("0. zero"), "<ol start=\"0\">"))
    assert(has(to_html("999999999. max"), "<ol start=\"999999999\">"))
    assert(to_html("1234567890. too long") == "<p>1234567890. too long</p>\n")
    let tight: str = to_html("- a\n- b\n\nafter")
    assert(has(tight, "<li>a</li>"))
    assert(has(tight, "<li>b</li>"))
    assert(has(tight, "<p>after</p>"))
    let multi: str = to_html("- p1\n\n  p2\n- p3")
    assert(has(multi, "<li><p>p1</p>\n<p>p2</p>\n</li>"))
    assert(to_html("-\n- b") == "<ul>\n<li></li>\n<li>b</li>\n</ul>\n")
}

// block_tests.blood:144
test "deeply nested lists and alternating quote-lists use the full nesting depth" {
    let deep_list: str = str.concat(str.repeat("- ", 200), "leaf")
    let hl: str = to_html(deep_list)
    assert(has(hl, "leaf"))
    assert(count(hl, "<ul>") == 200)
    let alt: str = str.concat(str.repeat("> - ", 120), "end")
    let ha: str = to_html(alt)
    assert(has(ha, "end"))
    assert(count(ha, "<blockquote>") + count(ha, "<ul>") == 240)
}

// block_tests.blood:155
test "GFM pipe tables handle ragged rows, escapes, alignments and block interrupts" {
    let bare: str = to_html("a | b | c | d\n- | :- | -: | :-:\n1 | 2 | 3 | 4")
    assert(has(bare, "<th>a</th>"))
    assert(has(bare, "<th style=\"text-align: left\">b</th>"))
    assert(has(bare, "<th style=\"text-align: right\">c</th>"))
    assert(has(bare, "<th style=\"text-align: center\">d</th>"))
    let head_only: str = to_html("| only |\n|---|")
    assert(has(head_only, "<thead>"))
    assert(!has(head_only, "<tbody>"))
    let ragged: str = to_html("| a | b | c |\n|---|---|---|\n| 1 |\n| 1 | 2 | 3 | 4 | 5 |")
    assert(count(ragged, "<td>") == 6)
    assert(has(ragged, "<td>1</td>\n<td></td>\n<td></td>"))
    assert(!has(ragged, "<td>4</td>"))
    assert(!has(to_html("| a | b |\n|---|\n| 1 | 2 |"), "<table>"))
    assert(!has(to_html("| a |\n|:|\n| 1 |"), "<table>"))
    assert(has(to_html("| h |\n|---|\n| `x \\| y` |"), "<td><code>x | y</code></td>"))
    let bs: str = to_html("| a | b |\n|---|---|\n| x \\\\| y |")
    assert(has(bs, "<td>x \\</td>"))
    assert(has(bs, "<td>y</td>"))
    assert(has(to_html("| h |\n|---|\n| x \\\\\\| y |"), "<td>x \\| y</td>"))
    assert(has(to_html("\\| a | b \\|\n|---|---|\n\\| 1 | 2 \\|"), "<th>| a</th>"))
    assert(!has(to_html("x \\| y\n|---|"), "<table>"))
    assert(!has(to_html("    | a | b |\n    |---|---|"), "<table>"))
    let after_h: str = to_html("| a | b |\n|---|---|\n| 1 | 2 |\n# Head | two")
    assert(has(after_h, "</table>\n<h1 id=\"head-two\">Head | two</h1>"))
    let after_q: str = to_html("| a | b |\n|---|---|\n| 1 | 2 |\n> q | r")
    assert(has(after_q, "</table>\n<blockquote>"))
    let after_l: str = to_html("| a | b |\n|---|---|\n| 1 | 2 |\n- item | x")
    assert(has(after_l, "</table>\n<ul>"))
    let after_p: str = to_html("| a |\n|---|\n| 1 |\nx \\| y")
    assert(has(after_p, "</table>\n<p>x | y</p>"))
    let empty_cells: str = to_html("| | |\n|---|---|\n|||")
    assert(count(empty_cells, "<th></th>") == 2)
    assert(count(empty_cells, "<td></td>") == 2)
}

// block_tests.blood:202
test "CRLF and lone CR line endings match LF identically in HTML and ANSI" {
    let lf: str = "# Title\n\nline1  \nline2\\\nline3\n\n`code\nspan`\n\n```rs\na\nb\n```\n\nSetext\n======\n\n| k | v |\n|:--|--:|\n| x | 1 |\n\n> q1\n> q2\n\n- i1\n- i2\n"
    let crlf: str = "# Title\r\n\r\nline1  \r\nline2\\\r\nline3\r\n\r\n`code\r\nspan`\r\n\r\n```rs\r\na\r\nb\r\n```\r\n\r\nSetext\r\n======\r\n\r\n| k | v |\r\n|:--|--:|\r\n| x | 1 |\r\n\r\n> q1\r\n> q2\r\n\r\n- i1\r\n- i2\r\n"
    let cr: str = "# Title\r\rline1  \rline2\\\rline3\r\r`code\rspan`\r\r```rs\ra\rb\r```\r\rSetext\r======\r\r| k | v |\r|:--|--:|\r| x | 1 |\r\r> q1\r> q2\r\r- i1\r- i2\r"
    let html_lf: str = to_html(lf)
    assert(to_html(crlf) == html_lf)
    assert(to_html(cr) == html_lf)
    assert(!has(html_lf, "\r"))
    assert(has(html_lf, "line1<br>\nline2<br>\nline3"))
    assert(has(html_lf, "<code>code span</code>"))
    let ansi_lf: str = to_ansi(lf, 50)
    assert(to_ansi(crlf, 50) == ansi_lf)
    assert(to_ansi(cr, 50) == ansi_lf)
    assert(!has(ansi_lf, "\r"))
}

// block_tests.blood:218
test "GFM pipe tables preserve pipes inside backtick code spans and stay linear" {
    let basic: str = to_html("| `a|b` | c |\n|---|---|\n| 1 | 2 |")
    assert(basic == "<table>\n<thead>\n<tr>\n<th><code>a|b</code></th>\n<th>c</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>1</td>\n<td>2</td>\n</tr>\n</tbody>\n</table>\n")
    let dbl: str = to_html("| ``a | `b` | c`` | d |\n|---|---|\n| ``x|y`` | z |")
    assert(has(dbl, "<th><code>a | `b` | c</code></th>") && has(dbl, "<td><code>x|y</code></td>"))
    let one: str = to_html("| `a|b` |\n|---|\n| `x|y` |")
    assert(has(one, "<th><code>a|b</code></th>") && has(one, "<td><code>x|y</code></td>"))
    let bare: str = to_html("`a|b` | c\n---|---\n`x|y` | z")
    assert(has(bare, "<th><code>a|b</code></th>") && has(bare, "<td><code>x|y</code></td>"))
    let trail_bs: str = to_html("| `a\\` | b |\n|---|---|\n| 1 | 2 |")
    assert(has(trail_bs, "<th><code>a\\</code></th>") && has(trail_bs, "<th>b</th>"))
    let esc_tick: str = to_html("| \\`a|b\\` | c |\n|---|---|---|\n| 1 | 2 | 3 |")
    assert(count(esc_tick, "<th>") == 3)
    let unclosed: str = to_html("| `a | b |\n|---|---|\n| 1 | 2 |")
    assert(has(unclosed, "<th>`a</th>") && has(unclosed, "<th>b</th>"))
    assert(to_html("`a|b`\n---") == "<h2 id=\"ab\"><code>a|b</code></h2>\n")
    assert(has(to_html("| a |\n|---|\n| 1 |\n`x|y`"), "</table>\n<p><code>x|y</code></p>\n"))
    let adv: str = str.concat(str.repeat("| `a ", 4000), "\n|---|")
    assert(to_html(adv).len() > 20000)
}

// block_tests.blood:244
test "duplicate heading ids disambiguate with -1, -2 and skip existing ids" {
    assert(to_html("# Hello\n# Hello") == "<h1 id=\"hello\">Hello</h1>\n<h1 id=\"hello-1\">Hello</h1>\n")
    let three: str = to_html("# Hello\n## Hello\nHello\n===")
    assert(has(three, "<h1 id=\"hello\">Hello</h1>"))
    assert(has(three, "<h2 id=\"hello-1\">Hello</h2>"))
    assert(has(three, "<h1 id=\"hello-2\">Hello</h1>"))
    let col1: str = to_html("# Foo\n# Foo 1\n# Foo")
    assert(has(col1, "<h1 id=\"foo\">Foo</h1>"))
    assert(has(col1, "<h1 id=\"foo-1\">Foo 1</h1>"))
    assert(has(col1, "<h1 id=\"foo-2\">Foo</h1>"))
    let col2: str = to_html("# Foo\n# Foo\n# Foo 1")
    assert(has(col2, "<h1 id=\"foo\">Foo</h1>"))
    assert(has(col2, "<h1 id=\"foo-1\">Foo</h1>"))
    assert(has(col2, "<h1 id=\"foo-1-1\">Foo 1</h1>"))
    assert(to_html("# Hello") == "<h1 id=\"hello\">Hello</h1>\n")
    assert(to_html_with("# Hello\n# Hello", 1) == "<h1>Hello</h1>\n<h1>Hello</h1>\n")
}

// inline_tests.blood:3
test "backslash escapes punctuation but preserves letters, UTF-8 and trailing slash" {
    assert(to_html("\\!\\\"\\#\\$\\%\\&\\'\\(\\)\\*\\+\\,\\-\\.\\/") == "<p>!&quot;#$%&amp;&#39;()*+,-./</p>\n")
    assert(to_html("\\[\\]\\\\\\^\\_\\`\\{\\|\\}\\~") == "<p>[]\\^_`{|}~</p>\n")
    assert(to_html("\\a \\1 \\日") == "<p>\\a \\1 \\日</p>\n")
    assert(to_html("trail\\") == "<p>trail\\</p>\n")
    assert(to_html("\\\\*em*") == "<p>\\<em>em</em></p>\n")
    assert(to_html("a\\\\\nb") == "<p>a\\\nb</p>\n")
    assert(to_html("*a*  \nb") == "<p><em>a</em><br>\nb</p>\n")
    assert(to_html("a \nb") == "<p>a\nb</p>\n")
}

// inline_tests.blood:14
test "code spans follow CommonMark matching, space stripping and escaping" {
    assert(to_html("` `") == "<p><code> </code></p>\n")
    assert(to_html("`  `") == "<p><code>  </code></p>\n")
    assert(to_html("` \n `") == "<p><code>  </code></p>\n")
    assert(to_html("`\na\n`") == "<p><code>a</code></p>\n")
    assert(to_html("`foo\\`") == "<p><code>foo\\</code></p>\n")
    assert(to_html("```a `` b```") == "<p><code>a `` b</code></p>\n")
    assert(to_html("`unmatched") == "<p>`unmatched</p>\n")
    assert(to_html("``one`") == "<p>``one`</p>\n")
    assert(to_html("`*not em* [not](link)`") == "<p><code>*not em* [not](link)</code></p>\n")
    assert(to_html_with("`<b>x</b>`", 3) == "<p><code>&lt;b&gt;x&lt;/b&gt;</code></p>\n")
}

// inline_tests.blood:30
test "emphasis, strong and strikethrough flanking, nesting and UTF-8 rules" {
    assert(to_html("a*b*c") == "<p>a<em>b</em>c</p>\n")
    assert(to_html("a**b**c") == "<p>a<strong>b</strong>c</p>\n")
    assert(to_html("a_b_c a__b__c") == "<p>a_b_c a__b__c</p>\n")
    assert(to_html("(_ok_) *(ok)*") == "<p>(<em>ok</em>) <em>(ok)</em></p>\n")
    assert(to_html("a * b * c") == "<p>a * b * c</p>\n")
    assert(to_html("___both___") == "<p><em><strong>both</strong></em></p>\n")
    assert(to_html("*a **b** c*") == "<p><em>a <strong>b</strong> c</em></p>\n")
    assert(to_html("**a *b* c**") == "<p><strong>a <em>b</em> c</strong></p>\n")
    assert(to_html("~~*a* **b**~~") == "<p><del><em>a</em> <strong>b</strong></del></p>\n")
    assert(to_html("*a _b* c_") == "<p><em>a _b</em> c_</p>\n")
    assert(to_html("** __ ~~ ~~~~") == "<p>** __ ~~ ~~~~</p>\n")
    assert(to_html("*日本語*") == "<p><em>日本語</em></p>\n")
    assert(to_html("日本語*強調*日本語") == "<p>日本語<em>強調</em>日本語</p>\n")
    assert(to_html("日本語_通常_日本語") == "<p>日本語_通常_日本語</p>\n")
    assert(to_html("**🚀 launch**") == "<p><strong>🚀 launch</strong></p>\n")
}

// inline_tests.blood:51
test "links and images handle code spans in labels, escapes, titles and nested links" {
    assert(to_html("[click `]` here](https://e.test)") == "<p><a href=\"https://e.test\">click <code>]</code> here</a></p>\n")
    assert(to_html("[call `(` fn](/doc)") == "<p><a href=\"/doc\">call <code>(</code> fn</a></p>\n")
    assert(to_html("`[` not](https://e.test)") == "<p><code>[</code> not](https://e.test)</p>\n")
    assert(to_html("[x](https://e.test/a\\)b \"say \\\"hi\\\"\")") == "<p><a href=\"https://e.test/a)b\" title=\"say &quot;hi&quot;\">x</a></p>\n")
    assert(to_html("[x](/u 'single')") == "<p><a href=\"/u\" title=\"single\">x</a></p>\n")
    assert(to_html("[x](/u (paren))") == "<p><a href=\"/u\" title=\"paren\">x</a></p>\n")
    assert(to_html("![a \\*b\\*](/i.png \"t\")") == "<p><img src=\"/i.png\" alt=\"a *b*\" title=\"t\"></p>\n")
    assert(to_html("[w](/a(b(c))d)") == "<p><a href=\"/a(b(c))d\">w</a></p>\n")
    assert(to_html("[](https://e.test)") == "<p><a href=\"https://e.test\"></a></p>\n")
    assert(to_html("[empty]()") == "<p><a href=\"\">empty</a></p>\n")
    assert(to_html("[x](https://e.test\n\"t\")") == "<p><a href=\"https://e.test\" title=\"t\">x</a></p>\n")
    assert(to_html("[x](a\nb)") == "<p>[x](a\nb)</p>\n")
    assert(to_html("[x](<unclosed)") == "<p>[x](&lt;unclosed)</p>\n")
    let nested: str = to_html("[outer [inner](/b)](/a)")
    assert(count(nested, "<a ") == 1)
    assert(count(nested, "</a>") == 1)
    assert(nested == "<p>[outer <a href=\"/b\">inner</a>](/a)</p>\n")
    assert(to_html("[a [b [c](/c)](/b)](/a)") == "<p>[a [b <a href=\"/c\">c</a>](/b)](/a)</p>\n")
    assert(to_html("[a ![i [b](/b)](/i.png) c](/a)") == "<p><a href=\"/a\">a <img src=\"/i.png\" alt=\"i b\"> c</a></p>\n")
    let deep: str = str.concat(str.concat(str.repeat("[", 100), "x"), str.repeat("](/u)", 100))
    let hd: str = to_html(deep)
    assert(has(hd, "x"))
    assert(count(hd, "<a ") == 1)
}

// inline_tests.blood:103
test "autolinks validate host presence and reject whitespace, controls and angle brackets" {
    assert(to_html("<http://e.test>") == "<p><a href=\"http://e.test\">http://e.test</a></p>\n")
    assert(to_html("<HTTPS://E.TEST/p?a=1&b=2>") == "<p><a href=\"HTTPS://E.TEST/p?a=1&amp;b=2\">HTTPS://E.TEST/p?a=1&amp;b=2</a></p>\n")
    assert(to_html("<MAILTO:u@e.test>") == "<p><a href=\"MAILTO:u@e.test\">MAILTO:u@e.test</a></p>\n")
    assert(!has(to_html("<https://>"), "<a "))
    assert(!has(to_html("<http://>"), "<a "))
    assert(!has(to_html("<mailto:>"), "<a "))
    assert(!has(to_html("<https://e.test extra>"), "<a "))
    assert(!has(to_html("<https://e.test\nnext>"), "<a "))
    assert(!has(to_html("<https://e.test\x07bell>"), "<a "))
    assert(!has(to_html("<https://a<b>"), "<a "))
}

// inline_tests.blood:116
test "raw HTML comments and non-tag angle brackets respect unsafe_html" {
    assert(to_html("<!-- note -->") == "<p>&lt;!-- note --&gt;</p>\n")
    assert(to_html_with("<!-- note -->", 3) == "<!-- note -->\n")
    assert(to_html_with("<?pi?>", 3) == "<?pi?>\n")
    assert(to_html_with("1 < 2 and <3>", 3) == "<p>1 &lt; 2 and &lt;3&gt;</p>\n")
}

// inline_tests.blood:124
test "URL allowlist blocks embedded controls, escapes, entities and huge schemes" {
    assert(!autolink.safe_url("javascript:alert(1)"))
    assert(!autolink.safe_url("java\xffscript:alert(1)"))
    assert(!autolink.safe_url("java\x0bscript:alert(1)"))
    assert(!autolink.safe_url("java\x1fscript:alert(1)"))
    assert(!autolink.safe_url("  \t\r\n JAVASCRIPT:1"))
    assert(!autolink.safe_url("file:///etc/passwd"))
    assert(!autolink.safe_url("blob:https://e.test/id"))
    assert(!autolink.safe_url("ftp://e.test/f"))
    assert(!autolink.safe_url("data:image/svg+xml,<svg/>"))
    assert(!autolink.safe_url(":leading-colon"))
    assert(to_html("[x](javascript\\:alert(1))") == "<p>x</p>\n")
    assert(to_html("[x](javascript&#58;alert(1))") == "<p>x</p>\n")
    let huge_scheme: str = str.concat(str.repeat("a", 20000), ":payload")
    assert(!autolink.safe_url(huge_scheme))
    assert(autolink.safe_url(""))
    assert(autolink.safe_url("./a:b"))
    assert(autolink.safe_url("../a:b"))
    assert(autolink.safe_url("dir/a:b"))
    assert(autolink.safe_url("?q=a:b"))
    assert(autolink.safe_url("#sec:1"))
    assert(autolink.safe_url("//cdn.e.test/x"))
    assert(autolink.safe_url("http://e.test"))
    assert(autolink.safe_url("https://e.test"))
    assert(autolink.safe_url("mailto:a@b.c"))
}

// inline_tests.blood:211
test "Rule of 3 emphasis nesting follows CommonMark 6.2 and stays linear" {
    assert(to_html("*foo**bar**baz* **foo*bar*baz**") == "<p><em>foo<strong>bar</strong>baz</em> <strong>foo<em>bar</em>baz</strong></p>\n")
    assert(to_html("*foo**bar*") == "<p><em>foo**bar</em></p>\n")
    assert(to_html("**foo*bar**") == "<p><strong>foo*bar</strong></p>\n")
    assert(to_html("foo***bar***baz") == "<p>foo<em><strong>bar</strong></em>baz</p>\n")
    assert(to_html("foo**bar*baz*") == "<p>foo**bar<em>baz</em></p>\n")
    assert(to_html("*foo***bar**baz*") == "<p><em>foo</em><strong>bar</strong>baz*</p>\n")
    assert(to_html("a***b**c*") == "<p>a<em><strong>b</strong>c</em></p>\n")
    assert(to_html("5*6*78") == "<p>5<em>6</em>78</p>\n")
    assert(to_html("foo**bar**baz") == "<p>foo<strong>bar</strong>baz</p>\n")
    assert(to_html("(_a__b__c_)") == "<p>(<em>a__b__c</em>)</p>\n")
    let s1: str = str.repeat("*a**a", 4000)
    let s2: str = str.repeat("**a*a", 4000)
    assert(to_html(s1).len() > 20000)
    assert(to_html(s2).len() > 20000)
}

// inline_tests.blood:257
test "image alt strips nested inline syntax per CommonMark 6.4" {
    assert(to_html("![foo *bar*](/x.png)") == "<p><img src=\"/x.png\" alt=\"foo bar\"></p>\n")
    assert(to_html("![foo **bar** ~~baz~~](/x.png)") == "<p><img src=\"/x.png\" alt=\"foo bar baz\"></p>\n")
    assert(to_html("![foo `bar`](/x.png)") == "<p><img src=\"/x.png\" alt=\"foo bar\"></p>\n")
    assert(to_html("![` a ` and `b\nc`](/x.png)") == "<p><img src=\"/x.png\" alt=\"a and b c\"></p>\n")
    assert(to_html("![foo [bar](/u)](/x.png)") == "<p><img src=\"/x.png\" alt=\"foo bar\"></p>\n")
    assert(to_html("![foo ![bar](/y.png)](/x.png)") == "<p><img src=\"/x.png\" alt=\"foo bar\"></p>\n")
    assert(to_html("![a <b>c</b>](/x.png)") == "<p><img src=\"/x.png\" alt=\"a c\"></p>\n")
    assert(to_html("![a \\*b\\* and *c*](/x.png)") == "<p><img src=\"/x.png\" alt=\"a *b* and c\"></p>\n")
    assert(to_html("![a * b](/x.png)") == "<p><img src=\"/x.png\" alt=\"a * b\"></p>\n")
    assert(to_html("![a \"q\" & *b*](/x.png)") == "<p><img src=\"/x.png\" alt=\"a &quot;q&quot; &amp; b\"></p>\n")
    assert(to_html("![foo *bar*](javascript:alert(1))") == "<p>foo bar</p>\n")
}

// inline_tests.blood:271
test "character references decode per CommonMark 2.5 in text, attributes, alt and info strings" {
    assert(to_html("AT&amp;T &lt;3 &gt; 2 &quot;q&quot; &apos;a&apos;") == "<p>AT&amp;T &lt;3 &gt; 2 &quot;q&quot; &#39;a&#39;</p>\n")
    assert(to_html("&copy; &mdash; &ndash; &hellip; &nbsp;") == "<p>© — – … \xc2\xa0</p>\n")
    assert(to_html("&AElig; &frac34; &Dcaron; &HilbertSpace; &DifferentialD;") == "<p>Æ ¾ Ď ℋ ⅆ</p>\n")
    assert(to_html("&AMP; &amp;") == "<p>&amp; &amp;</p>\n")
    assert(to_html("&lt;script&gt;alert(1)&lt;/script&gt;") == "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n")
    assert(to_html("&nvlt;") == "<p>&lt;\xe2\x83\x92</p>\n")
    assert(to_html("&#35; &#1234; &#992;") == "<p># Ӓ Ϡ</p>\n")
    assert(to_html("&#X22; &#XD06; &#xcab;") == "<p>&quot; ആ ಫ</p>\n")
    assert(to_html("&#x1F600;") == "<p>😀</p>\n")
    assert(to_html("&#0; &#x0; &#x110000; &#xD800; &#xFFFFFF;") == "<p>\xef\xbf\xbd \xef\xbf\xbd \xef\xbf\xbd \xef\xbf\xbd \xef\xbf\xbd</p>\n")
    assert(to_html("&#x10FFFF;") == "<p>\xf4\x8f\xbf\xbf</p>\n")
    assert(to_html("&#; &#x; &#98765432; &#12345678; &#x1000000; &#abcdef0; &nope; &amp") == "<p>&amp;#; &amp;#x; &amp;#98765432; &amp;#12345678; &amp;#x1000000; &amp;#abcdef0; &amp;nope; &amp;amp</p>\n")
    assert(to_html("\\&amp;") == "<p>&amp;amp;</p>\n")
    assert(to_html("[x](/a&amp;b \"t&amp;t\")") == "<p><a href=\"/a&amp;b\" title=\"t&amp;t\">x</a></p>\n")
    assert(to_html("[x](/u \"&#34;\")") == "<p><a href=\"/u\" title=\"&quot;\">x</a></p>\n")
    assert(to_html("![a&amp;b](/i?a=1&amp;b=2)") == "<p><img src=\"/i?a=1&amp;b=2\" alt=\"a&amp;b\"></p>\n")
    assert(to_html("\x60\x60\x60c&amp;\nx\n\x60\x60\x60") == "<pre><code class=\"language-c&amp;\">x</code></pre>\n")
    assert(to_html("\x60a&amp;b\x60") == "<p><code>a&amp;amp;b</code></p>\n")
    assert(to_html("\x60\x60\x60\na&amp;b\n\x60\x60\x60") == "<pre><code>a&amp;amp;b</code></pre>\n")
    assert(to_html("[x](java&#115;cript:alert(1))") == "<p>x</p>\n")
    assert(to_html("[x](javascript&colon;alert(1))") == "<p>x</p>\n")
    let amps: str = str.repeat("&", 200000)
    assert(to_html(amps).len() > 200000)
}

// reference_tests.blood:9
test "Unicode reference labels fold before lookup, but escapes are literal" {
    let defs = "[SS]: /sharp\n[ΑΓΩ]: /φου\n[ffi]: /ligature\n[foo!]: /plain\n"
    let text = "[ẞ] [αγω] [ﬃ] [a][foo\\!]\n\n"
    assert(common("$text$defs") == "<p><a href=\"/sharp\">ẞ</a> <a href=\"/%CF%86%CE%BF%CF%85\">αγω</a> <a href=\"/ligature\">ﬃ</a> [a][foo!]</p>\n")
    assert(common("[Foo   BAR]: /url\n\n[b][foo\n  bar]") == "<p><a href=\"/url\">b</a></p>\n")
}

// reference_tests.blood:16
test "reference lookup gives an explicit second label precedence over shortcuts" {
    assert(common("[foo][bar][baz]\n\n[baz]: /1\n[foo]: /2") == "<p>[foo]<a href=\"/1\">bar</a></p>\n")
    assert(common("[*foo*][]\n\n[*foo*]: /1\n[*foo*]: /2") == "<p><a href=\"/1\"><em>foo</em></a></p>\n")
    assert(common("![a [b]][id]\n\n[id]: <i p> 'title'") == "<p><img src=\"i%20p\" alt=\"a [b]\" title=\"title\" /></p>\n")
    assert(common("[x][a\\]]\n\n[a\\]]: <>") == "<p><a href=\"\">x</a></p>\n")
}

// reference_tests.blood:23
test "definitions belong to leading paragraph lines, even inside containers" {
    assert(common("[a]\n\n> [a]: /first\n\n[a]: /second") == "<p><a href=\"/first\">a</a></p>\n<blockquote>\n</blockquote>\n")
    assert(common("x\n[a]: /url\n\n[a]") == "<p>x\n[a]: /url</p>\n<p>[a]</p>\n")
    assert(common("[a]: /url\n---\n[a]") == "<hr />\n<p><a href=\"/url\">a</a></p>\n")
    assert(common("[a]: /url\nname\n===\n[a]") == "<h1>name</h1>\n<p><a href=\"/url\">a</a></p>\n")
    assert(common("    [a]: /u\n\n[a]") == "<pre><code>[a]: /u\n</code></pre>\n<p>[a]</p>\n")
}

// reference_tests.blood:31
test "a title can continue a definition or fail on the following line" {
    assert(common("[foo]:\r\n <my url>\r\n 'part 1\r\npart 2'\r\n\r\n[foo]") == "<p><a href=\"my%20url\" title=\"part 1\npart 2\">foo</a></p>\n")
    assert(common("[a]: /u\n\"title\" junk\n[a]") == "<p>&quot;title&quot; junk\n<a href=\"/u\">a</a></p>\n")
    assert(common("[a]: /u \"title\" junk\n[a]") == "<p>[a]: /u &quot;title&quot; junk\n[a]</p>\n")
    assert(!has(common("[a]: /u 'title\n\nanother paragraph'\n\n[a]"), "<a "))
    assert(common("[a]: my_(u) \"ok &amp; yes\"\n\n[a]") == "<p><a href=\"my_(u)\" title=\"ok &amp; yes\">a</a></p>\n")
}

// reference_tests.blood:39
test "the 999 character limit counts source scalars, not UTF-8 bytes" {
    let limit = str.repeat("字", 999)
    assert(common("[ok][$limit]\n\n[$limit]: /u") == "<p><a href=\"/u\">ok</a></p>\n")
    assert(!has(common("[no][${limit}字]\n\n[${limit}字]: /u"), "<a "))
    assert(!has(common("[]\n\n[]: /u"), "<a "))
    assert(!has(common("[ \n ]\n\n[ \n ]: /u"), "<a "))
}

// reference_tests.blood:57
test "bracket scope isolates emphasis, image alt and raw tag attributes" {
    assert(common("*[foo*](/uri)") == "<p>*<a href=\"/uri\">foo*</a></p>\n")
    assert(common("[foo *bar] baz*") == "<p>[foo <em>bar] baz</em></p>\n")
    assert(common("[foo <bar attr=\"](baz)\">") == "<p>[foo <bar attr=\"](baz)\"></p>\n")
    assert(common("![foo\n**bar** <i>x</i>](/i)") == "<p><img src=\"/i\" alt=\"foo bar &lt;i&gt;x&lt;/i&gt;\" /></p>\n")
}

// reference_tests.blood:64
test "a mixed-script delimiter uses Unicode symbol and space classes" {
    assert(common("* a * *€*bravo.") == "<p>* a * *€*bravo.</p>\n")
    assert(common("「_字_」") == "<p>「<em>字</em>」</p>\n")
}

// reference_tests.blood:69
test "empty link titles are distinct from absent titles" {
    assert(common("[a](a '') [b](b)") == "<p><a href=\"a\" title=\"\">a</a> <a href=\"b\">b</a></p>\n")
    assert(common("![pic][x]\n\n[x]: /i ()") == "<p><img src=\"/i\" alt=\"pic\" title=\"\" /></p>\n")
    assert(common("[a ![x [b](v)](y)](z)") == "<p>[a <img src=\"y\" alt=\"x b\" />](z)</p>\n")
}

// reference_tests.blood:148
test "nested labels keep only the outer image target and preserve adjacent text" {
    assert(common("![![a](u)](v \"t\")") == "<p><img src=\"v\" alt=\"a\" title=\"t\" /></p>\n")
    assert(common("![![a](u) b](v)") == "<p><img src=\"v\" alt=\"a b\" /></p>\n")
    assert(common("[[a](u)](v)") == "<p>[<a href=\"u\">a</a>](v)</p>\n")
    assert(common("\\[x]([ref])\n\n[ref]: /late") == "<p>[x](<a href=\"/late\">ref</a>)</p>\n")
}

// reference_tests.blood:155
test "reference definitions reject form feed and multiple line endings after colon" {
    assert(common("[a]:\x0c/u\n\n[a]") == "<p>[a]:\x0c/u</p>\n<p>[a]</p>\n")
    assert(common("[a]:\n\x0c\n/u\n\n[a]") == "<p>[a]:\n\n/u</p>\n<p>[a]</p>\n")
    assert(common("[a]:\n\n/u\n\n[a]") == "<p>[a]:</p>\n<p>/u</p>\n<p>[a]</p>\n")
    assert(common("[a]: \t\n\t /u\n\n[a]") == "<p><a href=\"/u\">a</a></p>\n")
}

// gfm_tests.blood:9
test "CommonMark and GFM can read the same text with different extensions" {
    let src = "~~gone~~ www.example.org\n\n- [x] done"
    assert(common(src) == "<p>~~gone~~ www.example.org</p>\n<ul>\n<li>[x] done</li>\n</ul>\n")
    assert(github(src) == "<p><del>gone</del> <a href=\"http://www.example.org\">www.example.org</a></p>\n<ul>\n<li><input checked=\"\" disabled=\"\" type=\"checkbox\"> done</li>\n</ul>\n")
    assert(github("x <title>ok</title> <b>hi</b>") == "<p>x &lt;title>ok&lt;/title> <b>hi</b></p>\n")
    assert(github("<div>\n<script\x0c>alert(1)</script\x0c>\n") == "<div>\n&lt;script\x0c>alert(1)&lt;/script\x0c>\n")
    assert(github("<div>\n<SCRIPT\x0csrc=x></SCRIPT\x0c>\n") == "<div>\n&lt;SCRIPT\x0csrc=x>&lt;/SCRIPT\x0c>\n")
    assert(github("<div>\n<scriptx></scriptx>\n") == "<div>\n<scriptx></scriptx>\n")
    assert(common("<div>\n<script\x0c>alert(1)</script\x0c>\n") == "<div>\n<script\x0c>alert(1)</script\x0c>\n")
    assert(to_html_with("<div>\n<script\x0c>x</script\x0c>\n", 2) == "<p>&lt;div&gt;\n&lt;script\x0c&gt;x&lt;/script\x0c&gt;</p>\n")
    assert(github("<script\x0c>alert(1)</script\x0c>") == "<p>&lt;script\x0c&gt;alert(1)&lt;/script\x0c&gt;</p>\n")
}

// gfm_tests.blood:22
test "GFM autolinks exclude alphanumeric entity-like suffixes only" {
    assert(github("www.example.org/x&sup2;") == "<p><a href=\"http://www.example.org/x\">www.example.org/x</a>²</p>\n")
    assert(github("https://example.org/x&sup2;") == "<p><a href=\"https://example.org/x\">https://example.org/x</a>²</p>\n")
    assert(github("www.example.org/a&123;") == "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;123;</p>\n")
    assert(github("www.example.org/a&A1;.") == "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;A1;.</p>\n")
    assert(github("www.example.org/a&;") == "<p><a href=\"http://www.example.org/a&amp;;\">www.example.org/a&amp;;</a></p>\n")
    assert(github("www.example.org/a&1_2;") == "<p><a href=\"http://www.example.org/a&amp;1_2;\">www.example.org/a&amp;1_2;</a></p>\n")
    assert(github("www.example.org/a&#123;") == "<p><a href=\"http://www.example.org/a&amp;#123;\">www.example.org/a&amp;#123;</a></p>\n")
    assert(github("www.example.org/?a=1&b=2;") == "<p><a href=\"http://www.example.org/?a=1&amp;b=2;\">www.example.org/?a=1&amp;b=2;</a></p>\n")
    assert(github("www.example.org;") == "<p><a href=\"http://www.example.org;\">www.example.org;</a></p>\n")
    assert(github("www.example.org/x&frac12;") == "<p><a href=\"http://www.example.org/x\">www.example.org/x</a>½</p>\n")
    assert(github("www.example.org/a&AMP;") == "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;</p>\n")
}

// gfm_tests.blood:36
test "GFM links trim punctuation, not balanced parentheses, and skip markup" {
    assert(github("(www.example.org/a(b)).") == "<p>(<a href=\"http://www.example.org/a(b)\">www.example.org/a(b)</a>).</p>\n")
    assert(github("www.example.org/a&name;") == "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;name;</p>\n")
    assert(github("`www.example.org` [x](https://example.org)") == "<p><code>www.example.org</code> <a href=\"https://example.org\">x</a></p>\n")
    assert(github("a.b-c_d@a.b.") == "<p><a href=\"mailto:a.b-c_d@a.b\">a.b-c_d@a.b</a>.</p>\n")
    assert(github("xmpp:scyther@pokemon.com/message.") == "<p><a href=\"xmpp:scyther@pokemon.com/message\">xmpp:scyther@pokemon.com/message</a>.</p>\n")
    assert(github("xmpp:a@b.c/a.b") == "<p><a href=\"xmpp:a@b.c/a.b\">xmpp:a@b.c/a.b</a></p>\n")
    assert(!has(github("xwww.example.org www.bad_name.org a.b@a.b- http://"), "<a "))
    assert(!has(common("<a@b.> <a@-b> <a@b->"), "<a "))
    assert(github("ftp://foo.bar") == "<p><a href=\"ftp://foo.bar\">ftp://foo.bar</a></p>\n")
}

// gfm_tests.blood:48
test "GFM tables accept a single-cell body line until another block starts" {
    let h = github("| a | b |\n| :- | -: |\nbar\n> baz")
    assert(has(h, "<th align=\"left\">a</th>\n<th align=\"right\">b</th>"))
    assert(has(h, "<td align=\"left\">bar</td>\n<td align=\"right\"></td>"))
    assert(has(h, "</table>\n<blockquote>\n<p>baz</p>"))
    assert(!has(common("a | b\n- | -\n1 | 2"), "<table>"))
}

// gfm_tests.blood:56
test "a bare URL probe inside adjacent link destinations never scans the remaining path" {
    let doc = str.repeat("[x](https://a.b)", 12000)
    assert(count(github(doc), "<a href=\"https://a.b\">x</a>") == 12000)
}

// gfm_tests.blood:61
test "GFM auto-links respect bracket scope, matched markers and email protocols" {
    assert(github("[see www.a.b](url)") == "<p><a href=\"url\">see www.a.b</a></p>\n")
    assert(github("~a~ ~~b~~ ~~~c~~~") == "<p><del>a</del> <del>b</del> ~~~c~~~</p>\n")
    assert(github("_www.foo.bar_") == "<p><em><a href=\"http://www.foo.bar\">www.foo.bar</a></em></p>\n")
    assert(github("mailto:abc@a.b.") == "<p><a href=\"mailto:abc@a.b\">mailto:abc@a.b</a>.</p>\n")
    assert(github("xmpp:a@b.c/message") == "<p><a href=\"xmpp:a@b.c/message\">xmpp:a@b.c/message</a></p>\n")
    assert(github("xmpp:a@b.c/chat@d.e/next") == "<p><a href=\"xmpp:a@b.c/chat@d.e\">xmpp:a@b.c/chat@d.e</a>/next</p>\n")
    assert(!has(to_html_with("xmpp:a@b.c/message", 2), "href="))
}

// gfm_tests.blood:71
test "the last line of prose can become the header; failed splits leave it intact" {
    let prose = "first\nsecond\na | b\n"
    let html = github("${prose}--- | ---\nx | y")
    assert(has(html, "<p>first\nsecond</p>\n<table>\n<thead>\n<tr>\n<th>a</th>\n<th>b</th>"))
    assert(github("${prose}--- | nope") == "<p>first\nsecond\na | b\n--- | nope</p>\n")
}

// gfm_tests.blood:78
test "GFM suppresses only directly nested strong tags" {
    assert(common("****x****") == "<p><strong><strong>x</strong></strong></p>\n")
    assert(github("**a **b** c**") == "<p><strong>a b c</strong></p>\n")
    assert(github("****x****") == "<p><strong>x</strong></p>\n")
    assert(github("**a [**b**](u) c**") == "<p><strong>a <a href=\"u\"><strong>b</strong></a> c</strong></p>\n")
}

// gfm_tests.blood:85
test "a www host can start at the end of either SIMD lane" {
    let short = str.repeat("x", 14)
    let long = str.repeat("x", 62)
    let link = "<a href=\"http://www.a.b\">www.a.b</a>"
    assert(github("$short www.a.b") == "<p>$short $link</p>\n")
    assert(github("$long www.a.b") == "<p>$long $link</p>\n")
}

// raw_tests.blood:3
test "raw block starts pick the end condition of each 4.6 type" {
    assert(raw.block_start("<pre>", false) == 1)
    assert(raw.block_start("<ScRiPt src=x>", false) == 1)
    assert(raw.block_start("<textarea\trows=2>", false) == 1)
    assert(raw.block_start("<style", false) == 1)
    assert(raw.block_start("<pre/>", false) == 0)
    assert(common("</pre>\n# raw\n\nend") == "</pre>\n# raw\n<p>end</p>\n")
    assert(raw.block_start("<!-- note", false) == 2)
    assert(raw.block_start("<?php echo", false) == 3)
    assert(raw.block_start("<!DOCTYPE html>", false) == 4)
    assert(raw.block_start("<![CDATA[x", false) == 5)
    assert(raw.block_start("<DIV CLASS=\"foo\">", false) == 6)
    assert(raw.block_start("<xmp>", false) == 6)
    assert(raw.block_start("<style\n type=\"text/css\">", false) == 1)
}

// raw_tests.blood:19
test "type 6 names need a delimiter and type 7 fills the line" {
    assert(raw.block_start("<div>", false) == 6)
    assert(raw.block_start("<div", false) == 6)
    assert(raw.block_start("<div/>", false) == 6)
    assert(raw.block_start("</table >", false) == 6)
    assert(raw.block_start("<divide>", false) == 6)
    assert(raw.block_start("<div>", true) == 6)
    assert(raw.block_start("<divide>", true) == 0)
    assert(raw.block_start("<x a=1 b='2'>", false) == 6)
    assert(raw.block_start("<x>text", false) == 0)
    assert(raw.block_start("<x", false) == 0)
    assert(raw.block_start("<a:b>", false) == 0)
    assert(raw.block_start("<33>", false) == 0)
    assert(raw.block_start("<x>\nfoo", false) == 6)
}

// raw_tests.blood:35
test "an html block closes on the first line that meets its end condition" {
    assert(raw.closes("a </ScRiPt> b",1))
    assert(raw.closes("</pre>",1))
    assert(!raw.closes("</pre",1))
    assert(!raw.closes("<pre>",1))
    assert(raw.closes("x --> y",2))
    assert(raw.closes("<!---->",2))
    assert(!raw.closes("--",2))
    assert(raw.closes("?>",3))
    assert(!raw.closes("? no\n?>",3))
    assert(raw.closes("<!DOCTYPE html>",4))
    assert(!raw.closes("no close",4))
    assert(raw.closes("x ]]> y",5))
    assert(!raw.closes("]]",5))
    assert(!raw.closes("anything",6))
    assert(!raw.closes("no close\n-->",2))
}

// raw_tests.blood:58
test "inline raw html tags reach the > that ends them" {
    assert(tag_end("<a>") == 3)
    assert(tag_end("<a b=\"c\">") == 9)
    assert(tag_end("<a b='c' />") == 11)
    assert(tag_end("<a b=c>") == 7)
    assert(tag_end("<a b = c>") == 9)
    assert(tag_end("<a/>") == 4)
    assert(tag_end("</a >") == 5)
    assert(tag_end("<a\nb=\"c\">") == 9)
    assert(tag_end("<a b=\"c\"d>") == -1)
    assert(tag_end("<a b=>") == -1)
    assert(tag_end("<a:b>") == -1)
    assert(tag_end("<33>") == -1)
    assert(tag_end("<__>") == -1)
    assert(tag_end("<a h*#ref=\"hi\">") == -1)
    assert(tag_end("<a href=\"hi'>") == -1)
    assert(tag_end("<https://x>") == -1)
    assert(tag_end("<a href='bar'title=title>") == -1)
    assert(tag_end("</a href=\"foo\">") == -1)
    assert(tag_end("<a href=\"\\\"\">") == -1)
    assert(tag_end("<a  /><b2") == 6)
    assert(tag_end("<a foo=\"bar\" bam = 'baz <em>\"</em>'>") == 36)
}

// raw_tests.blood:82
test "inline comments, instructions, declarations and cdata match 6.6" {
    assert(tag_end("<!-- hi -->") == 11)
    assert(tag_end("<!---->") == 7)
    assert(tag_end("<!-->") == 5)
    assert(tag_end("<!--->") == 6)
    assert(tag_end("<!-- x") == -1)
    assert(tag_end("<?php ?>") == 8)
    assert(tag_end("<?>") == -1)
    assert(tag_end("<!DOCTYPE html>") == 15)
    assert(tag_end("<![CDATA[x]]>") == 13)
    assert(tag_end("<![CDATA[x") == -1)
    assert(tag_end("text") == -1)
}

// raw_tests.blood:96
test "a malformed opener costs one pass and the cache keeps later matches" {
    assert(raw.inline_end("<!--a<!--b<!--c", 0) == -1)
    assert(raw.inline_end("<!--a<!--b<!--c", 5) == -1)
    assert(raw.inline_end("<!--a<!--b-->c", 0) == 13)
}

// raw_tests.blood:104
test "gfm tagfilter blocks the nine nested-html elements" {
    assert(gfm_disallowed_tag("<title>x"))
    assert(gfm_disallowed_tag("</TITLE >"))
    assert(gfm_disallowed_tag("<xmp/>"))
    assert(gfm_disallowed_tag("<script"))
    assert(gfm_disallowed_tag("<plaintext"))
    assert(gfm_disallowed_tag("<noembed"))
    assert(!gfm_disallowed_tag("<stylesheet>"))
    assert(!gfm_disallowed_tag("<titlebar>"))
    assert(gfm_disallowed_tag("<script\x0c>alert(1)"))
    assert(gfm_disallowed_tag("</script\x0c>"))
    assert(gfm_disallowed_tag("<iframe\x0c>"))
    assert(gfm_disallowed_tag("<style\x0c>"))
    assert(gfm_disallowed_tag("<textarea\x0c>"))
    assert(!gfm_disallowed_tag("<scriptx>"))
    assert(!gfm_disallowed_tag("<script\x0b>"))
    assert(!gfm_disallowed_tag("<div>"))
    assert(!gfm_disallowed_tag("text"))
    assert(raw.block_start("<script\x0c>", false) == 0)
}

// raw_tests.blood:125
test "type-7 html block start stays on the first line" {
    assert(raw.block_start("<x\nfoo>\n# raw\n", false) == 0)
    assert(raw.block_start("<x\rfoo>", false) == 0)
    assert(raw.block_start("<x a=\"1\n2\">\n", false) == 0)
    assert(raw.block_start("</x\n>\n", false) == 0)
    assert(raw.block_start("<x>  \r\nfoo", false) == 6)
    assert(raw.block_start("<x>text\n", false) == 0)
    assert(to_html_with("<x\nfoo>\n# raw\n", 4) == "<p><x\nfoo></p>\n<h1>raw</h1>\n")
}

// render_ansi_tests.blood:22
test "ANSI default width, headings, nested emphasis, links and images" {
    let long = str.repeat("alpha ", 20)
    let w0 = to_ansi(long, 0)
    assert(w0 == to_ansi(long, 80))
    assert(w0 != to_ansi(long, 40))
    assert(has(w0,"\nalpha"))
    assert(render_ansi.width(str.trim(to_ansi("---",0))) == 60)
    let h1: str = to_ansi("# One", 40)
    let h2: str = to_ansi("## Two", 40)
    let h3: str = to_ansi("### Three", 40)
    assert(has(h1, "\x1b[1m\x1b[4mOne\x1b[0m"))
    assert(has(h2, "\x1b[1m\x1b[4mTwo\x1b[0m"))
    assert(has(h3, "\x1b[1mThree\x1b[0m"))
    assert(!has(h3, "\x1b[4m"))
    let em: str = to_ansi("*a **b** ~~c~~*", 80)
    assert(has(em, "\x1b[3ma \x1b[1mb\x1b[22m \x1b[9mc\x1b[29m\x1b[23m"))
    assert(has(to_ansi("[go](https://e.test)", 80), "\x1b[4mgo\x1b[24m \x1b[2mhttps://e.test\x1b[22m"))
    assert(to_ansi("[top](#top)", 80) == "\x1b[4mtop\x1b[24m\n")
    assert(to_ansi("<https://e.test>", 80) == "\x1b[4mhttps://e.test\x1b[24m\n")
    assert(to_ansi("[x](<\x07\x1b>)", 80) == "\x1b[4mx\x1b[24m\n")
    assert(to_ansi("![logo](/logo.png)", 80) == "\x1b[2m[image: logo]\x1b[22m\n")
    assert(render_ansi.width(to_ansi("---", 100)) == 60)
    assert(render_ansi.width(to_ansi("---", 10)) == 10)
}

// render_ansi_tests.blood:74
test "ANSI strips complete control strings before parsing Markdown and preserves its own styles" {
    let strings = "\x1bP**dcs**\x07tail\x1b\\\x1bX[sos](url)\x1b\\\x1b^pm\x1b\\\x1b_apc\x1b\\"
    assert(to_ansi("日"+strings+"☃ **bold**", 80) == "日☃ \x1b[1mbold\x1b[22m\n")
    assert(to_ansi("a\x1b]8;;url\x07link\x1b]8;;\x1b\\b", 80) == "alinkb\n")
    assert(to_ansi("a\x1bc\x1b(0b\x1b☃\x1b[31m!", 80) == "ab☃!\n")
    assert(to_ansi("a\x1bPpayload\nstill hidden\x1b\\b", 80) == "a\nb\n")
    assert(to_ansi("a\x1bPtail", 80) == "a\n")
    assert(to_ansi("a\x1b_tail\x1b", 80) == "a\n")
    assert(to_ansi("a\x1b", 80) == "a\n")
    assert(render_ansi.width("a"+strings+"b") == 2)
    assert(render_ansi.fit("a"+strings+"bc", 2) == "a"+strings+"b\x1b[0m")
}

// render_ansi_tests.blood:87
test "ANSI interrupted escapes cannot consume fenced text on the second pass" {
    let doc = "```\na\x1b[\x1b[31m12345\nb\x1b(\x1b[0mXYZ\n```"
    assert(to_ansi(doc, 80) == to_ansi("```\na12345\nbXYZ\n```", 80))
}

// render_ansi_tests.blood:92
test "ANSI recognizes UTF-8 C1 strings without consuming ordinary continuation bytes" {
    let controls = "\xc2\x90dcs\xc2\x9c\xc2\x98sos\xc2\x9c\xc2\x9epm\xc2\x9c\xc2\x9fapc\xc2\x9c\xc2\x9b2J\xc2\x9dosc\xc2\x9c"
    let text = "Д"+controls+"界\xc2\xa0🚀"
    assert(to_ansi(text, 80) == "Д界\xc2\xa0🚀\n")
    assert(render_ansi.clean(text) == "Д界\xc2\xa0🚀")
    assert(render_ansi.width(text) == render_ansi.width("Д界\xc2\xa0🚀"))
}

// render_ansi_tests.blood:100
test "ANSI Unicode display width covers CJK, fullwidth, emoji, ZWJ, flags and combining marks" {
    assert(render_ansi.width("abc") == 3)
    assert(render_ansi.width("日本語") == 6)
    assert(render_ansi.width("ＡＢ") == 4)
    assert(render_ansi.width("🚀") == 2)
    assert(render_ansi.width("👨‍👩‍👧‍👦") == 2)
    assert(render_ansi.width("🇺🇸") == 2)
    assert(render_ansi.width("e\xcc\x81") == 1)
    assert(render_ansi.width("\x1b[1m日本語\x1b[0m") == 6)
    let styled: str = "\x1b[1mhello world again\x1b[22m"
    let wrapped: str = render_ansi.wrap(styled, 11)
    assert(wrapped == "\x1b[1mhello world\nagain\x1b[22m")
}

// render_ansi_tests.blood:128
test "ANSI lists render empty items on separate lines, numbers and checkboxes" {
    let empty_items: str = to_ansi("-\n- b", 40)
    assert(count(empty_items, "\n") == 2)
    assert(has(empty_items, "• \x1b[22m\n"))
    let ordered: str = to_ansi("3. first\n4. second", 40)
    assert(has(ordered, "3.\x1b[22m first\n"))
    assert(has(ordered, "4.\x1b[22m second\n"))
    let tasks: str = to_ansi("- [ ] todo\n- [x] done", 40)
    assert(has(tasks, "[ ] todo\n"))
    assert(has(tasks, "[x] done\n"))
}

// render_ansi_tests.blood:213
test "ANSI reflects Rule of 3 emphasis, backtick pipe tables and plain image alt" {
    let em: str = to_ansi("*foo**bar**baz* **foo*bar*baz**", 80)
    assert(em == "\x1b[3mfoo\x1b[1mbar\x1b[22mbaz\x1b[23m \x1b[1mfoo\x1b[3mbar\x1b[23mbaz\x1b[22m\n")
    let tbl: str = to_ansi("| `a|b` | c |\n|---|---|\n| 1 | 2 |", 40)
    assert(has(tbl, "a|b") && has(tbl, "─┼─") && has(tbl, "1   │ 2"))
    assert(to_ansi("![foo *bar* `baz`](/x.png)", 80) == "\x1b[2m[image: foo bar baz]\x1b[22m\n")
}

// render_ansi_tests.blood:221
test "ANSI suppresses unsafe link schemes, strips bidi overrides and folds tabs in table cells" {
    assert(to_ansi("[click](javascript:alert(1))", 80) == "click\n")
    assert(to_ansi("[x](<\x7fjavascript:alert(1)>)", 80) == "x\n")
    assert(to_ansi("[d](data:text/html,hi)", 80) == "d\n")
    let bidi: str = to_ansi("hi \xe2\x80\xaeevil\xe2\x80\xac\xe2\x81\xa6iso\xe2\x81\xa9\xd8\x9c\xe2\x80\x8f ok", 80)
    assert(bidi == "hi eviliso ok\n")
    let tab_tbl: str = to_ansi("| a\tb |\n|---|\n| c |", 40)
    assert(!has(tab_tbl, "\t"))
    let tlines = str.lines(tab_tbl)
    assert(tlines.len() == 3 && render_ansi.width(tlines.get(0)) == 3 && render_ansi.width(tlines.get(1)) == 3 && render_ansi.width(tlines.get(2)) == 3)
}

// render_ansi_tests.blood:233
test "ANSI strips U+2028/U+2029 line separators and leaves neighboring UTF-8 untouched" {
    assert(render_ansi.clean("a\xe2\x80\xa8b\xe2\x80\xa9c") == "abc")
    assert(render_ansi.clean("\xe2\x80\xa8\xe2\x80\xa9") == "")
    assert(render_ansi.clean("\xe2\x80\xa8mid\xe2\x80\xa9") == "mid")
    assert(to_ansi("a\xe2\x80\xa8b\xe2\x80\xa9c", 80) == "abc\n")
    assert(to_ansi("# H\xe2\x80\xa81", 80) == "\x1b[1m\x1b[4mH1\x1b[0m\n")
    assert(to_ansi("`c\xe2\x80\xa9d`", 80) == "\x1b[36mcd\x1b[39m\n")
    assert(to_ansi("```\ne\xe2\x80\xa8f\n```", 80) == to_ansi("```\nef\n```", 80))
    assert(to_ansi("[a\xe2\x80\xa8b](<https://e.test/x\xe2\x80\xa9y>)", 80) == to_ansi("[ab](<https://e.test/xy>)", 80))
    assert(to_ansi("| a\xe2\x80\xa8b |\n|---|\n| c\xe2\x80\xa9d |", 40) == to_ansi("| ab |\n|---|\n| cd |", 40))
}

// render_ansi_tests.blood:289
test "deeply nested ANSI blockquotes and lists stream with bounded output and merged dim bars" {
    let deep_q: str = str.concat(str.repeat("> ", 10000), "x")
    let aq: str = to_ansi(deep_q, 80)
    assert(str.len(aq) < str.len(deep_q) * 12u64)
    assert(has(aq, "x"))
    let nq: str = to_ansi("> > hi", 40)
    assert(nq == "\x1b[2m│ │ \x1b[22mhi\n")
    let q_in_l: str = to_ansi("- > q1\n\n  > q2\n", 40)
    assert(has(q_in_l, "• ") && count(q_in_l, "│") == 2 && has(q_in_l, "q1") && has(q_in_l, "q2"))
    let empty_q_in_l: str = to_ansi("- >\n\n  after\n", 40)
    assert(has(empty_q_in_l, "• ") && !has(empty_q_in_l, "│") && has(empty_q_in_l, "after"))
    let t_in_q: str = to_ansi("> | a | b |\n> |---|---|\n> | 1 | 2 |\n", 40)
    assert(count(t_in_q, "│") == 5)
    let deep_l: str = str.concat(str.repeat("- ", 10000), "x")
    let al: str = to_ansi(deep_l, 66)
    assert(str.len(al) < str.len(deep_l) * 8u64 && has(al, "x"))
}

// render_ansi_tests.blood:311
test "ANSI keeps leading and interior hard breaks and lead prefixes in lists and quotes" {
    assert(to_ansi("- \\\n  foo", 40) == "\x1b[2m• \x1b[22m\n  foo\n")
    assert(to_ansi("- \\\n  foo\n- bar", 40) == "\x1b[2m• \x1b[22m\n  foo\n\x1b[2m• \x1b[22mbar\n")
    assert(to_ansi("1. \\\n   foo", 40) == "\x1b[2m1.\x1b[22m \n   foo\n")
    assert(to_ansi("- [x] \\\n  foo", 40) == "\x1b[2m• \x1b[22m[x] \n      foo\n")
    assert(to_ansi("- \\\n  \\\n  foo", 40) == "\x1b[2m• \x1b[22m\n\n  foo\n")
    assert(to_ansi("- a\\\n  \\\n  b", 40) == "\x1b[2m• \x1b[22ma\n\n  b\n")
    assert(to_ansi("> \\\n> foo", 40) == "\n\x1b[2m│ \x1b[22mfoo\n")
    assert(to_ansi("foo\n\n> \\\n> bar\n", 40) == "foo\n\n\n\x1b[2m│ \x1b[22mbar\n")
    assert(to_ansi("[x]\n\n> \\\n> bar\n", 40) == "[x]\n\n\n\x1b[2m│ \x1b[22mbar\n")
    assert(to_ansi("- &#32;hello", 5) == "\x1b[2m• \x1b[22m hello\n")
    assert(to_ansi("- a\n\n  b", 40) == "\x1b[2m• \x1b[22ma\n  b\n")
    assert(to_ansi("- a\n\n  \\\n  b", 40) == "\x1b[2m• \x1b[22ma\n\n  b\n")
    assert(to_ansi("> foo\n>\n> bar", 40) == "\x1b[2m│ \x1b[22mfoo\n\n\x1b[2m│ \x1b[22mbar\n")
    assert(to_ansi("- > \\\n  > foo", 40) == "\x1b[2m• \x1b[22m\x1b[2m│ \x1b[22m\n  \x1b[2m│ \x1b[22mfoo\n")
    assert(to_ansi("> - \\\n>   foo", 40) == "\x1b[2m│ \x1b[22m\x1b[2m• \x1b[22m\n\x1b[2m│ \x1b[22m  foo\n")
    assert(to_ansi("- \xe2\x80\xa8", 40) == "\x1b[2m• \x1b[22m\n")
    assert(to_ansi("* a\n\x01", 40) == "\x1b[2m• \x1b[22ma\n")
    assert(to_ansi("- \xe2\x80\xa8\n\n  after", 40) == "\x1b[2m• \x1b[22mafter\n")
    assert(to_ansi("> \xe2\x80\xa8\n", 40) == "\n")
}
