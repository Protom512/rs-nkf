#!/usr/bin/env python3
"""Peak RSS (KB) of a short-lived command.

Windows: the child is created SUSPENDED so the PSAPI poller is running before the
program starts (a 10 ms run otherwise finishes before a thread can be spawned),
then resumed and sampled until it exits. GetProcessMemoryInfo.PeakWorkingSetSize
decays after exit, so samples must be taken while the process is alive.
Other platforms: psutil rss poll, else RUSAGE_CHILDREN.
"""
import subprocess
import sys
import threading
import time

cmd = sys.argv[1:]
peak = 0
lock = threading.Lock()


def bump(value):
    global peak
    with lock:
        if value > peak:
            peak = value


def poll_psapi(handle, stop):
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

    while not stop.is_set() and read_peak():
        time.sleep(0.0002)


def poll_psutil(pid):
    try:
        import psutil
        proc = psutil.Process(pid)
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


def poll_posix(pid):
    import os
    import resource
    while True:
        ru = resource.getrusage(resource.RUSAGE_CHILDREN)
        bump(ru.ru_maxrss * (1024 if sys.platform == "darwin" else 1))
        try:
            done, _ = os.waitpid(pid, os.WNOHANG)
            if done:
                return
        except ChildProcessError:
            return
        time.sleep(0.0005)


if sys.platform == "win32":
    import ctypes
    from ctypes import wintypes

    k32 = ctypes.windll.kernel32

    class STARTUPINFOW(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("lpReserved", wintypes.LPWSTR),
                    ("lpDesktop", wintypes.LPWSTR), ("lpTitle", wintypes.LPWSTR),
                    ("dwX", wintypes.DWORD), ("dwY", wintypes.DWORD),
                    ("dwXSize", wintypes.DWORD), ("dwYSize", wintypes.DWORD),
                    ("dwXCountChars", wintypes.DWORD), ("dwYCountChars", wintypes.DWORD),
                    ("dwFillAttribute", wintypes.DWORD), ("dwFlags", wintypes.DWORD),
                    ("wShowWindow", wintypes.WORD), ("cbReserved2", wintypes.WORD),
                    ("lpReserved2", ctypes.POINTER(ctypes.c_byte)),
                    ("hStdInput", wintypes.HANDLE), ("hStdOutput", wintypes.HANDLE),
                    ("hStdError", wintypes.HANDLE)]

    class PROCESS_INFORMATION(ctypes.Structure):
        _fields_ = [("hProcess", wintypes.HANDLE), ("hThread", wintypes.HANDLE),
                    ("dwProcessId", wintypes.DWORD), ("dwThreadId", wintypes.DWORD)]

    nul = k32.CreateFileW("NUL", 0x40000000 | 0x80000000, 0, None, 3, 0, None)
    si = STARTUPINFOW()
    si.cb = ctypes.sizeof(STARTUPINFOW)
    si.dwFlags = 0x00000101  # STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW
    si.wShowWindow = 0
    si.hStdInput = nul
    si.hStdOutput = nul
    si.hStdError = nul
    pi = PROCESS_INFORMATION()
    # argv[0] may be relative; CreateProcessW resolves it against the cwd.
    cmdline = " ".join(f'"{c}"' if " " in c else c for c in cmd)
    ok = k32.CreateProcessW(None, cmdline, None, None, True, 0x4, None, None,
                            ctypes.byref(si), ctypes.byref(pi))
    if not ok:
        print(0)
        sys.exit(1)

    stop = threading.Event()
    t = threading.Thread(target=poll_psapi, args=(pi.hProcess, stop))
    t.start()
    k32.ResumeThread(pi.hThread)
    k32.WaitForSingleObject(pi.hProcess, 120000)
    time.sleep(0.002)  # let the poller take its last in-life samples
    stop.set()
    t.join(timeout=5)
    k32.CloseHandle(pi.hThread)
    k32.CloseHandle(pi.hProcess)
    k32.CloseHandle(nul)
else:
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    t = threading.Thread(target=poll_posix, args=(p.pid,))
    t.start()
    p.wait()
    t.join(timeout=60)

print(peak // 1024)
