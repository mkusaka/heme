from pathlib import Path
import struct,subprocess,bisect,collections,json,sys
def load_raw(path):
 raw=Path(path).read_bytes()
 magic,pid,interval,base,cap,completed,dropped=struct.unpack_from('<8s6Q',raw)
 assert magic==b'B2RSP01\0' and 10<=interval<=1000000 and cap==250000 and len(raw)==56+cap*8
 pcs=struct.unpack_from('<'+str(cap)+'Q',raw,56)
 return {'pid':pid,'interval_us':interval,'main_base':base,'capacity':cap,'completed_header':completed,'dropped':dropped,'pcs':pcs}
def symbols(elf):
 rows=[]
 for line in subprocess.check_output(['nm','-n','-S','--defined-only',str(elf)],text=True).splitlines():
  a=line.split(None,3)
  if len(a)!=4 or a[2] not in 'tTwW':continue
  try:start=int(a[0],16);size=int(a[1],16)
  except ValueError:continue
  if size:rows.append((start,start+size,a[3]))
 rows.sort(key=lambda x:(x[0],-x[1]))
 return rows
def summarize(path,elf,start=0,end=None):
 x=load_raw(path);rows=symbols(elf); starts=[a[0] for a in rows];base=x['main_base'];p=x.pop('pcs');limit=len(p) if end is None else min(len(p),end); counts=collections.Counter(); total=0;unknown=0
 for pc in p[start:limit]:
  if not pc:continue
  total+=1; rel=pc-base; i=bisect.bisect_right(starts,rel)-1
  if i<0 or not(rows[i][0]<=rel<rows[i][1]):unknown+=1;continue
  counts[rows[i][2]]+=1
 x.update(sample_count=total,mapped_main=total-unknown,unmapped_or_shared=unknown,from_slot=start,to_slot=limit,approximate_cpu_sample_seconds=total*x['interval_us']/1e6,top=[{'symbol':n,'samples':v,'pct_total':100*v/total if total else 0} for n,v in counts.most_common(40)])
 return x
if __name__=='__main__':
 start=int(sys.argv[3]) if len(sys.argv)>3 else 0;end=int(sys.argv[4]) if len(sys.argv)>4 else None
 print(json.dumps(summarize(sys.argv[1],sys.argv[2],start,end),indent=2))
