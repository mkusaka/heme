# Results

Written by `bench/summary.py`; do not edit. Everything is divided by the value of Blood v0.0.25: below 1 needs less. Medians of 5 to 14 runs in turns on machines of GitHub Actions, which share their processors with others: a few percent mean nothing. Each number is the geometric mean of the commands of a tool, with the smallest and the largest.

- **Published** commands are those of `benchmarks/workloads`. The agents that wrote the ports could read them, and made the ports faster with them in view.
- **Held back** commands (`HELD` in `bench/inputs.py`) were kept from them until the ports were finished.
- *Checked* is Grace with `--checked-arith`, which stops on overflow as Blood and Heme do. The other columns of Grace are without it, as Grace builds releases.

## macOS ARM64 (Apple M1 (Virtual))

| Tool | Heme, CPU | Grace, CPU | Checked, CPU | Grace, time | Grace, memory | Held back: Heme, CPU | Held back: Grace, CPU | Size, Heme | Size, Grace |
|---|---|---|---|---|---|---|---|---|---|
| hsd | 0.81 | 0.51 (0.03 to 1.67) | 0.53 | 0.45 | 3.03 | 0.95 | 1.74 (0.33 to 11.4) | 0.97 | 0.29 |
| hsort | 0.98 | 0.59 (0.47 to 0.87) | 0.61 | 1.01 | 1.22 | 0.97 | 3.73 (1.51 to 12.4) | 0.73 | 0.13 |
| hsed | 0.92 | 0.89 (0.08 to 3.31) | 0.80 | 0.89 | 12.1 | 0.95 | 1.45 (0.18 to 21.4) | 0.92 | 0.32 |
| hgrep | 0.86 | 1.01 (0.33 to 1.83) | 1.06 | 2.24 | 3.42 | 0.91 | 2.38 (0.41 to 14.8) | 0.86 | 0.16 |
| hfzf | 1.02 | 1.22 (1.08 to 1.28) | 1.27 | 1.73 | 1.01 | 0.93 | 2.50 (1.11 to 4.57) | 0.83 | 0.12 |
| hdiff | 0.95 | 1.34 (0.71 to 1.71) | 1.49 | 1.35 | 1.08 | 0.99 | 1.94 (1.48 to 2.51) | 0.80 | 0.13 |
| hwc | 0.91 | 1.39 (1.25 to 1.60) | 1.38 | 2.93 | 19.0 | 0.95 | 1.53 (1.18 to 1.77) | 0.79 | 0.11 |
| hcsv | 0.96 | 1.62 (1.45 to 1.95) | 1.82 | 1.63 | 31.2 | 0.99 | 3.15 (1.07 to 7.34) | 0.82 | 0.07 |
| hbat | 1.03 | 1.71 (0.86 to 3.12) | 1.73 | 1.67 | 1.63 | 0.97 | 2.23 (1.37 to 5.42) | 0.82 | 0.26 |
| hfd | 0.92 | 2.53 (1.09 to 3.91) | 3.06 | 6.78 | 1.98 |  |  | 0.85 | 0.21 |
| hloc | 0.89 | 2.62 (2.61 to 2.63) | 2.59 | 7.74 | 1.22 |  |  | 0.83 | 0.11 |
| hjq | 0.98 | 2.75 (0.95 to 6.51) | 2.91 | 2.74 | 11.2 | 0.86 | 2.91 (1.21 to 4.88) | 0.90 | 0.19 |
| htoml | 0.86 | 2.81 (0.97 to 9.13) | 2.90 | 2.74 | 3.18 | 0.93 | 3.40 (2.49 to 4.65) | 0.98 | 0.14 |
| hhash | 0.96 | 2.86 (1.58 to 7.26) | 2.82 | 5.25 | 3.90 | 0.98 | 2.24 (1.41 to 5.56) | 0.77 | 0.09 |
| hawk | 0.97 | 5.12 (0.71 to 14.6) | 5.37 | 5.04 | 9.23 | 0.92 | 1.47 (0.49 to 16.9) | 0.78 | 0.23 |
| hmd | 0.89 | 8.78 (4.78 to 14.1) | 8.81 | 8.51 | 48.4 | 0.94 | 6.36 (4.96 to 7.47) | 0.97 | 0.22 |
| **Mean of the tools** | **0.93** | **1.79** | **1.86** | **2.43** | **4.46** | **0.95** | **2.42** | **0.85** | **0.16** |

Left out, because the output differs from that of Blood: `hsort spill-with-8m-buffer`.

## Linux ARM64 (Neoverse-N2)

