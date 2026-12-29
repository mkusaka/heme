use std.str
use std.collections.{Dict}
use output
use argv
use regex
use stats
use literal
use multiline
use tagged

// Project whole-buffer matches onto complete lines. A span containing only
// the terminator selects its line but doesn't yield a printable -o segment.
fn project(d: Bytes,all: Vec[i64],mut m: i64,lo: i64,hi: i64,end: i64,mut spans: Vec[i64],mut col: i64,mut count: i64,limit: i64,joined: bool,vim: bool) -> bool {
    var hit = joined
    while m<all.len() && all[m]<=end {
        let x = all[m]; let y = all[m+1]
        if y<lo || (x<lo && y==lo) { break }
        if x==d.len() {
            // EOF opens an unterminated final line but contributes no printable span.
            if count<limit { hit = true; if !joined && count==0 { col = 0 } }
            m += 2; break
        }
        if x>=lo {
            if count>=limit && (!hit || y>end+1) { m = all.len(); break }
            count += 1
            if !hit { col = x-lo+1 }
        }
        hit = true
        var a = x; var b = y
        if a<lo { a = lo }; if b>hi { b = hi }
        if vim {
            if x>=lo { if b<a { b = a }; spans.push(a); spans.push(b) }
        } else if b>a || x==y { spans.push(a); spans.push(b) }
        if y>end+1 { break }
        m += 2
    }
    hit
}
fn append_matches(d: Bytes,lo: i64,hi: i64,end: i64,r: Vec[i64],mut spans: Vec[i64],term: i64) -> bool {
    var t = Bytes.with_capacity(hi-lo)
    output.append(t,d,lo,hi)
    let local = regex.find_all(r,t,0,t.len())
    var k = 0
    while k<local.len() {
        if term!=0 && end==d.len() && local[k]==t.len() { break }
        spans.push(lo+local[k]); spans.push(lo+local[k+1]); k += 2
    }
    local.len()>0
}
static mut noticeEnd: i64 = -1
fn notice(mut out: Bytes,o: Dict,label: str,nul: i64,stop: bool) {
    if o.contains("show") { output.path(out,o,label,": ") }
    if stop { out.push_str("WARNING: stopped searching binary file after match") }
    else { out.push_str("binary file matches") }
    out.push_str(" (found \"\\0\" byte around offset "+str.from_i64(nul)+")\n")
    if !stop { noticeEnd = out.len() }
}
pub fn search(d: Bytes,label: str,walked: bool,compressed: bool,o: Dict,r: Vec[i64],mut out: Bytes) -> bool {
    let nul = d.find_byte(0,0)
    // Blood's transcoder converts NUL to a terminator for full stream scans,
    // retaining the original offset for JSON and statistics.
    if nul>=0 && !walked && !compressed && !o.contains("text") && !o.contains("null-data") && !o.contains("multiline") && o.contains("encoding") && o.get("encoding")!="auto" && o.get("encoding")!="none" && (o.contains("json") || o.get("mode")=="count" || o.get("mode")=="count-matches") {
        var t = Bytes.with_capacity(d.len()); output.append(t,d,0,d.len())
        var at = nul
        while at>=0 { t[at] = 10; at = t.find_byte(0,at+1) }
        return run(t,label,walked,compressed,o,r,out,nul)
    }
    run(d,label,walked,compressed,o,r,out,nul)
}
fn run(d: Bytes,label: str,walked: bool,compressed: bool,o: Dict,r: Vec[i64],mut out: Bytes,nul: i64) -> bool {
    let json = o.contains("json")
    let measure = json || o.contains("stats")
    if measure { stats.begin(out.len()) }
    let term = output.term(o)
    let binary = nul>=0 && term!=0 && !o.contains("text")
    let mode = o.get("mode")
    let invert = o.contains("invert-match")
    var limit = argv.number(o,"max-count",9223372036854775807)
    let multi = o.contains("multiline") && term!=0
    let both = argv.number(o,"context",0)
    let before = argv.number(o,"before-context",both)
    let after = argv.number(o,"after-context",both)
    let pass = o.contains("passthru") && mode==""
    if pass && multi && invert { limit = 9223372036854775807 }
    let whole = !multi && r[12]==0 && r[6]!=0 && r[17]>0 && term==10 && !binary && !o.contains("crlf") && !o.contains("empty-pattern-file")
    if (multi || whole) && !measure && !binary && term==10 && before==0 && after==0 && !pass && !o.contains("crlf") && !o.contains("paint") && !o.contains("heading") && !o.contains("vimgrep") && !o.contains("field-match-separator") && !o.contains("replace") && !o.contains("max-columns") && !o.contains("trim") {
        if !multi { return literal.scan(r,d,o,label,limit,out) }
        if mode=="" && !invert && !o.contains("show") && !o.contains("quiet") && !o.contains("line-number") && !o.contains("byte-offset") && !o.contains("column") && !o.contains("only-matching") && !o.contains("max-count") && r[12]==0 {
            let result = literal.multiline(r,d,out); if result>=0 { return result!=0 }
        }
    }
    let fullBinary = json || mode=="count" || mode=="count-matches" || (measure && mode!="")
    let splitNul = binary && !fullBinary && (!walked || o.contains("binary")) && !multi && !(o.contains("mmap") && (before>0 || pass))
    let firstOnly = binary && !multi && !fullBinary && !walked && !o.contains("quiet") && mode=="" && (before>0 || pass)
    var cutoff = d.len()
    let stopped = walked && binary && (!o.contains("binary") || o.contains("max-count"))
    if stopped {
        cutoff = 0
        if compressed { cutoff = nul }
        else if nul>=3 && !o.contains("mmap") && !pass && mode!="count" && mode!="count-matches" && mode!="files-without-match" {
            for j in 0..3 { if d[j]==10 { cutoff = j+1 } }
        }
        if cutoff==0 && !o.contains("binary") { return mode=="files-without-match" }
    }
    var offsets: Vec[i64] = Vec.new()
    var ends: Vec[i64] = Vec.new()
    var indices: Vec[i64] = Vec.new()
    var columns: Vec[i64] = Vec.new()
    var spans: Vec[i64] = Vec.new()
    var hits: Vec[i64] = Vec.new()
    var all: Vec[i64] = Vec.new()
    let cached = whole && r[23]==0 && r[21]==0 && d.len()>=4096
    if multi { all = regex.find_all(r,d,0,cutoff) }
    else if cached { tagged.scan(r,d,true,true,all) }
    // Keep raw indices as well as line clips: a newline-only match has
    // no colored bytes, but is still a submatch for JSON, vim and -r.
    var raw: Vec[i64] = Vec.new(); var joins: Vec[i64] = Vec.new()
    var m = 0; var col = 1; var extra = 0
    var tail = -1; var tailStart = -1; var budgetEnd = -1
    var lo = 0; var lines = 0; var count = 0; var matched = 0
    while lo<cutoff {
        var end = d.find_byte(term,lo); if end<0 || end>cutoff { end = cutoff }
        if splitNul {
            let zero = d.find_byte(0,lo)
            if zero>=0 && zero<end { end = zero }
        }
        var hi = end
        if o.contains("crlf") && hi>lo && d[hi-1]==13 { hi -= 1 }
        offsets.push(lo); ends.push(hi); indices.push(spans.len())
        let a = spans.len()
        var selected = false
        if !o.contains("empty-pattern-file") {
            if multi && tail>=0 {
                // The after-window is fixed. Test each remaining line locally,
                // but locate its real spans against the original subject.
                var text = Bytes.new(); output.append(text,d,lo,hi)
                selected = regex.is_match(r,text,0,text.len())
                joins.push(0); col = 0
                if selected {
                    var at = lo; var last = -1
                    while at<=hi {
                        let cap = regex.find(r,d,at,cutoff)
                        if cap.len()==0 || cap[0]>hi || cap[0]==cutoff { break }
                        let x = cap[0]; var y = cap[1]; if y>hi { y = hi }
                        if y>x || (x==cap[1] && last!=x) {
                            if col==0 { col = x-lo+1 }
                            spans.push(x); spans.push(y); all.push(x); all.push(y); last = y; matched += 1
                        }
                        if cap[1]>hi { break }
                        at = y; if x==y { at += 1 }
                    }
                    if last<0 && (mode=="count" || mode=="count-matches") { matched += 1 }
                    budgetEnd = end+1
                }
                raw.push(all.len())
            } else if multi {
                var bound = limit; if invert { bound = 9223372036854775807 }
                var joined = m<all.len() && all[m]<lo
                if !joined && m>0 && all[m-1]==lo && matched+extra<bound && r[17]==0 {
                    if regex.matches_empty_at(r,d,lo,cutoff) { joined = true; extra += 1 }
                }
                if joined { joins.push(1) } else { joins.push(0); col = 0 }
                selected = project(d,all,m,lo,hi,end,spans,col,matched,bound-extra,joined,o.contains("vimgrep") && !invert)
                raw.push(matched*2)
            } else if cached && (lines<limit || tail>=0 || (pass && invert)) {
                while m<all.len() && all[m]<end { spans.push(all[m]); spans.push(all[m+1]); m += 2; selected = true }
            } else if lines<limit || tail>=0 || (pass && invert) { selected = append_matches(d,lo,hi,end,r,spans,term) }
        }
        columns.push(col)
        let n = (spans.len()-a)/2
        if selected!=invert && (lines<limit || (multi && !invert) || tail>=0) {
            hits.push(offsets.len()-1); lines += 1
            if n==0 && !json && (!measure || mode=="count" || mode=="count-matches") { count += 1 } else { count += n }
            if !measure && (o.contains("quiet") || mode=="files-with-matches" || mode=="files-without-match") { break }
        }
        lo = end+1
        if firstOnly { break }
        if !multi && lines>=limit && after>0 {
            if tail<0 { tail = after } else { tail -= 1 }
            if tail==0 { break }
        }
        if !pass && lines>=limit && after==0 && (!multi || invert) { break }
        if multi && tail>=0 { tail -= 1; if tail==0 { break } }
        else if multi && !invert && matched+extra>=limit && (m>=all.len() || all[m]>=lo) {
            if m<all.len() || matched*2<all.len() { budgetEnd = lo }
            m = all.len()
            if !pass {
                if after==0 || o.contains("passthru") || (mode!="" && mode!="count" && mode!="count-matches") { break }
                tail = after; tailStart = offsets.len(); budgetEnd = cutoff
                // Replace discarded whole-buffer matches by tail spans.
                var kept: Vec[i64] = Vec.new()
                for j in 0..matched*2 { kept.push(all[j]) }
                all = kept
            }
        }
    }
    indices.push(spans.len())
    let found = lines>0
    if measure {
        var size = cutoff
        if !invert && !pass && lines>=limit && lo<size { size = lo }
        if multi && !invert { count = matched; size = cutoff; if budgetEnd>=0 && budgetEnd<size { size = budgetEnd } }
        if binary && nul<size { size = nul }
        if binary && !fullBinary && found { stats.account(1,1,size) }
        else { stats.account(lines,count,size) }
    }
    if o.contains("quiet") { if mode=="files-without-match" { return !found }; return found }
    if mode=="files-with-matches" || mode=="files-without-match" {
        let show = found==(mode=="files-with-matches")
        if show { output.path(out,o,label,"\n") }
        return show
    }
    if mode=="count" || mode=="count-matches" {
        if found || o.contains("include-zero") {
            if o.contains("show") { output.path(out,o,label,":") }
            var value = lines
            if !invert && (mode=="count-matches" || o.contains("only-matching")) { value = count }
            if multi && !invert { value = matched; if found && value==0 { value = 1 } }
            out.push_str(str.from_i64(value)); if o.contains("crlf") { out.push(13) }; out.push(term)
        }
        return found
    }
    if json {
        if !found && (!pass || d.len()==0) { return false }
        stats.json_begin(out,label)
    }
    if binary && !stopped && !json {
        let report = found
        if report { notice(out,o,label,nul,false) }
        return report
    }
    if !found && !pass { return false }
    let gap = out.len()>0 && out.len()!=noticeEnd
    if !json && o.contains("heading") {
        if gap { out.push(term) }
        if o.contains("show") { output.path(out,o,label,"\n") }
    } else if !json && gap && (before>0 || after>0) && !o.contains("no-context-separator") {
        out.push_str(o.get_or("context-separator","--")); if o.contains("crlf") { out.push(13) }; out.push(term)
    }
    var h = 0; var prev = -1; var through = -1; var opened = false
    for i in 0..offsets.len() {
        let hit = h<hits.len() && hits[h]==i
        let context = (h<hits.len() && hits[h]-i<=before) || (h>0 && i-hits[h-1]<=after)
        if !hit && !context && !pass { continue }
        if hit { h += 1 }
        if i<=through { continue }
        if opened && (!hit || i>prev+1) { multiline.newline(out,o); opened = false }
        if !json && prev>=0 && i>prev+1 && (before>0 || after>0) && !o.contains("no-context-separator") {
            out.push_str(o.get_or("context-separator","--")); if o.contains("crlf") { out.push(13) }; out.push(term)
        }
        if multi && hit && !invert {
            let only = o.contains("only-matching"); let vim = o.contains("vimgrep")
            if json || only || (!vim && o.contains("replace")) {
                var a = 0; if i>0 { a = raw[i-1] }
                through = i
                while through+1<joins.len() && joins[through+1]!=0 {
                    // An empty match after LF may select a line without spans.
                    if json && raw[through]==raw[through+1] && raw[through]>0 && all[raw[through]-1]<=offsets[through+1] { break }
                    through += 1
                }
                let b = raw[through]; prev = through
                if json { stats.row(out,o,label,d,offsets[i],ends[through],i+1,true,all,a,b,r); continue }
                if !only {
                    var end = d.len(); if through+1<offsets.len() { end = offsets[through+1] } else if lo<end { end = lo }
                    opened = multiline.replace(out,o,label,d,offsets[i],end,i+1,all,a,b,r,opened); continue
                }
                if b>a { multiline.only(out,o,label,d,offsets[i],i+1,all,a,b,r); continue }
            }
            if (only || vim) && indices[i]==indices[i+1] && matched>0 && (tailStart<0 || i<tailStart) { prev = i; continue }
        }
        var finish = indices[i+1]
        if invert && multi && !hit && !pass && !json {
            var local: Vec[i64] = Vec.new()
            append_matches(d,offsets[i],ends[i],ends[i],r,local,term)
            output.record(out,o,label,d,offsets[i],ends[i],i+1,false,local,0,local.len(),r,0,0,false)
            prev = i; continue
        }
        if invert && (multi || (!pass && term==0 && offsets[i]==ends[i])) { finish = indices[i] }
        if json {
            stats.row(out,o,label,d,offsets[i],ends[i],i+1,hit,spans,indices[i],finish,r)
            continue
        }
        output.record(out,o,label,d,offsets[i],ends[i],i+1,hit,spans,indices[i],finish,r,columns[i],0,false)
        prev = i
    }
    if opened { multiline.newline(out,o) }
    if json {
        var offset = -1; if binary { offset = nul }
        stats.json_end(out,label,offset); return found
    }
    if stopped && found && lines<limit { notice(out,o,label,nul,true) }
    found
}
