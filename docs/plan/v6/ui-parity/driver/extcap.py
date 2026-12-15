"""Opens a state with the reference driver, then photographs the window by its CoreGraphics id (screencapture -l).
usage: extcap.py <sid> [--list]   (writes ext/out/<sid>.<theme>.png, title bar cropped)"""
import sys, os, json, subprocess, time, io
HERE = os.path.dirname(os.path.abspath(__file__))
os.environ.setdefault('SHAREX_REPO', os.path.abspath(HERE + '/../../../../..'))
DRV = HERE
sys.path.insert(0, DRV)
import lib
from lib import *
import states
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import states_ext
sys.argv, argv = [sys.argv[0]], sys.argv[1:]
import importlib.util
spec = importlib.util.spec_from_file_location('runmod_launch', DRV + '/run.py')
src = open(DRV + '/run.py').read().split('ids = sys.argv[1:]')[0]
ns = {'__file__': DRV + '/run.py'}
sys.path.insert(0, DRV)
exec(compile(src, 'run_head', 'exec'), ns)
LAUNCH = ns['LAUNCH']
def _hold_launch():
    srv = states_ext.start_hold()
    return dict(env={"PATH": ns['REPO'] + "/target/e2e/empty-path", "SHAREX_E2E_FAKE_CAPTURE": ns['FIX'] + "single",
                     "SHAREX_E2E_UPLOAD_SERVER": f"http://127.0.0.1:{srv.server_port}"})
LAUNCH['noffmpeg-hold'] = _hold_launch
HERE = os.path.dirname(os.path.abspath(__file__))
OUTD = os.environ.get('PARITY_OUT', os.getcwd() + '/out')
os.makedirs(OUTD, exist_ok=True)
TITLEBAR = 32

def winlist(pid):
    r = subprocess.run(['swift', HERE + '/winlist.swift', str(pid)], capture_output=True, text=True)
    return [json.loads(l) for l in r.stdout.splitlines()]

def pick(wins, want):
    """want: dict(name=substring or None, size=(w,h) content size or None)"""
    cand = [w for w in wins if w['onscreen'] and w['w'] > 40 and w['h'] > 40]
    if want.get('name'):
        c = [w for w in cand if want['name'].lower() in (w['name'] or '').lower()]
        if c: return c[0]
    if want.get('size'):
        ww, hh = want['size']
        c = [w for w in cand if w['w'] == ww and w['h'] in (hh, hh + TITLEBAR)]
        if c: return c[0]
    return None

def run(sid, want, listing=False):
    launch, fn = states.STATES[sid]
    launch = want.get('launch', launch)
    a = App(**LAUNCH[launch]())
    try:
        viewport, crop = fn(a)
        time.sleep(1.2)
        wins = winlist(a.proc.pid)
        if listing:
            for w in wins:
                if w['onscreen']: print('  ', w)
            return
        from PIL import Image
        for th in (('dark',) if want.get('notheme') else ('dark', 'light')):
            if not want.get('notheme'):
                a.theme('Dark' if th == 'dark' else 'Light')
            time.sleep(1.0)
            wins = winlist(a.proc.pid)
            w = pick(wins, want)
            if not w:
                print(sid, th, 'NO WINDOW; onscreen:', [(x['name'], x['w'], x['h']) for x in wins if x['onscreen']])
                continue
            p = f'{OUTD}/{sid}.{th}.raw.png'
            r = subprocess.run(['screencapture', '-x', '-o', '-l', str(w['id']), p], capture_output=True, text=True)
            if r.returncode != 0:
                print(sid, th, 'screencapture failed', r.stderr[:200]); continue
            im = Image.open(p).convert('RGB')
            if want.get('titlebar', True) and (w['name'] or '') != '' and w['layer'] == 0:
                im = im.crop((0, TITLEBAR, im.width, im.height))
            im.save(f'{OUTD}/{sid}.{th}.png')
            print(sid, th, 'ok', im.size, 'window', w['name'], w['w'], w['h'])
    finally:
        a.close()

if __name__ == '__main__':
    sid = argv[0]
    listing = '--list' in argv
    want = json.loads(argv[1]) if len(argv) > 1 and not argv[1].startswith('--') else {}
    run(sid, want, listing)
