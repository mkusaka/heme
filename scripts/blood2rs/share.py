"""Fields that a program reads through a view while it hands on their owner as `mut`: `Conf.shared`.

Blood accepts `f(mut vm, vm.reader.buf.view_of())` when it can prove that `f` does not write the buffer, and refuses it
otherwise. Rust has no such proof across functions, so these fields are `Rc<T>`: a view that is live across such a call
holds the value itself, and a write goes through `rt::own_mut`, which copies only if a view is still held.

`Emit.x_dot` writes such a field as `NAME__shared`. This is the last pass over a function; it takes the mark away.
"""
import re
M='__shared'
W=r'[A-Za-z_]\w*'
# Methods of a vector that write it.
WRITES='push|clear|drain|extend_from_slice|truncate|reserve|resize|insert|remove|pop|copy_within|swap|swap_remove|fill|append|iter_mut|as_mut_slice|zeroize|consume|set|get_mut|sort|retain'
def back(c,i):
    """Where the place expression that ends before `i` begins: names, `.`, and `[..]`."""
    while i:
        if c[i-1]==']':
            d=1;i-=1
            while d: i-=1;d+={']':1,'[':-1}.get(c[i],0)
        elif c[i-1].isalnum() or c[i-1] in '_.': i-=1
        else: break
    return i
def close(c,i):
    """The bracket that closes the one at `i`. Texts and characters are skipped."""
    d=0
    while True:
        q=c[i]
        if q=='"':
            i+=1
            while c[i]!='"': i+=2 if c[i]=='\\' else 1
        elif q=="'" and re.match(r"'(\\.[^']*|[^'\\])'",c[i:]): i+=len(re.match(r"'(\\.[^']*|[^'\\])'",c[i:])[0])-1
        elif q in '([{': d+=1
        elif q in ')]}':
            d-=1
            if d==0: return i
        i+=1
def alive(c,names,root):
    """Whether one of `names` is used in or after a statement that hands on `root` whole. `c` is the rest of the function."""
    if not names: return False
    whole=r'\bself\.\w+\(' if root=='self' else rf'[(,] ?(?:&mut \*?)?{root}(?=[,)])'
    names=list(names)
    # what is made from the view is a view as well
    for m in re.finditer(r'\blet (?:mut )?(\w+)(?:: &[^=]*)? = ',c):
        k=m.end();d=0
        while k<len(c) and (c[k]!=';' or d): d+=(c[k] in '([{')-(c[k] in ')]}');k+=1
        if m[1] not in names and '&' in c[m.start():k] and re.search(r'\b(?:'+'|'.join(names)+r')\b',c[m.end():k]): names.append(m[1])
    use=re.compile(r'\b(?:'+'|'.join(map(re.escape,names))+r')\b')
    return any(use.search(c,c.rfind('\n',0,m.start())+1) for m in re.finditer(whole,c))
def share(c,owners):
    """`owners`: names of parameters that are handed on whole, so that a view has to hold the value."""
    n=[0]
    while M in c:
        i=c.index(M);e=i+len(M);a=back(c,i);path=c[a:i];rest=c[e:];root=path.split('.')[0].split('[')[0]
        own=f'rt::own_mut(&mut {path})'
        if c[:a].endswith('&mut '):
            c=c[:a-5]+own+rest if not rest[:1] in('.','[') else c[:a-5]+'&mut '+own+rest;continue
        m=re.match(r'\s=\s(?!=)',rest)
        if m:
            j=e+m.end();k=j;d=0
            while c[k]!=';' or d: d+=(c[k] in '([{')-(c[k] in ')]}');k+=1
            c=c[:a]+path+' = std::rc::Rc::new('+c[j:k]+')'+c[k:];continue
        if re.match(rf'\.(?:{WRITES})\(',rest) or re.match(r'(?:\.\w+|\[[^\]]*\])+\s(?:[-+*/|&^]|<<|>>)?=\s',rest): c=c[:a]+own+rest;continue
        if re.search(r'\blet [^=;\n]*\bref [^=;\n]* = $',c[:a]): c=c[:a]+'*'+path+rest;continue
        if rest.startswith('.clone()'): c=c[:a]+f'(*{path})'+rest;continue
        if c[:a].endswith('&'):
            line=c.rfind('\n',0,a)+1;head=c[line:a-1]
            let=re.match(r'let ([^=]*) = $',head);bound=re.findall(r'\b[a-z_]\w*\b',let[1].split(':')[0]) if let else []
            if root in owners and alive(c[c.find('\n',e):],[b for b in bound if b not in('mut','ref')],root):
                n[0]+=1;v=f'held_{n[0]}';c=c[:line]+f'let {v} = std::rc::Rc::clone(&{path});\n'+head+('&*'+v if rest[:1] not in('.','[') else '&'+v)+rest;continue
            # an argument next to its owner: `f(vm, &vm.reader.buf, ..)`
            o=c.rfind('(',line,a);hit=re.search(rf'({W}(?:(?:::|\.){W})*)\((?:&mut \*?)?{root}, (?:[^()]*, )?(?:&\()?&$',c[line:a]) if root in owners else None
            if hit:
                s=line+hit.start();b=line+hit.end(1);z=close(c,b);n[0]+=1;v=f'held_{n[0]}'
                c=c[:s]+f'{{ let {v} = std::rc::Rc::clone(&{path}); '+c[s:a-1]+('&*'+v if rest[:1] not in('.','[') else '&'+v)+c[e:z+1]+' }'+c[z+1:];continue
            c=c[:a]+('*' if rest[:1] not in('.','[') else '')+path+rest;continue
        c=c[:a]+path+rest
    return c
