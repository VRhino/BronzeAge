import subprocess, sys, os, time, pathlib
# uso: servir.py <exe> <carpeta> ; parar escribiendo el fichero <carpeta>/PARAR
exe, carpeta = sys.argv[1], pathlib.Path(sys.argv[2])
env = dict(os.environ, BRONZEAGE_DIRECCION=sys.argv[3] if len(sys.argv) > 3 else "127.0.0.1:4730", BRONZEAGE_DATOS="datos",
           BRONZEAGE_REPARTIDORES="4", CODIGO_REGISTRO_BOTS="bots-f7-carga")
env["BRONZEAGE_MUNDO"] = sys.argv[4]
log = open(carpeta / "servidor.log", "ab")
t0 = time.perf_counter()
p = subprocess.Popen([exe], cwd=carpeta, env=env, stdin=subprocess.PIPE, stdout=log, stderr=subprocess.STDOUT)
(carpeta / "servidor.pid").write_text(str(p.pid))
while p.poll() is None:
    if (carpeta / "PARAR").exists():
        (carpeta / "PARAR").unlink()
        t = time.perf_counter()
        p.stdin.write(b"parar\n"); p.stdin.flush()
        p.wait()
        log.write(f"\n[servir] apagado en {time.perf_counter() - t:.2f} s\n".encode()); log.flush()
        break
    time.sleep(0.2)
