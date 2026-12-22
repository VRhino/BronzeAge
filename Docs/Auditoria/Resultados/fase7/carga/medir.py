import json, sys, time, urllib.request, psutil

BASE = "http://127.0.0.1:4730"
TOKEN = open(sys.argv[1]).read().strip()


def pedir(metodo, ruta, cuerpo=None, timeout=600):
    datos = json.dumps(cuerpo).encode() if cuerpo is not None else None
    r = urllib.request.Request(BASE + ruta, data=datos, method=metodo,
                               headers={"Authorization": "Bearer " + TOKEN, "Content-Type": "application/json"})
    t = time.perf_counter()
    with urllib.request.urlopen(r, timeout=timeout) as resp:
        return resp.status, json.loads(resp.read() or b"null"), (time.perf_counter() - t) * 1000


def procesos():
    out = {}
    for p in psutil.process_iter(["name", "pid"]):
        n = p.info["name"] or ""
        if n.startswith("bronzeage-servidor") or n.startswith("bronce-age-bots-brain"):
            out[p.info["pid"]] = p
    return out


def vigilar(salida, segundos):
    ps = procesos()
    for p in ps.values():
        p.cpu_percent(None)
    fin, visto = time.time() + segundos, None
    with open(salida, "a", encoding="utf-8") as f:
        while time.time() < fin:
            time.sleep(10)
            _, c, _ = pedir("GET", "/v1/admin/carga")
            u = c.get("ultima")
            cpu = {}
            for pid, p in ps.items():
                a = cpu.setdefault(p.info["name"], {"pids": [], "pct": 0.0, "rss_mb": 0})
                a["pids"].append(pid)
                try:
                    a["pct"] += p.cpu_percent(None); a["rss_mb"] += round(p.memory_info().rss / 2**20)
                except psutil.NoSuchProcess:
                    a["muertos"] = a.get("muertos", 0) + 1
            if u and u.get("hasta_ms") != visto:
                visto = u["hasta_ms"]
                f.write(json.dumps({"t": time.time(), "cpu": cpu, "carga": u}, ensure_ascii=False) + "\n")
                f.flush()
                print(time.strftime("%H:%M:%S"), u.get("sesiones"), u.get("ordenes_por_s"), u.get("orden_ms", {}).get("p95"), cpu, flush=True)


if __name__ == "__main__":
    que = sys.argv[2]
    if que == "detalle":
        print(pedir("POST", "/v1/admin/carga", {"activo": True, "detalle": True}))
    elif que == "vigilar":
        vigilar(sys.argv[3], float(sys.argv[4]))
    elif que == "admin":
        for ruta, metodo in (("/v1/admin/partida", "GET"), ("/v1/admin/respaldos", "POST")):
            for i in range(3):
                s, v, ms = pedir(metodo, ruta, {} if metodo == "POST" else None)
                print(json.dumps({"t": time.time(), "ruta": ruta, "metodo": metodo, "estado": s, "ms": round(ms, 1),
                                  "resp": {k: v.get(k) for k in ("version", "instante", "cuentas", "bots", "id")} if isinstance(v, dict) else v}), flush=True)
                time.sleep(25)
    elif que == "partida":
        print(json.dumps(pedir("GET", "/v1/admin/partida")[1], ensure_ascii=False))
