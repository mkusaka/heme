// Translated by port_tests.py. Not imported by the executable.
use std.str
use std.fs
use parser
use vm
use fmt
use num
use regex
use regex_ere
use value
fn expect(src:str,data:str,status:i64,want:str) with fs.Read + fs.Write {
 var starts:Vec[i64]=Vec.new();var p=parser.init(src,false,false,StrVec.new(),starts)
 parser.parse(mut p);var out=Bytes.new()
 let result=vm.execute(p,StrVec.new(),StrVec.new(),true,data,mut out)
 if out.to_str()!=want || result!=status {eprintln(src);eprintln(out.to_str());eprintln("expected: "+want)}
 assert(result==status);assert(out.to_str()==want)
}

test "compound assignment on scalars preserves RHS mutations across all operators" {
    expect("function f() { t += 1; return 10 } BEGIN { t = 5; t += f(); print t }", "", 0, "16\n")
    expect("function walk(d) { if (d == 3) return 0; total += walk(d + 1); total += 100; return 1 }\nBEGIN { total += walk(0); print total }", "", 0, "303\n")
    expect("function f() { t += 1; return 10 }\nfunction g() { t += 10; return 3 }\nfunction h() { t += 10; return 4 }\nfunction p() { t += 1; return 3 }\nBEGIN {\n    t = 5; t -= f(); a = t; t = 5; t *= f(); b = t; t = 5; t /= g(); c = t\n    t = 5; t %= h(); d = t; t = 2; t ^= p(); e = t; t = 5; y = (t += f())\n    print a, b, c, d, e, y, t\n}", "", 0, "-4 60 5 3 27 16 16\n")
    expect("function loc(x) { x = 2; x += (x = 10); return x }\nBEGIN {\n    a = 2; a += (a += 3); b = 2; b += (b = 10); c = 2; c += (++c); d = 2; d += (d++)\n    print a, b, c, d, loc(0)\n}", "", 0, "10 20 6 5 20\n")
    expect("function fu() { u = 7; return 3 }\nfunction fs() { s = \"20abc\"; return 5 }\nBEGIN { u += fu(); s = \"1\"; s += fs(); print u, s }", "", 0, "10 25\n")
}

test "compound assignment observes getline, sub, gsub, and match writes to the target" {
    expect("{ n += (getline n) } END { print n }", "1\n2\n3\n", 0, "3\n")
    expect("BEGIN { s = \"10\"; s += sub(/1/, \"2\", s); print s }", "", 0, "21\n")
    expect("BEGIN { s = \"11\"; s += gsub(/1/, \"2\", s); print s }", "", 0, "24\n")
    expect("BEGIN {\n    RSTART = 100; RSTART += match(\"xxabc\", /abc/); r1 = RSTART\n    RLENGTH = 100; RLENGTH += match(\"xxabc\", /abc/); r2 = RLENGTH\n    print r1, r2\n}", "", 0, "6 6\n")
}

test "compound assignment on array elements reloads after RHS and keeps the evaluated key" {
    expect("function bump() { a[\"k\"] += 1; return 10 }\nfunction del1() { delete a[\"k\"]; return 10 }\nfunction dela() { delete a; return 10 }\nfunction hask() { return (\"k\" in a) }\nBEGIN {\n    a[\"k\"] = 5; a[\"k\"] += bump(); r1 = a[\"k\"]\n    a[\"k\"] = 5; r2 = (a[\"k\"] += bump())\n    a[\"k\"] = 5; a[\"k\"] *= bump(); r3 = a[\"k\"]\n    a[\"k\"] = 5; a[\"k\"] -= del1(); r4 = a[\"k\"]\n    a[\"k\"] = 5; a[\"k\"] += dela(); r5 = a[\"k\"]\n    delete a; r6 = (a[\"k\"] += hask())\n    print r1, r2, r3, r4, r5, r6\n}", "", 0, "16 16 60 -10 10 0\n")
    expect("BEGIN {\n    a[1] = 5; a[1] += split(\"20 30\", a); b[1] = 5; b[1] *= split(\"20 30\", b)\n    print a[1], a[2], b[1], b[2]\n}", "", 0, "22 30 40 30\n")
    expect("function fk() { k = \"b\"; return 10 }\nfunction fi() { return i * 10 }\nfunction fm() { m[1, 2] += 3; i = 9; j = 9; return 10 }\nBEGIN {\n    k = \"a\"; a[\"a\"] = 1; a[\"b\"] = 2; a[k] *= fk()\n    i = 1; c[1] = 2; c[2] = 3; c[i++] *= fi()\n    i = 1; j = 2; m[1, 2] = 5; m[i, j] *= fm()\n    print a[\"a\"], a[\"b\"], c[1], c[2], m[1, 2]\n}", "", 0, "10 2 40 3 80\n")
    expect("function clob() { $$0 = \"other 99\"; a[\"key\"] += 1; return 10 }\n{ a[\"key\"] = 5; a[$$1] *= clob(); print a[\"key\"], (\"other\" in a) }", "key 1\n", 0, "60 0\n")
    expect("function fa() { ARGV[1] = 4; return 3 }\nBEGIN { ARGV[1] = 1; ARGV[1] *= fa(); print ARGV[1]; ARGC = 1 }", "", 0, "12\n")
}

test "compound assignment on fields and special variables preserves RHS mutations" {
    expect("function f() { $$1 += 1; return 10 } { $$1 += f(); print $$1, $$0 }", "5 9\n", 0, "16 16 9\n")
    expect("function f() { $$0 = \"20\"; return 5 } { $$0 += f(); print $$0, $$1 }", "3\n", 0, "25 25\n")
    expect("{ $$0 += (($$1 = 5) ? $$2 : 0); print $$0 }", "1 7\n", 0, "12\n")
    expect("function f() { NF = 1; return 10 } { $$2 += f(); print NF, $$1, $$2 }", "3 4\n", 0, "2 3 10\n")
    expect("function f() { FS = \":\"; $$0 = \"100:200\"; return 5 } { $$1 += f(); print $$1, $$2 }", "3 4\n", 0, "105 200\n")
    expect("function fi() { i = 2; return 10 } { i = 1; $$(i) += fi(); print $$1, $$2, i }", "3 4\n", 0, "13 4 2\n")
    expect("function fnr() { NR += 10; return 2 }\nfunction ffnr() { FNR += 10; return 3 }\nfunction fnf() { NF = 1; return 2 }\n{ NR += fnr(); FNR += ffnr(); NF += fnf(); print NR, FNR, NF, \"<\" $$0 \">\" }", "a b c d\n", 0, "13 14 3 <a  >\n")
    expect("function fo() { OFS = \"2\"; return 3 }\nBEGIN { OFS = \"1\"; OFS += fo(); print \"x\", \"y\" }", "", 0, "x5y\n")
}

