import json, sys, statistics as st, csv, collections

ent, sal = sys.argv[1], sys.argv[2]
filas = [json.loads(l) for l in open(ent, encoding="utf-8") if l.strip()]
cols = ["t", "sesiones", "vistas", "actor_pct", "rep0", "rep1", "rep2", "rep3", "vistas_pct", "ordenes_s", "p50", "p95", "p99", "max",
        "fila_max", "descartes", "rehechas", "kb_s", "msg_s", "escr_lentas", "canales_medio", "serv_cpu", "serv_rss", "bots_cpu", "bots_rss"]
tipos, rech, fases = collections.defaultdict(lambda: [0, 0.0, 0.0]), collections.Counter(), collections.Counter()
with open(sal, "w", newline="", encoding="utf-8") as f:
    w = csv.writer(f)
    w.writerow(cols)
    for r in filas:
        c, cpu = r["carga"], r["cpu"]
        rep = (c.get("repartidores_ocupado_pct") or []) + [None] * 4
        sv = cpu.get("bronzeage-servidor.exe", {})
        bt = cpu.get("bronce-age-bots-brain.exe", {})
        d = c.get("detalle") or {}
        w.writerow([round(r["t"]), c["sesiones"], c["vistas"], c["actor_ocupado_pct"], *rep[:4], c["vistas_pct"], c["ordenes_por_s"],
                    c["orden_ms"]["p50"], c["orden_ms"]["p95"], c["orden_ms"]["p99"], c["orden_ms"]["max"], c["fila_maxima"],
                    c["descartadas_por_canal_lleno"], c["replicas_rehechas"], c["red"]["kb_por_s_enviados"], c["red"]["mensajes_por_s"],
                    c["red"]["escrituras_lentas"], d.get("canales_medio_llenos"), sv.get("pct"), sv.get("rss_mb"), bt.get("pct"), bt.get("rss_mb")])
        for o in d.get("ordenes_por_tipo", []):
            a = tipos[o["tipo"]]
            a[0] += o["n"]; a[1] += o["total_ms"]; a[2] = max(a[2], o["max_ms"])
        for x in d.get("rechazos", []):
            rech[f'{x["tipo"]} {x["codigo"]}'] += x["n"]
        for k, v in d.get("fases_ms", {}).items():
            fases[k] += v

seg = sum(r["carga"]["segundos"] for r in filas)
g = lambda f: [f(r) for r in filas]
def m(xs):
    xs = [x for x in xs if x is not None]
    return f"media {st.mean(xs):.1f} (min {min(xs):.1f}, max {max(xs):.1f})" if xs else "-"
C = lambda r: r["carga"]
print(f"ventanas {len(filas)}, {seg:.0f} s")
print("sesiones", m(g(lambda r: C(r)["sesiones"])))
print("actor %", m(g(lambda r: C(r)["actor_ocupado_pct"])))
for i in range(4):
    print(f"repartidor {i} %", m(g(lambda r: (C(r)["repartidores_ocupado_pct"] + [None] * 4)[i])))
print("vistas %", m(g(lambda r: C(r)["vistas_pct"])))
print("ordenes/s", m(g(lambda r: C(r)["ordenes_por_s"])))
for k in ("p50", "p95", "p99", "max"):
    print("orden", k, m(g(lambda r: C(r)["orden_ms"][k])))
print("fila max", m(g(lambda r: C(r)["fila_maxima"])))
print("descartes", sum(g(lambda r: C(r)["descartadas_por_canal_lleno"])), "rehechas", sum(g(lambda r: C(r)["replicas_rehechas"])),
      "escrituras lentas", sum(g(lambda r: C(r)["red"]["escrituras_lentas"])))
print("KB/s", m(g(lambda r: C(r)["red"]["kb_por_s_enviados"])), "msg/s", m(g(lambda r: C(r)["red"]["mensajes_por_s"])))
print("servidor CPU", m(g(lambda r: r["cpu"].get("bronzeage-servidor.exe", {}).get("pct"))), "RSS", m(g(lambda r: r["cpu"].get("bronzeage-servidor.exe", {}).get("rss_mb"))))
print("bots CPU", m(g(lambda r: r["cpu"].get("bronce-age-bots-brain.exe", {}).get("pct"))), "RSS", m(g(lambda r: r["cpu"].get("bronce-age-bots-brain.exe", {}).get("rss_mb"))))
print("fases ms/s:", ", ".join(f"{k} {v / seg:.1f}" for k, v in fases.most_common()))
print("ordenes por tipo (n, media ms, max ms):")
for k, (n, tot, mx) in sorted(tipos.items(), key=lambda x: -x[1][1])[:15]:
    print(f"  {k}: {n}, {tot / n:.2f}, {mx:.1f}")
tot_o = sum(C(r)["ordenes"] for r in filas)
print(f"rechazos: {sum(rech.values())} de {tot_o} órdenes")
for k, n in rech.most_common(12):
    print(f"  {k}: {n}")
