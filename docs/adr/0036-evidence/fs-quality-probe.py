"""Offline search probe on the fs-quality case (bn-1p32).
For each blind item (set.json): targets = active observations whose citation overlaps the item's batch lines.
Each item's question and keyword query are searched with `search Q --under q-2ak` in two modes of the bn-19hj
build: lexical (all-word, falling back to any-word) and meaning (MiniLM int8). Reports rank of the first target."""
import json, os, re, subprocess
from collections import Counter
H = "/home/bob/.local/share/investigation-dogfood/query-scope/harness"
X = f"{H}/cli-bin11/investigation"; MODEL = f"{H}/models/all-MiniLM-L6-v2-int8"
W = "/home/bob/.local/share/investigation-dogfood/fs-quality/casework"
OUT = "/home/bob/.local/share/investigation-dogfood/fs-quality-search"
S = json.load(open(f"{OUT}/set.json"))

def cli(*a, env=None):
    return subprocess.run([X, "--workspace", W, "--read-only", *a], capture_output=True, text=True, env=env).stdout

ids = []
off = 0
while True:
    t = cli("observation", "list", "--limit", "100", "--offset", str(off))
    got = re.findall(r"^(obs-\w+)\s+status active", t, re.M)
    ids += got
    if len(got) < 100: break
    off += 100
cites = {}
for i in ids:
    c = json.loads(cli("show", i, "--format", "json")).get("citation") or {}
    if c.get("lines"):
        cites[i] = (c["source"]["name"].split("/")[-1], c["lines"]["start"], c["lines"]["end"])
print(f"active observations {len(ids)}, with line citations {len(cites)}")

for it in S:
    a, b = it["lines"]
    it["targets"] = [i for i, (bat, s, e) in cites.items() if bat == it["batch"] and s <= b and e >= a]
print("items with no target:", sum(not it["targets"] for it in S), "of", len(S))

def trim(q):
    # the CLI takes at most 16 distinct terms; keep the first 16 distinct words in order
    seen, out = set(), []
    for w in re.findall(r"[^\W_]+", q):
        if w.lower() not in seen and len(seen) >= 16: continue
        seen.add(w.lower()); out.append(w)
    return " ".join(out)

def search(q, meaning):
    q = trim(q)
    env = dict(os.environ)
    env.pop("INVESTIGATION_SEARCH_MODEL", None)
    if meaning: env["INVESTIGATION_SEARCH_MODEL"] = MODEL
    order, ranking, off = [], None, 0
    while off < 600:
        d = json.loads(cli("search", q, "--under", "q-2ak", "--format", "json", "--limit", "100", "--offset", str(off), env=env))
        ranking = ranking or d.get("ranking")
        rs = d.get("results") or []
        order += [r["id"] for r in rs]
        if len(rs) < 100: break
        off += 100
    return order, ranking

res = []
for n, it in enumerate(S):
    if not it["targets"]: continue
    for qk in ("question", "keywords"):
        for mode in ("lexical", "meaning"):
            order, ranking = search(it[qk], mode == "meaning")
            hits = [order.index(t) + 1 for t in it["targets"] if t in order]
            res.append({"item": n, "qk": qk, "mode": mode, "ranking": ranking, "rank": min(hits) if hits else None, "listed": len(order), "order": order[:100]})
json.dump({"items": S, "results": res}, open(f"{OUT}/probe-out.json", "w"), indent=0)

def summ(rows):
    k = len(rows); r = [x["rank"] for x in rows]
    f = lambda c: sum(1 for x in r if x is not None and x <= c)
    return f"n={k:3} top1 {f(1):3} top5 {f(5):3} top10 {f(10):3} top20 {f(20):3} found {sum(x is not None for x in r):3}"
for qk in ("question", "keywords"):
    for mode in ("lexical", "meaning"):
        rows = [x for x in res if x["qk"] == qk and x["mode"] == mode]
        print(f"{qk:9} {mode:8} {summ(rows)}  rankings {dict(Counter(x['ranking'] for x in rows))}")
