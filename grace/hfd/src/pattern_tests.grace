use std.str
use std.sys
use std.fs
use std.collections.{Dict}
use argv
use cli
use glob
use pattern
use regex
use size
use changed
use walk
use checks

fn accepts(args: str,t: str) -> bool {
    var o = checks.options(args); var re: Vec[i64] = Vec.new()
    assert(pattern.prepare(mut o,mut re)==0)
    var span: Vec[i64] = Vec.zeroed(2)
    pattern.matches(o,t,re,mut span)
}
test "excludes preserve trailing slash directory and leading slash anchors" {
    assert(glob.verdict("sub/","sub","sub",false,true)==0)
    assert(glob.verdict("sub/","s/sub","sub",true,true)==1)
    assert(glob.verdict("/sub","s/sub","sub",true,true)==0)
}
test "oversized depth or count refuses without trapping" {
    assert(cli.number("18446744073709551615")==0)
    assert(checks.status("-d 18446744073709551616")==2)
    assert(checks.status("--max-results 99999999999999999999")==2)
}
test "literal fixed glob full-path and regex agree with smart case" {
    assert(checks.count("a","-tf readme")==1 && checks.count("a","-stf readme")==0)
    assert(checks.count("a","-Ftf main.rs")==1 && checks.count("a","-gtf *.md")==1)
    assert(checks.count("a","-ptf nested")==2 && checks.count("a","-tf [a-z]+\\.rs")==1)
}
test "short bundles attached equals and long names" {
    let o = checks.options("-HIu -e .rs -d2 --min-depth=1 foo src")
    assert(argv.on(o,"hidden") && argv.on(o,"no-ignore") && argv.num(o,"max-depth",0)==2)
    assert(argv.item(o,"extension",0)=="rs" && o.get("pattern")=="foo" && o.get("root")=="src")
}
test "boolean long flags honor false and reject bogus values" {
    let o = checks.options("-HIq --hidden=false --no-ignore=false --quiet=false --full-path --full-path=false")
    assert(!argv.on(o,"hidden") && !argv.on(o,"no-ignore") && !argv.on(o,"quiet") && !argv.on(o,"full-path"))
    assert(checks.status("--hidden=maybe")==2 && checks.status("--version=false")==2)
}
test "color resolves FORCE_COLOR and NO_COLOR" {
    sys.set_env("FORCE_COLOR","1"); sys.unset_env("NO_COLOR")
    assert(str.contains(checks.run("a","readme"),str.from_byte(27)))
    sys.set_env("NO_COLOR","1"); assert(checks.run("a","readme")=="README.md\n")
    sys.unset_env("NO_COLOR"); sys.unset_env("FORCE_COLOR")
}
test "last flag wins, end of flags, non-letter fold" {
    assert(accepts("-s -i Foo","foo") && !accepts("-i -s foo","Foo"))
    assert(!accepts("-s -i --ignore-case=false foo","Foo"))
    assert(accepts("-F -g *.rs","main.rs") && !accepts("-g -F *.rs","main.rs"))
    assert(accepts("-- --help","--help") && accepts("-F .md","README.MD"))
}
test "extensions repeat with compound suffixes and dotfiles" {
    assert(walk.has_ext("foo.tar.GZ","tar.gz") && walk.has_ext(".x.RS","rs"))
    assert(!walk.has_ext(".rs","rs") && !walk.has_ext("foo",""))
    assert(checks.count("a","-e ..rs -e .MD")==2)
}
test "regex error spans compensate for smart case and files are refused" {
    let r = regex.compile(Bytes.from_str("a["),"ip")
    assert(r[3]!=0 && r[4]==1 && r[5]==2)
    checks.rejected("a","-d0 '' README.md",1)
}
test "separator refusal and explicit dot root" {
    checks.rejected("a","src/main",1); assert(checks.run("a","main .")=="./src/main.rs\n")
}
test "full path reads below the root" { assert(checks.run("a","-p src/main")=="src/main.rs\n") }
test "threads follow and no-follow spellings" {
    let o = checks.options("-j2 --threads=4 -L --no-follow")
    assert(o.get("threads")=="4" && !argv.on(o,"follow"))
}
test "strip cwd prefix bare auto always never and other spellings" {
    assert(!argv.on(checks.options("-0 --strip-cwd-prefix"),"keep"))
    assert(argv.on(checks.options("--strip-cwd-prefix=never"),"keep"))
    assert(checks.status("--strip-cwd-prefix=true")==2)
}
test "one result and max-results read in argv order" {
    assert(checks.options("-1 --max-results 5").get("cap")=="5")
    assert(checks.options("--max-results 5 -1").get("cap")=="1")
    assert(checks.status("--one-result")==2)
}
test "quiet conflicts with max-results but not q1" {
    assert(checks.status("-q1")==0 && checks.status("--has-results --max-results=0")==2)
}
test "size signs decimal binary and required units" {
    assert(size.parse_size("100b")==100 && size.parse_size("+1k")==1000 && size.parse_size("-1KiB")==1024)
    assert(size.parse_size("1Mi")==1048576 && size.parse_size("2gi")==2147483648 && size.parse_size("1Tb")==1000000000000)
    let bad = str.split("100 +100 + 1.5k 1bb 1bib +50a 99999999999999999999b"," ")
    for i in 0..bad.len() { assert(size.parse_size(bad.get(i))<0) }
}
test "size ranges are an inclusive conjunction" {
    assert(size.admits("+100b",100) && size.admits("-2k",2000))
    assert(!size.admits("+100b",99) && !size.admits("-2k",2001))
    assert(checks.count("a","-S +1b -S -1b")==3)
}
test "raw size spellings including signed values" {
    assert(argv.count(checks.options("-S +1k --size -2k"),"size")==2)
    assert(checks.status("-S1k --size=1ki")==0 && checks.status("--size 100")==2)
}
test "multi-term durations and omitted units" {
    assert(changed.cutoff("10min",0)== -600 && changed.cutoff("2 hours",0)== -7200)
    assert(changed.cutoff("1h30m",0)== -5400 && changed.cutoff("1w",0)== -604800)
    assert(changed.cutoff("1M",0)< -9999999999 && changed.cutoff("1",0)< -9999999999)
}
test "compact and zoned dates and epoch seconds" {
    assert(changed.cutoff("20200101",0)==1577836800 && changed.cutoff("2020-01-01T00:00:00Z",0)==1577836800)
    assert(changed.cutoff("2020-01-01T00:00:00+02:00",0)==1577829600)
    assert(changed.cutoff("@1000000000",0)==1000000000 && changed.cutoff("2020-02-30",0)< -9999999999)
}
test "calendar month preserves time of day" {
    assert(changed.cutoff("2h",1600000000)==1599992800)
    assert(changed.cutoff("1mo",1600000000)==changed.parse_date("2020-08-13T12:26:40Z"))
}
test "resolve both change cutoffs and report invalid input" {
    var o = checks.options("--newer @1 --older @2"); assert(changed.resolve(mut o))
    assert(o.get("since")=="1" && o.get("until")=="2")
    o.set("changed-within","oops"); assert(!changed.resolve(mut o))
}
test "changed-within and before filter fresh tree" {
    assert(checks.count("a","--changed-within 2h")>0 && checks.count("a","--changed-before 1d")==0)
}
test "full path matches the absolute subject" { assert(checks.count("a","-p /fd-tests/a/src/main")==1) }
test "span over a longer printed record leaves dot slash alone" {
    assert(str.starts_with(checks.run("a","-pc always src/main ."),"./"+str.from_byte(27)))
}
test "base directory restores the caller" {
    let dir = sys.cwd(); assert(checks.run("a","main")=="src/main.rs\n" && sys.cwd()==dir)
}
test "every and pattern must match" {
    assert(accepts("--and b --and c a","abc") && !accepts("--and b --and x a","abc"))
    assert(accepts("-g --and *b a*","ab") && accepts("-F --and + a","a+"))
}
test "ignore-case folds Unicode" { assert(accepts("-i CAFÉ","café.txt")) }
test "bad flag and bad value" { assert(checks.status("-Z")==2 && checks.status("-t q")==2) }
test "full path with and alone" { assert(checks.count("a","-p --and src/nested/")==2) }
test "Kelvin sign and long s" { assert(accepts("-i k","K") && accepts("-i s","ſ")) }
test "dangling value flags are refused" { assert(checks.status("-e")==2 && checks.status("-S")==2) }
test "huge durations reject cleanly" {
    assert(changed.cutoff("99999999999999999999999h",0)< -9999999999)
    assert(changed.cutoff("@99999999999999999999999",0)< -9999999999)
}
test "strip conflicts with explicit PATH and exec with cap" {
    assert(checks.status("--strip-cwd-prefix=auto foo .")==2 && checks.status("-1 -x echo")==2)
}
test "duration outside the calendar" { assert(changed.cutoff("999999999999d",0)< -9999999999) }
test "unsigned Unix cutoff with a single plus" {
    assert(changed.cutoff("@+100",0)==100 && changed.cutoff("@++1",0)<0 && changed.cutoff("@-1",0)<0)
}
test "fractional duration only for last fixed unit" {
    assert(changed.cutoff("1.5h",0)== -5400 && changed.cutoff("1.5d",0)< -9999999999)
    assert(changed.cutoff("1.5h30m",0)< -9999999999 && changed.cutoff("1.2345678901s",0)< -9999999999)
}
test "huge span returns exit one" { checks.rejected("a","--changed-before 999999999999d",1) }
test "lookaround refused but literal bytes legal" {
    checks.rejected("a","(?!a)",2); assert(accepts("-F (?!a)","(?!a)"))
}
test "Unicode word and digit classes" {
    assert(accepts("^\\w+$","café") && accepts("^\\d+$","１２３") && !accepts("^\\W+$","é"))
}
test "malformed search glob exits one" { checks.rejected("a","-g [z-a]",1); checks.rejected("a","-g {abc",1) }
test "added options and inverses in argv order" {
    let o = checks.options("--search-path x -Ha --relative-path --no-hidden --ignore-file a --ignore-file b --hyper")
    assert(o.get("root")=="x" && !argv.on(o,"hidden") && !argv.on(o,"absolute-path"))
    assert(argv.count(o,"ignore-file")==2 && o.get("hyperlink")=="auto")
}
test "contradictory spellings exit two" {
    assert(checks.status("--exact -g")==2 && checks.status("--format {} -l")==2 && checks.status("--batch-size=2")==2)
}
test "malformed excludes exit two" { assert(checks.status("-E [")==2) }
test "exact fixed and explicit regex" {
    assert(!accepts("--exact foo","foobar") && accepts("-F foo","foobar") && accepts("-g --regex ^foo","foobar"))
}
test "and end-to-end" { assert(checks.run("cmd","--and b ^a[abq]")=="ab\n") }
test "changed date aliases" { assert(checks.run("a","--older @0")==checks.run("a","--changed-before @0")) }
test "regex restores and regex engine" { assert(accepts("-g --regex --and b+ a","ab") && !accepts("-g --regex --and b+ a","aq")) }
test "raw bundles after end of flags" {
    let o = checks.options("-HIers -- -weird --root"); assert(o.get("pattern")=="-weird" && o.get("root")=="--root")
    assert(argv.item(o,"extension",0)=="rs")
}
test "scanner reads spec arity" {
    var names = Dict.new(); var values = Dict.new(); var longs = StrVec.new(); cli.spec(mut names,mut values,mut longs)
    for i in 0..longs.len() { let k = longs.get(i); assert(names.get("--"+k)==k) }
    assert(values.contains(names.get("-t")) && !values.contains(names.get("-L")))
}
test "prune conflicts with size or exact-depth but not independent bounds" {
    assert(checks.status("--prune -S 1k")==2 && checks.status("--prune --exact-depth 2")==2)
    assert(checks.status("--prune -d2 --min-depth=2")==0)
}
