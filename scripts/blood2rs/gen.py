"""gen.py TOOL [OUT]: translates a tool; prints what has no rule."""
import sys,os,collections,re,subprocess
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import b2r,paths,stage
# `zeroed=False`: hsed and the regular expressions take no more instructions without it (measured on 719 combinations)
TOOLS={'hsed':b2r.Conf('hsed','apps/bsed','bsed',{'regex':'heme_regex'},zeroed=False),
 'hsort':b2r.Conf('hsort','apps/bsort','bsort',{'cli':'heme_cli'},inline=r'cmp_num_parse|cmp_numeric|cmp_slices_keys_only',hidden=r'KEY_LUT_PRINT(?:_FOLD)?'),
 'regex':b2r.Conf('regex','pkg/regex','regex',expand=r'(?:regex\.)?(?:match_utf8|lead_exact_eq)',zeroed=False),
 'hawk':b2r.Conf('hawk','apps/bawk2','bawk2',{'regex':'heme_regex'},rename={'bawk':'hawk'},shared={
  'InputReader.buf':'the record is a view of it while the VM that owns the reader prints or counts it',
  'RecordState.owned_rec':'as `InputReader.buf`, for a record that the program has changed',
  'RegexCacheEntry.re':'the slow path of `gsub` gets the regex and the cache that owns it'},outline=r'vm_run_num_loop|vm_op_(?!(?:enter_num_loop|check_field_idx|split_fast|builtin_slow|getline_slow|sub_op_slow)$)\w+'),
 'hjq':b2r.Conf('hjq','apps/bjq','bjq',{'regex':'heme_regex','cli':'heme_cli'},grown=True),
 'hwc':b2r.Conf('hwc','apps/bwc','bwc',{'cli':'heme_cli'}),'hhash':b2r.Conf('hhash','apps/bhash','bhash',{'cli':'heme_cli'}),
 'hfzf':b2r.Conf('hfzf','apps/bfzf','bfzf',{'cli':'heme_cli','fuzzy':'heme_fuzzy'}),
 'binfmt':b2r.Conf('binfmt','pkg/binfmt','binfmt'),
 'hbench':b2r.Conf('hbench','apps/bbench','bbench',{'cli':'heme_cli','binfmt':'heme_binfmt'},raw={'BenchWaitSys':'crate::bench_wait_sys'}),
 'hsqlite':b2r.Conf('hsqlite','apps/bsqlite','bsqlitecli',{'cli':'heme_cli','bsqlite':'crate::engine'}),
 'walk':b2r.Conf('walk','pkg/walk','walk',{'git':'heme_git::git'}),
 'csv':b2r.Conf('csv','pkg/csv','csv',shared={
  'StreamReader.buf':'a probe of the reader reads a view of it',
  'OwnedRecord.spans':'the record is filled from its own spans'},leaves={(caller,'for_each_row'):
  '`for_each_row` has no `defer` and changes nothing of the caller, and an error of its own comes second.'
  for caller in ('stop_on_three','Seeded quoted seams count physical breaks and decode doubled quotes')}),
 'hcsv':b2r.Conf('hcsv','apps/bcsv','bcsv',{'csv':'heme_csv_lib','cli':'heme_cli'}),
 'git':b2r.Conf('git','pkg/git','git',{'gitindex':'crate::gitindex'}),'gitindex':b2r.Conf('gitindex','pkg/gitindex','gitindex',{'git':'crate::git'}),
 'deflate':b2r.Conf('deflate','pkg/deflate','deflate'),'gzip':b2r.Conf('gzip','pkg/gzip','gzip',{'deflate':'crate::deflate'}),'zstd':b2r.Conf('zstd','pkg/zstd','zstd'),
 'hfd':b2r.Conf('hfd','apps/bfd','bfd',{'walk':'heme_walk','git':'heme_git::git','gitindex':'heme_git::gitindex','regex':'heme_regex','cli':'heme_cli'},raw={'SpecialFileSys':'crate::raw::special_file_sys'}),
 'hsd':b2r.Conf('hsd','apps/blood-sd','blood_sd',{'regex':'heme_regex','cli':'heme_cli'},rename={'blood-sd':'hsd'}),
 'ansi':b2r.Conf('ansi','pkg/ansi','ansi'),'hbat':b2r.Conf('hbat','apps/bbat','bbat',{'ansi':'heme_ansi','cli':'heme_cli'},rename={'bbat':'hbat'},raw={'PagerSigSym':'crate::raw::pager_sig_sym','GitEnvTestSys':'crate::raw::git_env_test_sys'}),
 'html':b2r.Conf('html','pkg/html','html',skip=tuple(f for f in os.listdir(b2r.ROOT+'pkg/html') if not f.startswith('entity'))),   # only the entities
 'md':b2r.Conf('md','pkg/md','md',{'ansi':'heme_ansi','html':'heme_html'}),
 'hmd':b2r.Conf('hmd','apps/bmd','bmd',{'ansi':'heme_ansi','html':'heme_html','md':'heme_md_lib','cli':'heme_cli'}),
 'fuzzy':b2r.Conf('fuzzy','pkg/fuzzy','fuzzy'),'diff':b2r.Conf('diff','pkg/diff','diff'),'toml':b2r.Conf('toml','pkg/toml','toml',grown=True),
 'hdiff':b2r.Conf('hdiff','apps/bdiff','bdiff',{'cli':'heme_cli','diff':'heme_diff_lib'}),'htoml':b2r.Conf('htoml','apps/btoml','btoml',{'cli':'heme_cli','toml':'heme_toml_lib','diff':'heme_diff_lib'},grown=True),
 'hloc':b2r.Conf('hloc','apps/blood-loc','bloc',{'cli':'heme_cli','walk':'heme_walk'}),
 'hgrep':b2r.Conf('hgrep','apps/bgrep','bgrep',{'walk':'heme_walk','regex':'heme_regex','cli':'heme_cli','verify':'crate::verify','deflate':'heme_compress::deflate','gzip':'heme_compress::gzip','zstd':'heme_compress::zstd'}),
 'cli':b2r.Conf('cli','std/cli','cli',skip=b2r.MACROS),
 'tokens':b2r.Conf('tokens','pkg/ui_tokens','ui_tokens'),'doc':b2r.Conf('doc','pkg/ui_doc','ui_doc',{'ui_tokens':'heme_ui_tokens'}),
 'terminal':b2r.Conf('terminal','pkg/terminal','terminal',{'ansi':'heme_ansi','ui_tokens':'heme_ui_tokens'}),
 'tui':b2r.Conf('tui','pkg/tui','tui',{'terminal':'heme_terminal','ui_tokens':'heme_ui_tokens','ui_doc':'heme_ui_doc','fuzzy':'heme_fuzzy'}),
 'hdu':b2r.Conf('hdu','apps/bdu','bdu',{'cli':'heme_cli','walk':'heme_walk','terminal':'heme_terminal','ui_tokens':'heme_ui_tokens'}),
 'hpm':b2r.Conf('hpm','apps/bpm','bpm',{'cli':'heme_cli','terminal':'heme_terminal','tui':'heme_tui','ui_tokens':'heme_ui_tokens'}),
}
def out_name(f): return 'tests/'+('expanded_' if f.startswith('expanded/') else '')+os.path.basename(f).replace('_tests.blood','.rs') if f.endswith('_tests.blood') else f.replace('.blood','.rs')
def expand(conf):
    """Writes what the derives of the sources stand for (`derive.py`), if a source is newer than that."""
    import derive as d
    for src in conf.src:
        fs=[f for f in b2r.sources(src,True,conf.skip) if '@derive' in open(f).read()]
        todo=[f for f in fs if d.types(f)]
        out=lambda f: os.path.join(b2r.EXPANDED,os.path.relpath(f,b2r.ROOT))
        if any(not os.path.exists(out(f)) or os.path.getmtime(out(f))<max(os.path.getmtime(f),os.path.getmtime(d.__file__)) for f in todo): d.main(b2r.EXPANDED,[os.path.relpath(f,b2r.ROOT) for f in todo],True)
