"""Inputs of other shapes than the workloads in benchmarks/workloads, and commands for them.

The ports were made faster with the published workloads in view, by agents that could read them. These commands were kept from them until the end (those of `KNOWN` were not), so they show how
a port does on work that nobody prepared it for."""
import os, random

WORDS = ["foo", "Bar", "naïve", "日本", "x", "error", "WARN", "2024-01-02", "10.0.0.7", '"q"', "ünï", "a_b", "--", ""]
PATTERNS = ["(red|green|blue|user|time)", "([a-z])([a-z])([a-z])", "(foo|[0-9]{3})x?", "[^ ]+$", "(in|on|at)[a-z]*", "([0-9]{1,3}\\.){3}[0-9]{1,3}", "e", "(a.*b)", "[aeiou]{2}", "^[^=]*=",
            "(one|two)|(three|four)+", "[[:upper:]][a-z]+ [0-9]", "日|ï", "([^ ]+) ([^ ]+)$"]


def make(folder):
    """Writes the files, always the same ones."""
    r = random.Random(2718)
    os.makedirs(folder, exist_ok=True)

    def w(name, lines):
        with open(os.path.join(folder, name), "w") as f:
            f.write("".join(lines))

    w("floats", (f"{r.uniform(-1e9, 1e9):.6f}\n" for _ in range(300000)))
    w("wide", (f"{r.getrandbits(80)}\n" for _ in range(300000)))
    w("text", (" ".join(r.choices(WORDS, k=r.randint(0, 14))) + "\n" for _ in range(300000)))
    w("keys", (f"{r.choice(WORDS)}:{r.randint(0, 10 ** r.randint(1, 9))}:{r.choice(WORDS)}{r.random():.3f}\n" for _ in range(250000)))
    w("dates", (f'{r.randint(1990, 2030)}-{r.randint(1, 12):02}-{r.randint(1, 28):02};{r.choice(["low", "HIGH", "mid"])};{r.random():.5f}\n' for _ in range(200000)))
    w("long", (" ".join(r.choices(["lorem", "ipsum", "dolor", "sit", "amet"], k=400)) + "\n" for _ in range(3000)))
    w("versions", (f"pkg-{r.randint(0, 40)}.{r.randint(0, 99)}.{r.randint(0, 9)}-rc{r.randint(1, 20)}\n" for _ in range(200000)))
    w("paths", ("/".join(r.choices(["Übung", "データ", "src", "Foo Bar", "x-y", "deep", "lib"], k=r.randint(2, 9))) + f".{r.randint(1, 999)}\n" for _ in range(300000)))
    old = [" ".join(r.choices(WORDS, k=r.randint(0, 9))) + "\n" for _ in range(100000)]
    new = old[:]
    for i in range(2500):
        new.insert(r.randrange(len(new)), f"new {i}\n")
        new.pop(r.randrange(len(new)))
    w("old", old)
    w("new", new)
    w("few1", (f"line {r.randint(0, 30)}\n" for _ in range(30000)))
    w("few2", (f"line {r.randint(0, 30)}\n" for _ in range(30000)))
    w("mix.csv", ["id,name,note,v\n"] + [f'{i},{"née" if i % 7 == 0 else "bob"},"{"a, b" if i % 3 else "x"" y"}",{r.randint(-99, 10**7) / 7:.4f}\n' for i in range(300000)])
    w("semi.csv", ["a;b;c\n"] + [f'{i};"{r.choice(["x;y", "p", "q r"])}";{r.randint(0, 9)}\n' for i in range(300000)])
    w("items.toml", (f'[[item]]\nname = "nämé {i}"\ndate = 2024-01-{i % 28 + 1:02}T10:00:00Z\nf = {r.random() * 1e5!r}\nl = [1, [2, "x\\n"], {{a = true}}]\n\n' for i in range(40000)))
    w("flat.toml", ["[a]\n"] + [f'k{i} = {r.choice(["1", "true", "3.25", "[1, 2, 3]"])}\n' for i in range(60000)])
    w("doc.md", (r.choice([f"# H {i} *x*\n\n", f"- it {i}\n  - `c` [l](u{i})\n", f"> q {i}\n> é 日本\n\n", "| a | b |\n|---|---|\n| c | **d** |\n\n", "```rs\nlet x = 1;\n```\n\n",
                           " ".join(r.choices(WORDS, k=20)) + "\n\n"]) for i in range(60000)))
    w("mixed.md", (r.choice(["1. one\n2. two\n", "***a** b* `x`\n\n", "[a][b]\n\n[b]: /u\n\n", "<div>\nx\n</div>\n\n", "    code\n\n", "a\\\nb  \nc\n\n"]) for _ in range(40000)))
    w("log.json", (f'{{"id":{i},"t":"{r.choice(WORDS[:8])} é","v":[{r.random()},{r.randint(0, 9)},null],"o":{{"k":{str(i % 3 == 0).lower()}}}}}\n' for i in range(120000)))
    w("code.py", (r.choice(["def f(x):\n    return x + 1\n", "# comment é\n", 's = """doc\nmore"""\n', "\n", 'class A(B):\n    y = {"k": [1, 2.5]}\n']) for i in range(12000)))


