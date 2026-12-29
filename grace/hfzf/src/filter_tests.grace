// Translated by translate_tests.py. Visible NUL and ESC stand for binary bytes.
use bfzf
use fuzzy_query
use std.str
fn data(s: str) -> Bytes {
    let parts = str.split(str.replace_all(s,"␛",str.from_byte(27)),"␀")
    var b = Bytes.new()
    for i in 0..parts.len() {
        if i > 0 { b.push(0) }
        b.push_str(parts.get(i))
    }
    b
}
fn matches_case(input: str, args: str, expected: str) -> bool {
    let words = str.split(args,"␟")
    var values = StrVec.new()
    var o: Vec[i64] = Vec.new()
    if bfzf.parse_raw_args_from(words,values,o) != 0 { return false }
    let q = fuzzy_query.parse_query_groups(values.get(0),(o[4]&1)!=0,o[0])
    var out = Bytes.new()
    let result = bfzf.filter_text(data(input),q,o[1],(o[4]&2)!=0,(o[4]&4)!=0,(o[4]&8)!=0,o[2],o[3],out)
    let want = data(expected)
    out.len() == want.len() && out.slice_eq(0,out.len(),want,0)
}
test "a multi-term query highlights every positive term in order and merges overlaps" {
    assert(matches_case("blood test","hfzf␟--highlight␟blood test","␛[1;32mblood␛[0m ␛[1;32mtest␛[0m\n"))
    assert(matches_case("foo bar","hfzf␟--highlight␟bar foo","␛[1;32mfoo␛[0m ␛[1;32mbar␛[0m\n"))
    assert(matches_case("abcd","hfzf␟--highlight␟'abc 'bcd","␛[1;32mabcd␛[0m\n"))
    assert(matches_case("blood line","hfzf␟--highlight␟!skip blood","␛[1;32mblood␛[0m line\n"))
    assert(matches_case("blood","hfzf␟--highlight␟!skip","blood\n"))
}
test "anchored suffix, prefix and whole highlights paint their own anchor" {
    assert(matches_case("foo/bar/foo","hfzf␟--highlight␟foo$","foo/bar/␛[1;32mfoo␛[0m\n"))
    assert(matches_case("foo/foo/foo","hfzf␟--highlight␟^foo foo$","␛[1;32mfoo␛[0m/foo/␛[1;32mfoo␛[0m\n"))
    assert(matches_case("exact","hfzf␟--highlight␟^exact$","␛[1;32mexact␛[0m\n"))
    assert(matches_case("café/café","hfzf␟--highlight␟é$","café/caf␛[1;32mé␛[0m\n"))
}
test "--no-sort preserves input order with and without --score and stops at --limit" {
    assert(matches_case("x_a_y_b_z\nab\nfoo\na/b\r\n","hfzf␟--no-sort␟--filter=ab","x_a_y_b_z\nab\na/b\r\n"))
    assert(matches_case("x_a_y_b_z\nab\nfoo\na/b\r\n","hfzf␟--no-sort␟--filter␟ab␟--limit␟2","x_a_y_b_z\nab\n"))
    assert(matches_case("x_a_y_b_z\nab\nfoo\na/b\r\n","hfzf␟--no-sort␟--filter=","x_a_y_b_z\nab\nfoo\na/b\r\n"))
    assert(matches_case("a1\na2\n","hfzf␟--limit␟0␟a",""))
    assert(matches_case("a1\na2\n","hfzf␟--limit=0␟--no-sort␟a",""))
    assert(matches_case("a1\na2\n","hfzf␟--limit␟0␟-f␟",""))
}
test "--exact makes plain terms substrings and a quoted term flips one back to fuzzy" {
    assert(matches_case("foo\nf_o_o\nbar\n","hfzf␟--no-sort␟--exact␟-f␟foo","foo\n"))
    assert(matches_case("foo\nf_o_o\nbar\n","hfzf␟--no-sort␟--exact␟-f␟'foo","foo\nf_o_o\n"))
    assert(matches_case("foo\nf_o_o\nbar\n","hfzf␟--no-sort␟-f␟'foo","foo\n"))
    assert(matches_case("foo\nf_o_o\nbar\n","hfzf␟--no-sort␟--exact␟-f␟^foo$","foo\n"))
    assert(matches_case("foo\nf_o_o\nbar\n","hfzf␟--no-sort␟--exact␟-f␟!bar","foo\nf_o_o\n"))
}
test "!term is inverse-exact, so f_o_o survives and only the literal foo drops" {
    assert(matches_case("f_o_o\nfoo\nbar\n","hfzf␟--no-sort␟-f␟!foo","f_o_o\nbar\n"))
    assert(matches_case("f_o_o\nfoo\nbar\n","hfzf␟--no-sort␟-f␟!'foo","bar\n"))
}
test "blank candidate lines and empty NUL records are kept like fzf" {
    assert(matches_case("a\n\nb\n","hfzf␟-f␟","a\n\nb\n"))
    assert(matches_case("a\n\nb\n","hfzf␟--no-sort␟-f␟!zzz","a\n\nb\n"))
    assert(matches_case("a␀␀b␀","hfzf␟--read0␟-f␟","a\n\nb\n"))
    assert(matches_case("a␀␀b␀","hfzf␟--read0␟--print0␟-f␟","a␀␀b␀"))
    assert(matches_case("␀a␀","hfzf␟--read0␟-f␟","\na\n"))
    assert(matches_case("\n","hfzf␟-f␟","\n"))
    assert(matches_case("a\n\n","hfzf␟-f␟","a\n\n"))
    assert(matches_case("","hfzf␟-f␟",""))
}
test "--ignore-case is a real flag, not a usage error, and the last case spelling wins" {
    assert(matches_case("a\nA\n","hfzf␟--no-sort␟-f␟A","A\n"))
    assert(matches_case("a\nA\n","hfzf␟--no-sort␟--ignore-case␟-f␟A","a\nA\n"))
}
test "empty and whitespace-only queries preserve original input order" {
    assert(matches_case("very_long_first\na\nmedium_third\nbb\n","hfzf␟-f␟","very_long_first\na\nmedium_third\nbb\n"))
    assert(matches_case("very_long_first\na\nmedium_third\nbb\n","hfzf␟-f␟   \t  ","very_long_first\na\nmedium_third\nbb\n"))
    assert(matches_case("very_long_first\na\nmedium_third\nbb\n","hfzf␟-f␟␟--limit␟2","very_long_first\na\n"))
    assert(matches_case("very_long_first\na\nmedium_third\nbb\n","hfzf␟--score␟-f␟  ","0\tvery_long_first\n0\ta\n0\tmedium_third\n0\tbb\n"))
    assert(matches_case("very_long_first\na\nmedium_third\nbb\n","hfzf","very_long_first\na\nmedium_third\nbb\n"))
}
test "Unicode folding, smart-case, rare-byte skip soundness and width-changing highlight" {
    assert(matches_case("CAFÉ\nother\n","hfzf␟café","CAFÉ\n"))
    assert(matches_case("CAFÉ\nCafé\ncafé\n","hfzf␟café","café\nCafé\nCAFÉ\n"))
    assert(matches_case("café\ncafÉ\nCAFÉ\n","hfzf␟cafÉ","cafÉ\n"))
    assert(matches_case("café\ncafÉ\nCAFÉ\n","hfzf␟-i␟cafÉ","cafÉ\ncafé\nCAFÉ\n"))
    assert(matches_case("ПРИВЕТ\nмир\n","hfzf␟привет","ПРИВЕТ\n"))
    assert(matches_case("ΑΒΓ\nδεζ\n","hfzf␟αβγ","ΑΒΓ\n"))
    assert(matches_case("xxCAFÉyy\n","hfzf␟'café","xxCAFÉyy\n"))
    assert(matches_case("CAFÉ_a\na_CAFÉ\n","hfzf␟^café","CAFÉ_a\n"))
    assert(matches_case("CAFÉ_a\na_CAFÉ\n","hfzf␟café$","a_CAFÉ\n"))
    assert(matches_case("CAFÉ\nother\n","hfzf␟!café","other\n"))
    assert(matches_case("100K!\n","hfzf␟--highlight␟'k","100␛[1;32mK␛[0m!\n"))
    assert(matches_case("ſmall\n","hfzf␟small","ſmall\n"))
    assert(matches_case("alpha\nbeta\n","hfzf␟café",""))
    assert(matches_case("FOO\nFoo\nfoo\n","hfzf␟'foo","foo\nFoo\nFOO\n"))
}
test "fzf OR-queries (`a | b`) support chaining, tight precedence over AND, negation, --exact, and highlights" {
    assert(matches_case("alpha\nbeta\ngamma\ndelta\n","hfzf␟--no-sort␟alpha | gamma","alpha\ngamma\n"))
    assert(matches_case("alpha\nbeta\ngamma\ndelta\n","hfzf␟alpha | beta | gamma","alpha\ngamma\nbeta\n"))
    assert(matches_case("alpha\nbeta\ngamma\ndelta\n","hfzf␟--no-sort␟alpha | beta | gamma","alpha\nbeta\ngamma\n"))
    assert(matches_case("foo bar\nfoo baz\nqux bar\nqux baz\n","hfzf␟--no-sort␟foo bar | baz","foo bar\nfoo baz\n"))
    assert(matches_case("foo bar\nfoo baz\nqux bar\nqux baz\n","hfzf␟--no-sort␟foo | qux bar","foo bar\nqux bar\n"))
    assert(matches_case("alpha\nbeta\ngamma\n","hfzf␟--no-sort␟!alpha | beta","beta\ngamma\n"))
    assert(matches_case("foo_x\nfoobar\n","hfzf␟foo | foobar","foo_x\nfoobar\n"))
    assert(matches_case("foo_x\nfoobar\n","hfzf␟foobar | foo","foobar\nfoo_x\n"))
    assert(matches_case("foobar\nbazqux\nf_o_o\n","hfzf␟--exact␟--no-sort␟foo | baz","foobar\nbazqux\n"))
    assert(matches_case("a|b\na\nb\n","hfzf␟|","a|b\n"))
    assert(matches_case("a|b\na\nb\n","hfzf␟| b","a|b\n"))
    assert(matches_case("a|b\na\nb\n","hfzf␟--no-sort␟a |","a|b\na\n"))
    assert(matches_case("ab\n|b\na\nb\n","hfzf␟--no-sort␟a | | b","ab\n|b\n"))
    assert(matches_case("alpha|beta\nalpha\nbeta\n","hfzf␟alpha|beta","alpha|beta\n"))
    assert(matches_case("alpha beta\n","hfzf␟--highlight␟alpha | beta","␛[1;32malpha␛[0m beta\n"))
}
test "CRLF candidate bytes are preserved verbatim on output while anchors still match cleanly" {
    assert(matches_case("alpha\r\nbeta\r\n","hfzf␟beta","beta\r\n"))
    assert(matches_case("alpha\r\nbeta\r\n","hfzf␟--no-sort␟beta","beta\r\n"))
    assert(matches_case("alpha\r\nbeta\r\n","hfzf␟","alpha\r\nbeta\r\n"))
    assert(matches_case("alpha\r\nbeta\r\n","hfzf␟beta$","beta\r\n"))
    assert(matches_case("alpha\r\nbeta\r\n","hfzf␟^beta$","beta\r\n"))
    assert(matches_case("alpha\r\nbeta\r\n","hfzf␟!alpha","beta\r\n"))
    assert(matches_case("alpha\r\nbeta\r\n","hfzf␟--highlight␟beta$","␛[1;32mbeta␛[0m\r\n"))
    assert(matches_case("alpha\r\nbeta\r\n","hfzf␟--print0␟beta","beta\r␀"))
}
test "smart-case literal skip does not drop inverse-only fold targets like ẞ for ß" {
    assert(matches_case("ẞ\n","hfzf␟ß","ẞ\n"))
    assert(matches_case("foo\nbarẞ\nbaz\n","hfzf␟ß","barẞ\n"))
}
test "bounded top-K stays active past 4096 in serial and parallel paths and caps initial reserve for u64.MAX" {
    assert(matches_case("qaa\nq\n","hfzf␟-j␟1␟--limit␟18446744073709551615␟q","q\nqaa\n"))
    assert(matches_case("qaa\nq\n","hfzf␟-j␟4␟--limit␟18446744073709551615␟q","q\nqaa\n"))
}
test "OR preserves pending state across discarded marker tokens without merging consecutive bars (fzf 0.75.0)" {
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ^ b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ! b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ' b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟--exact␟a | ^ b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ^ | b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ! | b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ' | b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ^ ^ b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ^ | ^ | b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ^$ b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | !^$ b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | '$ b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | !'$ b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | $ b","a b\n"))
    assert(matches_case("a\nb\n$ b\na b\n","hfzf␟--no-sort␟a | $ b","$ b\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | $ | b","a\nb\na b\n"))
    assert(matches_case("a\nb\n$\nx\n","hfzf␟--no-sort␟a | $ | b","a\nb\n$\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | | b","a b\n"))
    assert(matches_case("a\nb\na b\n| b\n|\n","hfzf␟--no-sort␟a | | b","a b\n| b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ^ | | b","a b\n"))
    assert(matches_case("a\nb\na b\n| b\n|\n","hfzf␟--no-sort␟a | ^ | | b","a b\n| b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | | | b","a\nb\na b\n"))
    assert(matches_case("a\nb\n|\nx\n","hfzf␟--no-sort␟a | | | b","a\nb\n|\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | | ^ b","a b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | | ^ | b","a\nb\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟| a",""))
    assert(matches_case("a\na |\n| b\n","hfzf␟--no-sort␟| a","a |\n"))
    assert(matches_case("a\nb\n|\na |\n","hfzf␟--no-sort␟| | a","a\n|\na |\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a |","a\na b\n"))
    assert(matches_case("a\nb\n|\na |\n","hfzf␟--no-sort␟a | |","a\n|\na |\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ^","a\na b\n"))
    assert(matches_case("a\nb\na b\n","hfzf␟--no-sort␟a | ^ |","a\na b\n"))
    assert(matches_case("a\nb\na b\n| b\n","hfzf␟--no-sort␟^ | b","| b\n"))
    assert(matches_case("a\nb\na b\n| b\n","hfzf␟--no-sort␟| ^ b","| b\n"))
    assert(matches_case("a\nb\n|\n| b\n","hfzf␟--no-sort␟| ^ | b","b\n|\n| b\n"))
    assert(matches_case("a\nb\nc\na b\na c\nb c\n","hfzf␟--no-sort␟a | ^ b c","a c\nb c\n"))
    assert(matches_case("a\nb\nc\na b\na c\nb c\n","hfzf␟--no-sort␟a b | ^ c","a b\na c\n"))
}
test "bfzf decodes escaped spaces and preserves literal backslashes and pipes like fzf 0.75.0" {
    assert(matches_case("foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n","hfzf␟--no-sort␟foo\\ bar","foo bar\nfxoxo bxaxr\n"))
    assert(matches_case("foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n","hfzf␟--no-sort␟--exact␟foo\\ bar","foo bar\n"))
    assert(matches_case("foo bar\nfxoxo bxaxr\nfoo\\ bar\nbar foo\n","hfzf␟--no-sort␟'foo\\ bar","foo bar\n"))
    assert(matches_case("foo bar\nfxoxo bxaxr\nbar foo\n","hfzf␟--no-sort␟--exact␟'foo\\ bar","foo bar\nfxoxo bxaxr\n"))
    assert(matches_case("foo bar\nx foo bar y\nxfoo bar\nfoo barx\n_foo bar_\n","hfzf␟--no-sort␟'foo\\ bar'","foo bar\nx foo bar y\n_foo bar_\n"))
    assert(matches_case("foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n","hfzf␟--no-sort␟!foo\\ bar","bar foo\nfoobar\nfxoxo bxaxr\n"))
    assert(matches_case("foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n","hfzf␟--no-sort␟!'foo\\ bar","bar foo\nfoobar\n"))
    assert(matches_case("foo bar\nxfoo bar\nfoo barx\nfoo\\ bar\n","hfzf␟--no-sort␟^foo\\ bar$","foo bar\n"))
    assert(matches_case("foo\\ bar\nfoo bar\nbar foo\\\n","hfzf␟--no-sort␟foo\\\\ bar","foo\\ bar\n"))
    assert(matches_case("foo\\ bar\nfoo bar\nbar foo\\\n","hfzf␟--no-sort␟--exact␟foo\\\\ bar","foo\\ bar\n"))
    assert(matches_case("foo\\tbar\nfoo\tbar\nfootbar\n","hfzf␟--no-sort␟foo\\tbar","foo\\tbar\n"))
    assert(matches_case("foo\\\nfoo\nfoo \n","hfzf␟--no-sort␟foo\\","foo\\\n"))
    assert(matches_case("a \\| b\na | b\na\nb\n\\| a b\n","hfzf␟--no-sort␟a \\| b","a \\| b\n\\| a b\n"))
    assert(matches_case("a | b\na |\\ b\n| b a\na\nb\na b\n","hfzf␟--no-sort␟--exact␟a |\\ b","a | b\n| b a\n"))
    assert(matches_case("foo bar\nbar foo\nbaz qux\nqux baz\nfoo qux\n","hfzf␟--no-sort␟foo\\ bar | baz\\ qux","foo bar\nbaz qux\n"))
    assert(matches_case("a b\n b\nb\na\n","hfzf␟--no-sort␟a | \\  b","a b\n b\n"))
    assert(matches_case("a \na b\na\nb\n","hfzf␟--no-sort␟a\\  | b","a \na b\nb\n"))
    assert(matches_case(" \na b\nab\n","hfzf␟--no-sort␟\\ "," \na b\n"))
    assert(matches_case(" \na b\nab\n","hfzf␟--no-sort␟'\\ "," \na b\n"))
    assert(matches_case(" \na b\na  b\na   b\n","hfzf␟--no-sort␟'\\ '"," \na   b\n"))
    assert(matches_case("foo bar\nfoo  bar\nbar foo \nfoobar\n","hfzf␟--no-sort␟foo\\  bar","foo bar\nfoo  bar\nbar foo \n"))
    assert(matches_case("a\n| b\nb\n","hfzf␟--no-sort␟a | |\\ b","a\n| b\n"))
    assert(matches_case("a\n b\nb\n","hfzf␟--no-sort␟a | \\ b","a\n b\n"))
    assert(matches_case("café bar\ncafé\\ bar\nbar café\n","hfzf␟--no-sort␟--exact␟café\\ bar","café bar\n"))
    assert(matches_case("foo bar\n","hfzf␟--highlight␟foo\\ bar","␛[1;32mfoo bar␛[0m\n"))
}
test "anchored terms trim Unicode whitespace like fzf 0.75.0 while preserving raw output and highlight offsets" {
    assert(matches_case(" foo \n\tfoo\t\n foo \n foo bar \n  foo\n foo  \nfoo\n   \n","hfzf␟--no-sort␟^foo"," foo \n\tfoo\t\n foo \n foo bar \n  foo\n foo  \nfoo\n"))
    assert(matches_case(" foo \n\tfoo\t\n foo \n foo bar \n  foo\n foo  \nfoo\n   \n","hfzf␟--no-sort␟foo$"," foo \n\tfoo\t\n foo \n  foo\n foo  \nfoo\n"))
    assert(matches_case(" foo \n\tfoo\t\n foo \n foo bar \n  foo\n foo  \nfoo\n   \n","hfzf␟--no-sort␟^foo$"," foo \n\tfoo\t\n foo \n  foo\n foo  \nfoo\n"))
    assert(matches_case(" foo \n\tfoo\t\n foo \n foo bar \n  foo\n foo  \nfoo\n   \n","hfzf␟--no-sort␟!^foo$"," foo bar \n   \n"))
    assert(matches_case(" foo \n\tfoo\t\n foo \n foo bar \n  foo\n foo  \nfoo\n   \n","hfzf␟--no-sort␟^foo\\ bar$"," foo bar \n"))
    assert(matches_case(" foo \n\tfoo\t\n foo \n foo bar \n  foo\n foo  \nfoo\n   \n","hfzf␟--no-sort␟^\\ foo"," foo \n foo bar \n foo  \n"))
    assert(matches_case(" foo \n foo  \nfoo \nfoo  \nfoo\n","hfzf␟--no-sort␟^foo\\ $"," foo \nfoo \n"))
    assert(matches_case("foo \nfoo  \n foo \nfoo\n","hfzf␟--no-sort␟foo\\ $","foo \n foo \n"))
    assert(matches_case(" \n  \n\t\n","hfzf␟--no-sort␟^\\ $"," \n"))
    assert(matches_case(" foo\n  foo\nfoo\n","hfzf␟--no-sort␟^ foo"," foo\n"))
    assert(matches_case(""+str.from_byte(11)+"foo"+str.from_byte(12)+"\n\rfoo\r\n foo　\n","hfzf␟--no-sort␟^foo$",""+str.from_byte(11)+"foo"+str.from_byte(12)+"\n\rfoo\r\n foo　\n"))
    assert(matches_case("\nfoo\n␀ foo␀","hfzf␟--read0␟--print0␟--no-sort␟^foo$","\nfoo\n␀ foo␀"))
    assert(matches_case(""+str.from_byte(28)+"foo\n﻿foo\n","hfzf␟--no-sort␟^foo$",""))
    assert(matches_case(" foo  \nfoo\n foo \n","hfzf␟^foo$","foo\n foo \n foo  \n"))
    assert(matches_case(" foo \n","hfzf␟--highlight␟^foo$"," ␛[1;32mfoo␛[0m \n"))
    assert(matches_case("\tfoo\t\n","hfzf␟--highlight␟^foo$","\t␛[1;32mfoo␛[0m\t\n"))
    assert(matches_case(" foo \n","hfzf␟--highlight␟^foo$"," ␛[1;32mfoo␛[0m \n"))
    assert(matches_case(" foo bar \n","hfzf␟--highlight␟^foo"," ␛[1;32mfoo␛[0m bar \n"))
    assert(matches_case(" foo bar \n","hfzf␟--highlight␟bar$"," foo ␛[1;32mbar␛[0m \n"))
    assert(matches_case(" foo \n","hfzf␟--highlight␟^\\ foo","␛[1;32m foo␛[0m \n"))
    assert(matches_case(" foo \n","hfzf␟--highlight␟^foo\\ $"," ␛[1;32mfoo ␛[0m\n"))
    assert(matches_case(" K \n","hfzf␟--highlight␟^k$"," ␛[1;32mK␛[0m \n"))
    assert(matches_case("\rfoo\r\n","hfzf␟--highlight␟^foo$","\r␛[1;32mfoo␛[0m\r\n"))
}
test "conflicting -0 and -n short flags fail closed with exit 2 while --read0 and --limit work" {
    assert(matches_case("-0\n-n\nx\n","hfzf␟--no-sort␟--␟-0","-0\n"))
    assert(matches_case("-0\n-n\nx\n","hfzf␟--no-sort␟--␟-n","-n\n"))
}
