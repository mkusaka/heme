#!/usr/bin/env python3
"""Append the exact additional 45 synthetic classifier inputs to generated Rust."""
import argparse,json
from pathlib import Path
from prepare_cli_probe import need,sha,read
CASES_SHA="c6617ff084fd61bae2eb784adeff70030d46d91e892031aeb8c55d089ff30db1"
GENERATED_SHA="e7335c5219b75db29ce943ce93339682f49eedf846f7f7b1606c0a93579b3157"
TEST_SHA="2993471a22687ed150dac26e726725d6c76e1a242548cbac14859e1145f965e4"
def harness(cases):
    t='\n'
    for fn,count in (('cli_is_help_flag',10),('cli_is_subcommand_word',35)):
        c=cases[fn];need(len(set(c['positive']+c['negative']))==count,"exact case count")
        t+=f'#[test]\nfn generated_{fn}_inputs(){{\n'
        for result,vals in [('true',c['positive']),('false',c['negative'])]:
            for v in vals:t+=f'assert_eq!({fn}({json.dumps(v,ensure_ascii=False)}), {result});\n'
        t+='}\n'
    return t.encode()
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--cases',required=True);p.add_argument('--generated',required=True)
    d=p.add_mutually_exclusive_group(required=True);d.add_argument('--out');d.add_argument('--verify-existing')
    a=p.parse_args()
    g,c=Path(a.generated),Path(a.cases)
    need(all(p.is_absolute() and p.resolve(strict=True)==p for p in (g,c)),"exact input paths")
    raw,cases=read(g),read(c)
    need(sha(raw)==GENERATED_SHA and sha(cases)==CASES_SHA,"exact reviewed generated and case bytes")
    combined=raw+harness(json.loads(cases))
    need(sha(combined)==TEST_SHA,"exact reviewed test crate")
    out=Path(a.out or a.verify_existing)
    need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and out not in (g,c),"canonical output")
    if a.out:
        need(not out.exists() and not out.is_symlink(),"fresh output required")
        with out.open('xb') as f:f.write(combined)
    else:need(out.resolve(strict=True)==out and read(out)==combined,"existing test crate differs")
    need(read(g)==raw,"generated source mutated")
    print(json.dumps({'generated_sha256':GENERATED_SHA,'test_crate_sha256':TEST_SHA,'synthetic_assertions':45,
        'generated_prefix_unchanged':True,'test_executed':False},sort_keys=True))
if __name__=='__main__':main()
