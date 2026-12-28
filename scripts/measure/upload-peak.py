#!/usr/bin/env python3
"""Peak memory of `sharex-cli upload` for a file sent to a server on this computer (PLAN-001, R1).

Linux: `VmHWM` of the process. macOS: the peak footprint `/usr/bin/time -l` prints; the resident size there falls when the
system compresses pages, so it is not the same from run to run.

usage: upload-peak.py <sharex-cli binary> <size in MiB> multipart|binary [limit in MiB]
Exit code 1 when the upload fails, the server gets a wrong size, or the peak is above the limit.
"""
import http.server, json, os, subprocess, sys, tempfile, threading, time

EXE, MIB, MODE = os.path.abspath(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
LIMIT = float(sys.argv[4]) if len(sys.argv) > 4 else None
received = []


class Host(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        left = total = int(self.headers["Content-Length"])
        # Read and drop the body in small pieces, so this script stays small
        while left:
            piece = self.rfile.read(min(1 << 20, left))
            if not piece:
                break
            left -= len(piece)
        received.append(total - left)
        answer = b"http://localhost/abc"
        self.send_response(200)
        self.send_header("Content-Length", str(len(answer)))
        self.end_headers()
        self.wfile.write(answer)

    def log_message(self, *_):
        pass


def peak_kib_linux(pid):
    # The process may end between two looks
    try:
        with open(f"/proc/{pid}/status") as status:
            return next((int(l.split()[1]) for l in status if l.startswith("VmHWM")), 0)
    except OSError:
        return 0


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Host)
threading.Thread(target=server.serve_forever, daemon=True).start()
with tempfile.TemporaryDirectory() as folder:
    data, uploader = f"{folder}/data.bin", f"{folder}/local.sxcu"
    with open(data, "wb") as out:
        out.write(b"x")
        # Random bytes, so that nothing can be compressed or shared
        for _ in range(MIB):
            out.write(os.urandom(1 << 20))
    item = {
        "Version": "17.0.0", "Name": "local", "DestinationType": "FileUploader", "RequestMethod": "POST",
        "RequestURL": f"http://127.0.0.1:{server.server_port}/", "URL": "{response}",
        "Body": "MultipartFormData" if MODE == "multipart" else "Binary",
    }
    if MODE == "multipart":
        item["FileFormName"] = "file"
    with open(uploader, "w") as out:
        json.dump(item, out)
    env = {k: v for k, v in os.environ.items() if "proxy" not in k.lower()} | {"HOME": folder}
    mac = sys.platform == "darwin"
    command = (["/usr/bin/time", "-l"] if mac else []) + [EXE, "upload", data, "--uploader", uploader]
    # /usr/bin/time reports on standard error, after what the upload itself wrote there
    run = subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE if mac else None, text=True)
    peak = 0
    while not mac and run.poll() is None:
        peak = max(peak, peak_kib_linux(run.pid))
        time.sleep(0.005)
    url, report = run.communicate()
    url = url.strip()
    if mac:
        peak = next(int(l.split()[0]) for l in report.splitlines() if l.endswith("peak memory footprint")) / 1024
    size = os.path.getsize(data)
peak /= 1024
# A form body is a little longer than the file, a binary body is exactly the file
sent_ok = len(received) == 1 and (received[0] == size if MODE == "binary" else size < received[0] < size + 1024)
ok = run.returncode == 0 and url == "http://localhost/abc" and sent_ok and (LIMIT is None or peak <= LIMIT)
# macOS: what the upload said went into the report
if mac and not ok:
    sys.stderr.write(report)
print(f"{MODE} {MIB} MiB: peak {peak:.0f} MiB, exit {run.returncode}, server got {received}, {'PASS' if ok else 'FAIL'}")
sys.exit(0 if ok else 1)
