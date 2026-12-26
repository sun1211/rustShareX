#!/usr/bin/env python3
"""Release app: N open/close cycles of the main window; threads, descriptors and footprint after each; names of the threads at the end.
usage: threads.py <bin> <workdir> <cycles> <linger ms>"""
import json,os,subprocess,sys,time,shutil,signal,collections,re
T=os.path.dirname(os.path.abspath(__file__)); BIN,W,N,L=sys.argv[1],sys.argv[2],int(sys.argv[3]),sys.argv[4]
def out(*a): return subprocess.run(a,capture_output=True,text=True).stdout
if out("pgrep","-x","sharex-desktop").strip(): sys.exit("another sharex-desktop runs")
shutil.rmtree(W,ignore_errors=True)
for d in "pdh": os.makedirs(f"{W}/{d}")
json.dump({"ShowStartScreen":False,"FirstTimeMinimizeToTray":False,"ShowTray":True},open(f"{W}/p/ApplicationConfig.json","w"))
env={**os.environ,"HOME":f"{W}/h","SHAREX_PERSONAL_FOLDER":f"{W}/p","SHAREX_DOCUMENTS_FOLDER":f"{W}/d","SHAREX_UI_LINGER_MS":L}
a=subprocess.Popen([BIN,"-silent"],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL); p=str(a.pid)
def st(l): print(l,"threads",len(out("ps","-M","-p",p).splitlines())-1,"fds",len(out("lsof","-p",p).splitlines())-1,"MiB",out(f"{T}/physfoot",p).strip()[:40],"windows on screen",sum(x.startswith("onscreen") for x in out(f"{T}/winlist",p).splitlines()),flush=True)
try:
    time.sleep(3); st("start")
    for i in range(1,N+1):
        subprocess.run([BIN],env=env,timeout=15,capture_output=True); time.sleep(1.0)
        c=out(f"{T}/axclose",p).strip(); time.sleep(1.0)
        if i in (1,2) or i%5==0: st(f"cycle {i} [{c}]")
    s=out("sample",p,"1","-mayDie"); names=collections.Counter(re.sub(r"^\s*\d+ ","",l).strip() for l in s.splitlines() if re.match(r"^    \d+ Thread_",l))
    names=collections.Counter(re.sub(r"Thread_\d+","Thread",n) for n in names.elements()); print(names.most_common(20)); open(f"{W}/sample.txt","w").write(s)
finally:
    a.send_signal(signal.SIGTERM)
    try: a.wait(5)
    except subprocess.TimeoutExpired: a.kill()
