"""A stand-in for WhoScored, for running the Android app on an emulator without touching the real site.

It behaves like the parts the app has to cope with: a browser check that ends by itself, a check that wants a
person, a month feed that refuses calls without the page's own headers, and match pages that arrive in pieces.
Every request is logged, so the run can be judged from the outside.

usage: python3 scripts/android_e2e/site.py <port> <log file>
"""

import datetime
import http.server
import json
import pathlib
import re
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
MATCH = json.loads((HERE / "../../crates/hub-core/tests/fixtures/whoscored_match.json").read_text())
LOG = open(sys.argv[2], "a", buffering=1)
TOKEN = "stand-in-token="
CLUBS = ["Harbourside Town", "Northgate Athletic", "Lakeside Rovers", "Stonebridge United"]
TODAY = datetime.date.today()
#: id -> day: six played matches of the last weeks and one that is still to come
GAMES = {str(2900001 + i): TODAY - datetime.timedelta(days=3 + 5 * i) for i in range(6)}
GAMES["2900099"] = TODAY + datetime.timedelta(days=1)
#: this match page asks for a person first
ASKS = "2900003"

CHECK = """<!DOCTYPE html><html><head><title>Just a moment...</title></head><body><h1>Checking your browser</h1>
<script>window._cf_chl_opt={};setTimeout(function(){document.cookie='passed=1;path=/';location.reload();},2500);</script></body></html>"""
PERSON = """<!DOCTYPE html><html><head><title>Just a moment...</title><meta name="viewport" content="width=device-width"></head>
<body style="margin:0"><script>window._cf_chl_opt={};</script>
<button style="width:100vw;height:95vh;font-size:28px" onclick="document.cookie='person=1;path=/';location.reload()">Verify you are human</button></body></html>"""


def match_page(mid: str) -> str:
    n = int(mid) - 2900001
    data = json.loads(json.dumps(MATCH))
    data["home"]["name"], data["away"]["name"] = CLUBS[n % 4], CLUBS[(n + 1 + n // 4) % 4]
    data["startDate"] = data["startTime"] = GAMES[mid].isoformat() + "T15:30:00"
    data["elapsed"] = "FT"
    return f"""<!DOCTYPE html><html><head><title>Match {mid}</title></head><body><h1>Match</h1>
<script>var require={{config:{{params:{{}}}}}};
require.config.params["args"] = {{ matchId: {mid}, matchCentreData: {json.dumps(data)}, matchCentreEventTypeJson: {{"goal":1}} }};</script>
<p>end</p></body></html>"""


class Site(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def reply(self, status, body, pieces=1):
        raw = body.encode()
        LOG.write(json.dumps({"path": self.path, "status": status, "agent": self.headers.get("User-Agent", "")}) + "\n")
        self.send_response(status)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        step = len(raw) // pieces + 1
        for i in range(0, len(raw), step):
            self.wfile.write(raw[i : i + step])
            self.wfile.flush()
            if pieces > 1:
                time.sleep(0.3)

    def do_GET(self):
        cookies = self.headers.get("Cookie", "")
        if "/favicon" in self.path:
            return self.reply(404, "")
        if "passed=1" not in cookies:
            return self.reply(403, CHECK)
        if m := re.match(r"/Matches/(\d+)/Live", self.path):
            mid = m.group(1)
            if mid == ASKS and "person=1" not in cookies:
                return self.reply(403, PERSON)
            return self.reply(200, match_page(mid), pieces=4) if mid in GAMES else self.reply(404, "no such match")
        if m := re.match(r"/tournamentsfeed/(\d+)/Fixtures/\?d=(\d{6})", self.path):
            if self.headers.get("Model-Last-Mode") != TOKEN or self.headers.get("X-Requested-With") != "XMLHttpRequest":
                return self.reply(403, "Sorry, you have been blocked")
            rows = [f"[{i},1,'{d.strftime('%A, %b')} {d.day} {d.year}','15:30',1,'x',0,2,'y',0]" for i, d in GAMES.items() if m.group(1) == "25666" and d.strftime("%Y%m") == m.group(2)]
            return self.reply(200, "[" + ",".join(rows) + "]")
        if self.path.endswith("/Fixtures"):
            links = "".join(f'<a href="/Matches/{i}/Live/x">{i}</a>' for i in list(GAMES)[:2]) if "25666" in self.path else '<a href="/Matches/1/x">x</a>'
            return self.reply(200, f"<!DOCTYPE html><html><head><title>Fixtures</title></head><body>{links}<script>var h={{'Model-last-Mode': '{TOKEN}'}};</script></body></html>")
        self.reply(404, "nothing here")


http.server.ThreadingHTTPServer(("0.0.0.0", int(sys.argv[1])), Site).serve_forever()
