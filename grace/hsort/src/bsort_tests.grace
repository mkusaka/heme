use std.str
use cli
use types
use key
use compare
use radix
use engine
use external
use argv
use fixtures
use version
use std.fs
use std.sys

fn options(flags: str) -> Vec[i64] {
    var o: Vec[i64] = Vec.zeroed(10)
    var files = StrVec.new()
    var out = StrVec.new()
    let words = str.split("hsort "+flags," ")
    assert(cli.cli_parse_raw_args(words,o,files,out)==0)
    o
}
fn field(flags: str, i: i64) -> i64 {
    let o = options(flags)
    o[i]
}
fn span(text: str, def: str, sep: i64, lo: i64, hi: i64) {
    var d = Bytes.from_str(text)
    var s: Vec[i64] = Vec.new()
    var o: Vec[i64] = Vec.zeroed(10)
    o[1] = sep
    cli.cli_parse_key(def,o)
    key.key_extract(d,0,d.len(),o,10,11,s)
    assert(s[0]==lo && s[1]==hi)
}
fn pair(f: i64, a: str, b: str) -> i64 {
    var d = Bytes.from_str(a+b)
    var o: Vec[i64] = Vec.zeroed(10)
    o[1] = -1
    o[4] = 1
    cli.cli_parse_key("1",o)
    o[14] = f
    var s: Vec[i64] = Vec.new()
    let n = str.len(a)
    let end = d.len()
    s.push(0); s.push(n)
    key.key_extract(d,0,n,o,10,11,s)
    s.push(n); s.push(end)
    key.key_extract(d,n,end,o,10,11,s)
    compare.cmp_slices_full(d,s,o,0,4)
}
fn sorted(text: str, flags: str, want: str) {
    var d = Bytes.from_str(text)
    let o = options(flags)
    var s: Vec[i64] = Vec.new()
    var a: Vec[i64] = Vec.new()
    let n = d.len()
    radix.rdx_index(d,o,s,a)
    radix.rdx_sort(d,s,o,a)
    let got = engine.eng_gather(d,s,o,a,n)
    assert(str.eq(got.to_str(),want))
}
test "default options and short and long ordering flags" {
    let o = options("")
    assert(o[0]==0 && o[1]==-1 && o[2]==10 && o[8]==16)
    for i in 3..8 { assert(o[i]==0) }
    assert(field("-nr",0)==576 && field("-b",0)==3072)
    assert(field("-g",0)==4 && field("-h",0)==8 && field("-M",0)==32)
    assert(field("-V",0)==256 && field("-R",0)==128)
    assert(field("--sort=general-numeric",0)==4 && field("--sort=human",0)==8)
    assert(field("--sort=m",0)==32 && field("--sort=n",0)==64)
    assert(field("--sort=r",0)==128 && field("--sort=v",0)==256)
    assert(field("--check=silent",3)==2 && field("--check=d",3)==1)
    assert(field("-k1,2b",14)==2048 && field("-k2b,3",14)==1024)
}
test "key bounds modifiers inheritance and plus" {
    assert(field("-n -k2r",14)==512 && field("-n -k2",14)==64)
    let m = options("-f -k1 -k2n -k3,4d")
    assert(m[14]==2 && m[19]==64 && m[24]==1)
    let k = options("-k2.3,4.5n")
    assert(k[10]==2 && k[11]==3 && k[12]==4 && k[13]==5 && k[14]==64)
    var o: Vec[i64] = Vec.zeroed(10)
    cli.cli_parse_key(" +2.+1b, +3.0",o)
    assert(o[10]==2 && o[11]==1 && o[12]==3 && o[13]==0 && o[14]==1024)
    assert(field("-k1dfi",14)==19)
}
test "separator output and double dash operands" {
    assert(field("-t, -t,",1)==44 && field("-t \\0",1)==0 && field("--field-separator=:",1)==58)
    var o: Vec[i64] = Vec.zeroed(10)
    var files = StrVec.new()
    var out = StrVec.new()
    let words = str.split("hsort -oa --output=a -- -n --help - -file"," ")
    assert(cli.cli_parse_raw_args(words,o,files,out)==0)
    assert(str.eq(out.get(0),"a") && files.len()==4 && str.eq(files.get(1),"--help") && str.eq(files.get(2),"-"))
}
test "buffer size suffixes percent and worker counts" {
    assert(field("-S1K -S2K",7)==2048 && field("-S2M",7)==2097152)
    assert(field("-S1G",7)==1073741824 && field("-S3",7)==3072 && field("-S7b",7)==7)
    assert(field("-S1%",7)==171798691 && field("-S25%",7)==4294967296)
    assert(field("--parallel=+2",9)==2 && field("--batch-size=8",8)==8)
}
test "default merge batch caps at available descriptors" {
    assert(cli.cli_max_batch(0)==0 && cli.cli_max_batch(6)==0)
    assert(cli.cli_max_batch(7)==1 && cli.cli_max_batch(8)==2)
    assert(cli.cli_max_batch(10)==4 && cli.cli_max_batch(21)==15)
    assert(cli.cli_max_batch(22)==16 && cli.cli_max_batch(1024)==1018)
    assert(cli.cli_default_batch(15)==15 && cli.cli_default_batch(1018)==16)
}
test "option table and prefix resolution" {
    let names = types.names()
    assert(names.len()==30 && str.len(types.codes())==30)
    assert(field("--rev",0)==512 && field("--stab",4)==1 && field("--un",5)==1)
    assert(field("--zero",2)==0 && field("--mer",6)==1)
}
test "key extraction blank and separator spans" {
    span("aa bb cc","2",-1,2,8)
    span("aa bb cc","1,1",-1,0,2)
    span("aa bb cc","2,2",-1,2,5)
    span("aa bb cc","2,1",-1,2,2)
    span("aa   bb cc","2b",-1,5,10)
    span("alpha beta","2.2,2.3",-1,6,8)
    span("aa","9",-1,2,2)
    span("aa:bb:cc","2",58,3,8)
    span("aa:bb:cc","2,2",58,3,5)
    span("aa bb cc dd","2,4",-1,2,11)
    span("aa bb cc dd","2.2,1",-1,3,3)
    span("aa:bb:cc:dd","2,4",58,3,11)
    span("aa:bb:cc:dd","2.2,2",58,4,5)
    span("aa:bb:cc:dd","4,2",58,9,9)
}
test "all 256 ASCII classifications" {
    for x in 0..256 {
        let letter = (x>=65 && x<=90) || (x>=97 && x<=122)
        let num = x>=48 && x<=57
        assert(key.alpha(x)==letter && key.digit(x)==num)
        assert(key.key_ignored(x,16)==(x<32 || x>126))
        assert(key.key_ignored(x,1)==!(letter || num || x==9 || x==10 || x==32))
        if x>=97 && x<=122 { assert(key.upper(x)==x-32) } else { assert(key.upper(x)==x) }
    }
}
test "filter and fold across text version and seeded hash" {
    assert(pair(3,"A-b!","ab")==0 && pair(18,"Ab\t","aB")==0)
    assert(pair(259,"B~10","b2")>0)
    assert(pair(131,"b:8","B8")==0)
    for n in 0..42 { assert(pair(2,str.repeat("a",n),str.repeat("A",n))==0) }
}
test "seed stable random compares antisymmetrically" {
    assert(pair(128,"alpha","alpha")==0)
    let ab = pair(128,"alpha","beta")
    assert(ab!=0 && ab==0-pair(128,"beta","alpha") && ab==pair(128,"alpha","beta"))
}
test "comparator order table: bytes fold numeric general human version month" {
    let cases = fixtures.cmp_order_cases()
    assert(cases.len()==328)
    for i in 0..82 {
        let k = i*4
        let f = str.parse_i64_or(cases.get(k),-1)
        let r = pair(f,cases.get(k+1),cases.get(k+2))
        let sign = str.parse_i64_or(cases.get(k+3),9)
        assert((r==0 && sign==0) || r*sign>0)
    }
    let big = "12345678901234567890123456789012345678901234567890"
    let bigger = "12345678901234567890123456789012345678901234567891"
    assert(pair(64,big,bigger)<0 && pair(64,bigger,big)>0 && pair(64,big,big)==0)
    assert(pair(64,big+".0000000001",big+".0000000002")<0)
}
test "radix whole-line modes numeric values and field ties" {
    let cases = fixtures.radix_1flag_cases()
    assert(cases.len()==24)
    for i in 0..8 { sorted(cases.get(3*i+1),cases.get(3*i),cases.get(3*i+2)) }
    sorted("b\na\nc\n","","a\nb\nc\n")
    sorted("B\na\nA\nb\n","-fs","a\nA\nB\nb\n")
    sorted("x:2:z\ny:1:z\nx:1:z\n","-t: -k2,2","x:1:z\ny:1:z\nx:2:z\n")
}
fn seeded(flags: str, seed: i64) {
    let o = options(flags)
    var d = Bytes.new()
    var state = seed
    for i in 0..161 {
        state = (state*48271)%2147483647
        d.push_str(str.from_i64(state%17))
        d.push(58)
        d.push(65+state%4)
        d.push(58)
        d.push_str(str.from_i64(state%61))
        d.push(10)
    }
    var s: Vec[i64] = Vec.new()
    var a: Vec[i64] = Vec.new()
    radix.rdx_index(d,o,s,a)
    var refrows: Vec[i64] = Vec.new()
    for i in 0..a.len() {
        let x = a[i]
        refrows.push(x)
        var j = i
        while j>0 && compare.cmp_slices_full(d,s,o,x,refrows[j-1])<0 {
            refrows[j] = refrows[j-1]
            j -= 1
        }
        refrows[j] = x
    }
    radix.rdx_sort(d,s,o,a)
    for i in 0..a.len() { assert(a[i]==refrows[i]) }
}
test "seeded radix matches stable comparison sort across modes" {
    let flags = str.split("-r -n -g -h -V -M -fs -u -d -i -R -b"," ")
    for i in 0..flags.len() { seeded(flags.get(i),i+1) }
}
test "seeded multi-key radix matches comparison sort" {
    for i in 1..12 {
        seeded("-s -t: -k2,2 -k1,1nr -k3,3",i)
        seeded("-u -t: -k1,1 -k3,3g",i)
    }
}
test "radix multi-key tie refinement beyond eight bytes" {
    sorted(str.repeat("abcdefghB:9:z\nabcdefghA:1:y\nabcdefghA:2:x\nabcdefghA:02:w\n",40),"-u -t: -k1,1 -k2,2nr","abcdefghA:2:x\nabcdefghA:1:y\nabcdefghB:9:z\n")
    sorted(str.repeat("1.00002:0\n1.00001:9\n",40),"-u -t: -k1,1n -k2,2n","1.00001:9\n1.00002:0\n")
}
test "radix index and gather retain NULs and delimiters" {
    var d = Bytes.new()
    d.push(97); d.push(0); d.push(10); d.push(97); d.push(10)
    let o = options("")
    var s: Vec[i64] = Vec.new()
    var a: Vec[i64] = Vec.new()
    radix.rdx_index(d,o,s,a)
    assert(a.len()==2 && s[1]==2 && s[4]==3)
    radix.rdx_sort(d,s,o,a)
    let got = engine.eng_gather(d,s,o,a,5)
    assert(got.len()==5 && got[1]==10 && got[3]==0 && got[4]==10)
}
test "presorted and reversed fast paths" {
    sorted("a\nb\nc\n","","a\nb\nc\n")
    sorted("c\nb\na\n","","a\nb\nc\n")
    sorted("c\nB\nb\na\n","-fs","a\nB\nb\nc\n")
}
test "tournament deduplication keeps first occurrence" {
    var d = Bytes.from_str("A\nc\na\nb\nB\nd\n")
    let o = options("-mfu --batch-size=2")
    var s: Vec[i64] = Vec.new()
    var a: Vec[i64] = Vec.new()
    radix.rdx_index(d,o,s,a)
    var cuts: Vec[i64] = Vec.new()
    cuts.push(2); cuts.push(4); cuts.push(6)
    external.ext_merge_files(d,s,o,cuts,a)
    let got = engine.eng_gather(d,s,o,a,12)
    assert(str.eq(got.to_str(),"A\nb\nc\nd\n"))
}
test "decimal rounding and extended precision boundaries" {
    for i in 0..651 {
        let e = str.from_i64(i-325)
        assert(pair(4,"123456789012345e"+e,"12345678901234.5e"+str.from_i64(i-324))==0)
    }
    assert(pair(4,"1e5000","inf")==0 && pair(4,"1e-5000","0")==0)
    assert(pair(4,"3.36210314311209350626e-4932","0x1p-16382")==0)
}
test "version packer codes and human and month order" {
    assert(version.rdx_ver_code(48)==0 && version.rdx_ver_code(57)==0)
    assert(version.rdx_ver_code(126)==5 && version.rdx_ver_code(46)==174 && version.rdx_ver_code(255)==255)
    assert(pair(8,"1k","1K")==0 && pair(8,"1m","1M")<0 && pair(10,"1m","1M")==0)
    let names = str.split("zzz JAN FEB MAR APR MAY JUN JUL AUG SEP OCT NOV DEC"," ")
    for j in 0..names.len() { assert(key.cmp_month_val(Bytes.from_str(names.get(j)),0,3)==j) }
    let d = Bytes.from_str("a0a")
    assert(version.rdx_version_0(d,0,2)==version.rdx_version_0(d,2,3))
}
test "engine gather across short and long copy boundaries" {
    for i in 0..131 {
        let line = str.repeat("x",i)
        sorted("z\n"+line+"\n","",line+"\nz\n")
    }
}
test "prefix jump through equal keys and exact NUL boundaries" {
    for i in 0..33 {
        let p = str.repeat("x",i)
        sorted(str.repeat(p+"b\n"+p+"\n"+p+"a\n",48),"-u",p+"\n"+p+"a\n"+p+"b\n")
    }
}
test "seeded k-way merge matches sorted concatenation" {
    for width in 1..12 {
        var d = Bytes.new()
        var cuts: Vec[i64] = Vec.new()
        for i in 0..width {
            for j in 0..27 { d.push_str(str.from_i64(j*17+(i*11)%17)+"\n") }
            cuts.push((i+1)*27)
        }
        let o = options("-mn --batch-size=3")
        var s: Vec[i64] = Vec.new()
        var a: Vec[i64] = Vec.new()
        radix.rdx_index(d,o,s,a)
        var expected: Vec[i64] = Vec.new()
        for i in 0..a.len() { expected.push(a[i]) }
        radix.rdx_sort(d,s,o,expected)
        external.ext_merge_files(d,s,o,cuts,a)
        for j in 0..a.len() { assert(expected[j]==a[j]) }
    }
}
test "file sink and lazy empty output" {
    let path = "test-hsort-"+str.from_i64(sys.pid())
    assert(!fs.exists(path))
    assert(fs.write_text(path,""))
    var paths = StrVec.new()
    paths.push(path)
    let o = options("")
    assert(engine.exec_opts(o,paths,paths)==0 && fs.file_size(path)==0)
    assert(fs.write_text(path,"b\na"))
    assert(engine.exec_opts(o,paths,paths)==0 && str.eq(fs.read_text(path),"a\nb\n"))
    assert(fs.remove(path))
}
test "in-place output preserves hard links" {
    let path = "test-hsort-"+str.from_i64(sys.pid())
    let alias = path+"-link"
    assert(!fs.exists(path) && !fs.exists(alias))
    assert(fs.write_text(path,"z\na\n") && fs.hard_link(path,alias))
    var files = StrVec.new()
    var out = StrVec.new()
    files.push(path); out.push(alias)
    let o = options("")
    assert(engine.exec_opts(o,files,out)==0 && str.eq(fs.read_text(path),"a\nz\n"))
    assert(fs.remove(alias) && fs.remove(path))
}
test "seeded comparator preorder and check agree on disorder" {
    let modes = str.split("-n -g -V -h -f -d -M"," ")
    var state = 71
    for k in 0..modes.len() {
        let o = options(modes.get(k)+"sC")
        var text = Bytes.new()
        for i in 0..100 {
            state = (state*48271)%2147483647
            text.push_str(str.from_i64(state%23)+"\n")
        }
        var s: Vec[i64] = Vec.new()
        var a: Vec[i64] = Vec.new()
        radix.rdx_index(text,o,s,a)
        for i in 2..a.len() {
            let x = a[i-2]
            let y = a[i-1]
            let z = a[i]
            let ab = compare.cmp_slices_full(text,s,o,x,y)
            assert(ab==0-compare.cmp_slices_full(text,s,o,y,x))
            if ab<=0 && compare.cmp_slices_full(text,s,o,y,z)<=0 { assert(compare.cmp_slices_full(text,s,o,x,z)<=0) }
        }
        var expected = 1
        if str.eq(modes.get(k),"-M") { expected = 0 }
        assert(engine.eng_check_inputs(text,s,o,a,"-")==expected)
        radix.rdx_sort(text,s,o,a)
        assert(engine.eng_check_inputs(text,s,o,a,"-")==0)
    }
}
test "exec check unique and zero terminated sorting" {
    let path = "test-hsort-"+str.from_i64(sys.pid())
    assert(!fs.exists(path))
    var d = Bytes.new()
    d.push(98); d.push(0); d.push(97); d.push(0); d.push(97)
    assert(fs.write_bytes(path,d))
    var paths = StrVec.new()
    paths.push(path)
    assert(engine.exec_opts(options("-zC"),paths,paths)==1)
    assert(engine.exec_opts(options("-zu"),paths,paths)==0)
    let got = fs.read_bytes(path)
    assert(got.len()==4 && got[0]==97 && got[1]==0 && got[2]==98 && got[3]==0)
    assert(engine.exec_opts(options("-zuC"),paths,paths)==0)
    assert(fs.remove(path))
}
test "merge dead heads and FF bytes" {
    var d = Bytes.new()
    d.push(255); d.push(10); d.push(0); d.push(10); d.push(255); d.push(10)
    let o = options("-m")
    var s: Vec[i64] = Vec.new()
    var a: Vec[i64] = Vec.new()
    radix.rdx_index(d,o,s,a)
    var cuts: Vec[i64] = Vec.new()
    cuts.push(0); cuts.push(1); cuts.push(1); cuts.push(3); cuts.push(3)
    external.ext_merge_files(d,s,o,cuts,a)
    assert(a[0]==4 && a[1]==0 && a[2]==8)
}
test "radix exact decimal key ordering across pack boundaries" {
    let nums = str.split("-100000000000000 -99999999999999.99991 -99999999999999.9999 -1.0001 -1.00001 -1.0000 -0.00001 0 0.00001 1.0000 1.00001 1.0001 99999999999999.9999 100000000000000"," ")
    for j in 1..nums.len() { assert(pair(64,nums.get(j-1),nums.get(j))<0) }
}
test "raw paths preserve malformed bytes and U+FFFD siblings" {
    var bad = Bytes.from_str("out-")
    bad.push(255)
    var words = StrVec.new()
    words.push("hsort"); words.push("-o"+bad.to_str()); words.push("in-�"); words.push("--"); words.push(bad.to_str()); words.push("-")
    var o: Vec[i64] = Vec.zeroed(10)
    var files = StrVec.new()
    var out = StrVec.new()
    assert(cli.cli_parse_raw_args(words,o,files,out)==0)
    assert(files.len()==3 && str.eq(files.get(0),"in-�") && str.eq(files.get(1),out.get(0)))
    assert(argv.invalid_at(bad)==4 && str.eq(argv.display_safe(out.get(0)),"out-\\xff"))
}
test "raw argv scanner preserves one-byte separator and help tail" {
    var bad = Bytes.new()
    bad.push(254)
    var words = StrVec.new()
    words.push("hsort"); words.push("-t"); words.push(bad.to_str()); words.push("--help"); words.push("-k")
    var o: Vec[i64] = Vec.zeroed(10)
    var files = StrVec.new()
    var out = StrVec.new()
    assert(cli.cli_parse_raw_args(words,o,files,out)==1 && o[1]==254)
}
