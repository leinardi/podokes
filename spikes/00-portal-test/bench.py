
import subprocess, json, sys, os, statistics as st, time
T, SP, D = sys.argv[1:4]
F="b.dat"
W="--filename={d}/b.dat --size=2G --direct=1 --thread --ioengine={e} --output-format=json --name=j --norandommap --randrepeat=0"
JOBS={
 "seqR_1M_q8":("--rw=read --bs=1M --iodepth=8 --runtime=5 --ramp_time=1 --time_based",3,"io_uring"),
 "seqR_1M_q1":("--rw=read --bs=1M --iodepth=1 --runtime=5 --ramp_time=1 --time_based",3,"io_uring"),
 "rndR_4k_q32":("--rw=randread --bs=4k --iodepth=32 --runtime=5 --ramp_time=1 --time_based",3,"io_uring"),
 "rndR_4k_q32_libaio":("--rw=randread --bs=4k --iodepth=32 --runtime=5 --ramp_time=1 --time_based",3,"libaio"),
 "rndR_4k_q1":("--rw=randread --bs=4k --iodepth=1 --runtime=5 --ramp_time=1 --time_based",3,"io_uring"),
 "seqW_1M_q8":("--rw=write --bs=1M --iodepth=8 --io_size=1G",2,"io_uring"),
 "rndW_4k_q32":("--rw=randwrite --bs=4k --iodepth=32 --io_size=128M",2,"io_uring"),
 "rndW_4k_q1":("--rw=randwrite --bs=4k --iodepth=1 --io_size=32M",2,"io_uring"),
}
L="/run/host/usr/lib/x86_64-linux-gnu"
FIO=["/run/host/usr/lib64/ld-linux-x86-64.so.2","--library-path",L+":"+L+"/ceph","/run/host/usr/bin/fio"]
P="org.freedesktop.Platform//25.08"
C={"native":(T,["fio"]),
   "flatpak_direct":(T,["flatpak","run","--filesystem=host-os","--filesystem="+T,"--command="+FIO[0],P]+FIO[1:]),
   "flatpak_portal":(D,["flatpak","run","--filesystem=host-os","--command="+FIO[0],P]+FIO[1:])}
def ds():
    for l in open("/proc/diskstats"):
        f=l.split()
        if f[2]=="nvme0n1": return [int(x) for x in f[3:14]]
res={}
subprocess.run(["fio","--name=l","--filename="+T+"/"+F,"--size=2G","--bs=1M","--rw=write","--direct=1","--iodepth=8","--ioengine=libaio","--output=/dev/null"],check=True)
order=list(C)
for rep in range(3):
  for j,(a,n,e) in JOBS.items():
    if rep>=n: continue
    for c in order[rep:]+order[:rep]:
      d,cmd=C[c]
      b=ds(); r=subprocess.run(cmd+(W.format(d=d,e=e)+" "+a).split(),capture_output=True,text=True,cwd="/"); x=ds()
      try: o=json.loads(r.stdout[r.stdout.index("{"):])
      except Exception: print("FAIL",j,c,r.stdout[-300:],r.stderr[-300:],flush=True); continue
      J=o["jobs"][0]; k="write" if "W_" in j else "read"; s=J[k]
      dio=(x[0]-b[0]) if k=="read" else (x[4]-b[4]); dby=((x[2]-b[2]) if k=="read" else (x[6]-b[6]))*512
      res.setdefault(j,{}).setdefault(c,[]).append(dict(mbs=s["bw_bytes"]/1e6,iops=s["iops"],lat=s["clat_ns"]["mean"]/1e3,p99=s["clat_ns"].get("percentile",{}).get("99.000000",0)/1e3,disk_gb=dby/1e9,req_kb=dby/max(dio,1)/1024,err=J["error"],cpu=J["sys_cpu"]))
json.dump(res,open(SP+"/res.json","w"))
for j in res:
  print(j)
  for c in C:
    v=res[j].get(c,[])
    if not v: continue
    m=lambda k: st.median(q[k] for q in v)
    print("  %-15s MB/s %8.1f [%s] iops %8.0f lat %8.1fus p99 %8.1fus diskGB %.2f req %.0fKB"%(c,m("mbs")," ".join("%.0f"%q["mbs"] for q in v),m("iops"),m("lat"),m("p99"),m("disk_gb"),m("req_kb")))
