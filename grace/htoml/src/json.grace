use core.{Parser}
fn label(k: i64) -> str {
    match k {
        6 => "string", 7 => "bool", 8 => "integer", 9 => "float", 10 => "time-local", 11 => "date-local", 12 => "datetime-local", _ => "datetime"
    }
}
pub fn encode_json_into(p: Parser, id: i64, tagged: bool, mut out: Bytes) {
    let k = p.nodes[id]
    if k >= 6 {
        let s = p.vals.get(p.nodes[id+8])
        if tagged {
            out.push_str("{\"type\":\""); out.push_str(label(k)); out.push_str("\",\"value\":\""); out.push_str(s); out.push_str("\"}")
        } else if k == 6 || k >= 10 || (k == 9 && (s == "nan" || s == "inf" || s == "-inf")) {
            out.push(34); out.push_str(s); out.push(34)
        } else { out.push_str(s) }
        return
    }
    if k < 4 { out.push(123) } else { out.push(91) }
    var child = p.nodes[id+2]
    while child >= 0 {
        if k < 4 { out.push(34); out.push_str(p.keys.get(child/12)); out.push_str("\":") }
        encode_json_into(p,child,tagged,mut out)
        child = p.nodes[child+4]
        if child >= 0 { out.push(44) }
    }
    if k < 4 { out.push(125) } else { out.push(93) }
}
