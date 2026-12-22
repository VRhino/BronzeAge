import json, sys, time, http.client, threading
from concurrent.futures import ThreadPoolExecutor

host, puerto, tanda, n = sys.argv[1], int(sys.argv[2]), sys.argv[3], int(sys.argv[4])
codigo = sys.argv[5] if len(sys.argv) > 5 else "bots-f7-carga"
t0 = time.perf_counter()


def post(ruta, cuerpo):
    c = http.client.HTTPConnection(host, puerto, timeout=120)
    t = time.perf_counter()
    try:
        c.request("POST", ruta, json.dumps(cuerpo), {"Content-Type": "application/json"})
        r = c.getresponse()
        r.read()
        return r.status, None, time.perf_counter() - t
    except Exception as e:
        return None, f"{type(e).__name__}: {e}", time.perf_counter() - t
    finally:
        c.close()


def uno(i):
    nick = f"rf{tanda}-{i}"
    out = []
    for ruta, cuerpo in (("/v1/registro", {"nick": nick, "clave": "rafaga-prueba-" + nick, "codigo": codigo}),
                         ("/v1/sesiones", {"nick": nick, "clave": "rafaga-prueba-" + nick})):
        inicio = time.perf_counter() - t0
        s, err, dur = post(ruta, cuerpo)
        out.append({"i": i, "ruta": ruta, "estado": s, "error": err, "inicio_s": round(inicio, 3), "dur_s": round(dur, 3)})
        if err or s not in (200, 201):
            break
    return out


with ThreadPoolExecutor(64) as ex:
    res = [x for r in ex.map(uno, range(n)) for x in r]
malos = [r for r in res if r["error"] or r["estado"] not in (200, 201)]
durs = sorted(r["dur_s"] for r in res)
print(json.dumps({"tanda": tanda, "peticiones": len(res), "malas": len(malos), "total_s": round(time.perf_counter() - t0, 1),
                  "dur_p50": durs[len(durs) // 2], "dur_p95": durs[int(len(durs) * 0.95)], "dur_max": durs[-1]}, ensure_ascii=False))
for m in malos:
    print(json.dumps(m, ensure_ascii=False))
