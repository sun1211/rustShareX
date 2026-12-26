#!/usr/bin/env python3
"""Does the memory kept after captures level off? 4 batches of 20 full-screen captures from the tray (no windows, no keys). usage: growth.py <bin> <workdir>"""
import json,os,subprocess,sys,time,shutil,signal,re
T=os.path.dirname(os.path.abspath(__file__)); BIN,W=sys.argv[1:3]
def out(*a): return subprocess.run(a,capture_output=True,text=True).stdout
if out("pgrep","-x","sharex-desktop").strip(): sys.exit("another sharex-desktop runs")
shutil.rmtree(W,ignore_errors=True)
for d in "pdh": os.makedirs(f"{W}/{d}")
json.dump({"ShowStartScreen":False,"DefaultTaskSettings":{"UseDefaultAfterCaptureJob":True,"AfterCaptureJob":"SaveImageToFile","GeneralSettings":{"PlaySoundAfterCapture":False,"PlaySoundAfterAction":False}}},open(f"{W}/p/ApplicationConfig.json","w"))
env={**os.environ,"HOME":f"{W}/h","SHAREX_PERSONAL_FOLDER":f"{W}/p","SHAREX_DOCUMENTS_FOLDER":f"{W}/d"}
a=subprocess.Popen([BIN,"-silent"],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL); p=str(a.pid)
def mb(): return round(int(re.search(r"=(\d+)",out(f"{T}/physfoot",p))[1])/1048576,1)
try:
    time.sleep(4); print("start",mb(),flush=True)
    for b in range(1,5):
        for _ in range(20): subprocess.run([BIN,"-PrintScreen"],env=env,capture_output=True,timeout=15); time.sleep(.35)
        time.sleep(3); print(f"after {b*20} captures",mb(),flush=True)
    time.sleep(75); print("75 s later",mb(),flush=True)
    v=out("vmmap","-summary",p); open(f"{W}/vmmap.txt","w").write(v)
    print("\n".join(l for l in v.splitlines() if re.match(r"^(MALLOC|IOSurface|IOAccel|CG |CoreAnim|Image|REGION|=+|TOTAL|owned|VM_ALL|DefaultMalloc|MallocStack)",l))[:3500])
finally:
    a.send_signal(signal.SIGTERM); a.wait(8)
    n=0
    for r,_,f in os.walk(W):
        for x in f:
            if x.endswith((".png",".jpg",".jpeg")): os.remove(f"{r}/{x}"); n+=1
    print("pictures made and deleted",n)
