#!/usr/bin/env python3
"""Portable proof-data helpers. Explicit actual input pins; no archive or private workspace dependencies."""
from __future__ import annotations
import hashlib,importlib.util,json,math,os,re,stat,sys,shutil
from collections import Counter
from pathlib import Path
sys.dont_write_bytecode=True

COMPILER='c3b7430d145ebedb7248e0b92a86780d14c8c211'


FULL_SHA='da5c20670f937156b143da131c9f516770478b1e1a804ec26211887e45376420'


TINY_SHA='33d371eeb93be38ac96d7802682a78d8b7205e1e05e9c93f4011dee4abd825d6'


VALIDATORS={'validate-instance-proof-detached.py':'322d90d87614f76a002feb0b2990c2e69562e53a2cdd0c25f071f52fea237e73',
            'validate-place-contract-instance-detached.py':'e54029f03834309a4b8b0ded8dd1b48e3bb8537fbf84a259267ceccb388fdf9f'}


REPORT_FIELDS={'schema','compiler_sha','proof_scope','entry','entry_hi','entry_lo','target','source_files','selected_source_defs','instances'}


ROW_FIELDS={'id_hi','id_lo','caller','file','unit_id','link_unit_kind','link_unit_hash','specialization','status','checked_unit_sha256','proof'}


IDENTITY_FIELDS=ROW_FIELDS-{'status','checked_unit_sha256','proof'}


PROOF_FIELDS={'source_def_hash','source_hi','source_lo','source_start','source_end','request_key','origin_key','cfg_hex','cfg_sha256','facts_hex','facts_sha256','facts_complete','slots','env_rows','op_count','block_count','use_count','temp_count','place_count','type_count','release_count','ownership','operations','place_graph','calls'}


class Refusal(ValueError):pass


def need(ok,msg):
    if not ok:raise Refusal(msg)


def sha(b):return hashlib.sha256(b).hexdigest()


def sha_file(path):
    path=Path(path);regular(path)
    h=hashlib.sha256()
    with path.open('rb') as f:
        for b in iter(lambda:f.read(2**20),b''):h.update(b)
    return h.hexdigest()


def regular(path):
    path=Path(path);need(path.is_absolute() and path.resolve(strict=True)==path and stat.S_ISREG(path.lstat().st_mode),'nonregular or linked input '+str(path))


def pinned(path,digest):
    need(hash64(digest),'missing actual expected hash');regular(path);b=Path(path).read_bytes();need(sha(b)==digest,'pinned bytes differ '+str(path));return b


def hash64(h):return type(h) is str and re.fullmatch('[0-9a-f]{64}',h) is not None


def uint(x,lim=2**64):return type(x) is int and 0<=x<lim


def u(s):
    need(type(s) is str and not s.startswith('/') and '\\' not in s and all(n not in ('','.','..') for n in s.split('/')),'unsafe relative source '+str(s));return s


def unique(rows):
    x={}
    for k,v in rows:need(k not in x,'duplicate JSON key '+k);x[k]=v
    return x


def nonfinite(_):raise Refusal('nonfinite JSON number')


def decode(raw):return json.loads(raw.decode('utf8'),object_pairs_hook=unique,parse_constant=nonfinite)


def canonical(x):return json.dumps(x,sort_keys=True,ensure_ascii=False,separators=(',',':'),allow_nan=False).encode('utf8')


def eq(a,b):return canonical(a)==canonical(b)


def cj(x):return sha(canonical(x))


def write(path,obj):
    path=Path(path);need(path.is_absolute() and path.parent.resolve(strict=True)==path.parent and not path.exists() and not path.is_symlink(),'new receipt path required')
    with path.open('x') as f:json.dump(obj,f,sort_keys=True,indent=2,ensure_ascii=False,allow_nan=False);f.write('\n')
    return sha_file(path)


