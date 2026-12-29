use lines
fn confirmed(a:Bytes,b:Bytes,s:Vec[i64],t:Vec[i64],o:Vec[i64],i:i64,j:i64,n:i64,m:i64,wide:bool) -> bool {
    if i>n || j>m { return false }
    var want=8
    if wide { want=32 }
    var k=0
    while k<want && i+k<n && j+k<m && lines.matches(a,b,s,t,i+k,j+k,o) { k+=1 }
    if k==want { return true }
    if wide { return false }
    if i+k==n || j+k==m { return i+k==n && j+k==m }
    k>=4 && s[i+4]-s[i]>=128
}
// Return a pair of offsets, low 16 bits for the right side.
pub fn find_local_resync(a:Bytes,b:Bytes,s:Vec[i64],right:Vec[i64],o:Vec[i64],i:i64,j:i64,n:i64,m:i64,band:bool) -> i64 {
    for d in 1..25 {
        for x in 0..(d+1) {
            if confirmed(a,b,s,right,o,i+x,j+d-x,n,m,false) { return 65536*x+d-x }
        }
    }
    if band {
        for k in 13..49 {
            if i+k>n || j+k>m { break }
            if confirmed(a,b,s,right,o,i+k,j+k,n,m,false) { return 65537*k }
            for t in 1..4 {
                if confirmed(a,b,s,right,o,i+k-t,j+k,n,m,false) { return 65537*k-t*65536 }
                if confirmed(a,b,s,right,o,i+k,j+k-t,n,m,false) { return 65537*k-t }
            }
        }
    }
    for k in 25..1025 {
        if i+k+32>n && j+k+32>m { break }
        if confirmed(a,b,s,right,o,i+k,j,n,m,true) { return k*65536 }
        if confirmed(a,b,s,right,o,i,j+k,n,m,true) { return k }
    }
    -1
}