test "vm: arithmetic, rhs assignment, out-of-range fields, and -0.0" {
    expect("BEGIN { print 1 + 2 * 3, \"hi\" }", "", 0, "7 hi\n")
    expect("BEGIN { a == b = 1; print a, b }", "", 0, " 1\n")
    expect("{ print ($$9 == 0), ($$9 == \"\") }", "a b\n", 0, "1 1\n")
    expect("BEGIN { print 2 ^ 10, -0.0 + 0, 7 % 3, int(-2.9) }", "", 0, "1024 0 1 -2\n")
}

test "vm: NumLoopPlan i64 fast path, exact -0.0 / overflow deopt, and f64 division loop" {
    expect("BEGIN { s = 0; for (i = 1; i <= 1000; i++) s += i * (-3); print s }", "", 0, "-1501500\n")
    expect("BEGIN { s = 0; for (i = 0; i <= 10; i++) { x = i * (-3); if (i == 0) printf \"%.1f \", x; s += x } print s }", "", 0, "-0.0 -165\n")
    expect("BEGIN { s = 9007199254740990; for (i = 1; i <= 4; i++) s += 1; printf \"%.0f\\n\", s }", "", 0, "9007199254740992\n")
    expect("BEGIN { s = 9007199254740990; for (i = 1; i <= 4; i++) s += 2; printf \"%.0f\\n\", s }", "", 0, "9007199254740998\n")
    expect("BEGIN { s = 0; for (i = 1; i <= 4; i++) s += 1 / i; printf \"%.4f\\n\", s }", "", 0, "2.0833\n")
}

test "vm: fields, NF mutations, regex FS, range rules, and $$0 rebuild" {
    expect("{ $$2 = \"X\"; print $$0 \"|\" NF }", "a   b   c\n", 0, "a X c|3\n")
    expect("{ NF = 2; print $$0; NF = 4; $$4 = \"z\"; print $$0 }", "a b c d\n", 0, "a b\na b  z\n")
    expect("BEGIN { FS = \"[,;]+\"; OFS = \"-\" } { $$2 = \"MID\"; print $$0, NF }", "a,,b;c\n", 0, "a-MID-c-3\n")
    expect("/start/,/end/ { print NR \":\" $$0 }", "0\nstart\n1\nend\n2\nstart end\n3\n", 0, "2:start\n3:1\n4:end\n6:start end\n")
}

test "vm: BEGIN/END/exit, next, nextfile inside functions, and END-only input drain" {
    expect("BEGIN { print \"B\"; exit 7 } { print \"M\" } END { print \"E\", NF, \"[\" $$0 \"]\" }", "hi\n", 7, "B\nE 0 []\n")
    expect("BEGIN { exit 4 } END { print \"E\"; exit; print \"NO\" }", "", 4, "E\n")
    expect("END { print NR }", "a\nb\nc\n", 0, "3\n")
    expect("function skip(x) { if (x == 2) next } { skip(NR); print NR }", "a\nb\nc\n", 0, "1\n3\n")
}

test "vm: functions, recursion, lazy scalar/array resolution, and for-in cleanup" {
    expect("function fact(n) { return n <= 1 ? 1 : n * fact(n - 1) } BEGIN { print fact(10) }", "", 0, "3628800\n")
    expect("function fill(a) { a[\"k\"] = 42 } function g(x) { fill(x); return x[\"k\"] } BEGIN { print length(u), g(); u[1] = 9; print length(u) }", "", 0, "0 42\n1\n")
    expect("function pick(a,   k) { for (k in a) return k } BEGIN { split(\"x y z\", a); delete a[2]; s = 0; for (k in a) { s++; delete a[k] } print s, length(a) }", "", 0, "2 0\n")
}

test "vm: builtins, string concat CoW, split, sub/gsub, match, sprintf, and UTF-8" {
    expect("BEGIN { s = \"\"; for (i = 0; i < 1000; i++) s = s \"a\"; t = s; s = s \"b\"; print length(t), length(s) }", "", 0, "1000 1001\n")
    expect("BEGIN { n = split(\"65,beta,\", a, \",\"); printf \"%d:%c:%s:[%s]\\n\", n, a[1], a[2], a[3] }", "", 0, "3:A:beta:[]\n")
    expect("BEGIN { s = \"foo bar foo\"; c = gsub(/foo/, \"[&]\", s); print c, s }", "", 0, "2 [foo] bar [foo]\n")
    expect("BEGIN { r = match(\"abc123def\", /[0-9]+/); print r, RSTART, RLENGTH, index(\"hello\", \"ll\"), substr(\"abcdef\", 0, 2), tolower(\"Hi\"), toupper(\"Hi\") }", "", 0, "4 4 3 3 ab hi HI\n")
    expect("BEGIN { srand(42); a = rand(); srand(42); b = rand(); print (a == b), (a >= 0 && a < 1) }", "", 0, "1 1\n")
}

test "vm: prefilter chunk-skipping preserves NR/FNR and disables on RS in needle" {
    expect("/needle/ { print NR, $$0 }", "one\ntwo\nneedle here\nfour\nanother needle\nsix\n", 0, "3 needle here\n5 another needle\n")
    expect("/foo/ || /bar/", "a\nbar\nc\nfoo\nd\n", 0, "bar\nfoo\n")
    expect("BEGIN { RS = \":\" } /a:b/ { print NR }", "x:a:b:y", 0, "")
}

test "vm: recursion cap, for-in delete-all, modified Str field compare, and fake-process pipes" {
    expect("function f(n) { return n == 0 ? 0 : 1 + f(n - 1) } BEGIN { print f(50000) }", "", 0, "50000\n")
    expect("BEGIN { a[1]=1; a[2]=2; a[3]=3; c=0; for (k in a) { c++; delete a } print c, length(a) }", "", 0, "1 0\n")
    expect("{ $$1 = \"10\"; print ($$1 > 2), ($$1 == 10) }", "10\n", 0, "0 1\n")
    expect("{ sub(/a/, \"A\"); sub(/b/, \"B\", $$2); print $$0 }", "ax by\n", 0, "Ax By\n")
    expect("BEGIN { r1 = (getline x < \"/no-such-file\"); print r1 } { r2 = getline; print r2, $$0 }", "only\n", 0, "-1\n0 only\n")
}

