use std.str
use std.fs
use std.sys
use argv
use checks
use ignore

fn has(folder: str,args: str,needle: str) -> bool with fs.Read { str.contains(checks.run(folder,args),needle) }
test "explicit symlink root follows the directory" { assert(has("links","'' alias","alias/keep.txt\n")) }
test "unreadable ignore rows do not end walk" { assert(has("flags","","bad/keep\n") && !has("flags","","bad/ignore\n")) }
test "unstattable link does not answer empty" { assert(!has("links","-te","broken")) }
test "nested and negated rules, ignore and git info exclude" {
    let s = checks.run("ign","")
    assert(!str.contains(s,"gone") && !str.contains(s,"drop.bin") && str.contains(s,"sub/deleted"))
}
test "root ignore files reach rule stack" { assert(!has("ign","","drop.log") && has("ign","-I","drop.log")) }
test "hidden and no-ignore are separate" {
    assert(has("ign","-H",".hidden") && !has("ign","-H","drop.log") && !has("ign","-I",".hidden"))
    assert(has("ign","-u",".hidden"))
}
test "depth bounds empty extension and caps" {
    assert(checks.count("a","--min-depth=2 -d2 -e sh")==2 && checks.count("a","--max-results=2")==2)
    assert(checks.run("a","-te -d1")=="empty/\n")
}
test "walk past 256 levels" { assert(checks.count("deep","-tf end")==1) }
test "quiet and caps stop" { assert(checks.run("a","-q")==""); checks.rejected("a","-q nosuch",1); assert(checks.count("a","-1")==1) }
test "anchored excludes and directory rules" {
    assert(!has("a","-E /src/","main.rs") && has("a","-E /nested/","a.txt"))
    assert(!has("a","-E nested/","a.txt") && has("a","-E *.md/","README.md"))
}
test "no-ignore literal path exact folded and extension" { assert(checks.run("a","-IFp -e RS src/MAIN -i")=="src/main.rs\n") }
test "max depth zero" { assert(checks.count("a","-d0")==0 && checks.count("a","-u --max-depth 0")==0) }
test "fdignore precedence and I" { assert(!has("ign","","build/tool") && has("ign","-I","build/tool")) }
test "fd never reads rgignore" { assert(has("ign","","good\n")) }
test "fdignore whitelist revives ignored hits" { assert(has("ign","","allow.bin") && has("ign","","allow.log")) }
test "child fdignore overrides parent" { assert(has("ign","","sub/deleted") && !has("ign","","sub/other.log")) }
test "ancestor fdignore reaches a root below it" { assert(!has("parent/sub","","a.bin") && has("parent/sub","--no-ignore-parent","a.bin")) }
test "empty is a modifier of f d and l" {
    assert(checks.count("a","-te -tf")==3 && checks.run("a","-te -td")=="empty/\n")
    assert(checks.run("links","-tl -te")=="empty/\nplain\na/keep.txt\na/b/z\n")
}
test "executable over link union follows access" {
    let s = checks.run("links","-tx -tl")
    assert(str.contains(s,"linkrun\n") && str.contains(s,"linkdir\n") && !str.contains(s,"linkplain\n") && !str.contains(s,"broken"))
}
test "exclude negation cannot revive hidden or ignored" {
    assert(!has("ign","-E !drop.log","drop.log") && !has("ign","-E !.hidden",".hidden"))
}
test "thread settings agree across ignore negation and excludes" {
    assert(checks.run("ign","-j1 -E *.log -E !allow.log")==checks.run("ign","-j4 -E *.log -E !allow.log"))
}
test "follow files and directories, cycles and broken links" {
    assert(checks.run("links","-L -tl")=="broken\n")
    let s = checks.run("links","-L"); assert(str.contains(s,"alias/keep.txt") && !str.contains(s,"/up"))
}
test "serial and parallel settings agree with color" {
    assert(checks.run("a","-j1 -c always sh")==checks.run("a","-j4 -c always sh"))
}
test "executable files only" { assert(checks.count("a","-tx")==3 && checks.count("a","-tf -tx")==3) }
test "exec union with explicit nonfiles and empty modifier" {
    assert(has("a","-tx -td","empty/\n") && checks.run("a","-tx -te")=="sub/empty.sh\n")
}
test "exact depth sets both bounds" {
    assert(checks.count("a","--exact-depth=3")==2 && checks.status("--exact-depth=2 -d2")==2)
    assert(checks.status("--exact-depth 2 --min-depth 1")==2)
}
test "prune emits matching directory without entering" {
    let s = checks.run("a","--prune"); assert(str.contains(s,"src/\n") && !str.contains(s,"main.rs"))
}
test "one bad root is nonfatal beside good" {
    checks.rejected("a","'' missing",1); assert(has("a","'' src missing","src/main.rs"))
}
test "size filters keep directories out" {
    assert(checks.count("a","-td -S +0b")==0 && checks.run("a","-S +3b -S -4b")=="src/main.rs\n")
}
test "type names cover all fd kinds" {
    let names = str.split("file directory symlink executable empty socket pipe block-device char-device"," ")
    for i in 0..names.len() { assert(argv.want_of(names.get(i))==str.slice("fdlxespbc",i,i+1)) }
    assert(argv.want_of("dir")=="d" && argv.want_of("z")=="")
}
test "no ignore vcs retains fdignore and ignore" {
    let s = checks.run("ign","--no-ignore-vcs")
    assert(str.contains(s,"gone") && str.contains(s,"drop.log") && !str.contains(s,"drop.bin") && !str.contains(s,"build/"))
}
test "loop skipped with show errors" { assert(!has("links","-L --show-errors","/up")) }
test "execute access uses effective uid class" { assert(checks.run("mode","-tx")=="owner\n") }
test "C displays relative to base" { assert(checks.run("a/src","main")=="main.rs\n") }
test "search path alternative root set" {
    assert(checks.run("a","--search-path src main")=="src/main.rs\n")
    assert(checks.status("--search-path foo x bar")==2)
}
test "custom ignore works even under I" { assert(!has("flags","-I --ignore-file cache/fd-tests/flags/rules","a.txt")) }
test "no ignore parent still detects repository" {
    assert(!has("parent/sub","","a.tmp") && has("parent/sub","--no-ignore-parent","a.tmp"))
}
test "no require git applies gitignore outside repository" {
    assert(has("outside","","a.tmp") && !has("outside","--no-require-git","a.tmp"))
}
test "no hidden and relative path undo earlier flags" {
    assert(!has("a","-H --no-hidden",".hid") && checks.run("a","-a --relative-path main")=="src/main.rs\n")
}
test "ignore contain skips marked directory" { assert(!has("flags","--ignore-contain CACHEDIR.TAG","cache/")) }
test "search path dot keeps prefix" { assert(checks.run("a","--search-path . main")=="./src/main.rs\n") }
test "custom ignore anchored under base" { assert(!has("flags","--ignore-file cache/fd-tests/flags/rules '' sub","c.rs")) }
test "custom whitelist and children under I" {
    let s = checks.run("flags","-I --ignore-file cache/fd-tests/flags/rules")
    assert(str.contains(s,".f\n") && !str.contains(s,"x.txt"))
}