| Tool | Heme, CPU | Grace, CPU | Checked, CPU | Grace, time | Grace, memory | Held back: Heme, CPU | Held back: Grace, CPU | Size, Heme | Size, Grace |
|---|---|---|---|---|---|---|---|---|---|
| hsd | 0.85 | 0.43 (0.03 to 1.09) | 0.44 | 0.38 | 3.04 | 0.92 | 1.60 (0.24 to 12.0) | 1.23 | 0.28 |
| hsort | 0.97 | 0.61 (0.56 to 0.67) | 0.62 | 1.16 | 1.33 | 0.94 | 4.00 (1.55 to 11.3) | 0.92 | 0.18 |
| hsed | 0.87 | 0.37 (0.04 to 1.41) | 0.39 | 0.37 | 12.0 | 0.97 | 1.24 (0.16 to 37.5) | 1.20 | 0.33 |
| hgrep | 0.86 | 1.26 (0.26 to 3.44) | 1.27 | 3.35 | 3.12 | 0.91 | 2.55 (0.40 to 14.5) | 1.09 | 0.16 |
| hfzf | 0.96 | 0.90 (0.81 to 1.04) | 0.92 | 1.20 | 0.98 | 0.91 | 2.16 (0.92 to 4.23) | 1.01 | 0.13 |
| hdiff | 0.97 | 1.38 (0.54 to 2.29) | 1.46 | 1.38 | 1.05 | 0.98 | 2.16 (1.67 to 2.70) | 1.03 | 0.14 |
| hwc | 0.88 | 1.47 (1.20 to 1.96) | 1.49 | 4.47 | 17.1 | 0.89 | 1.93 (1.28 to 2.43) | 0.95 | 0.17 |
| hcsv | 0.92 | 1.61 (1.34 to 2.78) | 1.74 | 1.61 | 28.9 | 0.90 | 5.02 (1.53 to 10.8) | 0.98 | 0.09 |
| hbat | 0.94 | 2.15 (0.79 to 5.49) | 2.19 | 2.15 | 1.66 | 0.96 | 3.52 (1.96 to 11.1) | 1.05 | 0.27 |
| hfd | 0.94 | 3.93 (2.52 to 4.64) | 3.94 | 14.3 | 1.69 |  |  | 1.10 | 0.23 |
| hloc | 0.99 | 2.95 (2.94 to 2.95) | 3.01 | 10.8 | 1.52 |  |  | 1.02 | 0.13 |
| hjq | 0.95 | 2.67 (0.95 to 6.11) | 2.71 | 2.67 | 9.94 | 0.90 | 2.79 (1.25 to 5.56) | 1.11 | 0.19 |
| htoml | 0.94 | 3.42 (1.28 to 8.10) | 3.45 | 3.42 | 4.31 | 0.93 | 4.56 (3.85 to 5.40) | 1.21 | 0.18 |
| hhash | 0.96 | 3.04 (1.48 to 5.98) | 3.06 | 6.89 | 3.40 | 0.91 | 2.14 (1.29 to 5.54) | 0.97 | 0.09 |
| hawk | 0.94 | 4.67 (0.63 to 13.6) | 4.69 | 4.67 | 9.09 | 0.89 | 1.49 (0.47 to 23.5) | 1.02 | 0.23 |
| hmd | 0.91 | 9.00 (4.60 to 20.2) | 9.05 | 8.97 | 62.3 | 0.92 | 7.23 (5.46 to 8.33) | 1.25 | 0.28 |
| **Mean of the tools** | **0.93** | **1.78** | **1.82** | **2.65** | **4.49** | **0.92** | **2.67** | **1.07** | **0.18** |

Left out, because the output differs from that of Blood: `hsort spill-with-8m-buffer`.

## Linux x86-64 (AMD EPYC 9V74 80-Core Processor, Intel(R) Xeon(R) 6975P-C, AMD EPYC 7763 64-Core Processor)

| Tool | Heme, CPU | Grace, CPU | Checked, CPU | Grace, time | Grace, memory | Held back: Heme, CPU | Held back: Grace, CPU | Size, Heme | Size, Grace |
|---|---|---|---|---|---|---|---|---|---|
| hsd | 0.91 | 0.52 (0.04 to 1.85) | 0.51 | 0.46 | 2.84 | 0.86 | 1.67 (0.29 to 9.60) | 1.13 | 0.25 |
| hsort | 0.99 | 0.52 (0.41 to 0.72) | 0.53 | 1.04 | 1.30 | 0.93 | 4.00 (1.46 to 13.9) | 0.82 | 0.11 |
| hsed | 0.89 | 0.52 (0.05 to 1.99) | 0.50 | 0.52 | 10.6 | 0.88 | 1.40 (0.19 to 32.0) | 1.10 | 0.28 |
| hgrep | 0.94 | 1.18 (0.29 to 2.66) | 1.19 | 3.23 | 2.94 | 0.88 | 2.39 (0.35 to 16.4) | 1.06 | 0.13 |
| hfzf | 1.00 | 0.98 (0.72 to 1.15) | 1.00 | 1.36 | 0.97 | 1.01 | 2.11 (1.08 to 3.80) | 0.94 | 0.11 |
| hdiff | 0.96 | 1.53 (0.56 to 2.81) | 1.53 | 1.53 | 1.05 | 0.98 | 2.15 (1.76 to 2.58) | 0.91 | 0.10 |
| hwc | 1.01 | 1.11 (0.85 to 1.29) | 1.12 | 2.92 | 15.8 | 0.95 | 1.58 (0.90 to 2.59) | 0.86 | 0.09 |
| hcsv | 0.94 | 1.99 (1.30 to 4.60) | 2.11 | 1.99 | 24.7 | 0.84 | 5.38 (1.62 to 14.7) | 0.91 | 0.06 |
| hbat | 0.89 | 2.19 (0.79 to 6.11) | 2.25 | 2.19 | 1.57 | 0.90 | 3.53 (1.96 to 11.3) | 0.95 | 0.23 |
| hfd | 0.93 | 2.94 (1.53 to 3.75) | 2.95 | 10.8 | 1.56 |  |  | 1.01 | 0.18 |
| hloc | 1.05 | 2.28 (2.26 to 2.30) | 2.34 | 8.46 | 1.43 |  |  | 0.94 | 0.10 |
| hjq | 0.93 | 2.84 (0.96 to 7.16) | 2.89 | 2.84 | 9.46 | 0.91 | 2.71 (1.27 to 8.05) | 1.02 | 0.15 |
| htoml | 0.92 | 3.76 (0.96 to 11.3) | 3.77 | 3.75 | 4.21 | 0.90 | 4.80 (3.99 to 5.77) | 1.11 | 0.12 |
| hhash | 0.98 | 3.22 (1.84 to 6.30) | 3.18 | 7.26 | 3.37 | 0.95 | 2.47 (1.59 to 5.78) | 0.82 | 0.07 |
| hawk | 0.91 | 5.00 (0.61 to 16.0) | 5.26 | 4.99 | 8.26 | 0.89 | 1.39 (0.43 to 20.2) | 0.92 | 0.20 |
| hmd | 0.92 | 8.88 (4.45 to 19.4) | 9.00 | 8.84 | 54.1 | 0.93 | 6.31 (4.74 to 7.28) | 1.15 | 0.23 |
| **Mean of the tools** | **0.95** | **1.80** | **1.82** | **2.67** | **4.21** | **0.91** | **2.65** | **0.97** | **0.14** |