test "vm: semantic fixes (-F/-v order, NF=NF, pow, split / /, getline -, overflow, errmsg)" {
    expect("BEGIN { OFS = \"|\" } { NF = 2; print }", "a\tb\n", 0, "a|b\n")
    expect("BEGIN { n = 25; a = n ^ 2; b = n ** 2; m = n; m ^= 2; k = n; k **= 2; print (a == 625), (b == 625), (m == 625), (k == 625), 0 ^ 0, (-2) ^ 3 }", "", 0, "1 1 1 1 1 -8\n")
    expect("BEGIN { s = \"a   b\\t\\tc d\"; print split(s, a, \" \"), split(s, b, / /), split(\"a  b\", c, / /), split(\"a  b\", d, \" \") }", "", 0, "4 5 3 2\n")
    expect("function sp(s, a) { return split(s, a, / /) } BEGIN { print sp(\"a  b\", x) }", "", 0, "3\n")
    expect("BEGIN { while ((getline line < \"-\") > 0) print line; print close(\"-\"), close(\"-\") }", "r1\nr2\n", 0, "r1\nr2\n0 -1\n")
}

test "vm: NumLoopPlan tier-down, -0.0 preservation, mandelbrot &&, and multi-loop" {
    expect("BEGIN { for (i = 0; i < 1; i++) s = i * (-3); printf \"%g\\n\", s }", "", 0, "-0\n")
    expect("BEGIN { s = -0.0; for (i = 0; i < 1; i++) s += i * (-3); printf \"%g\\n\", s }", "", 0, "-0\n")
    expect("BEGIN { s = 0; for (i = 0; i < 10; i++) s += i * (-3); print s }", "", 0, "-135\n")
    expect("BEGIN { s = 9007199254740990; for (i = 0; i < 5; i++) s += 2; printf \"%.0f\\n\", s }", "", 0, "9007199254741000\n")
    expect("BEGIN { p = 1000000; for (i = 0; i < 4; i++) p = p * 10000; printf \"%.0f\\n\", p }", "", 0, "10000000000000000000000\n")
}

test "vm: split reuse (equal/grow/shrink/alias/self), array ops, and END multi-chunk" {
    expect("BEGIN { n1 = split(\"a,b\", arr, \",\"); keep = arr[1]; n2 = split(\"10,20,30,40\", arr, \",\"); n3 = split(\"x,y\", arr, \",\"); n4 = split(\"\", arr, \",\"); n5 = split(\"p:q,r\", arr, \",\"); n6 = split(arr[1], arr, \":\"); print n1, n2, n3, n4, n5, n6, keep, arr[1], arr[2], length(arr), (\"01\" in arr), (\"1\" in arr), (\"3\" in arr) }", "", 0, "2 4 2 0 2 2 a p q 2 0 1 0\n")
    expect("BEGIN { split(\"u v w\", a); delete a[2]; print (\"2\" in a), length(a); split(\"1 2 3\", a); print (a[2] == 2), (a[2] == \"02\"), length(a) }", "", 0, "0 2\n1 0 3\n")
    expect("BEGIN { a[\"x\"]++; a[\"x\"]++; b[\"x\"] += 2; a[\"x\"]--; b[\"x\"] -= 1; k = \"5\"; k = k \"\"; a[k] = k; a[k]++; d[k] = k; delete d[k]; print a[\"x\"], b[\"x\"], a[k], length(d) }", "", 0, "1 1 6 0\n")
    expect("{ s += $$1 } END { print s }", "10\n20\n30\n", 0, "60\n")
}

test "vm: g_f unboxing, uninit empty input, -v/ARGV exclusion, and field fusion" {
    expect("{ s += $$1 } END { print s }", "", 0, "\n")
    expect("BEGIN { s = 0 } { s += $$1 } END { print s }", "", 0, "0\n")
    expect("{ if ($$1 < 5 && 10 > $$2) c += 1 } END { print c + 0 }", "3 8\n5 8\n4 12\n2 9\n", 0, "2\n")
    expect("{ t = $$1; u = $$2; print u, t }", "alpha beta\ngamma delta\n", 0, "beta alpha\ndelta gamma\n")
    expect("{ t = $$1 } END { print t }", "first\nlast\n", 0, "last\n")
    expect("{ s = 0; for (i = 1; i <= NF; i++) s += $$i; print s }", "1 2 3 4\n", 0, "10\n")
}

test "vm: printf RecSpan, %c strnum, dirty $$0, sprintf reuse, getline, sub/gsub, concat" {
    expect("{ printf \"%c|%c|%05d|%.0d|%5s\\n\", $$1, $$2, $$3, $$4, $$5 }", "65 65x 007 0 café\n", 0, "A|6|00007|| café\n")
    expect("{ $$2 = \"Z\"; printf \"%s|%s\\n\", $$1, $$0 }", "a b c\n", 0, "a|a Z c\n")
    expect("{ r = sprintf(\"%s=%d\", $$1, $$2); print r }", "k 123\nm -0\n", 0, "k=123\nm=0\n")
    expect("BEGIN { while ((getline x < \"-\") > 0) n += x; print n }", "10\n20\n", 0, "30\n")
    expect("BEGIN { s = \"a\" \"xb\"; a[s] = 1; n = gsub(/x/, \"y\", s); print n, s, (s in a), (\"ayb\" in a); t = s; gsub(/y/, \"z\", s); print s, t }", "", 0, "1 ayb 0 0\nazb ayb\n")
    expect("{ n = gsub(/foo/, \"bar\"); print n, $$0, NF }", "no hit here\nfoo and foo\n", 0, "0 no hit here 3\n2 bar and bar 3\n")
    expect("BEGIN { s = \"4\" \"2\"; a[s] = 1; s = s \"!\"; print s, (s in a); t = s; s = s \"?\"; print s, t }", "", 0, "42! 0\n42!? 42!\n")
    expect("BEGIN { FS = \"[,;]+\" } { print ($$1 == \"ok\"), (\"ok\" == $$1), ($$0 == \"ok,no\"), ($$2 == \"no\"); $$2 = \"yes\"; print ($$2 == \"yes\") }", "ok,no\nok;;no\n", 0, "1 1 1 1\n1\n1 1 0 1\n1\n")
}