def compile_time(w):
    """Leaves out what runs derivers of Blood on `std.meta.Schema` values: tests, or statements of tests, and the helpers only they have. Returns their names."""
    gone=[];exported=set()
    for f in w.pkg:
        for it in w.pkg[f][0]:
            if it.k=='fn' and any(a[0]=='export' for a in it.attrs): exported.add(it.name.split('.')[-1]);gone.append(f'{f}:{it.line} fn {it.name} (for C)')
        w.pkg[f][0][:]=[it for it in w.pkg[f][0] if not(it.k=='fn' and it.name.split('.')[-1] in exported and any(a[0]=='export' for a in it.attrs))]
    for f in [f for f in w.pkg if f.endswith('_tests.blood')]:
        its,toks=w.pkg[f][0],w.pkg[f][1];names=set(exported)
        def hit(ts,names):
            v=[t.v if t.k!='str' else '' if isinstance(t.v,str) else '' for t in ts]
            return any(v[i:i+3]==['std','.','meta'] or v[i]=='internal' and v[i+2:i+3] in(['derive_command'],['derive_value']) for i in range(len(v))) or any(t.v in names if t.k=='id' else isinstance(t.v,list) and any(re.search(r'\b'+n+r'\b',repr([p[1:] for p in t.v if p[0]=='e'])) for n in names) for t in ts)
        while True:
            n0=len(names)
            for it in its:
                if it.k in('fn','const','struct','enum') and it.name.split('.')[-1] not in names and hit(toks[it.t0:it.t1],names): names.add(it.name.split('.')[-1]);gone.append(f'{f}:{it.line} {it.k} {it.name}')
            if len(names)==n0: break
        keep=[]
        for it in its:
            if it.k in('fn','const','struct','enum') and it.name.split('.')[-1] in names: continue
            if it.k=='test' and hit(toks[it.t0:it.t1],names):
                st=it.body.stmts;own=set(names);left=[]
                for i,q in enumerate(st):
                    ts=[t for t in toks[it.t0:it.t1] if t.line>=q.line and (i+1==len(st) or t.line<st[i+1].line)]
                    if not hit(ts,own): left.append(q)
                    elif q.k=='let': own|={t.v for t in ts[1:2] if isinstance(t.v,str)}
                    elif ts and ts[0].v in own: pass
                said=any(q.k=='assert' or q.k=='expr' and q.e.k=='call' and getattr(q.e.f,'v','')=='assert' for q in left)
                gone.append(f'{f}:{it.line} test {it.name}'+(f' (kept {len(left)} of {len(st)} statements)' if said else ''))
                if not said or (exported and hit(toks[it.t0:it.t1],exported)): gone[-1]=gone[-1].split(' (kept ')[0]+(' (needs functions for C)' if (exported and hit(toks[it.t0:it.t1],exported)) else '');continue
                it.body.stmts=left
            keep.append(it)
        its[:]=keep
    return gone
