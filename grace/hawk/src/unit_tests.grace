// Direct translations of the portable assertions in bawk2's module tests.
use std.str
use std.fs
use parser
use record
use syntax
use value
use num
use regex
use regex_ere
use vm

fn verify_awk(program:str,input:str,want:str) with fs.Read + fs.Write {
    var starts:Vec[i64]=Vec.new()
    var p=parser.init(program,false,false,StrVec.new(),starts)
    parser.parse(mut p)
    var out=Bytes.new()
    let status=vm.execute(p,StrVec.new(),StrVec.new(),true,input,mut out)
    assert(status==0)
    if out.to_str()!=want { eprintln(program); eprintln(out.to_str()) }
    assert(out.to_str()==want)
}

// Port-specific regressions, additional to the translated Blood tests.
test "numeric whitespace is not all control bytes" {
    verify_awk("{print $1+0}",str.from_byte(30) + "9m\n\t9m\n","0\n9\n")
}
test "arena relocation preserves older string prefixes" {
    verify_awk("BEGIN{for(i=0;i<80000;i++){s=s \"x\";if(i==999)t=s};u=t \"a\";print length(s),length(t),substr(u,999)}","","80000 1000 xxa\n")
}
test "regex field and split searches do not clobber each other" {
    verify_awk("BEGIN{FS=\"[,:]+\"}{print split($0,a,/./),$2,a[1]}","x,abc\n","6 abc \n")
}

test "parser: empty, comments, rules, ranges" {
    var starts:Vec[i64]=Vec.new()
    var p=parser.init("  \n# comment\n;;\n",false,false,StrVec.new(),starts)
    parser.parse(mut p)
    assert(p.rules.len()==0)
    var q=parser.init("1\n{print} /a/,\n/b/ {print} /c/,/d/",true,false,StrVec.new(),starts)
    parser.parse(mut q)
    assert(q.rules.len()==4)
    assert(q.a[q.rules[1]]==0)
    assert(q.b[q.rules[2]]!=0 && q.b[q.rules[3]]!=0)
}

test "parser: POSIX CAT > relop > match and regex promotion" {
    var starts:Vec[i64]=Vec.new()
    var p=parser.init("BEGIN{0 == \"x\" ~ /y/; \"a\" ~ /a/ == 1; $$1~/abc/ !$$2}",false,true,StrVec.new(),starts)
    parser.parse(mut p)
    let first=p.a[p.c[p.rules[0]]]
    assert(p.ops.get(first)=="~" && p.ops.get(p.a[first])=="==")
    assert(p.ops.get(p.b[first])=="Ry")
    let second=p.link[first]
    assert(p.ops.get(second)=="~" && p.ops.get(p.b[second])=="==")
    assert(p.ops.get(p.b[p.link[second]])=="cat")
}

