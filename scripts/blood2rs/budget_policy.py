"""Reviewed original @budget subset for test-only allocation guards.

Blood's fixed compiler accepts unsigned decimal u64 literals (optionally
underscored, no suffix/radix/sign). This consumer starts after the original
official check, refuses other budget kinds, and never changes production
Rust. Guards count only actual Rust allocations observed under Heme's
test global allocator; an emitted guard does not prove it ran.
"""
import re

import bparse
from checked_facts import item_name
from target_closure import TargetError, digest


class BudgetError(SystemExit):
    pass


def heap_limit(item):
    attrs=[a for a in (getattr(item,"attrs",()) or ()) if a[0]=="budget"]
    if not attrs:return None
    if (len(attrs)!=1 or item.k!="fn" or not getattr(item,"body",None)
            or getattr(item,"constfn",False)):
        raise BudgetError("allocation budget requires one non-const function body")
    args=getattr(attrs[0],"args",None)
    if not args or len(args)!=1 or args[0].name!="max_heap_allocs" or args[0].mode:
        raise BudgetError("only literal @budget(max_heap_allocs: N) is supported")
    node=args[0].e
    while node.k=="paren":node=node.e
    val=getattr(node,"v",None)
    if (node.k!="int" or getattr(node,"suf",None) is not None or not isinstance(val,str)
            or not re.fullmatch(r"[0-9](?:[0-9_]*[0-9])?",val)):
        raise BudgetError("allocation budget requires an original unsigned decimal u64 literal")
    value=int(val.replace("_",""))
    if value>=2**64:
        raise BudgetError("allocation budget overflows u64")
    return value


def guard_record(item, emitter_file, walk):
    limit=heap_limit(item)
    if limit is None:return None
    caller=item_name(item)
    start,end=getattr(item,"original_span",None) or (item.start,item.end)
    if not caller or type(start) is not int or type(end) is not int or start>=end:
        raise BudgetError("allocation budget has no exact original declaration identity")
    names={getattr(n,"name",None) for n in walk([item]) if isinstance(getattr(n,"name",None),str)}
    names.update(getattr(n,"v",None) for n in walk([item]) if isinstance(getattr(n,"v",None),str))
    name="_blood2rs_alloc_budget"
    while name in names:name+="_"
    code=f"#[cfg(test)]\nlet {name} = rt::testing::AllocBudget::new({limit}u64);\n"
    return dict(kind="allocation-budget",file=emitter_file,start=start,end=end,caller=caller,
                max_heap_allocs=limit,guard_name=name,guard_code=code)


def source_contracts(files):
    """Expected original declarations; reject nested/unsupported budget forms."""
    import b2r
    expected={}
    for path,data in sorted(files.items()):
        items,_=bparse.parse_src(data.decode(),strict=True)
        originals=set(items)
        for node in b2r.walk(items):
            if not any(a[0]=="budget" for a in (getattr(node,"attrs",()) or ())):continue
            if node not in originals:
                raise BudgetError(f"{path}: nested/test/trait allocation budget is not projected")
            record=guard_record(node,path,b2r.walk)
            if record is None:continue
            key=(path,record["start"],record["end"],record["caller"])
            if key in expected:
                raise BudgetError(f"{path}: duplicate allocation budget declaration")
            expected[key]=dict(record,source_sha256=digest(data))
    return expected


def validate_emission(expected, proofs, outputs, package, actual):
    """Each original budget appears once in the emitted file and ledger."""
    observed={}
    for record in proofs:
        if not isinstance(record,dict) or record.get("kind")!="allocation-budget":continue
        file=package+"/"+record.get("file","")
        key=(file,record.get("start"),record.get("end"),record.get("caller"))
        original=expected.get(key)
        if original is None or key in observed:
            raise TargetError("extra, duplicate or unbound allocation budget guard")
        compared=dict(record,file=file)
        if any(compared.get(k)!=v for k,v in original.items() if k!="source_sha256"):
            raise TargetError("allocation budget changed from original source")
        if file not in outputs or outputs[file] not in actual:
            raise TargetError("allocation budget output file unavailable")
        observed[key]=dict(original,rust_file=outputs[file],rust_sha256=digest(actual[outputs[file]]))
    if set(observed)!=set(expected):
        raise TargetError("missing original allocation budget guard")
    # The source-bound proof ledger counts function identities. Verify the
    # corresponding exact guard statements in the actual unedited Rust.
    from collections import Counter
    guards=Counter((x["rust_file"],x["guard_code"]) for x in observed.values())
    for (file,code),count in guards.items():
        if actual[file].count(code.encode())!=count:
            raise TargetError(f"{file}: missing or repeated generated allocation guard")
    return {"schema":1,"coverage":"test-only inserted guards; execution coverage is not measured",
            "original_budget_functions":len(expected),"emitted_budget_guards":len(observed),
            "guards":[observed[key] for key in sorted(observed)]}
