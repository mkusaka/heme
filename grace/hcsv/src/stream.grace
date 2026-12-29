use std.str
use std.collections.{StrMap}
use count
use csv
use filter
use ops
use jsonout
use utf
use project

pub fn run_stream(mut b: Bytes,mut o: Vec[i64],pos: StrVec,mut out: Bytes) {
    let cmd = pos.get(0)
    let header = o[10] == 0
    var sp: Vec[i64] = Vec.with_capacity(64)
    var cols: Vec[i64] = Vec.new()
    var all: Vec[i64] = Vec.new()
    var keys = StrVec.new()
    var p = csv.bom_start(o,b)
    var line = 1
    var reserved = StrMap.new()
    if cmd == "dump" || (cmd == "to-json" && !header) { o[15] = 1 }
    var have = csv.scan_row(b,mut p,mut line,o,sp,"")
    let width = sp.len()/4
    if cmd == "count" && have && o[2] < 0 {
        let remaining = count.plain_lf(b,p,o)
        if remaining >= 0 {
            out.push_str(str.from_i64(remaining+o[10])+"\t"+str.from_i64(width)+"\n")
            return
        }
    }
    if cmd == "headers" { ops.headers(out,b,sp); return }
    if cmd == "select" || cmd == "stats" || cmd == "filter" { ops.resolve_cols(cols,pos.get(1),b,sp,header,cmd == "select") }
    if cmd == "to-json" && header {
        // Delay an invalid header diagnostic until the first data field.
        for j in 0..width {
            let k = j*4
            if utf.invalid_at(b,sp[k],sp[k+1]) >= 0 {
                o[17] = sp[k]; o[18] = sp[k+1]; o[19] = sp[k+2]; break
            }
        }
        if o[19] == 0 { jsonout.disambiguate_headers(keys,b,sp,reserved) }
        o[15] = 1
    }
    let base_line = line
    // With a bare CR header Blood already buffered the following bytes
    // while looking for LF, so it cannot skip the prefix by logical count.
    let skip_prefix = cmd == "slice" && o[2] < 0 && b.len()-p > o[5] && p > 0 && b[p-1] == 10
    var op = ""
    var want = ""
    if cmd == "filter" { op = pos.get(2); want = pos.get(3) }
    let w = Bytes.from_str(want)
    let num = filter.numeric(w,0,w.len())
    var m: Vec[f64] = Vec.zeroed(9)
    var rows = 0
    var first = header
    while have {
        if cmd == "dump" || (cmd == "to-json" && !first && sp.len() > 0) {
            jsonout.row(out,b,sp,keys,cmd == "to-json" && header,reserved)
        } else if cmd == "select" {
            csv.write_row_for(out,b,sp,cols,o,false)
        } else if cmd == "to-tsv" || (cmd == "slice" && (first || ops.in_window(rows,o[5],o[6]))) {
            csv.write_row_for(out,b,sp,all,o,cmd == "to-tsv")
        } else if cmd == "filter" || cmd == "stats" {
            let k = cols[0]*4
            var a = 0
            var z = 0
            if k < sp.len() { a = sp[k]; z = sp[k+1] }
            if cmd == "filter" {
                if first || filter.field_matches_op(b,a,z,op,w,num) { csv.write_row_for(out,b,sp,all,o,false) }
            } else if !first && filter.numeric(b,a,z) { filter.add_f64(m,str.parse_f64_or(b.slice_str(a,z-a),0.0)) }
        }
        if !first { rows += 1 }
        if first && o[2] < 0 && b.len()-p >= 32 {
            if cmd == "to-json" { jsonout.plain_objects(out,b,mut p,mut line,o,keys) }
            var mode = 0
            if cmd == "filter" && op == "==" { mode = 1 }
            if cmd == "filter" && op == "contains" { mode = 4 }
            if cmd == "stats" { mode = 2 }
            if cmd == "select" { mode = 3 }
            if mode != 0 { project.prefix(b,mut p,mut line,o,cols,w,m,out,mode) }
        }
        first = false
        // Blood's skipped quoted prefix contributes logical rows, not embedded line breaks.
        if skip_prefix && header && rows <= o[5] { o[16] = line-base_line-rows } else { o[16] = 0 }
        have = csv.scan_row(b,mut p,mut line,o,sp,"")
    }
    if cmd == "count" { out.push_str(str.from_i64(rows)+"\t"+str.from_i64(width)+"\n") }
    if cmd == "stats" { out.push_str(filter.render(m)) }
}
