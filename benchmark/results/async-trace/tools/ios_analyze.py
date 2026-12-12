import sys, csv, statistics, collections
rows=[]; names={}
for r in csv.reader(open(sys.argv[1])):
    if r[0]=='ev': continue
    if r[0]=='name': names[int(r[1])]=r[2] or 'swift-pool'; continue
    rows.append((int(r[0]),int(r[1]),int(r[2]),int(r[3])))
N={0:"call",1:"poll>",2:"poll<",3:"wake-cb",4:"resumed",5:"complete",7:"transport>",8:"transport<",9:"task-start",10:"send-done",19:"req-lifted",16:"resp-lowered",12:"result-cb<",13:"return"}
its=[];cur=[]
for r in rows:
    cur.append(r)
    if r[0]==13: its.append(cur); cur=[]
tot=sorted((i[-1][1]-i[0][1])/1000 for i in its)
q=lambda a,p:a[int(len(a)*p)]
print(f"refreshes={len(its)} total median={q(tot,.5):.1f}us p10={q(tot,.1):.1f} p90={q(tot,.9):.1f}")
qosn={0x21:'UI',0x19:'UInit',0x15:'Def',0x11:'Util',0x09:'BG',0:'none'}
groups=collections.defaultdict(list)
for i in its: groups[' '.join(str(r[0]) for r in i)].append(i)
for sig,g in sorted(groups.items(),key=lambda x:-len(x[1]))[:2]:
    print(f"shape x{len(g)}: {sig}")
    for s in range(1,len(g[0])):
        d=sorted((i[s][1]-i[s-1][1])/1000 for i in g)
        hop=sum(1 for i in g if i[s][2]!=i[s-1][2])*100//len(g)
        a=g[0][s-1]; b=g[0][s]
        print(f"  {N[a[0]]:13s} -> {N[b[0]]:13s} median {q(d,.5):7.1f}us p90 {q(d,.9):7.1f}us  [{names.get(a[2],'?')} -> {names.get(b[2],'?')}] hop={hop}% qos={qosn.get(b[3],b[3])}")
