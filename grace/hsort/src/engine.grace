use std.fs
use std.str
use argv
use compare
use external
use radix
use packed
use sort_io
pub fn eng_check_inputs(d: Bytes, s: Vec[i64], o: Vec[i64], rows: Vec[i64], path: str) -> i64 with fs.Write {
    for i in 1..rows.len() {
        let a = rows[i]
        let r = compare.cmp_slices_full(d,s,o,rows[i-1],a)
        if r>0 || (r==0 && o[5]!=0) {
            if o[3]==1 {
                let n = s[a+1]-s[a]+1
                var msg = Bytes.with_capacity(n+96)
                msg.push_str("hsort: "+argv.display_safe(path)+":"+str.from_i64(i+1)+": disorder: ")
                let start = msg.len()
                msg.reserve(n)
                msg.set_len(start+n)
                msg.copy_from(start,d,s[a],n)
                let wrote = fs.write_bytes("/dev/stderr",msg)
            }
            return 1
        }
    }
    0
}
pub fn eng_gather(d: Bytes, s: Vec[i64], o: Vec[i64], rows: Vec[i64], size: i64) -> Bytes {
    var data = Bytes.with_capacity(size)
    data.set_len(size)
    var at = 0
    var prev = -1
    for i in 0..rows.len() {
        let a = rows[i]
        if o[5]!=0 && prev>=0 && compare.cmp_slices_full(d,s,o,prev,a)==0 { continue }
        let n = s[a+1]-s[a]+1
        data.copy_from(at,d,s[a],n)
        at += n
        prev = a
    }
    data.set_len(at)
    data
}
pub fn exec_opts(o: Vec[i64], files: StrVec, out: StrVec) -> i64 with fs.Read + fs.Write {
    var cuts: Vec[i64] = Vec.new()
    var d = sort_io.io_read_inputs(files,o,cuts)
    let n = d.len()
    let count = d.count_byte(o[2])
    external.ext_limits(o,n,count)
    if packed.attempt(d,o,count,out) { return 0 }
    if packed.whole(d,o,count,out) { return 0 }
    var rows: Vec[i64] = Vec.with_capacity(count)
    var spans: Vec[i64] = Vec.with_capacity(count*(2+(o.len()-10)/5*2))
    radix.rdx_index(d,o,spans,rows)
    if o[3]!=0 { return eng_check_inputs(d,spans,o,rows,files.get(0)) }
    if o[6]!=0 { external.ext_merge_files(d,spans,o,cuts,rows) }
    else { radix.rdx_sort(d,spans,o,rows) }
    let result = eng_gather(d,spans,o,rows,n)
    sort_io.io_sink_finish(out,result)
    0
}
