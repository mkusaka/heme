#!/usr/bin/env python3
"""Append the exact reviewed synthetic tests without altering generated Rust."""
import argparse,json
from pathlib import Path
from prepare_cli_probe import need,read,sha,CASES_SHA

PINS={
    "cli_takes_value":("b8df52d54a43045d81eb07be733f251a11b18431947cf2c53d795f347442229b",
                       "655cd2031cbddda5dbfc9413b9219a725d0887dfa0c7a8b15d978ad1d8acc04f"),
    "cli_problem_text":("44e0936067168b3855b46105f45f46d49923f34ca6f7c600c4bf26caf288893b",
                        "be483fe7b486d220ae331782d5b1840d18dc4dd7d8f68d85203939e1a05893ea"),
}
def harness(name,cases):
    def q(s):return json.dumps(s,ensure_ascii=False)
    if name=="cli_takes_value":
        t='\n#[test]\nfn generated_cli_value_flags(){\n'
        for x in cases["positive_flags"]:t+=f'assert_eq!(cli_takes_value({q(x)}), true);\n'
        for x in cases["negative_flags"]:t+=f'assert_eq!(cli_takes_value({q(x)}), false);\n'
    elif name=="cli_problem_text":
        t='\n#[test]\nfn generated_cli_problem_messages(){\n'
        for kind,field,x,y in cases["problem_cases"]:
            t+=f'assert_eq!(cli_problem_text(&CliProblem::{kind}{{{field}: String::from({q(x)})}}), {q(y)});\n'
    else:raise ValueError("unreviewed root")
    return (t+'}\n').encode()
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cases",required=True);p.add_argument("--root",required=True,choices=PINS)
    p.add_argument("--generated",required=True)
    dest=p.add_mutually_exclusive_group(required=True);dest.add_argument("--out");dest.add_argument("--verify-existing")
    a=p.parse_args()
    inputs=[Path(a.cases),Path(a.generated)]
    need(all(x.is_absolute() and x.resolve(strict=True)==x for x in inputs),"noncanonical inputs")
    raw=read(inputs[0]);generated=read(inputs[1])
    need(sha(raw)==CASES_SHA and sha(generated)==PINS[a.root][0],"unreviewed source or case bytes")
    total=generated+harness(a.root,json.loads(raw))
    need(total.startswith(generated) and sha(total)==PINS[a.root][1],"exact reviewed test-crate bytes differ")
    out=Path(a.out or a.verify_existing)
    need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and out not in inputs,
         "noncanonical or intersecting output")
    if a.out:
        need(not out.exists() and not out.is_symlink(),"output exists")
        with out.open('xb') as f:f.write(total)
    else:
        need(out.resolve(strict=True)==out and read(out)==total,"existing test bytes differ")
    need(read(inputs[1])==generated,"generated input mutated")
    print(json.dumps({"root":a.root,"generated_sha256":sha(generated),"test_crate_sha256":sha(total),
       "generated_prefix_unchanged":True,"synthetic_test_assertions":40 if a.root=="cli_takes_value" else 6,
       "test_executed":False},sort_keys=True))
if __name__=="__main__":
    main()
