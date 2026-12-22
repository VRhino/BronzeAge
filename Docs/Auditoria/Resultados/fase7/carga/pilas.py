import ctypes as C, ctypes.wintypes as W, sys, time, collections, psutil

k32 = C.WinDLL("kernel32", use_last_error=True)
dbg = C.WinDLL("dbghelp", use_last_error=True)
pid, segundos, filtro = int(sys.argv[1]), float(sys.argv[2]), sys.argv[3] if len(sys.argv) > 3 else ""
CADA = 0.02

class ADDRESS64(C.Structure):
    _fields_ = [("Offset", C.c_uint64), ("Segment", W.WORD), ("Mode", C.c_uint32)]

class KDHELP64(C.Structure):
    _fields_ = [("a", C.c_uint64 * 8), ("b", C.c_uint32 * 2), ("c", C.c_uint64 * 5)]

class STACKFRAME64(C.Structure):
    _fields_ = [("AddrPC", ADDRESS64), ("AddrReturn", ADDRESS64), ("AddrFrame", ADDRESS64), ("AddrStack", ADDRESS64),
                ("AddrBStore", ADDRESS64), ("FuncTableEntry", C.c_void_p), ("Params", C.c_uint64 * 4), ("Far", W.BOOL),
                ("Virtual", W.BOOL), ("Reserved", C.c_uint64 * 3), ("KdHelp", KDHELP64)]

class SYMBOL_INFO(C.Structure):
    _fields_ = [("SizeOfStruct", C.c_ulong), ("TypeIndex", C.c_ulong), ("Reserved", C.c_uint64 * 2), ("Index", C.c_ulong),
                ("Size", C.c_ulong), ("ModBase", C.c_uint64), ("Flags", C.c_ulong), ("Value", C.c_uint64), ("Address", C.c_uint64),
                ("Register", C.c_ulong), ("Scope", C.c_ulong), ("Tag", C.c_ulong), ("NameLen", C.c_ulong), ("MaxNameLen", C.c_ulong),
                ("Name", C.c_char * 1024)]

k32.OpenProcess.restype = W.HANDLE
k32.OpenThread.restype = W.HANDLE
k32.GetCurrentProcess.restype = W.HANDLE
k32.GetThreadDescription.argtypes = [W.HANDLE, C.POINTER(C.c_wchar_p)]
dbg.SymFunctionTableAccess64.restype = C.c_void_p
dbg.SymFunctionTableAccess64.argtypes = [W.HANDLE, C.c_uint64]
dbg.SymGetModuleBase64.restype = C.c_uint64
dbg.SymGetModuleBase64.argtypes = [W.HANDLE, C.c_uint64]
FTA = C.WINFUNCTYPE(C.c_void_p, W.HANDLE, C.c_uint64)(lambda h, a: dbg.SymFunctionTableAccess64(h, a))
GMB = C.WINFUNCTYPE(C.c_uint64, W.HANDLE, C.c_uint64)(lambda h, a: dbg.SymGetModuleBase64(h, a))
dbg.StackWalk64.argtypes = [W.DWORD, W.HANDLE, W.HANDLE, C.POINTER(STACKFRAME64), C.c_void_p, C.c_void_p, C.c_void_p, C.c_void_p, C.c_void_p]
dbg.SymFromAddr.argtypes = [W.HANDLE, C.c_uint64, C.POINTER(C.c_uint64), C.POINTER(SYMBOL_INFO)]

hp = k32.OpenProcess(0x1F0FFF, False, pid)
dbg.SymSetOptions(0x2 | 0x4 | 0x10)
assert dbg.SymInitialize(hp, sys.argv[4].encode() if len(sys.argv) > 4 else None, True), C.get_last_error()

hilos = {}
for t in psutil.Process(pid).threads():
    h = k32.OpenThread(0x1F03FF, False, t.id)
    p = C.c_wchar_p()
    nombre = p.value if k32.GetThreadDescription(h, C.byref(p)) >= 0 and p.value else ""
    if filtro in nombre:
        hilos[t.id] = (h, nombre or f"tid{t.id}")

ctx_buf = C.create_string_buffer(1232 + 16)
ctx_addr = (C.addressof(ctx_buf) + 15) & ~15
def contexto(h):
    C.c_uint32.from_address(ctx_addr + 0x30).value = 0x10000B
    if not k32.GetThreadContext(W.HANDLE(h), C.c_void_p(ctx_addr)):
        return None
    return ctx_addr

def pila(h):
    if k32.SuspendThread(W.HANDLE(h)) == 0xFFFFFFFF:
        return []
    try:
        c = contexto(h)
        if not c:
            return []
        f = STACKFRAME64()
        f.AddrPC.Offset, f.AddrPC.Mode = C.c_uint64.from_address(c + 0xF8).value, 3
        f.AddrStack.Offset, f.AddrStack.Mode = C.c_uint64.from_address(c + 0x98).value, 3
        f.AddrFrame.Offset, f.AddrFrame.Mode = C.c_uint64.from_address(c + 0xA0).value, 3
        out = []
        while len(out) < 64 and dbg.StackWalk64(0x8664, hp, W.HANDLE(h), C.byref(f), C.c_void_p(c), None, FTA, GMB, None):
            if not f.AddrPC.Offset:
                break
            out.append(f.AddrPC.Offset)
        return out
    finally:
        k32.ResumeThread(W.HANDLE(h))

cache = {}
def nombre(a):
    if a not in cache:
        s = SYMBOL_INFO(); s.SizeOfStruct = 88; s.MaxNameLen = 1024
        d = C.c_uint64()
        cache[a] = s.Name.decode(errors="replace") if dbg.SymFromAddr(hp, a, C.byref(d), C.byref(s)) else hex(a)
    return cache[a]

ESPERA = ("NtWaitFor", "NtRemoveIoCompletion", "ZwRemoveIoCompletion", "NtReadFile", "ZwWaitFor", "ZwWaitFor", "NtDelayExecution", "WaitOnAddress", "SleepConditionVariable", "NtWaitForAlertByThreadId")
por_hilo = collections.defaultdict(lambda: [0, 0, collections.Counter(), collections.Counter()])
fin = time.time() + segundos
while time.time() < fin:
    for tid, (h, nom) in hilos.items():
        p = [nombre(a) for a in pila(h)]
        if not p:
            continue
        r = por_hilo[(nom, tid)]
        r[0] += 1
        if any(w in p[0] for w in ESPERA):
            continue
        r[1] += 1
        r[2][p[0]] += 1
        for fn in set(p):
            r[3][fn] += 1
    time.sleep(CADA)

for (nom, tid), (n, corr, propia, incl) in sorted(por_hilo.items(), key=lambda x: -x[1][1]):
    if corr == 0:
        continue
    print(f"== {nom} (tid {tid}): {n} muestras, {corr} corriendo")
    print("-- propia (arriba de la pila):")
    for fn, c in propia.most_common(15):
        print(f"  {c:4d} {100 * c / corr:4.0f}%  {fn[:200]}")
    print("-- inclusiva:")
    for fn, c in incl.most_common(25):
        print(f"  {c:4d} {100 * c / corr:4.0f}%  {fn[:200]}")