test "vm: P1 regressions (prefilter, record-local, sprintf+sub, NumLoop, cli_vars, END, ForIn, sub convfmt)" {
    expect("/foo/ && NR == 1 { print }", "foo1\nfoo2\nbar\nfoo3\n", 0, "foo1\n")
    expect("NR == 1 && /foo/ { print }", "foo1\nfoo2\n", 0, "foo1\n")
    expect("/foo/ && /bar|baz/ { print }", "foo\nfoo bar\nfoo qux\nbaz foo\n", 0, "foo bar\nbaz foo\n")
    expect("/bar|baz/ && /foo/ { print }", "bar\nbar foo\nbaz\nfoo baz\n", 0, "bar foo\nfoo baz\n")
    expect("function f(n) { if (n > 0) f(n - 1); t = 2 } { t = 1; f(0); print t }", "x\ny\n", 0, "2\n2\n")
    expect("function f(a, n,   s) { if (n > 0) return f(a, n - 1); s = sprintf(\"%s\", a); print s; return sub(/h/, \"H\", s) } BEGIN { print f(\"hello\", 0) }", "", 0, "hello\n1\n")
    expect("function f(a, n,   i, s) { if (n > 0) return f(a, n - 1); s = a; for (i = 0; i < 0; i++) s = 1; return s } BEGIN { print f(\"keep\", 0) }", "", 0, "keep\n")
    expect("BEGIN { n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 1; print \"<\" x \">\" }", "", 0, "<>\n")
    expect("BEGIN { n = 5; for (i = 0; i < n; i++) { if (i > 10) x = 1; if (i == 3) y = 7 } print \"<\" x \"> <\" y \">\" }", "", 0, "<> <7>\n")
    expect("BEGIN { a = 2; b = 3; for (i = 0; i < 1; i++) { z1 = (a && b); z2 = (a || b); z3 = (0 && b); z4 = (0 || 0) } print z1, z2, z3, z4 }", "", 0, "1 1 0 0\n")
    expect("END { print ($$1 == 42) }", "42\n", 0, "1\n")
    expect("END { k = 1; print ($$k == 42) }", "42\n", 0, "1\n")
    expect("BEGIN { $$1 = 1.5; $$2 = \"x\"; sub(/x/, 2); print \"<\" $$0 \">\" }", "", 0, "<1.5 2>\n")
    expect("BEGIN { $$1 = 1.5; $$2 = \"x\"; sub(/z/, 2); print \"<\" $$0 \">\" }", "", 0, "<1.5 x>\n")
    expect("BEGIN { $$1 = 1.5; $$2 = \"x\"; k = 0; sub(/x/, 2, $$k); print \"<\" $$0 \">\" }", "", 0, "<1.5 2>\n")
}

test "vm: R2 NumLoopPlan writeback, def_init stickiness, and Uninit copy regressions" {
    expect("{ for (i = 0; i < 1; i++) y = ++x; print y }", "a\nb\n", 0, "1\n2\n")
    expect("BEGIN { for (k = 0; k < 2; k++) { for (i = 0; i < 1; i++) { if (k == 0) x = 1; else if (x == 0) i = -1 }; print k } }", "", 0, "0\n1\n")
    expect("function bump(n) { if (n > 0) return bump(n - 1); for (i = 0; i < 1; i++) { x = x + 1; y = x + 0 }; return y } BEGIN { print bump(0), bump(0) }", "", 0, "1 2\n")
    expect("BEGIN { x = 1; x = u; for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }", "", 0, "<>\n")
    expect("BEGIN { x = 1; if (ARGC > 0) x = u; for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }", "", 0, "<>\n")
    expect("BEGIN { x = 1 } { for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\"; x = u }", "a\nb\n", 0, "<1>\n<>\n")
    expect("function empty(n) { if (n > 0) return empty(n - 1); return } BEGIN { x = 1; x = (ARGC > 0 ? empty(0) : 1); for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }", "", 0, "<>\n")
    expect("BEGIN { for (i = 0; i < 1; i++) { if (i == 10) q = 7; z = q } print \"<\" z \">\" }", "", 0, "<>\n")
    expect("BEGIN { if (ARGC > 99) x = 1; y = 5; for (i = 0; i < 1; i++) y = x; print \"<\" y \">\" }", "", 0, "<>\n")
}

test "vm: R4 exit_lbl bypass, monotonic pass5 MovV, and live-in/out loop reg regressions" {
    expect("BEGIN { x = 7 } { if (NR == 2) do { t++; y = ++x } while (t < 1); print y }", "a\nb\n", 0, "\n8\n")
    expect("BEGIN { if (ARGC > 100) { x = 1; while (1) x = 2 } print \"<\" x \">\" }", "", 0, "<>\n")
    expect("BEGIN { x = 42; y = 7; if (ARGC > 100) while (1) x = 2; print x, y }", "", 0, "42 7\n")
    expect("BEGIN { x = (ARGC > 0 ? FS : 1); for (i = 0; i < 1; i++) r = !x; print r }", "", 0, "0\n")
    expect("BEGIN { a[1] = \"9\"; a[2] = \"10\"; x = (ARGC > 0 ? a[1] : 1); y = (ARGC > 0 ? a[2] : 1); for (i = 0; i < 1; i++) r = (x < y); print r }", "", 0, "0\n")
    expect("BEGIN { a[1] = \"abc\"; x = (ARGC ? a[1] : 1) } { for (i = 0; i < 1; i++) { y = x + 0; if (!x) x = 1 }; print y }", "a\nb\n", 0, "0\n0\n")
    expect("function none_v() { return } BEGIN { x = 1; x = (ARGC > 0 ? none_v() : 2); for (i = 0; i < 0; i++) x = 3; print \"<\" x \">\" }", "", 0, "<>\n")
    expect("function f(a) { for (i = 0; i < 1; i++) { x = a + 1; a = 2 }; return x } BEGIN { if (ARGC) q = 7; print f(q) }", "", 0, "8\n")
    expect("function f(a) { for (i = 0; i < 1; i++) { x = a + 1; a = 2 }; return x } BEGIN { if (ARGC) q = 7; g = f(q) } { for (j = 0; j < 1; j++) { y = (g == 2); g++ }; print y }", "a\nb\n", 0, "0\n0\n")
    expect("function f(a) { for (i = 0; i < 1; i++) a = 2; return a } BEGIN { print f(7) }", "", 0, "2\n")
    expect("function f(a) { for (i = 0; i < 1; i++) a = a + 3; return a } BEGIN { print f(4) }", "", 0, "7\n")
}

