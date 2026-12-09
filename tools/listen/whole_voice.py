#!/usr/bin/env python3
"""Whole-voice A/B check: is the voice, as a whole, better than the original?

A per-experiment pair tests one sound. This tests the voice: ten fixed sentences (five of Whisper's
training sentences and five held-out ones, `tools/asr/sentences.tsv`), rendered by the original
build and by the current one, male body, app defaults (`chimera render text`). The pairs are
loudness-matched (both scaled to the quieter one's RMS, so nothing is boosted into clipping) and
which build is A is random per pair. The listener answers two questions per pair: which sounds
better overall, and which sounds more like a native Canadian English speaker (A, B or no
preference), with an optional note. The key stays in `answers/`.

  tools/listen/whole_voice.py make  --original <chimera binary> --current <chimera binary> [--out DIR]
  tools/listen/whole_voice.py serve DIR [--port 8765]     # a local page at http://127.0.0.1:8765
  tools/listen/whole_voice.py tally DIR                   # the answers against the key

`make` writes DIR/pairs/, DIR/pairs.json, DIR/index.html and DIR/answers/key.json (default DIR:
out/listen/whole-voice/<date>-<git head>). `serve` writes DIR/results.csv as the listener answers.
`tally` decodes it, prints the count for each question and says whether the stop rule has tripped:
the original preferred in more than 3 of the 10 pairs on either question.

The audio is generated and never committed: the repository is public, so DIR belongs under out/.
Python standard library only.
"""

import argparse
import array
import csv
import datetime
import http.server
import json
import math
import os
import posixpath
import random
import subprocess
import sys
import urllib.parse
import wave

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
SENTENCES = os.path.join(ROOT, "tools", "asr", "sentences.tsv")
# which sentences of each kind, within a (set, kind) group of ten, in file order: evenly spaced, fixed
PICK = {"harvard": [0, 4, 9], "nonsense": [2, 7]}
STOP_AFTER = 3  # the original preferred in more than this many of the pairs, on either question


def sentences():
    """The ten fixed sentences: [(id, set, kind, text)], five training and five held-out."""
    rows = [line.rstrip("\n").split("\t") for line in open(SENTENCES, encoding="utf-8") if line.strip() and not line.startswith("#")]
    out = []
    for which in ("train", "held"):
        for kind in ("harvard", "nonsense"):
            group = [r for r in rows if r[2] == which and r[0] == kind]
            out += [(which, kind, group[i][1]) for i in PICK[kind]]
    return [(f"{n:02d}", w, k, t) for n, (w, k, t) in enumerate(out, 1)]


def read_wav(path):
    with wave.open(path) as w:
        assert w.getsampwidth() == 2, f"{path}: expected 16-bit PCM"
        a = array.array("h")
        a.frombytes(w.readframes(w.getnframes()))
        return a, w.getframerate(), w.getnchannels()


def write_wav(path, samples, rate, channels):
    with wave.open(path, "wb") as w:
        w.setnchannels(channels)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(samples.tobytes())


def rms(a):
    return math.sqrt(sum(x * x for x in a) / max(1, len(a)))


def scaled(a, k):
    return array.array("h", (max(-32768, min(32767, round(x * k))) for x in a))


def render(binary, text, stem, body):
    subprocess.run([binary, "render", "text", stem, text, body], check=True, stdout=subprocess.DEVNULL)
    return stem + ".wav"


def head():
    return subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip() or "nogit"


def make(a):
    out = os.path.abspath(a.out or os.path.join(ROOT, "out", "listen", "whole-voice", f"{datetime.date.today()}-{head()}"))
    for d in ("pairs", "answers", "work"):
        os.makedirs(os.path.join(out, d), exist_ok=True)
    rng = random.Random(a.seed) if a.seed is not None else random.SystemRandom()
    pairs, key, levels = [], {}, {}
    order = sentences()
    rng.shuffle(order)  # the listener cannot tell training from held-out by position
    for n, (sid, which, kind, text) in enumerate(order, 1):
        pid = f"{n:02d}"
        wavs = {}
        for build, binary in (("original", a.original), ("current", a.current)):
            wavs[build] = read_wav(render(binary, text, os.path.join(out, "work", f"{sid}-{build}"), a.body))
        target = min(rms(wavs["original"][0]), rms(wavs["current"][0]))
        assign = ["original", "current"]
        rng.shuffle(assign)
        files = {}
        for letter, build in zip("AB", assign):
            samples, rate, ch = wavs[build]
            k = target / max(1.0, rms(samples))
            levels[f"{pid}-{letter}"] = {"build": build, "gain_db": round(20 * math.log10(k), 2)}
            files[letter] = f"pairs/{pid}-{letter}.wav"
            write_wav(os.path.join(out, files[letter]), scaled(samples, k), rate, ch)
        pairs.append({"id": pid, "text": text, "A": files["A"], "B": files["B"]})
        key[pid] = {"A": assign[0], "B": assign[1], "sentence": sid, "set": which, "kind": kind, "text": text}
    json.dump(pairs, open(os.path.join(out, "pairs.json"), "w"), ensure_ascii=False, indent=1)
    json.dump({"original": a.original, "current": a.current, "head": head(), "body": a.body, "key": key, "levels": levels}, open(os.path.join(out, "answers", "key.json"), "w"), ensure_ascii=False, indent=1)
    open(os.path.join(out, "index.html"), "w", encoding="utf-8").write(PAGE)
    print(f"{len(pairs)} pairs in {out}\nnext: tools/listen/whole_voice.py serve {out}")


