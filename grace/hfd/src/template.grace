use std.str
// Length of an unescaped placeholder starting at an opening brace.
pub fn placeholder_at(s: str,i: i64) -> i64 {
    if str.byte_at(s,i)!=123 { return 0 }
    let end = str.find_from(s,"}",i+1)
    if end<0 || end-i>3 || (end+1<str.len(s) && str.byte_at(s,end+1)==125) { return 0 }
    let key = str.slice(s,i+1,end)
    if key=="" || key=="/" || key=="//" || key=="." || key=="/." { return end-i+1 }
    0
}
pub fn tokens(s: str) -> bool {
    var i = 0
    while i<str.len(s) {
        if str.byte_at(s,i)==123 {
            if i+1<str.len(s) && str.byte_at(s,i+1)==123 { i += 2; continue }
            if placeholder_at(s,i)>0 { return true }
        }
        i += 1
    }
    false
}