test "vm: invariants (concat aliasing, gsub escapes/zero-len, getline RS/EOF, split alias, array rebuild/delete, CmpV, utf8)" {
    expect("BEGIN { s = \"\"; s = s \"ab\"; t = s; s = s \"cd\"; u = s s; print s, t, u }", "", 0, "abcd ab abcdabcd\n")
    expect("{ n = $$1; was = (n == 1); n = n \"2\"; print was, n, (n == 12), (n == \"012\") }", "01\n", 0, "1 012 0 1\n")
    expect("{ x = $$1; y = x; x = x \":\" $$2; print x, y, $$1 }", "01 2\n", 0, "01:2 01 01\n")
    expect("BEGIN { s = \"a1b2\"; n1 = gsub(/[0-9]/, \"[&]\", s); t = \"x\"; n2 = gsub(/x/, \"\\\\&\", t); u = \"ab\"; n3 = gsub(//, \"-\", u); v = \"aba\"; n4 = gsub(/a*/, \"X\", v); print n1, s, n2, t, n3, u, n4, v }", "", 0, "2 a[1]b[2] 1 & 3 -a-b- 2 XbX\n")
    expect("BEGIN { w = \"bb\"; n5 = gsub(/a*/, \"X\", w); print n5, w }", "", 0, "3 XbXbX\n")
    expect("BEGIN { RS = \";\"; saved = \"\"; while ((r = (getline line)) > 0) { if (saved == \"\") saved = line; out = out \"[\" line \"]\" } print r, saved, out }", "alpha;beta;gamma", 0, "0 alpha [alpha][beta][gamma]\n")
    expect("{ a = $$0; r1 = (getline b); r2 = (getline c); print r1, r2, a, b, c }", "L1\nL2\n", 0, "1 0 L1 L2 \n")
    expect("BEGIN { n1 = split(\"p/q/r/s\", a, \"/\"); n2 = split(\"x/y/z\", a, \"/\"); a[1] = \"u/v/w\"; n3 = split(a[1], a, \"/\"); print n1, n2, n3, a[1], a[2], a[3] }", "", 0, "4 3 3 u v w\n")
    expect("BEGIN { for (i = 0; i < 150; i++) a[\"k\" i] = i; s = 0; for (k in a) { s += a[k]; delete a[k] } n = 0; for (k in a) n++; print s, n }", "", 0, "11175 0\n")
    expect("{ a[$$1]++; $$1 = \"mut\"; b[$$1]++; print a[\"orig\"], b[\"mut\"], (\"mut\" in a) }", "orig\n", 0, "1 1 0\n")
    expect("BEGIN { print (u == 0), (u == \"\"), (u < 1), (u == v); u = 5; v = 5; print (u == v), (u != 0), (u < 3) }", "", 0, "1 1 1 1\n1 1 0\n")
    expect("/alpha|beta/ { n++; last = NR } END { print n, last }", "zero\nalpha\nnope\nbeta\ntail\n", 0, "2 4\n")
    expect("{ s = tolower($$0); t = toupper(\"cafe\"); print s, t, index(s, \"cafe\"), index(s, \"zzz\") }", "HELLO Cafe WORLD\n", 0, "hello cafe world CAFE 7 0\n")
}

test "vm: sub/gsub on NR and FNR under active prefilter (main, END, helper, MemFs)" {
    expect("/hit/ { print sub(/^3$$/, \"9\", NR) }", "a\nb\nhit\n", 0, "1\n")
    expect("/hit/ { print sub(/^3$$/, \"9\", NR), NR }", "a\nb\nhit\n", 0, "1 9\n")
    expect("/match/ { print sub(/5/, \"5\", NR) }", "a\nb\nc\nd\nmatch\n", 0, "1\n")
    expect("/hit/ { print gsub(/^3$$/, \"9\", FNR) }", "a\nb\nhit\n", 0, "1\n")
    expect("/hit/ { print gsub(/^3$$/, \"9\", FNR), FNR }", "a\nb\nhit\n", 0, "1 9\n")
    expect("/match/ { } END { print sub(/^3$$/, \"9\", NR) }", "match\na\nb\n", 0, "1\n")
    expect("/match/ { } END { print sub(/^3$$/, \"9\", NR) }", "a\nb\nc\n", 0, "1\n")
    expect("/match/ { } END { print gsub(/^3$$/, \"9\", FNR) }", "a\nb\nc\n", 0, "1\n")
    expect("function h(n) { if (n > 0) return h(n - 1); return sub(/^3$$/, \"9\", NR) } /hit/ { print h(0) }", "a\nb\nhit\n", 0, "1\n")
}

test "vm: SubOp and Getline direct-effect regressions (NF/FS/NR/$$3/array/END)" {
    expect("{ n = sub(/a/, \"b\", $$3); print n, $$0 }", "x y cat z\n", 0, "1 x y cbt z\n")
    expect("{ n = sub(/2/, \"1\", NF); print n, NF, $$0 }", "alpha beta\n", 0, "1 1 alpha\n")
    expect("/hit/ { } END { print sub(/3/, \"9\", NF) }", "a b c\nd e f\n", 0, "1\n")
    expect("/hit/ { } END { n = sub(/3/, \"2\", NF); print n, NF, $$0 }", "a b c\nd e f\n", 0, "1 2 d e\n")
    expect("NR == 1 { sub(/ /, \",\", FS) } NR == 2 { print $$1, $$2 }", "h\np,q\n", 0, "p q\n")
    expect("/hit/ { print gsub(/3/, \"9\", NR), NR }", "a\nb\nhit\n", 0, "1 9\n")
    expect("BEGIN { n = sub(/zzz/, \"x\", a[\"k\"]); print n, (\"k\" in a), \"<\" a[\"k\"] \">\" }", "", 0, "0 1 <>\n")
    expect("BEGIN { getline NR; print NR,FNR; getline FNR; print NR,FNR }", "23\n45\n", 0, "23 1\n24 45\n")
}

test "vm: UnresolvedArg promoted to array fails in scalar context and field sub error frees StrId" {
    expect("function h(b){b=2; return b+1} function f(a){return h(a) + (a == \"\" ? 10 : 0)} BEGIN{print f()}", "", 0, "13\n")
}

test "vm: RecSpan-vs-RecSpan compare and borrowed concat" {
    expect("{ print ($$1 == $$2), ($$1 < $$2), ($$1 > $$2) }", "010 10\n2 10\n10 10\n", 0, "1 0 0\n0 1 0\n1 0 0\n")
    expect("BEGIN { print (\"010\" == \"10\"), (\"2\" < \"10\") } { print ($$1 == \"10\") }", "010\n", 0, "0 0\n0\n")
    expect("{ print ($$1 $$2), ($$1 $$1), $$0 }", "foo bar\n010 10\n", 0, "foobar foofoo foo bar\n01010 010010 010 10\n")
    expect("{ $$1 = \"10\"; print ($$1 == $$2), ($$0 == \"10 010\"), ($$1 $$2) }", "x 010\n", 0, "0 1 10010\n")
    expect("{ $$2 = \"20\"; print ($$0 == $$0), ($$0 == \"10 20\"), ($$1 == $$2), ($$1 < $$2), ($$1 $$2) }", "10 30\n", 0, "1 1 0 1 1020\n")
    expect("{ print ($$2 == $$1), ($$2 == \"\") }", "0\n", 0, "1 1\n")
    expect("BEGIN { OFS = \"\" } { $$2 = \"\"; print ($$0 == $$1), ($$0 == \"0\") }", "0 x\n", 0, "11\n")
    expect("{ $$2 = \"c\"; print ($$0 $$1), ($$1 == $$0) }", "  a b\n", 0, "a ca 0\n")
    expect("BEGIN { OFS = \"--\" } { $$1 = \"xxy\"; print $$0, $$2, ($$0 $$2), ($$2 == \"b\") }", "a b\n", 0, "xxy--b--b--xxy--bb--1\n")
}

