"""findbreak.py DIR..: `break;` without a label right in the loop of a `for .. else`, which must leave the `else` out as well."""
import re,os,sys
for d in sys.argv[1:]:
    n=0
    for r,_,fs in os.walk(d):
        for f in fs:
            if not f.endswith('.rs'): continue
            t=open(os.path.join(r,f)).read()
            for m in re.finditer(r"'find_\d+(?:__)?: \{",t):
                n+=1;i=t.index('{',m.end());dep=0;loops=[0];j=i
                toks=re.finditer(r"'(?:\\.|[^'\\])'|b?\"(?:\\.|[^\"\\])*\"|//[^\n]*|\{|\}|\b(?:for|while|loop)\b|\bbreak\s*;",t[i:]);pend=False;stack=[]
                for k in toks:
                    x=k[0]
                    if x in('for','while','loop'): pend=True
                    elif x=='{': stack.append(pend);pend=False
                    elif x=='}':
                        stack.pop()
                        if not stack: break
                    elif x.startswith('break') and not any(stack[1:]): print(os.path.join(r,f).split('/convert/')[1],t.count('\n',0,i+k.start())+1,re.findall(r'fn (\w+)',t[:i])[-1])
    print(d.split('/convert/')[1],'for-else blocks:',n)
