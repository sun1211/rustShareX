#!/usr/bin/env python3
"""For each job: start the release app in the tray, send the job as a second launch, list the windows after WAIT s.
usage: tray_jobs.py <bin> <workdir> <main-open 0|1> job..."""
import json,os,subprocess,sys,time,shutil,signal
T=os.path.dirname(os.path.abspath(__file__)); BIN,WORK,MAIN=sys.argv[1:4]
def out(*a): return subprocess.run(a,capture_output=True,text=True).stdout
if out("pgrep","-x","sharex-desktop").strip(): sys.exit("another sharex-desktop runs")
for j in sys.argv[4:]:
    shutil.rmtree(WORK,ignore_errors=True)
    for d in "pdh": os.makedirs(f"{WORK}/{d}")
    json.dump({"ShowStartScreen":False,"DefaultTaskSettings":{"UseDefaultAfterCaptureJob":True,"AfterCaptureJob":"SaveImageToFile","GeneralSettings":{"PlaySoundAfterCapture":False,"PlaySoundAfterAction":False}}},open(f"{WORK}/p/ApplicationConfig.json","w"))
    env={**os.environ,"HOME":f"{WORK}/h","SHAREX_PERSONAL_FOLDER":f"{WORK}/p","SHAREX_DOCUMENTS_FOLDER":f"{WORK}/d"}
    a=subprocess.Popen([BIN,"-silent"],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        time.sleep(1.2)
        if MAIN=="1": subprocess.run([BIN],env=env,timeout=15); time.sleep(1)
        rc=subprocess.run([BIN,"-"+j],env=env,capture_output=True,timeout=15).returncode
        time.sleep(2.0)
        w=[l.split('name=')[1] for l in out(f"{T}/winlist",str(a.pid)).splitlines() if l.startswith("onscreen")]
        extra=[x for x in w if x.strip('"')!="ShareX"] if MAIN=="1" else w
        print(f"{'OPENS ' if extra else 'NOTHING'} {j} rc={rc} windows={w}",flush=True)
    finally:
        a.send_signal(signal.SIGTERM)
        try: a.wait(4)
        except subprocess.TimeoutExpired: a.kill(); a.wait()
