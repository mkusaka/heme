// Ported string-level cases from pkg/toml/edit_fmt_tests.blood.
use testkit.{set_value,delete_path,format,layout,shown}
test "set replaces scalar in place while preserving key formatting, spaces, and inline comments byte-for-byte" {
    let src = "# Top file header\nname   =   \"old\"   # keep this comment!\ncount = 1 # untouched\n\n# Section doc\n[server] # server inline\n  host = \"127.0.0.1\" # bind addr\n  port = 8080 # default port\n"
    let out1 = set_value(src, "name", "\"new\"")
    assert(out1 == "# Top file header\nname   =   \"new\"   # keep this comment!\ncount = 1 # untouched\n\n# Section doc\n[server] # server inline\n  host = \"127.0.0.1\" # bind addr\n  port = 8080 # default port\n")
    let out2 = set_value(out1, "server.port", "9090")
    assert(out2 == "# Top file header\nname   =   \"new\"   # keep this comment!\ncount = 1 # untouched\n\n# Section doc\n[server] # server inline\n  host = \"127.0.0.1\" # bind addr\n  port = 9090 # default port\n")
}
test "set inserts cleanly into existing table matching indentation, before trailing blank lines and next table" {
    let src = "# Header\n[server]\n  host = \"localhost\" # keep\n  port = 8080\n\n# DB section\n[db]\nurl = \"sqlite://test\"\n"
    let out = set_value(src, "server.timeout", "30")
    assert(out == "# Header\n[server]\n  host = \"localhost\" # keep\n  port = 8080\n  timeout = 30\n\n# DB section\n[db]\nurl = \"sqlite://test\"\n")
}
test "set inserts root key before first [table] section and handles empty/comment-only files" {
    let with_tbl = "# File header\n\n[server]\nhost = \"localhost\"\n"
    let out1 = set_value(with_tbl, "version", "2")
    assert(out1 == "# File header\n\nversion = 2\n\n[server]\nhost = \"localhost\"\n")
    assert(set_value("", "a", "1") == "a = 1\n")
    assert(set_value("# only comment\n", "a", "1") == "# only comment\na = 1\n")
    assert(set_value("x = 1", "y", "2") == "x = 1\ny = 2\n")
}
test "set creates new [a.b] section when missing and extends dotted table inside existing section" {
    let src = "# config\nname = \"app\"\n"
    let out1 = set_value(src, "server.tls.enabled", "true")
    assert(out1 == "# config\nname = \"app\"\n\n[server.tls]\nenabled = true\n")
    let dotted = "[a]\nb.x = 1 # keep\n"
    let out2 = set_value(dotted, "a.b.y", "2")
    assert(out2 == "[a]\nb.x = 1 # keep\nb.y = 2\n")
}
test "set updates and inserts inside arrays, inline tables, and [[array_of_tables]] preserving comments" {
    let arr_src = "tags = [\n  \"alpha\", # first\n  \"beta\", # second\n  \"gamma\", # third\n]\n"
    let a1 = set_value(arr_src, "tags[1]", "\"BETA\"")
    assert(a1 == "tags = [\n  \"alpha\", # first\n  \"BETA\", # second\n  \"gamma\", # third\n]\n")
    let a2 = set_value(a1, "tags[-1]", "\"GAMMA\"")
    assert(a2 == "tags = [\n  \"alpha\", # first\n  \"BETA\", # second\n  \"GAMMA\", # third\n]\n")
    let it_src = "pt = { x = 1, y = 2 } # coords\nempty = {}\n"
    let it1 = set_value(it_src, "pt.x", "10")
    assert(it1 == "pt = { x = 10, y = 2 } # coords\nempty = {}\n")
    let it2 = set_value(it1, "pt.z", "30")
    assert(it2 == "pt = { x = 10, y = 2, z = 30 } # coords\nempty = {}\n")
    let it3 = set_value(it2, "empty.k", "\"v\"")
    assert(it3 == "pt = { x = 10, y = 2, z = 30 } # coords\nempty = { k = \"v\" }\n")
    let ml_it = "cfg = {\n  a = 1 # keep a\n}\n"
    let ml_out = set_value(ml_it, "cfg.b", "2")
    assert(ml_out == "cfg = {\n  a = 1, # keep a\n  b = 2,\n}\n")
    let aot = "[[bin]]\nname = \"first\" # bin 0\n\n[[bin]]\nname = \"second\" # bin 1\n"
    let aot1 = set_value(aot, "bin[1].name", "\"two\"")
    assert(aot1 == "[[bin]]\nname = \"first\" # bin 0\n\n[[bin]]\nname = \"two\" # bin 1\n")
    let aot2 = set_value(aot1, "bin[0].meta.tag", "\"v1\"")
    assert(aot2 == "[[bin]]\nname = \"first\" # bin 0\n\n[bin.meta]\ntag = \"v1\"\n\n[[bin]]\nname = \"two\" # bin 1\n")
    let aot_crlf = "[[bin]]\r\nname = \"first\"\r\n\r\n[[bin]]\r\nname = \"second\"\r\n"
    let aot_crlf2 = set_value(aot_crlf, "bin[0].meta.tag", "\"v1\"")
    assert(aot_crlf2 == "[[bin]]\r\nname = \"first\"\r\n\r\n[bin.meta]\r\ntag = \"v1\"\r\n\r\n[[bin]]\r\nname = \"second\"\r\n")
}
test "del removes top-level and table keys cleanly while preserving comments on other entries" {
    let src = "# Header\nfirst = 1 # keep 1\nsecond = 2 # del 2\n# comment for third\nthird = 3 # keep 3\n"
    let out = delete_path(src, "second")
    assert(out == "# Header\nfirst = 1 # keep 1\n# comment for third\nthird = 3 # keep 3\n")
    let spaced = "a = 1\n\nb = 2\n\nc = 3\n"
    assert(delete_path(spaced, "b") == "a = 1\n\nc = 3\n")
}
test "del removes entire [table], subtables, and specific [[array_of_tables]] elements cleanly" {
    let src = "[a]\nx = 1\n\n# b doc\n[b]\ny = 2\n\n[b.sub]\nz = 3\n\n# c doc\n[c]\nw = 4\n"
    let out = delete_path(src, "b")
    assert(out == "[a]\nx = 1\n\n# c doc\n[c]\nw = 4\n")
    let tail_del = delete_path("[a]\nx = 1\n\n[b]\ny = 2\n", "b")
    assert(tail_del == "[a]\nx = 1\n")
    let aot = "[[items]]\nid = 0\n\n[[items]]\nid = 1\n[items.meta]\ntag = \"mid\"\n\n[[items]]\nid = 2\n"
    let aot_del = delete_path(aot, "items[1]")
    assert(shown(aot_del) == "{\"items\":[{\"id\":0},{\"id\":2}]}")
}
test "format handles empty, whitespace-only, comment-only, indent=4, and --sort-keys with [[aot]]" {
    assert(format("") == "")
    assert(format("   \n\t\n") == "")
    assert(format("# hello   \n\n") == "# hello\n")
    let nested = "arr = [\n1,\n[\n2,\n],\n]\n"
    let ind4 = layout(nested,4,false)
    assert(ind4 == "arr = [\n    1,\n    [\n        2,\n    ],\n]\n")
    assert(layout(ind4,4,false) == ind4)
    let unsorted = "# File header\n\n# z doc\nz = { b = 2, a = 1 }\n# a doc\na = 1\n\n[zebra]\nk = 1\n\n[[items]]\nname = \"first\"\n[items.meta]\nz = 2\na = 1\n\n[[items]]\nname = \"second\"\n[items.meta]\ny = 3\n\n[alpha]\nk = 2\n"
    let sorted = layout(unsorted,2,true)
    assert(layout(sorted,2,true) == sorted)
}
test "set inserts inside a multiline inline table whose closing brace shares the last entry's line" {
    let nested = "outer = {\n  inner = {\n    a = 1 },\n}\n"
    let n1 = set_value(nested, "outer.inner.b", "2")
    assert(n1 == "outer = {\n  inner = {\n    a = 1,\n    b = 2,\n  },\n}\n")
    assert(set_value("t = {\n  a = 1 }\n", "t.b", "2") == "t = {\n  a = 1,\n  b = 2,\n}\n")
    assert(set_value("t = {\n  a = 1, }\n", "t.b", "2") == "t = {\n  a = 1,\n  b = 2,\n}\n")
    assert(set_value("t = {\r\n  a = 1 }\r\n", "t.b", "2") == "t = {\r\n  a = 1,\r\n  b = 2,\r\n}\r\n")
    assert(set_value("t = { a = 1,\n  b = 2 }\n", "t.c", "3") == "t = { a = 1,\n  b = 2,\n  c = 3,\n}\n")
}
test "del in multiline arrays and inline tables keeps sibling and standalone comments" {
    let last_arr = "arr = [\n  1, # keep comment on 1\n  # keep standalone comment\n  2]\n"
    assert(delete_path(last_arr, "arr[1]") == "arr = [\n  1, # keep comment on 1\n  # keep standalone comment\n]\n")
    let last_tbl = "t = {\n  a = 1, # keep a\n  # keep standalone\n  b = 2}\n"
    assert(delete_path(last_tbl, "t.b") == "t = {\n  a = 1, # keep a\n  # keep standalone\n}\n")
    assert(delete_path("arr = [1,\n  # comment on 2\n  2,\n]\n", "arr[0]") == "arr = [\n  # comment on 2\n  2,\n]\n")
    assert(delete_path("t = {a = 1,\n  # about b\n  b = 2,\n}\n", "t.a") == "t = {\n  # about b\n  b = 2,\n}\n")
    assert(delete_path("arr = [\n  1\n  # keep\n  ,\n]\n", "arr[0]") == "arr = [\n  # keep\n]\n")
    assert(delete_path("arr = [\n  1\n  # keep\n  , 2,\n]\n", "arr[0]") == "arr = [\n  # keep\n  2,\n]\n")
    assert(delete_path("arr = [\n  1, 2 # two\n]\n", "arr[1]") == "arr = [\n  1\n]\n")
}
test "format with sort_keys keeps every header comment paragraph above the sorted entries" {
    let root = "# one\n\n# two\n\n# three\n\n# about b\nb = 2\na = 1\n\n# trailer\n"
    let f1 = layout(root,2,true)
    assert(f1 == "# one\n\n# two\n\n# three\n\na = 1\n# about b\nb = 2\n\n# trailer\n")
    assert(layout(f1,2,true) == f1)
    let tbl = "[t]\n# one\n\n# two\n\nz = 1\ny = 2\n"
    let f2 = layout(tbl,2,true)
    assert(f2 == "[t]\n# one\n\n# two\n\ny = 2\nz = 1\n")
    assert(layout(f2,2,true) == f2)
}
test "CST keys, arrays and inline tables keep every item past their first reservation" {
    let src = "a.b.c = 1\n\n[x.y.z]\ne = []\none = [1]\ntwo = [1, 2]\nfive = [1, 2, 3, 4, 5]\nt0 = {}\nt1 = { k = 1 }\nt3 = { k = 1, l.m = 2, n = 3 }\n"
    assert(format(src) == src)
}
test "format preserves space-separated datetimes, CRLF multiline scalars, and inline empty containers" {
    let dt = "a = 2020-01-01 12:00:00   # keep\nb = [2020-01-01 12:00:00 , 42]\nc = { t = 2020-01-01 12:00:00 }\nd = 2020-01-01 12:00:00"
    assert(format(dt) == "a = 2020-01-01 12:00:00 # keep\nb = [2020-01-01 12:00:00, 42]\nc = { t = 2020-01-01 12:00:00 }\nd = 2020-01-01 12:00:00\n")
    let crlf_ml = "s = \"\"\"\r\nline1\r\nline2\"\"\"\r\ndt = 2020-01-01 12:00:00\r\n"
    assert(format(crlf_ml) == "s = \"\"\"\nline1\nline2\"\"\"\ndt = 2020-01-01 12:00:00\n")
    let lf_ml = "s = \"\"\"\nline1\nline2\"\"\"\n"
    assert(format(lf_ml) == lf_ml)
    assert(format("a = [[\n]]\nb = [{\n}]\nc = [{ x = [\n] }]\n") == "a = [[]]\nb = [{}]\nc = [{ x = [] }]\n")
    let s1 = "t = { z = 1 }\n\n[only]\nb = 2\na = 1\n"
    assert(layout(s1,2,true) == "t = { z = 1 }\n\n[only]\na = 1\nb = 2\n")
}
test "set indents empty nested multiline inline tables and keeps tight shared closing braces intact" {
    let empty_nested = "outer = {\n  inner = {\n    # keep\n  },\n}\n"
    let r1 = set_value(empty_nested, "outer.inner.a", "1")
    assert(r1 == "outer = {\n  inner = {\n    # keep\n    a = 1,\n  },\n}\n")
    let empty_crlf = "outer = {\r\n  inner = {\r\n    # keep\r\n  },\r\n}\r\n"
    assert(set_value(empty_crlf, "outer.inner.a", "1") == "outer = {\r\n  inner = {\r\n    # keep\r\n    a = 1,\r\n  },\r\n}\r\n")
    let tight = "outer = {\n  inner = {\n    a = 1 }}\n"
    let r2 = set_value(tight, "outer.inner.b", "2")
    assert(r2 == "outer = {\n  inner = {\n    a = 1,\n    b = 2,\n  }}\n")
    let commented = "outer = {\n  inner = {\n    a = 1 } # keep\n}\n"
    assert(set_value(commented, "outer.inner.b", "2") == "outer = {\n  inner = {\n    a = 1,\n    b = 2,\n  } # keep\n}\n")
    assert(set_value("t = { a = { b = 1 } }\n", "t.a.c", "2") == "t = { a = { b = 1, c = 2 } }\n")
    assert(set_value("t = { a = 1 } # keep\n", "t.b", "2") == "t = { a = 1, b = 2 } # keep\n")
    assert(set_value("t = {}\n", "t.a", "1") == "t = { a = 1 }\n")
}
test "del drops leading-comma last-element lines cleanly and keeps trailing container comments" {
    let lead_arr = "arr = [\n  1\n  # keep\n  , 2 # drop\n]\n"
    assert(delete_path(lead_arr, "arr[1]") == "arr = [\n  1\n  # keep\n]\n")
    let lead_crlf = "arr = [\r\n  1\r\n  # keep\r\n  , 2,\r\n]\r\n"
    assert(delete_path(lead_crlf, "arr[1]") == "arr = [\r\n  1\r\n  # keep\r\n]\r\n")
    let lead_close = "t = {\n  a = 1\n  # keep\n  , b = 2 } # outer\n"
    assert(delete_path(lead_close, "t.b") == "t = {\n  a = 1\n  # keep\n} # outer\n")
    let lead_nested = "outer = {\n  inner = {\n    a = 1\n    # keep\n    , b = 2 },\n}\n"
    assert(delete_path(lead_nested, "outer.inner.b") == "outer = {\n  inner = {\n    a = 1\n    # keep\n  },\n}\n")
    assert(delete_path("t = { a = 1, b = 2 } # keep\n", "t.b") == "t = { a = 1 } # keep\n")
    assert(delete_path("t = { a = 1, b = 2 } # keep\n", "t.a") == "t = { b = 2 } # keep\n")
    assert(delete_path("t = { a = 1 } # keep\n", "t.a") == "t = {} # keep\n")
}
test "format preserves CRLF multi-paragraph head comments and CST edits spill AoT hash slots" {
    let crlf_heads = "# first\r\n# first-b\r\n\r\n# second\r\n\r\nb = 2\r\na = 1\r\n"
    let fh = layout(crlf_heads,2,true)
    assert(fh == "# first\n# first-b\n\n# second\n\na = 1\nb = 2\n")
    assert(layout(fh,2,true) == fh)
    let only_comments = "# p1\r\n\r\n# p2\r\n\r\n# p3\r\n"
    let fc = layout(only_comments,2,true)
    assert(fc == "# p1\n\n# p2\n\n# p3\n")
    assert(layout(fc,2,true) == fc)
}
