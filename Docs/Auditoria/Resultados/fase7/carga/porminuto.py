import json, sys, time
f = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8")]
t0 = f[0]["t"]
print("min  hora      sesiones  RSS_MB  actor%  fila  rehechas  p95_ms   descartes")
grupos = {}
for r in f:
    grupos.setdefault(int((r["t"] - t0) // 60), []).append(r)
for m, g in sorted(grupos.items()):
    c = [x["carga"] for x in g]
    rss = max(x["cpu"].get("bronzeage-servidor.exe", {}).get("rss_mb", 0) for x in g)
    print(f"{m:3d}  {time.strftime('%H:%M:%S', time.localtime(g[0]['t']))}  {c[-1]['sesiones']:8d}  {rss:6d}  {max(x['actor_ocupado_pct'] for x in c):6.1f}  {max(x['fila_maxima'] for x in c):4d}  {sum(x['replicas_rehechas'] for x in c):8d}  {max(x['orden_ms']['p95'] for x in c):8.0f}  {sum(x['descartadas_por_canal_lleno'] for x in c):6d}")
