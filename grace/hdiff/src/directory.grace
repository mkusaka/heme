use std.fs
use std.str
use read
use title
fn entry(dir:str,leaf:str) -> str {
    var n=str.len(dir)
    while n>0 && str.byte_at(dir,n-1)==47 { n-=1 }
    str.slice(dir,0,n)+"/"+leaf
}
fn leaf(path:str) -> str { str.slice(path,str.rfind(path,"/")+1,str.len(path)) }
fn not_dir(path:str) -> bool with fs.Read {
    for i in 1..str.len(path) {
        if str.byte_at(path,i)==47 && fs.is_file(str.slice(path,0,i)) { return true }
    }
    false
}
pub fn input_error(path:str) -> i64 with fs.Read {
    var why="No such file or directory"
    if not_dir(path) { why="Not a directory" }
    else if fs.is_dir(path) { why="Is a directory" }
    eprintln("hdiff: "+path+": "+why)
    2
}
fn kind(path:str) -> str with fs.Read {
    if fs.is_dir(path) { return "directory" }
    if fs.file_size(path)==0 { return "regular empty file" }
    "regular file"
}
fn directory(mut out:Bytes,x:str,y:str,names:StrVec,o:Vec[i64],depth:i64,mut parents:StrVec) -> i64 with fs.Read {
    if depth>0 && o[114]==0 { out.push_str("Common subdirectories: "+x+" and "+y+"\n"); return 0 }
    let ax=fs.abs_path(x); let ay=fs.abs_path(y)
    if ax==ay { return 0 }
    for k in 0..depth {
        if parents.get(2*k)==ax && parents.get(2*k+1)==ay { eprintln("hdiff: "+x+": recursive directory loop"); return 2 }
    }
    var stack=StrVec.new()
    for k in 0..(2*depth) { stack.push(parents.get(k)) }
    stack.push(ax); stack.push(ay)
    var left=fs.list_dir(x); var right=fs.list_dir(y)
    left.sort(); right.sort()
    var i=0; var j=0; var code=0
    while i<left.len() || j<right.len() {
        var cmp=0
        if i==left.len() { cmp=1 } else if j==right.len() { cmp= -1 } else { cmp=str.cmp(left.get(i),right.get(j)) }
        var name=""
        if cmp<=0 { name=left.get(i); i+=1 }
        if cmp>=0 { name=right.get(j); j+=1 }
        var c=1
        if cmp!=0 && o[78]==0 {
            var parent=x
            if cmp>0 { parent=y }
            out.push_str("Only in "+parent+": "+name+"\n")
        } else { c=dispatch(mut out,entry(x,name),entry(y,name),names,o,depth+1,mut stack) }
        if c>code { code=c }
    }
    code
}
fn dispatch(mut out:Bytes,x:str,y:str,names:StrVec,o:Vec[i64],depth:i64,mut parents:StrVec) -> i64 with fs.Read {
    let ma=x!="-" && !fs.exists(x); let mb=y!="-" && !fs.exists(y)
    let da=x!="-" && fs.is_dir(x); let db=y!="-" && fs.is_dir(y)
    if (ma || mb) && (o[78]==0 || (ma && mb) || (ma && not_dir(x)) || (mb && not_dir(y))) {
        if ma { input_error(x) }; if mb { input_error(y) }; return 2
    }
    if (da || ma) && (db || mb) { return directory(mut out,x,y,names,o,depth,mut parents) }
    if da || db {
        if depth==0 {
            if x=="-" || y=="-" { eprintln("hdiff: cannot compare '-' to a directory"); return 2 }
            if da {
                let p=entry(x,leaf(y))
                if !fs.exists(p) { return input_error(p) }
                if !fs.is_dir(p) { return read.files_run(mut out,p,y,names,o,false) }
            } else {
                let p=entry(y,leaf(x))
                if !fs.exists(p) { return input_error(p) }
                if !fs.is_dir(p) { return read.files_run(mut out,x,p,names,o,false) }
            }
        }
        out.push_str("File "+title.name(names,0,x)+" is a "+kind(x)+" while file "+title.name(names,1,y)+" is a "+kind(y)+"\n")
        return 1
    }
    read.files_run(mut out,x,y,names,o,depth>0)
}
pub fn diff_run(mut out:Bytes,x:str,y:str,names:StrVec,o:Vec[i64]) -> i64 with fs.Read {
    var stack=StrVec.new()
    dispatch(mut out,x,y,names,o,0,mut stack)
}
