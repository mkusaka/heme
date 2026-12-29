use std.str
use std.sys
use std.fs
use std.collections.{Dict}
use argv
use cli

pub fn ds_name_ok(raw: Bytes) -> bool {
    if raw.len()==0 || raw.to_str()=="." || raw.to_str()==".." { return false }
    for i in 0..raw.len() { if raw[i]<32 || raw[i]==127 || raw[i]==47 { return false } }
    true
}
fn parse_id(body: str) -> i64 {
    if cli.number(body)!=0 { return -1 }
    let value = str.parse_i64_or(body,-1)
    if value<0 || value>4294967295 { return -1 }; value
}
// Parsing a Directory Services record is independent of acquiring one.
pub fn parse_dscl_id(text: str,attr: str) -> i64 {
    let lines = str.split(text,"\n")
    for i in 0..lines.len() {
        let line = lines.get(i); let p = str.find(line,":")
        if p<0 || str.trim(str.slice(line,0,p))!=attr { continue }
        let n = parse_id(str.trim(str.slice(line,p+1,str.len(line))))
        if n>=0 { return n }
    }
    -1
}
pub fn resolve_name(name: str,side: str) -> i64 with fs.Read {
    if !ds_name_ok(Bytes.from_str(name)) { return -1 }
    var path = "/etc/passwd"
    if side=="group" { path = "/etc/group" }
    let lines = fs.read_lines(path)
    for i in 0..lines.len() {
        let line = lines.get(i)
        if str.starts_with(line,name+":") {
            let fields = str.split(line,":")
            if fields.len()>=3 { return parse_id(fields.get(2)) }
        }
    }
    -1
}
pub fn owner_of(mut o: Dict) -> i64 with fs.Read {
    let spec = o.get("owner")
    if spec=="" || spec==":" { return 0 }
    let parts = str.split(spec,":")
    if parts.len()>2 { return argv.fail("more than one ':' present in owner string '"+spec+"'. See 'hfd --help'.") }
    var need_stat = false
    for i in 0..parts.len() {
        let text = parts.get(i)
        if text=="" { continue }
        let body = str.strip_prefix(text,"!")
        var side = "user"
        if i==1 { side = "group" }
        if body!="" && cli.number(body)==1 {
            if resolve_name(body,side)<0 && !(side=="user" && body==sys.env("USER")) { return argv.fail("'"+body+"' is not a recognized "+side+" name") }
            need_stat = true; continue
        }
        let id = parse_id(body)
        if id<0 || id>4294967295 { return argv.fail("invalid value '"+text+"' for '--owner <user:group>'") }
        need_stat = true
    }
    if need_stat { return argv.fail("owner metadata is not available") }
    0
}