PAGE = """<!doctype html>
<meta charset="utf-8">
<title>Whole-voice A/B</title>
<style>
  body { font: 16px/1.5 system-ui, sans-serif; max-width: 46rem; margin: 2rem auto; padding: 0 1rem; color: #111; }
  .pair { border: 1px solid #bbb; border-radius: 8px; padding: 1rem; margin: 1rem 0; }
  .pair h2 { font-size: 1.05rem; margin: 0 0 .25rem; }
  .text { color: #333; margin-bottom: .75rem; }
  .players { display: flex; gap: 1.5rem; flex-wrap: wrap; }
  .players div { flex: 1 1 16rem; }
  fieldset { border: 0; padding: 0; margin: .75rem 0 0; }
  legend { font-weight: 600; }
  label { margin-right: 1rem; white-space: nowrap; }
  input[type=text] { width: 100%; box-sizing: border-box; padding: .4rem; font: inherit; margin-top: .5rem; }
  #status { position: sticky; top: 0; background: #fff; padding: .5rem 0; border-bottom: 1px solid #ddd; }
  .ok { color: #070; }
</style>
<h1>Whole-voice A/B</h1>
<div id="status">Ten sentences. For each, listen to A and B (as often as you like) and answer both questions. Your answers save as you go.</div>
<div id="pairs"></div>
<script>
const Q = [["better", "Which sounds better overall?"], ["canadian", "Which sounds more like a native Canadian English speaker?"]];
const answers = {};
const status = document.getElementById("status");
async function save(id) {
  const r = await fetch("/save", { method: "POST", body: JSON.stringify({ pair: id, ...answers[id] }) });
  const j = await r.json();
  status.innerHTML = `<span class="ok">Saved.</span> ${j.answered} of ${j.total} pairs have both answers.`;
}
fetch("pairs.json").then(r => r.json()).then(pairs => {
  const box = document.getElementById("pairs");
  for (const p of pairs) {
    answers[p.id] = { better: "", canadian: "", note: "" };
    const d = document.createElement("div");
    d.className = "pair";
    d.innerHTML = `<h2>Pair ${p.id}</h2><div class="text">${p.text.replace(/&/g, "&amp;").replace(/</g, "&lt;")}</div>
      <div class="players"><div><b>A</b><br><audio controls preload="auto" src="${p.A}"></audio></div>
      <div><b>B</b><br><audio controls preload="auto" src="${p.B}"></audio></div></div>`;
    for (const [q, label] of Q) {
      const f = document.createElement("fieldset");
      f.innerHTML = `<legend>${label}</legend>` + [["A", "A"], ["B", "B"], ["none", "No preference"]].map(([v, t]) =>
        `<label><input type="radio" name="${q}-${p.id}" value="${v}"> ${t}</label>`).join("");
      f.addEventListener("change", e => { answers[p.id][q] = e.target.value; save(p.id); });
      d.appendChild(f);
    }
    const note = document.createElement("input");
    note.type = "text";
    note.placeholder = "Optional note";
    note.addEventListener("change", () => { answers[p.id].note = note.value; save(p.id); });
    d.appendChild(note);
    box.appendChild(d);
  }
});
</script>
"""


