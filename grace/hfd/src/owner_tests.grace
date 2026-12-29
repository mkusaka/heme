use std.str
use std.fs
use owner

test "dscl read ids" {
    assert(owner.parse_dscl_id("UniqueID:   501  \n","UniqueID")==501)
    assert(owner.parse_dscl_id("PrimaryGroupID: 20\n","PrimaryGroupID")==20)
    assert(owner.parse_dscl_id("UniqueID: 0\n","UniqueID")==0)
    assert(owner.parse_dscl_id("UniqueID: 4294967295\n","UniqueID")==4294967295)
}
test "dscl matches only requested attribute" {
    let s = "UniqueIDString: 7\nUniqueID: 501\nPrimaryGroupID: 20\n"
    assert(owner.parse_dscl_id(s,"UniqueID")==501 && owner.parse_dscl_id(s,"PrimaryGroupID")==20)
    assert(owner.parse_dscl_id("UniqueIDString: 7\n","UniqueID")== -1)
}
test "missing malformed and oversized dscl data" {
    let bad = str.split("alice -1 501x 4294967296 18446744073709551616"," ")
    for i in 0..bad.len() { assert(owner.parse_dscl_id("UniqueID: "+bad.get(i),"UniqueID")== -1) }
    assert(owner.parse_dscl_id("broken\nUniqueID: 9\n","UniqueID")==9)
    assert(owner.parse_dscl_id("","UniqueID")== -1)
}
test "directory services names fit one record" {
    assert(owner.ds_name_ok(Bytes.from_str("alice smith")) && owner.ds_name_ok(Bytes.from_str("_www")))
    assert(!owner.ds_name_ok(Bytes.from_str("..")) && !owner.ds_name_ok(Bytes.from_str("a/b")))
    var b = Bytes.from_str("alice"); b.push(0); assert(!owner.ds_name_ok(b))
    assert(!owner.ds_name_ok(Bytes.from_str("a\n")))
}
test "passwd and group first" {
    assert(owner.resolve_name("root","user")==0)
    assert(owner.resolve_name("staff","group")==20)
}
