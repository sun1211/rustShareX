import http.server,sys,json,time
log=open(sys.argv[2],'a')
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(s):
        n=int(s.headers.get('content-length') or 0); body=b''
        if s.path.startswith('/slow'):
            # an uplink of about 1 MB/s
            t=time.time()
            while len(body)<n:
                b=s.rfile.read(min(100000,n-len(body)))
                if not b: break
                body+=b; time.sleep(0.1)
            log.write(json.dumps({'path':s.path,'expected':n,'got':len(body),'secs':round(time.time()-t,1)})+'\n')
        else:
            body=s.rfile.read(n); log.write(json.dumps({'path':s.path,'body':body.decode('utf8','replace')[:3000]})+'\n')
        log.flush()
        out=b'{"status":0,"id":"abc","url":"/?abc","deletetoken":"t"}'
        s.send_response(200); s.send_header('content-type','application/json'); s.send_header('content-length',str(len(out))); s.end_headers(); s.wfile.write(out)
    do_PUT=do_POST
    def do_GET(s): s.send_response(200); s.end_headers()
    def log_message(s,*a): pass
http.server.ThreadingHTTPServer(('127.0.0.1',int(sys.argv[1])),H).serve_forever()