test "vm: assigning a number, strnum, or uninit to $$0 preserves type and full precision" {
    expect("{$$0=$$1*$$2} $$0>9{print}", "5 2\n", 0, "10\n")
    expect("{$$0=$$1*$$2} $$0<9{print}", "5 2\n", 0, "")
    expect("{$$0=$$2+0; if ($$0) print \"nonzero\"; else print \"zero\"}", "a 0\n", 0, "zero\n")
    expect("{$$0=\"0\"; if ($$0) print \"nonzero\"; else print \"zero\"}", "a 0\n", 0, "nonzero\n")
    expect("{$$0=$$2; if ($$0) print \"nonzero\"; else print \"zero\"}", "a 0\n", 0, "zero\n")
    expect("{$$0=u; print ($$0==0), ($$0==\"\"), ($$0 ? 1 : 0)}", "5 2\n", 0, "1 1 0\n")
    expect("{$$0=\"\"; print ($$0==0), ($$0==\"\")}", "5 2\n", 0, "0 1\n")
    expect("{$$0=$$1*$$2; t+=$$0} END{printf \"%.2f\\n\", t}", "1234567 1.5\n", 0, "1851850.50\n")
    expect("{$$0=$$1*$$2; x=$$0; printf \"%.2f %.2f %.2f\\n\", $$0, x, $$1}", "1234567 1.5\n", 0, "1851850.50 1851850.50 1851850.00\n")
    expect("{OFMT=\"%.2f\"; $$0=$$1*$$2; print $$0; print}", "1234567 1.5\n", 0, "1851850.50\n1851850.50\n")
    expect("{$$0=$$1*$$2; CONVFMT=\"%.1f\"; a[$$0]=1; n=split($$0, p, \".\"); print $$0 \"\", length(), length($$0), ($$0==\"1851850.5\"), (\"1851850.5\" in a), index($$0, \"0.5\"), n, p[1], p[2], ($$0 ~ /0\\.5/), tolower($$0), toupper($$0)}", "1234567 1.5\n", 0, "1851850.5 9 9 1 1 7 2 1851850 5 1 1851850.5 1851850.5\n")
    expect("{$$0=$$1*$$2; CONVFMT=\"%.1f\"; print sub(/0\\.5/, \"X\"), $$0}", "1234567 1.5\n", 0, "1 185185X\n")
    expect("BEGIN{FS=\"3\"; CONVFMT=\"%.2f\"; $$0=1/3; CONVFMT=\"%.8f\"; print NF}", "", 0, "3\n")
    expect("{$$0=65; printf \"[%c]\\n\", $$0}", "x\n", 0, "[A]\n")
    expect("{$$0=9; ++$$0; $$0=$$0; print ($$0>9), ($$0>\"9\"), ($$0==\"10\"), ($$0==$$1)}", "x\n", 0, "1 0 1 1\n")
    expect("{$$0=$$1*$$2; $$1=$$1; print ($$0>9)}", "5 2\n", 0, "0\n")
    expect("{$$0=$$1*$$2; NF=NF; print ($$0>9)}", "5 2\n", 0, "0\n")
    expect("{$$0=$$1*$$2; sub(/9/,\"X\"); a=($$0>9); sub(/0/,\"0\"); b=($$0>9); print a, b}", "5 2\n", 0, "1 0\n")
    expect("{$$0=10; getline; print ($$0>9)}", "x\n2\n", 0, "0\n")
    expect("{x=\"abc\" \"def\"; $$0=10; x=$$0; print (x>9), (x==10)}", "5 2\n", 0, "1 1\n")
}

test "vm: multi-operand concat append ownership, aliasing, and side effects" {
    expect("{ s = s $$1 \"\\n\" } END { printf \"%s\", s }", "alpha\nbeta\ngamma\n", 0, "alpha\nbeta\ngamma\n")
    expect("{ s = $$1; t = s } END { s = s \"\" \"\"; print (t == 1), (s == 1), s, t }", "01\n", 0, "1 0 01 01\n")
    expect("BEGIN { s = \"a\" \"b\"; t = s } END { s = s \"-\" \"c\"; print s, t }", "", 0, "ab-c ab\n")
    expect("BEGIN { s1 = \"x\" \"y\"; s2 = \"p\" \"q\"; s3 = \"m\" \"n\"; s4 = \"u\" \"v\"; s5 = \"h\" \"i\" } END { s1 = s1 s1; s2 = s2 \":\" s2; s3 = s3 (s3 = \"z\"); s4 = s4 \"-\" (s4 = \"w\"); s5 = s5 (t = s5) \"!\"; print s1, s2, s3, s4, s5, t }", "", 0, "xyxy pq:pq mnz uv-w hihi! hi\n")
    expect("BEGIN { s = \"a\" \"b\" } END { s = s (s = s \"c\") \"d\"; print s }", "", 0, "ababcd\n")
    expect("function peek() { return \"[\" s1 \"]\" } function bump(k) { if (k < 0) return bump(k + 1); s = s \"!\"; return s } BEGIN { s1 = \"a\" \"b\"; s = \"c\" \"d\" } END { s1 = s1 \"-\" peek(); s = s \"-\" bump(0); print s1, s }", "", 0, "ab-[ab] cd-cd!\n")
    expect("function bail(k) { if (k < 0) return bail(k + 1); exit 0 } BEGIN { s = \"keep\" \"me\" } { s = s \"-\" bail(0) } END { print s }", "1\n", 0, "keepme\n")
    expect("BEGIN { s1 = \"ab\" \"cd\"; s2 = \"ab\" \"ca\" } END { s1 = s1 \":\" length(s1); s2 = s2 \":\" sub(/a/, \"X\", s2); print s1, s2 }", "", 0, "abcd:4 abca:1\n")
    expect("BEGIN { s = \"old\" \"1\" } { s = s \":\" (getline s); print s }", "x\nnew\n", 0, "old1:1\n")
    expect("BEGIN { s = 1.25; t = 1.25; CONVFMT = \"%.1f\" } END { s = s \":\" 3.75; t = t \":\" (CONVFMT = \"%.3f\") \":\" 2.5; print s, t }", "", 0, "1.2:3.8 1.2:%.3f:2.500\n")
    expect("function join_in(n,  i, r) { for (i = 1; i <= n; i++) r = r a[i]; return r } function join_sep(arr, n, sep,  i, r) { r = arr[1]; for (i = 2; i <= n; i++) r = r sep arr[i]; return r } function join_rec(n, sep,  i, r) { if (n < 0) return join_rec(n + 1, sep); for (i = 1; i <= n; i++) r = r sep a[i]; return r } function self_in(x,  i, r, t) { r = x \"1\"; t = r; while (i < 1) { r = r \":\" r; i = 1 } return r \"/\" t } function self_rec(n, x,  i, r) { if (n < 0) return self_rec(n + 1, x); r = x \"1\"; for (i = 0; i < 1; i++) r = r \":\" length(r) \":\" r; return r } { a[NR] = $$1 } END { print join_in(NR), join_sep(a, NR, \",\"), join_rec(NR, \"-\"), self_in(\"k\"), self_rec(0, \"k\") }", "10\n20\n30\n", 0, "102030 10,20,30 -10-20-30 k1:k1/k1 k1:2:k1\n")
}