def selected_sources(report,root):
    root=Path(root);need(root.is_absolute() and root.resolve(strict=True)==root and root.is_dir(),'noncanonical source root')
    out={}
    for s in report['source_files']:
        need(type(s) is dict and set(s)=={'file','sha256','bytes'} and uint(s['bytes']),'bad actual source record')
        name=u(s['file']);need(name.endswith('.blood') and name not in out,'duplicate source record')
        content=pinned(root/name,s['sha256']);need(len(content)==s['bytes'],'source length mismatch');content.decode('utf8');out[name]=content
    need(out,'empty source selection');return out


def identity(r):return {k:r[k] for k in sorted(IDENTITY_FIELDS)}


def product(r):return (r['id_hi'],r['id_lo'],r['specialization'],r['unit_id'])


def source_defs(report):
    out={}
    for d in report['selected_source_defs']:
        need(type(d) is dict and set(d)=={'hi','lo','caller','file'} and uint(d['hi']) and uint(d['lo']) and type(d['caller']) is str and bool(d['caller']),'bad selected source identity')
        k=(d['hi'],d['lo']);need(k not in out,'duplicate selected source');u(d['file']);out[k]=d
    return out


def check_identity(r,defs,sources):
    k=(r['id_hi'],r['id_lo']);need(all(uint(x) for x in k) and k in defs,'unselected Link product')
    d=defs[k];need(r['caller']==d['caller'] and r['file']==d['file'] and r['file'] in sources,'Link owner/source identity mismatch')
    need(hash64(r['unit_id']) and hash64(r['link_unit_hash']) and r['link_unit_kind'] in ('symbol','content') and (r['specialization'] is None or hash64(r['specialization'])),'invalid Link product lineage')
    return product(r)


def old_check(old,sources):
    defs=source_defs(old);seen=set();units=set()
    statuses=Counter()
    for r in old['instances']:
        need(type(r) is dict and set(r)==ROW_FIELDS,'unexpected earlier Link row schema')
        k=check_identity(r,defs,sources);need(k[:-1] not in seen and r['unit_id'] not in units,'duplicate old Link product')
        seen.add(k[:-1]);units.add(r['unit_id']);need(hash64(r['checked_unit_sha256']),'earlier CheckedUnit hash missing')
        statuses[r['status']]+=1
        if r['status']=='checked_instance':
            p=r['proof'];need(type(p) is dict and set(p)==PROOF_FIELDS and p['facts_complete'] is True and (p['source_hi'],p['source_lo'])==k[:2],'old complete Instance proof mismatch')
            need(p['origin_key']['def']['kind']=='definition' and hash64(p['origin_key']['canonical_id']) and p['place_graph']['phase']=='instance_checked','old proof scope mismatch')
        else:need(r['status']=='unavailable' and r['proof'] is None,'old unavailable proof unexpectedly supplied')
    return {'selected_defs':len(defs),'link_rows':len(seen),'statuses':dict(statuses)}


def incoming(old,accepted=None):
    accepted=accepted if accepted is not None else {product(r):r['proof'] for r in old['instances'] if r['status']=='checked_instance'}
    index={product(r):r for r in old['instances']}; counts=Counter();hit=Counter()
    for caller,proof in accepted.items():
        need(caller in index and type(proof) is dict and type(proof['calls']) is list,'invalid incoming source proof')
        for c in proof['calls']:
            target=(c['id_hi'],c['id_lo'],c['specialization'],c['unit_id']);counts['all_observed_edges']+=1
            if target in index:
                counts['captured_edges']+=1;hit[target]+=1
                if index[target]['status']=='unavailable':counts['to_old_unavailable']+=1
            else:counts['outside_captured_edges']+=1
    unavail=[product(r) for r in old['instances'] if r['status']=='unavailable']
    root=[k for k in unavail if k[:2]==(old['entry_hi'],old['entry_lo'])]
    return {'observed_counts':dict(counts),'old_unavailable_with_incoming':sum(hit[k]>0 for k in unavail),'old_unavailable_without_observed_incoming':sum(hit[k]==0 for k in unavail),'old_unavailable_root_rows':len(root),'no_unused_rows_claimed':True}