class Handler(http.server.SimpleHTTPRequestHandler):
    """Serves DIR (never `answers/` or `work/`) and takes the answers at POST /save."""

    def __init__(self, *args, root, state, **kw):
        self.state = state
        super().__init__(*args, directory=root, **kw)

    def do_GET(self):
        # the first segment of the path as the file system will resolve it (`/pairs/../answers/key.json`
        # is `answers`), so the key cannot be reached by a detour
        norm = posixpath.normpath(urllib.parse.unquote(self.path.split("?")[0])).lstrip("/")
        top = norm.split("/")[0]
        if top in ("answers", "work", "results.csv"):
            self.send_error(404)
            return
        if top == "pairs":
            return self.send_audio()
        super().do_GET()

    def send_audio(self):
        # Safari plays audio only from a server that answers byte-range requests
        path = self.translate_path(self.path.split("?")[0])
        try:
            data = open(path, "rb").read()
        except OSError:
            self.send_error(404)
            return
        start, end = 0, len(data) - 1
        rng = self.headers.get("Range", "")
        if rng.startswith("bytes="):
            a, _, b = rng[6:].partition("-")
            start = int(a) if a else max(0, len(data) - int(b))
            end = min(int(b), len(data) - 1) if a and b else end
        self.send_response(206 if rng else 200)
        self.send_header("Content-Type", "audio/wav")
        self.send_header("Accept-Ranges", "bytes")
        if rng:
            self.send_header("Content-Range", f"bytes {start}-{end}/{len(data)}")
        self.send_header("Content-Length", str(end - start + 1))
        self.end_headers()
        self.wfile.write(data[start : end + 1])

    def do_POST(self):
        if self.path != "/save":
            self.send_error(404)
            return
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))))
        pid = body.pop("pair")
        ans = self.state["answers"]
        ans[pid] = {k: str(body.get(k, "")) for k in ("better", "canadian", "note")} | {"saved_at": datetime.datetime.now().isoformat(timespec="seconds")}
        write_results(self.state["root"], self.state["pairs"], ans)
        done = sum(1 for v in ans.values() if v["better"] and v["canadian"])
        out = json.dumps({"answered": done, "total": len(self.state["pairs"])}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)

    def log_message(self, *a):
        pass


def write_results(root, pairs, ans):
    texts = {p["id"]: p["text"] for p in pairs}
    with open(os.path.join(root, "results.csv"), "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["pair", "sentence", "better_overall", "more_canadian", "note", "saved_at"])
        for pid in sorted(ans):
            v = ans[pid]
            w.writerow([pid, texts.get(pid, ""), v["better"], v["canadian"], v["note"], v["saved_at"]])


def serve(a):
    root = os.path.abspath(a.dir)
    pairs = json.load(open(os.path.join(root, "pairs.json"), encoding="utf-8"))
    state = {"root": root, "pairs": pairs, "answers": {}}
    # keep earlier answers if the page is reopened
    old = os.path.join(root, "results.csv")
    if os.path.exists(old):
        for r in csv.DictReader(open(old, encoding="utf-8")):
            state["answers"][r["pair"]] = {"better": r["better_overall"], "canadian": r["more_canadian"], "note": r["note"], "saved_at": r["saved_at"]}
    h = lambda *args, **kw: Handler(*args, root=root, state=state, **kw)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", a.port), h)
    print(f"http://127.0.0.1:{a.port}  (answers go to {os.path.join(root, 'results.csv')}; Ctrl-C to stop)", flush=True)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass


def tally(a):
    root = os.path.abspath(a.dir)
    meta = json.load(open(os.path.join(root, "answers", "key.json"), encoding="utf-8"))
    key = meta["key"]
    rows = list(csv.DictReader(open(os.path.join(root, "results.csv"), encoding="utf-8"))) if os.path.exists(os.path.join(root, "results.csv")) else []
    lines = [f"whole-voice check, head {meta['head']}, {meta['body']} body: {len(rows)} of {len(key)} pairs answered", ""]
    tripped = False
    for col, label in (("better_overall", "sounds better overall"), ("more_canadian", "sounds more like a native Canadian English speaker")):
        c = {"original": 0, "current": 0, "none": 0, "unanswered": 0}
        for r in rows:
            v = r[col]
            c["unanswered" if v == "" else "none" if v == "none" else key[r["pair"]][v]] += 1
        c["unanswered"] += len(key) - len(rows)
        lines.append(f"{label}: original {c['original']}, current {c['current']}, no preference {c['none']}, unanswered {c['unanswered']}")
        tripped |= c["original"] > STOP_AFTER
    lines += ["", ("STOP RULE TRIPPED: the original is preferred in more than %d pairs on a question: stop and report before the next experiment." % STOP_AFTER) if tripped else "stop rule not tripped (the original preferred in at most %d pairs on each question)" % STOP_AFTER]
    notes = [f"  pair {r['pair']} ({key[r['pair']]['set']}): {r['note']}" for r in rows if r["note"]]
    if notes:
        lines += ["", "notes:"] + notes
    text = "\n".join(lines)
    print(text)
    open(os.path.join(root, "answers", "tally.txt"), "w", encoding="utf-8").write(text + "\n")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    m = sub.add_parser("make", help="render, level-match and shuffle the ten pairs")
    m.add_argument("--original", required=True, help="the original build's chimera binary")
    m.add_argument("--current", required=True, help="the current build's chimera binary")
    m.add_argument("--out", help="default out/listen/whole-voice/<date>-<git head>")
    m.add_argument("--body", default="male")
    m.add_argument("--seed", type=int, help="fix the shuffles (for tests); default is random")
    s = sub.add_parser("serve", help="a local page that plays the pairs and records the answers")
    s.add_argument("dir")
    s.add_argument("--port", type=int, default=8765)
    t = sub.add_parser("tally", help="the answers against the key")
    t.add_argument("dir")
    a = p.parse_args()
    {"make": make, "serve": serve, "tally": tally}[a.cmd](a)


if __name__ == "__main__":
    main()