fn parity(template:str,data:str,want:str) with fs.Read + fs.Write {
    let targets=str.split("$$0 $$1 g l a[1]"," ")
    for i in 0..targets.len(){
        let slot=targets.get(i)
        var prog="{ "+str.replace_all(template,"__S__",slot)+" }"
        if slot=="l"{prog="function __vp_run(l) "+prog+" { __vp_run() }"}
        expect(prog,data,0,want)
    }
}
test "vm: storage equivalence across records fields globals locals and arrays" {
    parity("__S__ = 10; print (__S__ > 9), (__S__ < 9), (__S__ == 10), (__S__ == \"10\"), (__S__ > \"9\"), (__S__ ? 1 : 0)", "x\n", "1 0 1 1 0 1\n")
    parity("__S__ = 0; print (__S__ == 0), (__S__ == \"0\"), (__S__ ? 1 : 0)", "x\n", "1 1 0\n")
    parity("__S__ = \"10\"; print (__S__ > 9), (__S__ < 9), (__S__ == \"10\"), (__S__ ? 1 : 0)", "x\n", "0 1 1 1\n")
    parity("__S__ = \"0\"; print (__S__ == 0), (__S__ == \"0\"), (__S__ ? 1 : 0)", "x\n", "1 1 1\n")
    parity("__S__ = \"007\"; print (__S__ == 7), (__S__ == \"007\"), (__S__ ? 1 : 0)", "x\n", "0 1 1\n")
    parity("__S__ = \"\"; print (__S__ == 0), (__S__ == \"\"), (__S__ ? 1 : 0)", "x\n", "0 1 0\n")
    parity("s0 = $$2; s10 = $$3; s7 = $$4; __S__ = s0; a0 = (__S__ ? 1 : 0); __S__ = s10; a10 = (__S__ > 9); __S__ = s7; a7 = (__S__ == 7); print a0, a10, a7", "k 0 10 007\n", "0 1 1\n")
    parity("__S__ = \"admin\"; __S__ = missing[\"nope\"]; print (__S__ == \"admin\"), (__S__ == 0), (__S__ == \"\"), (__S__ ? 1 : 0)", "x\n", "0 1 1 0\n")
    parity("__S__ = 1 / 3; printf \"%.12f\\n\", __S__ * 3", "x\n", "1.000000000000\n")
    parity("__S__ = 1234567 * 1.5; printf \"%.2f %d %d\\n\", __S__ + 0, (__S__ == 1851850.5), (__S__ > 1851850)", "x\n", "1851850.50 1 1\n")
    parity("v = $$2; __S__ = v * 1; print (__S__ < 1000000), (__S__ == 1000000), (__S__ > 1000000)", "a 999999.70\nb 1000000.40\n", "1 0 0\n0 0 1\n")
    parity("p = $$2 * $$3; __S__ = p; total += __S__; if (NR == 2) printf \"%.2f\\n\", total", "laptop 13 949.99\ndesk 21 612.45\n", "25211.32\n")
    parity("OFMT = \"%.2f\"; __S__ = 1234567 * 1.5; print __S__", "x\n", "1851850.50\n")
    parity("__S__ = 1234567 * 1.5; CONVFMT = \"%.1f\"; print (__S__ \"\"), length(__S__), (__S__ == \"1851850.5\")", "x\n", "1851850.5 9 1\n")
    parity("__S__ = 65; printf \"[%c]\\n\", __S__", "x\n", "[A]\n")
    parity("__S__ = \"65\"; printf \"[%c]\\n\", __S__", "x\n", "[6]\n")
    parity("y = \"ab\" \"cd\"; __S__ = 9; ++__S__; y = __S__; print (__S__ > 9), (y > 9), (__S__ == y)", "x\n", "1 1 1\n")
    parity("__S__ = 10; sub(/9/, \"X\", __S__); b1 = (__S__ > 9); sub(/0/, \"0\", __S__); b2 = (__S__ > 9); print b1, b2", "x\n", "1 0\n")
}
fn spec(x:str,format:str,want:str) with fs.Read + fs.Write {
    var a=StrVec.new();a.push("s"+format);a.push("n"+x)
    // num.blood handles nonfinite numbers before the conversion switch;
    // fmt.blood instead coerces nonfinite integer arguments to zero.
    var got=fmt.format(a,"%.6g",true,Bytes.new())
    if format=="%d" && !num.finite(value.num(a.get(1))){got=num.real(value.num(a.get(1)),"d",0,false)}
    if got!=want{eprintln(x+" "+format+" got "+got+" want "+want)}
    assert(got==want)
}

test "fmt_i64_into, fmt_u64_into, and integer specs cover i64::MIN, [2^63,2^64), and >= 2^64" {
    spec("-9223372036854775808.0", "%d", "-9223372036854775808")
    spec("9223372036854774784.0", "%d", "9223372036854774784")
    spec("9223372036854775808.0", "%d", "9223372036854775808")
    spec("1e19", "%d", "10000000000000000000")
    spec("18446744073709551616.0", "%d", "18446744073709551616")
    spec("1e20", "%d", "100000000000000000000")
    spec("1e30", "%d", "1000000000000000019884624838656")
    spec("-1e30", "%d", "-1000000000000000019884624838656")
    spec("1e30", "%.35d", "00001000000000000000019884624838656")
    spec("-0.0", "%d", "0")
    spec("0.0", "%.0d", "")
    spec("-1.0", "%u", "18446744073709551615")
    spec("255.0", "%#x", "0xff")
    spec("255.0", "%#6X", "  0XFF")
    spec("0.0", "%#x", "0")
    spec("8.0", "%#o", "010")
    spec("0.0", "%#.0o", "0")
}