def exact_metadata(old,new,allowed_new_report_fields=()):
    need(type(new) is dict and set(new)==REPORT_FIELDS|set(allowed_new_report_fields),'candidate report field set differs')
    for k in REPORT_FIELDS-{'instances'}:need(eq(new[k],old[k]),'candidate source/report metadata differs '+k)
    need(type(new['instances']) is list and len(new['instances'])==len(old['instances']),'candidate Link product cardinality differs')


def compare_old_rows(old,new,source_root,extra_fields,rev3_digest_field,*,allowed_new_report_fields=()):
    """Base-line identity + proof parity only. New status/reason schemas are
    intentionally a separate gate. Never accepts a new proof by projection."""
    exact_metadata(old,new,allowed_new_report_fields)
    sources=selected_sources(new,source_root);defs=source_defs(new);old_check(old,sources);seen=set();old_proofs=0
    changes=0;oldhashes=0
    for i,(a,b) in enumerate(zip(old['instances'],new['instances'])):
        need(type(b) is dict and set(b)==ROW_FIELDS|set(extra_fields),'candidate Link row field set differs')
        key=check_identity(b,defs,sources);need(key[:-1] not in seen,'duplicate candidate Link product');seen.add(key[:-1])
        need(eq(identity(a),identity(b)),'candidate original ordered Link identity differs at '+str(i))
        need(hash64(b['checked_unit_sha256']),'candidate actual CheckedUnit hash absent')
        need(rev3_digest_field in b and b[rev3_digest_field]==a['checked_unit_sha256'],'candidate actual Rev3-prefix CheckedUnit digest differs')
        oldhashes+=1;changes+=int(a['checked_unit_sha256']!=b['checked_unit_sha256'])
        if a['status']=='checked_instance':
            need(b['status']=='checked_instance' and eq(a['proof'],b['proof']),'old checked Instance lost or canonical proof changed '+str(i));old_proofs+=1
        else:need(a['proof'] is None,'old unavailable baseline proof present')
    return {'old_checked_proofs_byte_exact_canonical':old_proofs,'all_ordered_source_link_identities_exact':len(seen),'all_legacy_checked_unit_prefix_digests_exact':oldhashes,'changed_actual_new_checked_unit_digests':changes,'new_proof_eligibility_checked_here':False},sources


def workspace_digest(root):
    root=Path(root);need(root.is_absolute() and root.resolve(strict=True)==root and root.is_dir(),'noncanonical workspace root')
    rows={}
    for directory,dirs,names in os.walk(root,followlinks=False):
        base=Path(directory)
        dirs[:]=sorted(x for x in dirs if x not in ('.git','.blood','__pycache__'))
        need(not any((base/x).is_symlink() for x in dirs),'linked workspace directory')
        for n in names:
            if n.endswith('.blood') or n=='package.lock':
                f=base/n;rows[f.relative_to(root).as_posix()]=sha_file(f)
    need(rows,'empty actual workspace')
    return sha(json.dumps(rows,sort_keys=True,separators=(',',':'),ensure_ascii=True).encode())


def guard(root):
    m=int(next(x.split()[1] for x in Path('/proc/meminfo').read_text().splitlines() if x.startswith('MemAvailable:')));d=shutil.disk_usage(root).free
    need(m>=4194304 and d>=4*1024**3,'independent data verifier resource guard');return {'mem_available_kib':m,'free_bytes':d}
def load_old_validator(directory):
    need(directory.is_absolute() and directory.resolve(strict=True)==directory and directory.is_dir(),'canonical old validator directory required')
    for name,digest in VALIDATORS.items():pinned(directory/name,digest)
    spec=importlib.util.spec_from_file_location('pinned_instance_detached',directory/'validate-instance-proof-detached.py');module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);return module