def main():
    if os.environ.get('B2R_EXPANDED'): paths.part(os.environ['B2R_EXPANDED'],'derives that are there already')
    t=sys.argv[1];b2r.CONF=TOOLS[t];out=sys.argv[2] if len(sys.argv)>2 else f'{paths.WORK}/{t}/gen'
    if t in stage.NEEDS_UI:
        b2r.ROOT=stage.make_ui(paths.WORK+'/stage_ui');b2r.EXPANDED=paths.WORK+'/stage_ui_exp';stage.expand_ui(b2r.CONF,b2r.EXPANDED)
        import b2r_std
        b2r_std.STDFN['std.arena.check_ordinal_bound']=lambda s,e,x: b2r.R(f'assert!({s.rv(s.ex(e.args[0].e,b2r.U64)).c} < {s.rv(s.ex(e.args[1].e,b2r.U64)).c})',b2r.UNIT)
    else: expand(b2r.CONF)
    if t in stage.NEEDS: b2r.ROOT=stage.make(paths.WORK+'/stage')
    w=b2r.World();msgs=[];gone=compile_time(w)
    import checked_facts
    w.checked=(w.canonical_routes.facts if w.canonical_routes is not None else
               checked_facts.configured(w,b2r.CONF,b2r.ROOT))
    os.makedirs(out,exist_ok=True);open(os.path.join(out,'omitted.txt'),'w').write('\n'.join(gone)+'\n')
    if any('for C)' in g for g in gone): print(sum(g.endswith('(for C)') for g in gone),'functions for C and',sum('needs functions for C' in g for g in gone),'tests of them left out, see omitted.txt')
    if gone: print(sum(' test ' in g and ' (kept ' not in g and 'for C' not in g for g in gone),'tests of compile-time derivers left out, see omitted.txt')
    if not any(f=='main.blood' for f in w.pkg):
        ty={n:w.struct.get(n) or w.enum.get(n) for n in w.user if w.struct.get(n) or w.enum.get(n)}
        def names(t):
            if isinstance(t,tuple) and t and t[0]=='path': yield t[1]
            for x in t if isinstance(t,(tuple,list)) else ():
                if isinstance(x,(tuple,list)): yield from names(x)
        parts=lambda it:[f.ty for f in it.fields] if it.k=='struct' else [t for v in it.variants for _,t in v.fields]
        bad={n for n,it in ty.items() if getattr(it,'linear',False)}
        no={'Fd','DirFd','Mutex','Channel','Atomic','ReadMap','SharedReadMap','SharedReadWriteMap','Task','AtomicFile','DirPinPool','SlotMap'}
        while True:
            new={n for n,it in ty.items() if n not in bad and any(x in bad or x.split('.')[-1] in no or t and t[0]=='fn' for t in map(w.norm,parts(it)) for x in names(t))}
            if not new: break
            bad|=new
        for n in ty:
            if n not in bad and not n.startswith('std.'): b2r.Emit.clones.add(n)
    # The first pass finds which types have to be cloned.
    for f in w.pkg: e=b2r.Emit(w,f);e.msgs=[];e.file_out()
    b2r.WINDOWS.clear()
    b2r.STATS.clear();w.used=set()
    if w.checked is not None: w.checked.reset_usage()
    if w.canonical_routes is not None:w.canonical_routes.reset_usage()
    prog=set();every=set();rewrites=[]
    for f in w.pkg:
        w.used=set();e=b2r.Emit(w,f);e.watch=True;e.msgs=[];c=e.file_out();rewrites.extend(e.rewrite_records);p=os.path.join(out,out_name(f));os.makedirs(os.path.dirname(p),exist_ok=True)
        for z in set(re.findall(r'(?<![\w:.])[A-Z]\w+',c)):  # a type that only a pattern names
            if z not in w.user and not hasattr(b2r,'_'+z) and (z in w.struct or z in w.enum) and 'type '+z not in w.used and re.search(r'\bErr\('+z+r' \{',c): w.used.add('type '+z)
        if t in ('walk','md'):
            # Both import heme-rt's hand port of Blood's std.btree, not Rust's collection.
            alias='AncestorMap' if t=='walk' else 'OrderedMap'
            c=re.sub(r'\b(?:rt::)?BTreeMap(?=<|::new\()', alias, c)
            w.used-={'type BTreeMap',*('std.BTreeMap.'+m for m in ('new','len','get_view','get_cloned','insert','remove','clear','is_empty','contains'))}
        open(p,'w').write(f'//! `{b2r.CONF.src[0]}/{f}`.\nuse crate::*;\n\n'+c);msgs+=e.msgs;prog|=set() if f.endswith('_tests.blood') else w.used;every|=w.used
    root=''
    for f in w.pkg:
        o=out_name(f);m=re.sub(r'\W+','_',o[:-3]);tst=f.endswith('_tests.blood')
        if tst:
            root+=f'#[cfg(test)]\n#[allow(non_snake_case)]\n#[path = "{o}"]\nmod {b2r.rn(m)};\n';ns=lambda f:{i.ns for i in w.pkg[f][0][:1]};gs=[g for g in w.pkg if g!=f and g.endswith('_tests.blood') and ns(g)==ns(f)]
            if gs:
                p=os.path.join(out,o);c=open(p).read();us=''.join('#[allow(unused_imports)]\nuse crate::'+b2r.rn(re.sub(r'\W+','_',out_name(g)[:-3]))+'::*;\n' for g in gs);open(p,'w').write(c.replace('use crate::*;\n','use crate::*;\n'+us,1))
            continue
        root+=('#[cfg(test)]\n' if tst else '')+f'#[path = "{o}"]\nmod {b2r.rn(m)};\n'+('#[cfg(test)]\n' if tst else '')+f'#[allow(unused_imports)]\npub use {b2r.rn(m)}::*;\n'
    if len({out_name(f) for f in w.pkg})!=len(w.pkg): raise SystemExit('two sources have one name: '+str(sorted(map(out_name,w.pkg))))
    own=set(w.user)|{i.tr[1].split('.')[-1] for v in w.pkg.values() for i in v[0] if i.k=='trait'}|{n.split('.')[-1] for n,f in w.fn.items() if f.user}|{n for n,c in w.const.items() if getattr(c,'user',False)}
    names=sorted((set(b2r.RTNAMES)|({'PushGrown'} if b2r.CONF.grown else set())|{u[5:] for u in prog if u.startswith('type ') and '.' not in u})-own-{'Option','Result','Box','Vec','Ordering'})
    root='#[allow(unused_imports)]\npub(crate) use rt::{'+', '.join(names)+'};\n#[allow(unused_imports)]\npub(crate) use std::cmp::Ordering;\n'+root
    more=sorted({u[5:] for u in every-prog if u.startswith('type ') and '.' not in u}-own-set(names)-{'Option','Result','Box','Vec','Ordering'})
    if more: root='#[cfg(test)]\n#[allow(unused_imports)]\npub(crate) use rt::{'+', '.join(more)+'};\n'+root
    open(os.path.join(out,'mods.rs'),'w').write(root)
    const={f'const {n}' for n in w.conststd};every|=const;prog|=const
    ours=lambda u:u.split(' ')[-1].split('.')[0] not in w.ext  # what other packages define is not for heme-rt
    every={u for u in every if ours(u)};prog={u for u in prog if ours(u)}
    open(os.path.join(out,'used.txt'),'w').write('\n'.join(sorted(every)));open(os.path.join(out,'used_program.txt'),'w').write('\n'.join(sorted(prog)))  # without the tests
    if getattr(w,"namespace_lowering",None) is not None:
        from dataclasses import asdict
        import hashlib,json
        lowered=w.namespace_lowering
        aliases=[]
        for key,alias in sorted(lowered.aliases.items()):
            decl=lowered.plan.symbols[key].declaration
            file=w.namespace_source_files[decl.anchor.file]
            rust_file=out_name(file)
            with open(os.path.join(out,rust_file),'rb') as raw: data=raw.read()
            text=data.decode()
            kind=decl.kind
            # The mapping is a declaration identity witness, not just a
            # changed word count. Refuse an alias that the emitter omitted,
            # duplicated or allocated to a different declaration.
            count=len(re.findall(r'\b'+re.escape(kind)+r'\s+'+re.escape(b2r.rn(alias))+r'\b',text))
            aliases.append({'binding':asdict(key),'alias':alias,'definition':asdict(decl.anchor),
                            'rust_file':rust_file,'rust_file_sha256':hashlib.sha256(data).hexdigest(),
                            'declaration_count':count})
            if count!=1:msgs.append(f'{file}: namespace alias {alias} declaration count {count}, expected one')
        audit={'schema':1,'scope':'bounded source-proven canonical alias emission, not arbitrary dynamic dispatch',
               'aliases':aliases,'events':[asdict(e) for e in lowered.events]}
        with open(os.path.join(out,'namespace-rewrites.json'),'w',encoding='utf-8') as f:
            json.dump(audit,f,sort_keys=True,indent=2);f.write('\n')
    import rustfns;msgs+=rustfns.wrong(out)
    k=collections.Counter(re.sub(r"^[^:]*:\d+: ",'',m)[:110] for m in msgs)
    msgs+=[f'shared field without a use: {k}' for k in b2r.CONF.shared if k not in b2r.CONF.sharedseen]
    if b2r.WINDOWS: print('one range check for several loads:',len(b2r.WINDOWS));[print('  ',f'{f}: {t}') for f,l,t in b2r.WINDOWS]
    print(len(msgs),'messages');[print(n,m) for m,n in k.most_common(int(os.environ.get('N','70')))]
    open(out+'/messages.txt','w').write('\n'.join(msgs))
    if w.checked is not None: w.checked.finish(os.path.join(out,'checked-facts.json'))
    if w.canonical_routes is not None:w.canonical_routes.finish(os.path.join(out,'canonical-bindings.json'))
    if rewrites:
        import json
        with open(os.path.join(out,'rewrite-proofs.json'),'w') as log: json.dump(rewrites,log,indent=2,sort_keys=True);log.write('\n')
    n={m[7:]:n for m,n in b2r.STATS.items() if m.startswith('order: ')}
    print('lists worked out in part before they are made:',sum(n.values()),dict(sorted(n.items())))
    k=[m[16:] for m in b2r.STATS if m.startswith('element copied: ')];print('elements of lists copied into a value of their own:',len(k));[print('  ',m) for m in sorted(k)]
    folded={k.split(': ',1)[1]:v for k,v in b2r.STATS.items() if k.startswith('field move/restore folded: ')}
    if folded: print('field move/restore folded:',sum(folded.values()),dict(sorted(folded.items())))
    print('--- std used');[print(n,m[4:]) for m,n in b2r.STATS.most_common() if m.startswith(('std:','method:'))][:0]
if __name__=='__main__': main()