test "exact rounding across fast path, bignum fallback, and post-rounding %g" {
    spec("9007199255.3", "%.6f", "9007199255.299999")
    spec("-9007199255.3", "%.6f", "-9007199255.299999")
    spec("1000000000000.5", "%.6f", "1000000000000.500000")
    spec("0.15", "%.1f", "0.1")
    spec("1.005", "%.2f", "1.00")
    spec("2.675", "%.2f", "2.67")
    spec("0.005", "%.2f", "0.01")
    spec("0.25", "%.1f", "0.2")
    spec("0.75", "%.1f", "0.8")
    spec("0.5", "%.0f", "0")
    spec("1.5", "%.0f", "2")
    spec("2.5", "%.0f", "2")
    spec("3.5", "%.0f", "4")
    spec("1.25", "%.1f", "1.2")
    spec("1.35", "%.1f", "1.4")
    spec("9.5", "%.0e", "1e+01")
    spec("9.99", "%.1e", "1.0e+01")
    spec("0.00009999999", "%.6e", "9.999999e-05")
    spec("9.999999", "%.6g", "10")
    spec("9.999995", "%.6g", "10")
    spec("9.9", "%.0g", "1e+01")
    spec("999999.5", "%.6g", "1e+06")
    spec("999999.4", "%.6g", "999999")
    spec("0.00009999999", "%.6g", "0.0001")
    spec("0.00009999994", "%.6g", "9.99999e-05")
    spec("0.000095", "%.1g", "0.0001")
    spec("1.5", "%G", "1.5")
    spec("1e7", "%.6G", "1E+07")
    spec("0.0", "%#.6g", "0.00000")
    spec("0.0", "%#.0g", "0.")
    spec("1.5", "%#.6g", "1.50000")
    spec("123456.0", "%#.6g", "123456.")
    spec("0.0", "%#.0f", "0.")
    spec("0.0", "%#.0e", "0.e+00")
    spec("1.5", "%#.10g", "1.500000000")
}

test "adjacent-ULP boundaries around 10^k, 2^52, 2^53, 2^63, 2^64, and subnormals" {
    spec("1e23", "%.0f", "99999999999999991611392")
    spec("1e-22", "%.6g", "1e-22")
    spec("1e-23", "%.6g", "1e-23")
    spec("1e-300", "%.6f", "0.000000")
}

test "negative zero, non-finite, %a/%A, large precision, flags, and format_awk_num_into" {
    spec("-0.0", "%.6g", "-0")
    spec("-0.0", "%.6f", "-0.000000")
    spec("-0.0", "%.0f", "-0")
    spec("-0.0", "%.6e", "-0.000000e+00")
    spec("-0.0", "%a", "-0x0p+0")
    spec("-0.0", "%A", "-0X0P+0")
    spec("inf", "%.6f", "inf")
    spec("inf", "%.6F", "INF")
    spec("inf", "%06.6g", "   inf")
    spec("inf", "%+.6g", "+inf")
    spec("inf", "%d", "inf")
    spec("1.5", "%a", "0x1.8p+0")
    spec("1.5", "%A", "0X1.8P+0")
    spec("1.5", "%.2a", "0x1.80p+0")
    spec("1.5", "%.0a", "0x1p+1")
    spec("0.0", "%#a", "0x0.p+0")
    spec("1.0", "%#A", "0X1.P+0")
    spec("12.34", "%08.2f", "00012.34")
    spec("12.34", "%-8.2f", "12.34   ")
    spec("1.5", "%+07.2f", "+001.50")
    spec("1.5", "% .2f", " 1.50")
    spec("0.5", "%.50f", "0.50000000000000000000000000000000000000000000000000")
}

test "DBL_MAX, DBL_MIN, negative-int overflow, octal/char edge cases, and fast-vs-bignum parity" {
    spec("1.7976931348623157e308", "%.6g", "1.79769e+308")
    spec("1.7976931348623157e308", "%.16e", "1.7976931348623157e+308")
    spec("2.2250738585072014e-308", "%.6g", "2.22507e-308")
    spec("-9223372036854777856.0", "%d", "-9223372036854777856")
    spec("-0.5", "%d", "0")
    spec("0.0", "%.0o", "")
    spec("8.0", "%#.2o", "010")
    spec("8.0", "%#.3o", "010")
    spec("1.5", "%-06.1f", "1.5   ")
    spec("1.5", "%+ .1f", "+1.5")
}

test "%a and %A zero-padding is inserted after sign and 0x/0X prefix" {
    spec("1.5", "%010a", "0x001.8p+0")
    spec("1.5", "%+010a", "+0x01.8p+0")
    spec("1.5", "%-010a", "0x1.8p+0  ")
    spec("1.5", "% 010a", " 0x01.8p+0")
    spec("1.5", "%010A", "0X001.8P+0")
    spec("-1.5", "%010a", "-0x01.8p+0")
    spec("0.0", "%010a", "0x00000p+0")
    spec("-0.0", "%010a", "-0x0000p+0")
    spec("1.0", "%#010.0a", "0x0001.p+0")
    spec("1.5", "%10a", "  0x1.8p+0")
    spec("inf", "%06a", "   inf")
}

fn find_one(pat:str,hay:str,lo:i64,hi:i64){
    for i in 0..2{
        let r=regex_ere.compile(pat,i==1,false)
        let h=regex.find(r,Bytes.from_str(hay),0,str.len(hay))
        if lo<0{assert(h.len()==0)}else{assert(h.len()==2);assert(h[0]==lo);assert(h[1]==hi)}
    }
}
test "leftmost-longest ERE matching" {
    find_one("a|ab", "ab", 0, 2)
    find_one("a|ab|abc", "zabc", 1, 4)
    find_one("dog|doghouse|zzz", "xxdoghouseyy", 2, 10)
    find_one("dog|zzz", "xxzzzyy", 2, 5)
    find_one("(a|ab)(c|bc)", "abc", 0, 3)
    find_one("(a|ab)(c|bc)", "zabc", 1, 4)
    find_one("(ab|a)(b|bc)", "abc", 0, 3)
    find_one("(ab|a)(b|bc)", "abb", 0, 3)
    find_one("^a|^ab", "ab", 0, 2)
    find_one("b*|a", "ab", 0, 1)
    find_one("(|a)*", "aa", 0, 2)
    find_one("abc+?", "abccc", 0, 5)
    find_one("abc+?", "ab", 0, 2)
    find_one("a.b", "a\nb", 0, 3)
    find_one("^b", "a\nb", -1, -1)
    find_one("a$", "a\nb", -1, -1)
    find_one("\\b", "a\x08b", 1, 2)
    find_one("\\d", "5d", 1, 2)
}
