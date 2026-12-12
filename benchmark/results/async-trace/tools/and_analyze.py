import sys, csv, collections
rows=[]; names={}; caller=None
for r in csv.reader(open(sys.argv[1])):
    if r[0]=='ev': continue
    if r[0]=='name': names[int(r[1])]=r[2]; continue
    if r[0]=='caller': caller=int(r[1]); continue
    rows.append((int(r[0]),int(r[1]),int(r[2]),int(r[3])))
names[caller]='caller'
N={0:"call",1:"poll>",2:"poll<",3:"wake-cb",4:"resumed",5:"complete",15:"lifted",6:"freed",7:"transport>",8:"transport<",9:"launch-start",10:"send-done",11:"written",16:"resp-lowered",17:"status-new",18:"result-new",19:"req-lifted",12:"result-cb<",13:"return"}
its=[];cur=[]
for r in rows:
    cur.append(r)
    if r[0]==13: its.append(cur); cur=[]
tot=sorted((i[-1][1]-i[0][1])/1000 for i in its)
q=lambda a,p:a[int(len(a)*p)]
print(f"refreshes={len(its)} total median={q(tot,.5):.1f}us p10={q(tot,.1):.1f} p90={q(tot,.9):.1f}")
print("events per cpu:", dict(sorted(collections.Counter(r[3] for r in rows).items())))
groups=collections.defaultdict(list)
for i in its: groups[' '.join(str(r[0]) for r in i)].append(i)
for sig,g in sorted(groups.items(),key=lambda x:-len(x[1]))[:1]:
    print(f"shape x{len(g)}: {sig}")
    for s in range(1,len(g[0])):
        d=sorted((i[s][1]-i[s-1][1])/1000 for i in g)
        a=g[0][s-1]; b=g[0][s]
        cl=collections.Counter('L' if i[s][3]<4 else ('M' if i[s][3]<8 else 'B') for i in g)
        print(f"  {N[a[0]]:13s} -> {N[b[0]]:13s} median {q(d,.5):7.1f}us p90 {q(d,.9):7.1f}us  [{names.get(a[2],'?')[:20]} -> {names.get(b[2],'?')[:20]}] cores={dict(cl)}")
