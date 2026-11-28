#!/usr/bin/env python3
"""Peak RSS (KB) of a short-lived command.

Windows: PSAPI GetProcessMemoryInfo.PeakWorkingSetSize (kernel-recorded peak),
polled until the process exits, plus a final read. Other platforms: psutil rss
poll, else RUSAGE_CHILDREN.
"""
import subprocess
import sys
import threading
import time

cmd = sys.argv[1:]
p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
peak = 0
lock = threading.Lock()


def bump(value):
    global peak
    with lock:
        if value > peak:
            peak = value


def poll_psapi():
    import ctypes
    class PMC(ctypes.Structure):
        _fields_ = [("cb", ctypes.c_size_t),
                    ("PageFaultCount", ctypes.c_uint32),
                    ("PeakWorkingSetSize", ctypes.c_size_t),
                    ("WorkingSetSize", ctypes.c_size_t),
                    ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
                    ("QuotaPagedPoolUsage", ctypes.c_size_t),
                    ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
                    ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                    ("PagefileUsage", ctypes.c_size_t),
                    ("PeakPagefileUsage", ctypes.c_size_t)]
    psapi = ctypes.CDLL("psapi.dll")
    psapi.GetProcessMemoryInfo.argtypes = [ctypes.c_void_p, ctypes.POINTER(PMC), ctypes.c_size_t]
    psapi.GetProcessMemoryInfo.restype = ctypes.c_int
    handle = getattr(p, "_handle", None) or getattr(p, "handle", None)
    pmc = PMC()
    pmc.cb = ctypes.sizeof(PMC)

    def read_peak():
        try:
            if psapi.GetProcessMemoryInfo(handle, ctypes.byref(pmc), pmc.cb):
                bump(max(pmc.PeakWorkingSetSize, pmc.WorkingSetSize))
                return True
        except Exception:
            return False
        return False

    while p.poll() is None:
        if not read_peak():
            break
        time.sleep(0.0005)
    # one last read before the handle is reaped
    read_peak()


def poll_psutil():
    try:
        import psutil
        proc = psutil.Process(p.pid)
    except Exception:
        return
    while True:
        try:
            rss = proc.memory_info().rss
        except Exception:
            return
        bump(rss)
        if not proc.is_running():
            return
        time.sleep(0.0005)


def poll_posix():
    import resource
    while p.poll() is None:
        ru = resource.getrusage(resource.RUSAGE_CHILDREN)
        bump(ru.ru_maxrss * (1024 if sys.platform == "darwin" else 1))
        time.sleep(0.0005)


if sys.platform == "win32":
    target = poll_psapi
else:
    target = poll_posix

t = threading.Thread(target=target)
t.start()
t.join(timeout=60)
p.wait()
print(peak // 1024)
