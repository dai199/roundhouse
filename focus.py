import re,json,glob
s=open(sorted(glob.glob("target/cargo-timings/cargo-timing-*.html"))[0]).read()
U=json.loads(re.search(r"const UNIT_DATA = (\[.*?\]);",s,re.S).group(1))
print("MEASURE   ",[((u.get("target","").strip() or "lib"),round(u["start"]),round(u["duration"])) for u in U if u["name"]=="roundhouse" and u["duration"]>20])
m=re.search(r"const CPU_USAGE_DATA = (\[.*?\]);",s,re.S)
if m:
    b={}
    for t,v in json.loads(m.group(1)): b.setdefault(int(t//30),[]).append(v)
    print("MEASURE    cpu% per 30 s",[round(sum(v)/len(v)) for v in b.values()])