test "parser: match chaining, RHS assignment and ternary continuation" {
    verify_awk("BEGIN{a==b=1;print b, (\"a\" ~ /a/ ~ 1), (1 ?\n2 :\n3)}","","1 1 2\n")
}
test "parser: power, unary, field, increment, index and in" {
    verify_awk("{a[1]=3;print -2^2,2^3^2,$$1++,$$1,a[1],(1 in a)}","5\n","-4 512 5 6 3 1\n")
}
test "parser: parenthesized print arguments" {
    verify_awk("{print ($$1,$$2);print ($$1)($$2)}","a b\n","a b\nab\n")
}
test "parse_awk_num_bytes: whitespace, strnum, prefixes, hex and nonfinite" {
    assert(value.num(value.input(" -1.25e+3 "))== (0.0-1250.0))
    assert(value.numeric(value.input(" \t42\n")))
    assert(!value.numeric(value.input("12.5abc")))
    assert(value.num(value.input("12.5abc"))==12.5)
    assert(value.num(value.input("0x10"))==0.0)
    assert(value.num(value.input("5.e2"))==500.0)
    assert(value.num(value.input("1e+"))==1.0)
    assert(!num.finite(value.num(value.input("+INF"))))
}
test "parse_field_f64_fast and generic numeric prefixes agree" {
    let cases=str.split("0 -0 12 +3.5 12x .005 123. 1.01e-10 abc 1e+ 0xff"," ")
    for i in 0..cases.len(){
        let s=cases.get(i)
        assert(value.num(value.input(s))==value.num("s"+s))
    }
}
test "awk_mod exact IEEE fmod across magnitudes" {
    assert(num.awk_mod(7.5,2.0)==1.5)
    assert(num.awk_mod(1.0e20,3.0)==1.0)
    assert(num.awk_mod(1.0e20,7.0)==2.0)
    assert(num.awk_mod(1.0e300,7.0)==1.0)
    assert(num.real(num.awk_mod(1.5,0.4),"g",17,false)=="0.29999999999999993")
}
test "awk_mod i53 preserves dividend sign" {
    assert(num.awk_mod(0.0-7.0,3.0)== (0.0-1.0))
    assert(num.awk_mod(7.0,0.0-3.0)==1.0)
    assert(num.bits(num.awk_mod(0.0-6.0,3.0))==(1<<63))
}
test "awk_pow exact small integer exponents" {
    assert(value.power(2.0,10.0)==1024.0)
    assert(value.power(2.0,0.0-3.0)==0.125)
    assert(value.power(0.0,0.0)==1.0)
    assert(value.power(0.0-2.0,3.0)== (0.0-8.0))
}
test "fmt percent literals and length modifiers" {
    verify_awk("BEGIN{printf \"%%|%5%|a%%b\";printf \"[%*%][%d]\",5,7}","","%|%|a%b[%][7]")
    verify_awk("BEGIN{printf \"%hd|%hhd|%ld|%lld|%jd|%zd|%td|%ji|%'d\",1,2,3,4,5,6,7,-8,1234}","","1|2|3|4|5|6|7|-8|1234")
}
test "fmt decimal padding precision signs and 1e19" {
    verify_awk("BEGIN{printf \"[%08d][%08d][%+08d][% 08d][%-08d][%08.3d][%+ d]\",42,-42,42,42,42,42,3}","","[00000042][-0000042][+0000042][ 0000042][42      ][     042][+3]")
    verify_awk("BEGIN{printf \"%d\",1e19}","","10000000000000000000")
}
test "fmt alternate octal hex and unsigned" {
    verify_awk("BEGIN{printf \"%u|%x|%o|%u\",-1,-1,-1,1e19}","","18446744073709551615|ffffffffffffffff|1777777777777777777777|10000000000000000000")
}
test "fmt strings padding, precision and negative star" {
    verify_awk("BEGIN{printf \"[%.3s][%4s][%.2s][%.0s][%.*s]\",-123,7,987,1,-1,\"abcdef\"}","","[-12][   7][98][][abcdef]")
}
test "fmt character NUL and empty string" {
    verify_awk("BEGIN{printf \"%c%c%c\",65,0,\"\"}","","A"+syntax.unescape("\\0\\0"))
}
test "fmt star floats and binary rounding" {
    verify_awk("BEGIN{printf \"%*.*f|%.6f\",6,2,1.5,9007199255.3}","","  1.50|9007199255.299999")
}
test "single byte RS missing trailing newline embedded NUL and CRLF" {
    let data=syntax.unescape("a\\0b\r\nc")
    var off=0
    assert(record.next_record(data,mut off,"\n",false,true)=="s"+syntax.unescape("a\\0b\r"))
    assert(record.next_record(data,mut off,"\n",false,true)=="sc")
}
test "paragraph mode and FS promotion" {
    var pos=0
    let r=record.next_record("\n\na:b\nc\n\nd",mut pos,"",false,true)
    assert(r=="sa:b\nc")
    let fields=record.split(value.raw(r),":",true,true)
    assert(fields.len()==3 && fields.get(2)=="c")
}
test "regex RS leftmost longest" {
    var pos=0
    assert(record.next_record("xabcdy",mut pos,"ab|abcd",false,true)=="sx")
    assert(pos==5)
}
test "FS modes space, trailing separator and UTF-8 empty FS" {
    let a=record.split(" \ta b  "," ",true,false)
    assert(a.len()==2 && a.get(0)=="a")
    let b=record.split("a::",":",true,false)
    assert(b.len()==3 && b.get(2)=="")
    let c=record.split("é界🚲","",true,false)
    assert(c.len()==3 && c.get(1)=="界")
}
test "single byte and paragraph splits across SIMD boundaries" {
    for k in 0..67 {
        let text=str.repeat("x",k)
        let fields=record.split(text+":"+text+"\nZ",":",true,true)
        assert(fields.len()==3 && fields.get(1)==text && fields.get(2)=="Z")
    }
}
test "utf ASCII case covers boundaries and high bytes" {
    for k in 0..67 {
        let text=str.repeat("@AZ[azé",k)
        assert(record.case_map(text,true,false)==str.repeat("@AZ[AZé",k))
        assert(record.case_map(text,false,false)==str.repeat("@az[azé",k))
    }
}
test "strict ERE errors and bracket syntax" {
    let bad=str.split("a{5,2} a{256} a{0,257} [z-a] [abc ( (a )( *a +a [[:nope:]]"," ")
    for i in 0..bad.len(){assert(regex_ere.error(bad.get(i),true)!="")}
    assert(regex_ere.error("[[:alpha:]]+",true)=="")
}
test "lone unmatched right paren matches literally" {
    let hit=regex.find(regex_ere.compile(")",true,false),Bytes.from_str("a)b"),0,3)
    assert(hit.len()==2 && hit[0]==1 && hit[1]==2)
}
test "ere substitution ampersands and empty matches" {
    verify_awk("BEGIN{s=\"ab\";print gsub(/x*/,\"-\",s),s;print sub(/b/,\"[&]\",s),s}","","3 -a-b-\n1 -a-[b]-\n")
}
test "array basic insert overwrite delete and key edges" {
    verify_awk("BEGIN{a[\"\"]=3;a[1]=2;a[1]=4;print a[\"\"],a[1],length(a);delete a[1];print (1 in a),length(a)}","","3 4 2\n0 1\n")
}
test "array get or vivify and add_num" {
    verify_awk("BEGIN{a[0];a[1]++;a[1]+=3;print length(a),a[1],(0 in a)}","","2 4 1\n")
}
test "array for-in delete current and next skip reinserts" {
    verify_awk("BEGIN{a[1];a[2];a[3];for(k in a){print k;delete a[k];delete a[2];a[2]=1}}","","1\n3\n")
}
test "array clear during for-in invalidates open iterators" {
    verify_awk("BEGIN{a[1];a[2];for(k in a){print k;delete a};print length(a)}","","1\n0\n")
}
test "array rehash and 12k keys" {
    verify_awk("BEGIN{for(i=0;i<12000;i++)a[\"k\" i]=i;print length(a),a[\"k11999\"]}","","12000 11999\n")
}
test "AwkArray.add_int_at i53 boundary" {
    verify_awk("BEGIN{a[1]=2^53-1; a[1]++; a[1]++; print a[1]}","","9007199254740992\n")
}
