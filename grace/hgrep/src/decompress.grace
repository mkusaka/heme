use std.str
use std.collections.{Dict}
use gzip
use bzip
use xz
use lz
use file
use stats
use search
use output

pub fn detect_compression(path: str,d: Bytes) -> str {
    let p = str.to_lower(path)
    if d.len()>=2 && d[0]==31 && d[1]==139 { return "gzip" }
    if d.len()>=4 && d.read_u32_le(0)==0xfd2fb528 { return "zstd" }
    if d.len()>=3 && d.slice_str(0,3)=="BZh" { return "bzip2" }
    if d.len()>=6 && d[0]==253 && d.slice_str(1,4)=="7zXZ" && d[5]==0 { return "xz" }
    if d.len()>=4 && d.read_u32_le(0)==0x184d2204 { return "lz4" }
    if d.len()>=2 && d[0]==31 && d[1]==157 { return "compress" }
    if str.ends_with(p,".gz") || str.ends_with(p,".tgz") { return "bad-gzip" }
    if str.ends_with(p,".zst") || str.ends_with(p,".zstd") { return "bad-zstd" }
    if str.ends_with(p,".bz2") || str.ends_with(p,".tbz2") { return "bzip2" }
    if str.ends_with(p,".xz") || str.ends_with(p,".txz") { return "xz" }
    if str.ends_with(p,".lz4") { return "lz4" }
    if str.ends_with(path,".Z") { return "compress" }
    ""
}
pub fn decode(path: str,d: Bytes,mut out: Bytes) -> str {
    let kind = detect_compression(path,d)
    if kind=="gzip" { return gzip.decompress(d,out) }
    if kind=="zstd" && (d.len()<6 || (d[4]&8)!=0) { return "invalid compressed data" }
    if kind=="bad-gzip" || kind=="bad-zstd" { return "not a valid compressed file" }
    if kind=="zstd" { return "zstd decompression is unavailable" }
    if kind!="" {
        if d.len()>0 && kind=="bzip2" && bzip.decode(d,out) { return "" }
        if d.len()>0 && kind=="xz" && xz.decode(d,out) { return "" }
        if d.len()>0 && kind=="lz4" && lz.frame(d,out) { return "" }
        if kind=="compress" && lz.unix(d,out) { return "" }
        return "the decompression tool failed"
    }
    output.append(out,d,0,d.len())
    ""
}
pub fn process(data: Bytes,label: str,walked: bool,o: Dict,r: Vec[i64],enc: i64,mut out: Bytes,mut error: bool) -> bool {
    if !o.contains("search-zip") {
        if enc==1 || (enc==0 && (data.len()==0 || (data[0]!=239 && data[0]!=254 && data[0]!=255))) {
            return search.search(data,label,walked,false,o,r,out)
        }
        let d = file.decode(data,enc)
        return search.search(d,label,walked,false,o,r,out)
    }
    var bytes = Bytes.new()
    let msg = decode(label,data,bytes)
    let compressed = detect_compression(label,data)!=""
    var mode = enc
    if label=="<stdin>" && !compressed && !o.contains("null-data") { mode = 1 }
    let d = file.decode(bytes,mode)
    if label=="<stdin>" && d.find_byte(0,0)>=0 && !o.contains("null-data") && !o.contains("text") && (!compressed || !o.contains("binary")) {
        if o.contains("json") || o.contains("stats") { stats.begin(out.len()); stats.account(0,0,0) }
        return o.get("mode")=="files-without-match"
    }
    let found = search.search(d,label,walked,compressed,o,r,out)
    if msg!="" && !(found && (o.contains("quiet") || o.contains("max-count"))) && !(o.get("mode")=="files-without-match" && !found) {
        error = true
        if !o.contains("no-messages") { eprintln("hgrep: "+label+": "+msg) }
    }
    found
}