Left out, because the output differs from that of Blood: `hsort spill-with-8m-buffer`.

## Every command

CPU time of Blood in ms and of the others divided by it, then peak memory in MiB of Blood and Grace, on macOS ARM64.

| Tool | Set | Command | Blood | Heme | Grace | Checked | Memory, Blood | Memory, Grace |
|---|---|---|---:|---:|---:|---:|---:|---:|
| hawk | published | `group-sum` | 74.3 | 0.94 | 3.12 | 3.19 | 4 | 66 |
| hawk | published | `regex-gsub` | 61.5 | 0.95 | 8.40 | 8.25 | 4 | 207 |
| hawk | published | `literal-filter` | 7.7 | 0.94 | 11.2 | 12.0 | 3 | 65 |
| hawk | published | `interpreter-loop` | 395.5 | 0.95 | 0.71 | 0.76 | 3 | 2 |
| hawk | published | `print-fields` | 11.2 | 0.99 | 14.6 | 15.0 | 3 | 66 |
| hawk | published | `count-field` | 17.7 | 1.02 | 7.04 | 7.26 | 3 | 65 |
| hawk | published | `gsub-print` | 20.3 | 0.95 | 8.51 | 9.26 | 4 | 66 |
| hawk | published | `sum-loop` | 110.1 | 1.01 | 2.57 | 2.86 | 3 | 2 |
| hawk | known | `-F: {s[$1]+=$2} END{for(k in s) print k,s[k]} keys` | 23.5 | 0.95 | 1.83 | 1.90 | 3 | 12 |
| hawk | known | `{gsub(/o+/,"0");print NF,$0} text` | 66.4 | 0.99 | 2.16 | 2.21 | 4 | 23 |
| hawk | known | `length($0)>40{n++;print substr($0,3,9)} END{print n} text` | 39.8 | 0.90 | 1.57 | 1.68 | 4 | 23 |
| hawk | known | `BEGIN { for (i = 1; i <= 3000000; i++) s += i*i; print s }` | 58.0 | 0.80 | 1.78 | 2.00 | 3 | 2 |
| hawk | held | `BEGIN{for(i=0;i<2000000;i++){x=i*2+1;y=x-i;if(y>z)z=y};print z}` | 52.4 | 0.99 | 2.52 | 2.81 | 3 | 2 |
| hawk | held | `BEGIN{n=50000;for(i=2;i<=n;i++)c[i]=1;for(i=2;i*i<=n;i++)if(c[i])for(j=i*i;j<=n;j+=i)c[j]=0;for(i in c)k+=c[i];print k}` | 21.8 | 0.96 | 0.55 | 0.57 | 7 | 8 |
| hawk | held | `BEGIN{for(i=0;i<200000;i++)s+=length(sprintf("%d:%s",i,i%7));print s}` | 29.4 | 0.95 | 0.97 | 1.00 | 3 | 2 |
| hawk | held | `BEGIN{for(i=0;i<200000;i++){k=substr("abcdefghij",i%10+1,3);n[k]++};for(k in n)t+=n[k];print t}` | 23.8 | 0.93 | 1.01 | 1.06 | 3 | 2 |
| hawk | held | `function g(a,b){return b?g(b,a%b):a} BEGIN{for(i=1;i<100000;i++)s+=g(i,360);print s}` | 59.7 | 1.00 | 0.49 | 0.58 | 3 | 2 |
| hawk | held | `-F- {y[$1]++;if($2>6)h++} END{print length(y),h} dates` | 20.6 | 0.93 | 1.56 | 1.58 | 3 | 11 |
| hawk | held | `-F; $2=="HIGH"{s+=$3;$2="x";o=$0} END{printf "%.2f %s\n",s,o} dates` | 18.8 | 0.94 | 1.99 | 2.02 | 3 | 11 |
| hawk | held | `{for(i=1;i<=NF;i++)w[$i]++} END{for(k in w)print k,w[k]\|"sort"} long` | 49.0 | 0.81 | 16.9 | 16.8 | 3 | 251 |
| hawk | held | `{$1="";n+=length($0)} END{print n} text` | 78.9 | 0.90 | 1.74 | 1.78 | 3 | 23 |
| hawk | held | `/err/&&/WARN/{print NR": "tolower($0)} text` | 32.3 | 0.89 | 1.95 | 2.00 | 4 | 23 |
| hawk | held | `{n+=split($0,p,/[ .-]+/)} END{print n} text` | 185.4 | 0.90 | 1.12 | 1.18 | 3 | 23 |
| hawk | held | `{l[NR]=$0} END{for(i=NR;i>0;i--)print l[i]} versions` | 57.1 | 0.87 | 0.68 | 0.71 | 43 | 36 |
| hawk | held | `match($0,/[0-9]+\.[0-9]+/){s+=substr($0,RSTART,RLENGTH)} END{print s} versions` | 45.2 | 0.95 | 1.64 | 1.69 | 3 | 8 |
| hbat | published | `highlight-rust` | 65.5 | 0.96 | 1.74 | 1.90 | 16 | 22 |
| hbat | published | `decorated-json` | 31.1 | 1.10 | 3.12 | 3.14 | 15 | 20 |
| hbat | published | `small-file` | 2.3 | 0.91 | 0.86 | 0.84 | 3 | 2 |
| hbat | published | `plain-pipe` | 2.7 | 1.18 | 1.81 | 1.79 | 2 | 15 |
| hbat | held | `--color=always --style=full code.py` | 3.6 | 0.91 | 1.37 | 1.45 | 3 | 3 |
| hbat | held | `--color=always -p code.py` | 3.2 | 0.99 | 1.50 | 1.53 | 3 | 3 |
| hbat | held | `-n dates` | 5.2 | 1.00 | 5.42 | 5.20 | 7 | 24 |
| hcsv | published | `filter-plain` | 29.9 | 1.00 | 1.53 | 1.54 | 3 | 68 |
| hcsv | published | `stats-quoted` | 42.4 | 0.95 | 1.60 | 2.00 | 2 | 54 |
| hcsv | published | `select-quoted` | 48.4 | 0.93 | 1.45 | 1.56 | 3 | 71 |
| hcsv | published | `to-json-plain` | 34.8 | 0.96 | 1.95 | 2.28 | 3 | 150 |
| hcsv | known | `to-json mix.csv` | 17.9 | 1.09 | 1.01 | 1.19 | 3 | 29 |
| hcsv | known | `filter name contains é mix.csv` | 11.2 | 1.01 | 1.20 | 1.40 | 3 | 11 |
| hcsv | known | `stats v mix.csv` | 13.2 | 0.96 | 1.36 | 1.58 | 2 | 10 |
| hcsv | known | `select note,id mix.csv` | 14.0 | 0.92 | 0.92 | 1.09 | 3 | 16 |
| hcsv | held | `-d; to-json semi.csv` | 13.7 | 1.05 | 1.07 | 1.23 | 3 | 17 |
| hcsv | held | `-d; count semi.csv` | 2.8 | 1.00 | 7.34 | 8.13 | 2 | 5 |
| hcsv | held | `-d; filter c > 4 semi.csv` | 15.4 | 0.94 | 3.98 | 4.19 | 3 | 21 |
| hdiff | published | `unified-scattered-edits` | 8.7 | 0.92 | 1.71 | 1.85 | 27 | 28 |
| hdiff | published | `ignore-white-space` | 21.0 | 0.94 | 0.71 | 0.78 | 49 | 28 |
| hdiff | published | `repetitive-rewrite` | 522.2 | 0.99 | 1.57 | 1.94 | 5 | 7 |
| hdiff | published | `side-by-side` | 14.3 | 0.96 | 1.69 | 1.76 | 30 | 51 |
| hdiff | held | `--label x --label x -u old new` | 12.0 | 1.00 | 2.45 | 2.45 | 14 | 23 |
| hdiff | held | `-y old new` | 25.6 | 0.94 | 1.57 | 1.60 | 14 | 26 |
| hdiff | held | `-i -w --label x --label x -u old new` | 19.5 | 0.98 | 2.51 | 2.54 | 20 | 23 |
| hdiff | held | `--label x --label x -u few1 few2` | 513.8 | 1.04 | 1.48 | 1.85 | 5 | 6 |
| hfd | published | `list-everything` | 308.2 | 0.85 | 2.99 | 4.47 | 4 | 11 |
| hfd | published | `glob-with-ignore-rules` | 258.7 | 0.97 | 3.91 | 3.83 | 4 | 8 |
| hfd | published | `regex` | 277.1 | 1.05 | 3.23 | 4.08 | 4 | 7 |
| hfd | published | `size-filter` | 936.5 | 0.84 | 1.09 | 1.26 | 4 | 7 |
| hfzf | published | `fuzzy` | 30.0 | 1.05 | 1.28 | 1.41 | 27 | 26 |
| hfzf | published | `fuzzy-top-100-score` | 34.8 | 0.96 | 1.08 | 1.05 | 26 | 24 |
| hfzf | published | `terms` | 20.7 | 1.03 | 1.25 | 1.40 | 26 | 25 |
| hfzf | published | `no-sort` | 23.7 | 1.03 | 1.26 | 1.25 | 25 | 30 |
| hfzf | known | `übda paths` | 61.2 | 0.92 | 0.79 | 0.86 | 14 | 13 |
| hfzf | known | `src !deep paths` | 30.4 | 0.85 | 2.08 | 2.41 | 19 | 19 |
| hfzf | held | `^Foo 'lib \| x paths` | 16.5 | 1.00 | 4.21 | 5.24 | 16 | 14 |
| hfzf | held | `--limit 5 fbd paths` | 18.4 | 0.94 | 1.11 | 1.16 | 13 | 12 |
| hfzf | held | `pkg 1rc versions` | 36.6 | 0.92 | 1.68 | 1.62 | 13 | 10 |
| hfzf | held | `HIGH dates` | 10.0 | 0.94 | 2.76 | 3.16 | 12 | 10 |
| hfzf | held | `'2004 \| '2011 dates` | 16.6 | 0.87 | 4.57 | 5.03 | 8 | 7 |
| hgrep | published | `literal-large-file` | 65.3 | 0.74 | 0.63 | 0.64 | 7 | 97 |
| hgrep | published | `regex-large-file` | 148.9 | 0.76 | 0.33 | 0.34 | 6 | 97 |
| hgrep | published | `walk-literal` | 377.4 | 0.90 | 1.65 | 1.70 | 5 | 7 |
| hgrep | published | `walk-ignore-case-sorted` | 365.0 | 0.94 | 1.83 | 2.12 | 5 | 8 |
| hgrep | published | `multiline-literal-prefix` | 22.9 | 0.96 | 1.65 | 1.69 | 100 | 97 |
| hgrep | known | `-n err[oe]r text` | 18.8 | 0.78 | 1.29 | 1.34 | 5 | 22 |
| hgrep | known | `-c -i WARN\|naï text` | 23.9 | 0.71 | 1.27 | 1.36 | 5 | 12 |
| hgrep | known | `-w -o [a-z]+_b text` | 46.5 | 0.87 | 2.01 | 2.17 | 6 | 13 |
| hgrep | known | `-v foo text` | 14.6 | 0.87 | 1.29 | 1.29 | 5 | 20 |
| hgrep | held | `-n (red\|green\|blue\|user\|time) text` | 4.8 | 0.93 | 10.6 | 11.4 | 5 | 12 |
| hgrep | held | `-n (red\|green\|blue\|user\|time) long` | 4.9 | 0.84 | 7.48 | 7.87 | 5 | 8 |
| hgrep | held | `-n ([a-z])([a-z])([a-z]) text` | 48.0 | 0.75 | 1.25 | 1.32 | 5 | 26 |
| hgrep | held | `-n ([a-z])([a-z])([a-z]) long` | 6.2 | 0.83 | 0.82 | 0.82 | 6 | 16 |
| hgrep | held | `-n (foo\|[0-9]{3})x? text` | 49.6 | 0.99 | 1.01 | 1.06 | 6 | 29 |
| hgrep | held | `-n (foo\|[0-9]{3})x? long` | 17.6 | 0.95 | 0.41 | 0.41 | 5 | 8 |
| hgrep | held | `-n [^ ]+$ text` | 63.6 | 0.97 | 1.67 | 1.78 | 6 | 34 |
| hgrep | held | `-n [^ ]+$ long` | 27.8 | 0.92 | 1.71 | 1.91 | 6 | 16 |
| hgrep | held | `-n (in\|on\|at)[a-z]* text` | 5.5 | 0.87 | 7.34 | 7.75 | 5 | 12 |
| hgrep | held | `-n (in\|on\|at)[a-z]* long` | 4.2 | 1.02 | 6.24 | 7.59 | 5 | 8 |
| hgrep | held | `-n ([0-9]{1,3}\.){3}[0-9]{1,3} text` | 26.8 | 0.83 | 1.90 | 2.13 | 5 | 25 |
| hgrep | held | `-n ([0-9]{1,3}\.){3}[0-9]{1,3} long` | 4.3 | 0.91 | 1.82 | 1.84 | 5 | 8 |
| hgrep | held | `-n e text` | 18.9 | 1.00 | 1.27 | 1.28 | 5 | 26 |
| hgrep | held | `-n e long` | 3.4 | 1.04 | 1.43 | 1.53 | 5 | 16 |
| hgrep | held | `-n (a.*b) text` | 24.8 | 0.83 | 1.96 | 2.16 | 5 | 25 |
| hgrep | held | `-n (a.*b) long` | 5.1 | 0.86 | 8.10 | 9.71 | 5 | 8 |
| hgrep | held | `-n [aeiou]{2} text` | 46.7 | 0.89 | 1.24 | 1.35 | 5 | 22 |
| hgrep | held | `-n [aeiou]{2} long` | 69.8 | 0.83 | 0.56 | 0.59 | 5 | 8 |
| hgrep | held | `-n ^[^=]*= text` | 5.1 | 1.05 | 14.8 | 19.2 | 5 | 12 |
| hgrep | held | `-n ^[^=]*= long` | 4.1 | 0.89 | 9.24 | 12.4 | 5 | 8 |
| hgrep | held | `-n (one\|two)\|(three\|four)+ text` | 7.8 | 0.96 | 4.28 | 4.51 | 6 | 12 |
| hgrep | held | `-n (one\|two)\|(three\|four)+ long` | 3.8 | 1.00 | 6.62 | 7.66 | 6 | 8 |
| hgrep | held | `-n [[:upper:]][a-z]+ [0-9] text` | 15.0 | 0.92 | 2.45 | 2.78 | 5 | 14 |
| hgrep | held | `-n [[:upper:]][a-z]+ [0-9] long` | 3.1 | 0.93 | 2.08 | 2.09 | 5 | 8 |
| hgrep | held | `-n 日\|ï text` | 26.0 | 0.76 | 1.32 | 1.36 | 5 | 31 |
| hgrep | held | `-n 日\|ï long` | 2.7 | 0.92 | 2.50 | 2.52 | 5 | 8 |
| hgrep | held | `-n ([^ ]+) ([^ ]+)$ text` | 62.8 | 0.97 | 1.38 | 1.58 | 6 | 32 |
| hgrep | held | `-n ([^ ]+) ([^ ]+)$ long` | 36.0 | 0.94 | 1.25 | 1.46 | 6 | 16 |
| hhash | published | `blake3-256mb` | 187.4 | 0.99 | 2.05 | 2.10 | 3 | 257 |
| hhash | published | `sha256-256mb` | 183.5 | 0.96 | 7.26 | 6.93 | 258 | 257 |
| hhash | published | `check-2000-small-files` | 69.4 | 0.93 | 1.58 | 1.54 | 3 | 2 |
| hhash | held | `paths` | 10.9 | 0.97 | 1.43 | 1.43 | 3 | 12 |
| hhash | held | `--sha256 text` | 8.9 | 0.99 | 5.56 | 5.46 | 12 | 12 |
| hhash | held | `long versions dates` | 14.3 | 0.99 | 1.41 | 1.51 | 3 | 11 |
| hjq | published | `ndjson-select-project` | 123.3 | 0.94 | 6.51 | 7.00 | 3 | 131 |
| hjq | published | `ndjson-regex-raw` | 471.7 | 0.97 | 2.57 | 2.60 | 4 | 136 |
| hjq | published | `array-group-aggregate` | 408.3 | 0.99 | 0.95 | 1.06 | 379 | 344 |
| hjq | published | `array-pretty-print` | 128.3 | 1.03 | 3.61 | 3.72 | 35 | 440 |
| hjq | known | `-c {id,k:.o.k,m:(.v\|map(numbers)\|add)} log.json` | 140.6 | 0.92 | 5.07 | 5.02 | 3 | 21 |
| hjq | known | `-r select(.t\|test("err"))\|.t log.json` | 110.5 | 0.89 | 2.52 | 2.47 | 4 | 21 |
| hjq | known | `-s map(.id)\|add log.json` | 21.8 | 0.98 | 4.99 | 5.02 | 21 | 168 |
| hjq | held | `-c to_entries log.json` | 156.2 | 0.84 | 1.93 | 2.00 | 3 | 21 |
| hjq | held | `[.v[]\|select(.!=null)]\|length log.json` | 92.9 | 0.93 | 4.36 | 4.31 | 3 | 21 |
| hjq | held | `-r "\(.id):\(.t\|ascii_upcase)" log.json` | 103.2 | 0.89 | 3.69 | 3.76 | 3 | 42 |
| hjq | held | `-c del(.v)\|.o.k\|=not log.json` | 147.9 | 0.77 | 2.69 | 2.70 | 3 | 21 |
| hjq | held | `-s group_by(.o.k)\|map(length) log.json` | 18.1 | 0.98 | 4.88 | 5.01 | 3 | 162 |
| hjq | held | `. log.json` | 31.2 | 0.96 | 4.62 | 4.70 | 12 | 21 |
| hjq | held | `-c [paths] log.json` | 156.2 | 0.88 | 2.07 | 2.07 | 3 | 21 |
| hjq | held | `-n reduce inputs.id as $x (0;.+$x) log.json` | 112.0 | 0.81 | 1.21 | 1.24 | 3 | 186 |
| hjq | held | `-n [range(200000)\|select(.%7==0)]\|add` | 50.1 | 0.73 | 3.12 | 3.06 | 3 | 122 |
| hloc | published | `tree-12000-files` | 423.9 | 0.87 | 2.63 | 2.51 | 3 | 4 |
| hloc | published | `files-json` | 377.3 | 0.90 | 2.61 | 2.68 | 7 | 9 |
| hmd | published | `mixed-gfm-html` | 52.8 | 0.82 | 10.9 | 11.2 | 3 | 166 |
| hmd | published | `mixed-ansi` | 76.2 | 0.95 | 9.56 | 9.62 | 2 | 212 |
| hmd | published | `prose-html` | 7.4 | 0.90 | 14.1 | 14.0 | 2 | 100 |
| hmd | published | `late-definition-html` | 56.7 | 0.90 | 7.41 | 7.31 | 3 | 167 |
| hmd | published | `distinct-headings-html-rss` | 128.1 | 0.90 | 4.78 | 4.79 | 14 | 294 |
| hmd | held | `doc.md` | 24.1 | 1.07 | 7.47 | 7.71 | 2 | 70 |
| hmd | held | `--ansi doc.md` | 27.8 | 0.87 | 6.94 | 6.88 | 2 | 70 |
| hmd | held | `mixed.md` | 14.1 | 0.88 | 4.96 | 4.93 | 3 | 26 |
| hsd | published | `no-match` | 15.0 | 0.60 | 1.61 | 1.49 | 2 | 29 |
| hsd | published | `literal-in-place` | 23.5 | 0.67 | 0.80 | 0.88 | 3 | 29 |
| hsd | published | `captures-in-place` | 21.0 | 0.84 | 1.00 | 1.02 | 3 | 29 |
| hsd | published | `preview` | 10.3 | 1.00 | 1.67 | 1.61 | 31 | 58 |
| hsd | published | `captures-in-place-general` | 913.3 | 0.80 | 0.03 | 0.03 | 3 | 29 |
| hsd | published | `preview-json` | 118.8 | 0.86 | 0.42 | 0.43 | 116 | 87 |
| hsd | published | `preview-many-files-rss` | 672.0 | 0.87 | 0.42 | 0.44 | 368 | 151 |
| hsd | published | `preview-many-files-captures-rss` | 523.1 | 0.89 | 0.45 | 0.45 | 141 | 156 |
| hsd | held | `-p (red\|green\|blue\|user\|time) <$0> text` | 4.5 | 1.00 | 9.46 | 10.1 | 13 | 22 |
| hsd | held | `-p (red\|green\|blue\|user\|time) <$0> long` | 6.4 | 1.00 | 5.96 | 6.38 | 9 | 14 |
| hsd | held | `-p ([a-z])([a-z])([a-z]) <$0> text` | 76.3 | 0.98 | 1.66 | 1.83 | 68 | 54 |
| hsd | held | `-p ([a-z])([a-z])([a-z]) <$0> long` | 65.7 | 0.97 | 1.90 | 2.43 | 88 | 92 |
| hsd | held | `-p (foo\|[0-9]{3})x? <$0> text` | 160.2 | 0.98 | 1.01 | 0.93 | 73 | 55 |
| hsd | held | `-p (foo\|[0-9]{3})x? <$0> long` | 4.4 | 0.92 | 2.30 | 1.97 | 9 | 14 |
| hsd | held | `-p [^ ]+$ <$0> text` | 458.0 | 0.95 | 0.60 | 0.62 | 90 | 74 |
| hsd | held | `-p [^ ]+$ <$0> long` | 222.5 | 0.86 | 0.40 | 0.44 | 55 | 41 |
| hsd | held | `-p (in\|on\|at)[a-z]* <$0> text` | 4.6 | 0.97 | 10.4 | 10.5 | 13 | 22 |
| hsd | held | `-p (in\|on\|at)[a-z]* <$0> long` | 7.9 | 0.92 | 5.26 | 5.37 | 9 | 14 |
| hsd | held | `-p ([0-9]{1,3}\.){3}[0-9]{1,3} <$0> text` | 42.9 | 0.93 | 2.14 | 2.50 | 63 | 46 |
| hsd | held | `-p ([0-9]{1,3}\.){3}[0-9]{1,3} <$0> long` | 4.7 | 0.97 | 2.19 | 2.28 | 9 | 14 |
| hsd | held | `-p e <$0> text` | 50.7 | 0.91 | 1.00 | 1.03 | 72 | 54 |
| hsd | held | `-p e <$0> long` | 28.1 | 0.97 | 0.93 | 0.96 | 69 | 58 |
| hsd | held | `-p (a.*b) <$0> text` | 90.8 | 0.89 | 1.51 | 1.44 | 46 | 44 |
| hsd | held | `-p (a.*b) <$0> long` | 5.7 | 0.97 | 11.4 | 11.8 | 9 | 14 |
| hsd | held | `-p [aeiou]{2} <$0> text` | 92.7 | 0.95 | 1.27 | 1.28 | 46 | 45 |
| hsd | held | `-p [aeiou]{2} <$0> long` | 70.6 | 0.84 | 0.80 | 0.84 | 9 | 14 |
| hsd | held | `-p ^[^=]*= <$0> text` | 274.7 | 0.84 | 0.45 | 0.52 | 13 | 22 |
| hsd | held | `-p ^[^=]*= <$0> long` | 179.0 | 0.97 | 0.43 | 0.49 | 9 | 14 |
| hsd | held | `-p (one\|two)\|(three\|four)+ <$0> text` | 10.8 | 1.13 | 5.19 | 5.30 | 13 | 22 |
| hsd | held | `-p (one\|two)\|(three\|four)+ <$0> long` | 8.3 | 1.03 | 5.79 | 6.49 | 9 | 14 |
| hsd | held | `-p [[:upper:]][a-z]+ [0-9] <$0> text` | 31.7 | 1.06 | 2.22 | 2.22 | 25 | 30 |
| hsd | held | `-p [[:upper:]][a-z]+ [0-9] <$0> long` | 3.3 | 1.01 | 2.65 | 2.72 | 9 | 14 |
| hsd | held | `-p 日\|ï <$0> text` | 69.4 | 0.89 | 1.37 | 1.42 | 72 | 60 |
| hsd | held | `-p 日\|ï <$0> long` | 5.5 | 0.98 | 2.09 | 2.12 | 9 | 14 |
| hsd | held | `-p ([^ ]+) ([^ ]+)$ <$0> text` | 651.8 | 0.94 | 0.41 | 0.48 | 72 | 57 |
| hsd | held | `-p ([^ ]+) ([^ ]+)$ <$0> long` | 446.7 | 0.88 | 0.33 | 0.44 | 55 | 41 |
| hsed | published | `literal-global` | 16.3 | 0.74 | 3.31 | 3.30 | 4 | 57 |
| hsed | published | `regex-captures` | 17.0 | 0.99 | 2.19 | 2.03 | 4 | 57 |
| hsed | published | `filter` | 29.9 | 1.13 | 1.02 | 0.94 | 3 | 29 |
| hsed | published | `general-path` | 42.9 | 0.95 | 0.88 | 0.65 | 3 | 31 |
| hsed | published | `regex-captures-general` | 717.5 | 0.85 | 0.08 | 0.08 | 4 | 57 |
| hsed | known | `s/[0-9][0-9]*/<&>/g text` | 13.6 | 1.07 | 3.08 | 3.34 | 5 | 24 |
| hsed | known | `-n /err/,/WARN/p text` | 16.2 | 0.64 | 2.62 | 2.71 | 4 | 20 |
| hsed | known | `-E s/(\w+):([0-9]+)/\2 \1/ keys` | 128.7 | 0.98 | 0.23 | 0.25 | 4 | 12 |
| hsed | known | `y/abc/xyz/;$!N;P;D text` | 56.5 | 0.82 | 1.48 | 1.34 | 3 | 24 |
| hsed | held | `-E s/(red\|green\|blue\|user\|time)/<&>/g text` | 19.5 | 1.06 | 4.51 | 4.75 | 3 | 23 |
| hsed | held | `-E s/(red\|green\|blue\|user\|time)/<&>/g long` | 4.5 | 1.03 | 11.1 | 10.9 | 3 | 14 |
| hsed | held | `-E s/([a-z])([a-z])([a-z])/<&>/g text` | 85.9 | 0.88 | 0.72 | 0.70 | 4 | 23 |
| hsed | held | `-E s/([a-z])([a-z])([a-z])/<&>/g long` | 82.8 | 1.02 | 0.94 | 0.89 | 4 | 16 |
| hsed | held | `-E s/(foo\|[0-9]{3})x?/<&>/g text` | 86.3 | 0.94 | 1.41 | 1.46 | 4 | 23 |
| hsed | held | `-E s/(foo\|[0-9]{3})x?/<&>/g long` | 20.3 | 1.01 | 2.58 | 2.50 | 3 | 14 |
| hsed | held | `-E s/[^ ]+$/<&>/g text` | 322.1 | 0.95 | 0.37 | 0.41 | 4 | 23 |
| hsed | held | `-E s/[^ ]+$/<&>/g long` | 171.7 | 0.93 | 0.32 | 0.36 | 4 | 14 |
| hsed | held | `-E s/(in\|on\|at)[a-z]*/<&>/g text` | 24.6 | 0.83 | 3.86 | 4.05 | 3 | 23 |
| hsed | held | `-E s/(in\|on\|at)[a-z]*/<&>/g long` | 4.5 | 1.00 | 12.9 | 12.9 | 3 | 14 |
| hsed | held | `-E s/([0-9]{1,3}\.){3}[0-9]{1,3}/<&>/g text` | 43.3 | 0.92 | 2.47 | 2.67 | 4 | 23 |
| hsed | held | `-E s/([0-9]{1,3}\.){3}[0-9]{1,3}/<&>/g long` | 4.1 | 1.05 | 12.4 | 13.1 | 3 | 14 |
| hsed | held | `-E s/e/<&>/g text` | 45.9 | 0.93 | 0.76 | 0.75 | 4 | 23 |
| hsed | held | `-E s/e/<&>/g long` | 38.8 | 0.86 | 0.81 | 0.94 | 4 | 15 |
| hsed | held | `-E s/(a.*b)/<&>/g text` | 302.4 | 0.89 | 0.38 | 0.42 | 4 | 23 |
| hsed | held | `-E s/(a.*b)/<&>/g long` | 249.5 | 0.90 | 0.22 | 0.23 | 3 | 14 |
| hsed | held | `-E s/[aeiou]{2}/<&>/g text` | 73.9 | 0.94 | 0.59 | 0.46 | 4 | 23 |
| hsed | held | `-E s/[aeiou]{2}/<&>/g long` | 68.1 | 0.84 | 0.35 | 0.36 | 3 | 14 |
| hsed | held | `-E s/^[^=]*=/<&>/g text` | 3.8 | 1.00 | 21.4 | 26.0 | 3 | 23 |
| hsed | held | `-E s/^[^=]*=/<&>/g long` | 3.9 | 0.99 | 13.6 | 16.7 | 3 | 14 |
| hsed | held | `-E s/(one\|two)\|(three\|four)+/<&>/g text` | 22.3 | 1.01 | 3.31 | 3.53 | 3 | 23 |
| hsed | held | `-E s/(one\|two)\|(three\|four)+/<&>/g long` | 4.2 | 0.99 | 13.9 | 13.6 | 3 | 14 |
| hsed | held | `-E s/[[:upper:]][a-z]+ [0-9]/<&>/g text` | 30.1 | 1.06 | 1.07 | 1.04 | 4 | 22 |
| hsed | held | `-E s/[[:upper:]][a-z]+ [0-9]/<&>/g long` | 4.5 | 0.85 | 2.10 | 1.94 | 3 | 14 |
| hsed | held | `-E s/日\|ï/<&>/g text` | 316.7 | 0.96 | 0.34 | 0.36 | 4 | 23 |
| hsed | held | `-E s/日\|ï/<&>/g long` | 151.1 | 0.94 | 0.35 | 0.40 | 3 | 14 |
| hsed | held | `-E s/([^ ]+) ([^ ]+)$/<&>/g text` | 594.6 | 1.01 | 0.21 | 0.24 | 4 | 23 |
| hsed | held | `-E s/([^ ]+) ([^ ]+)$/<&>/g long` | 340.5 | 0.95 | 0.18 | 0.23 | 4 | 14 |
| hsort | published | `log-lines` | 59.6 | 0.97 | 0.50 | 0.55 | 45 | 61 |
| hsort | published | `numeric-one-thread` | 61.8 | 1.00 | 0.87 | 0.88 | 51 | 67 |
| hsort | published | `two-csv-keys` | 83.0 | 0.96 | 0.47 | 0.48 | 59 | 59 |
| hsort | published | `spill-with-8m-buffer` | 82.5 | 0.96 | differs | differs | 7 | 28 |
| hsort | known | `-g floats` | 29.4 | 1.05 | 0.54 | 0.58 | 19 | 16 |
| hsort | known | `-n --parallel=1 wide` | 16.1 | 0.98 | 1.05 | 1.16 | 15 | 20 |
| hsort | known | `--parallel=1 text` | 24.1 | 0.95 | 3.96 | 4.46 | 18 | 37 |
| hsort | known | `-u -r text` | 33.8 | 1.01 | 3.32 | 3.73 | 23 | 36 |
| hsort | held | `-t: -k2,2n -k1,1 --parallel=1 keys` | 16.6 | 0.98 | 5.25 | 5.83 | 14 | 30 |
| hsort | held | `-f --parallel=1 text` | 26.9 | 1.00 | 3.74 | 4.21 | 18 | 46 |
| hsort | held | `--parallel=1 dates` | 14.2 | 1.01 | 1.78 | 2.03 | 12 | 13 |
| hsort | held | `--parallel=1 -t; -k3,3g dates` | 39.2 | 0.89 | 4.11 | 4.86 | 10 | 22 |
| hsort | held | `--parallel=1 -V versions` | 30.4 | 0.94 | 12.4 | 12.7 | 8 | 18 |
| hsort | held | `--parallel=1 -r long` | 3.2 | 1.02 | 1.51 | 1.48 | 9 | 14 |
| htoml | published | `json` | 18.5 | 1.06 | 9.13 | 8.82 | 28 | 160 |
| htoml | published | `check` | 26.0 | 0.85 | 5.57 | 5.70 | 17 | 103 |
| htoml | published | `fmt` | 27.8 | 0.81 | 1.98 | 2.18 | 21 | 37 |
| htoml | published | `set` | 128.0 | 0.71 | 0.97 | 0.97 | 119 | 61 |
| htoml | published | `check-60-files-memory` | 231.7 | 0.87 | 2.57 | 2.73 | 17 | 73 |
| htoml | published | `fmt-check-60-files-memory` | 531.7 | 0.92 | 1.97 | 2.03 | 24 | 182 |
| htoml | known | `--check items.toml` | 12.3 | 1.05 | 5.10 | 6.08 | 7 | 66 |
| htoml | known | `items.toml` | 18.3 | 0.99 | 9.10 | 9.34 | 11 | 133 |
| htoml | held | `flat.toml` | 8.2 | 0.90 | 4.65 | 4.39 | 9 | 29 |
| htoml | held | `--check flat.toml` | 6.8 | 0.95 | 2.49 | 2.57 | 7 | 24 |
| hwc | published | `default-ascii-90mb` | 22.5 | 0.75 | 1.25 | 1.25 | 4 | 81 |
| hwc | published | `lines-ascii-90mb` | 14.1 | 0.98 | 1.40 | 1.31 | 4 | 81 |
| hwc | published | `chars-mixed` | 19.6 | 0.93 | 1.60 | 1.65 | 4 | 64 |
| hwc | published | `words-and-max-line-mixed` | 92.7 | 1.00 | 1.34 | 1.35 | 4 | 64 |
| hwc | held | `text` | 5.5 | 0.89 | 1.77 | 1.86 | 4 | 12 |
| hwc | held | `-m text` | 5.4 | 0.91 | 1.18 | 1.16 | 4 | 12 |
| hwc | held | `-L paths` | 13.3 | 1.03 | 1.74 | 1.76 | 4 | 12 |
| hwc | held | `-w doc.md` | 2.3 | 0.93 | 1.35 | 1.39 | 2 | 4 |
| hwc | held | `-L long` | 3.3 | 0.98 | 1.71 | 1.68 | 2 | 8 |