# Commands that the agents were told of before the end.
KNOWN = {
    "hsort": [["-g", "floats"], ["-n", "--parallel=1", "wide"], ["--parallel=1", "text"], ["-u", "-r", "text"]],
    "hfzf": [["übda", "paths"], ["src !deep", "paths"]],
    "htoml": [["--check", "items.toml"], ["items.toml"]],
    "hcsv": [["to-json", "mix.csv"], ["filter", "name", "contains", "é", "mix.csv"], ["stats", "v", "mix.csv"], ["select", "note,id", "mix.csv"]],
    "hawk": [["-F:", "{s[$1]+=$2} END{for(k in s) print k,s[k]}", "keys"], ['{gsub(/o+/,"0");print NF,$0}', "text"], ["length($0)>40{n++;print substr($0,3,9)} END{print n}", "text"],
             ["BEGIN { for (i = 1; i <= 3000000; i++) s += i*i; print s }"]],
    "hsed": [["s/[0-9][0-9]*/<&>/g", "text"], ["-n", "/err/,/WARN/p", "text"], ["-E", "s/(\\w+):([0-9]+)/\\2 \\1/", "keys"], ["y/abc/xyz/;$!N;P;D", "text"]],
    "hgrep": [["-n", "err[oe]r", "text"], ["-c", "-i", "WARN|naï", "text"], ["-w", "-o", "[a-z]+_b", "text"], ["-v", "foo", "text"]],
    "hjq": [["-c", "{id,k:.o.k,m:(.v|map(numbers)|add)}", "log.json"], ["-r", 'select(.t|test("err"))|.t', "log.json"], ["-s", "map(.id)|add", "log.json"]],
}
HELD = {
    "hsort": [["-t:", "-k2,2n", "-k1,1", "--parallel=1", "keys"], ["-f", "--parallel=1", "text"], ["--parallel=1", "dates"], ["--parallel=1", "-t;", "-k3,3g", "dates"], ["--parallel=1", "-V", "versions"],
              ["--parallel=1", "-r", "long"]],
    "hfzf": [["^Foo 'lib | x", "paths"], ["--limit", "5", "fbd", "paths"], ["pkg 1rc", "versions"], ["HIGH", "dates"], ["'2004 | '2011", "dates"]],
    "hdiff": [["--label", "x", "--label", "x", "-u", "old", "new"], ["-y", "old", "new"], ["-i", "-w", "--label", "x", "--label", "x", "-u", "old", "new"], ["--label", "x", "--label", "x", "-u", "few1", "few2"]],
    "htoml": [["flat.toml"], ["--check", "flat.toml"]],
    "hcsv": [["-d;", "to-json", "semi.csv"], ["-d;", "count", "semi.csv"], ["-d;", "filter", "c", ">", "4", "semi.csv"]],
    "hmd": [["doc.md"], ["--ansi", "doc.md"], ["mixed.md"]],
    "hwc": [["text"], ["-m", "text"], ["-L", "paths"], ["-w", "doc.md"], ["-L", "long"]],
    "hhash": [["paths"], ["--sha256", "text"], ["long", "versions", "dates"]],
    "hbat": [["--color=always", "--style=full", "code.py"], ["--color=always", "-p", "code.py"], ["-n", "dates"]],
    "hsd": [["-p", p, "<$0>", f] for p in PATTERNS for f in ("text", "long")],
    "hsed": [["-E", f"s/{p}/<&>/g", f] for p in PATTERNS for f in ("text", "long")],
    "hgrep": [["-n", p, f] for p in PATTERNS for f in ("text", "long")],
    "hawk": [[p] for p in (
        "BEGIN{for(i=0;i<2000000;i++){x=i*2+1;y=x-i;if(y>z)z=y};print z}",
        "BEGIN{n=50000;for(i=2;i<=n;i++)c[i]=1;for(i=2;i*i<=n;i++)if(c[i])for(j=i*i;j<=n;j+=i)c[j]=0;for(i in c)k+=c[i];print k}",
        'BEGIN{for(i=0;i<200000;i++)s+=length(sprintf("%d:%s",i,i%7));print s}',
        'BEGIN{for(i=0;i<200000;i++){k=substr("abcdefghij",i%10+1,3);n[k]++};for(k in n)t+=n[k];print t}',
        "function g(a,b){return b?g(b,a%b):a} BEGIN{for(i=1;i<100000;i++)s+=g(i,360);print s}")] + [
        ["-F-", "{y[$1]++;if($2>6)h++} END{print length(y),h}", "dates"], ["-F;", '$2=="HIGH"{s+=$3;$2="x";o=$0} END{printf "%.2f %s\\n",s,o}', "dates"],
        ['{for(i=1;i<=NF;i++)w[$i]++} END{for(k in w)print k,w[k]|"sort"}', "long"], ['{$1="";n+=length($0)} END{print n}', "text"], ['/err/&&/WARN/{print NR": "tolower($0)}', "text"],
        ["{n+=split($0,p,/[ .-]+/)} END{print n}", "text"], ["{l[NR]=$0} END{for(i=NR;i>0;i--)print l[i]}", "versions"], ["match($0,/[0-9]+\\.[0-9]+/){s+=substr($0,RSTART,RLENGTH)} END{print s}", "versions"]],
    "hjq": [["-c", "to_entries", "log.json"], ["[.v[]|select(.!=null)]|length", "log.json"], ["-r", '"\\(.id):\\(.t|ascii_upcase)"', "log.json"], ["-c", "del(.v)|.o.k|=not", "log.json"], ["-s", "group_by(.o.k)|map(length)", "log.json"],
            [".", "log.json"], ["-c", "[paths]", "log.json"], ["-n", "reduce inputs.id as $x (0;.+$x)", "log.json"], ["-n", "[range(200000)|select(.%7==0)]|add"]],
}
