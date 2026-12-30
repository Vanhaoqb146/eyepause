"""Measure owned Windows process groups, including terminated-process CPU."""

import ctypes
from ctypes import wintypes
from pathlib import Path
import os
import subprocess
import time

import psutil
import pywintypes
import win32api
import win32con
import win32gui
import win32job
import win32process


class MemoryCounters(ctypes.Structure):
    _fields_ = [
        ("size", wintypes.DWORD), ("faults", wintypes.DWORD),
        *[(key, ctypes.c_size_t) for key in (
            "peak_working", "working", "peak_paged_pool", "paged_pool", "peak_nonpaged_pool",
            "nonpaged_pool", "commit", "peak_commit", "private_commit", "private_working",
        )],
        ("shared_commit", ctypes.c_uint64),
    ]


kernel = ctypes.WinDLL("kernel32", use_last_error=True)
memory_info = kernel.K32GetProcessMemoryInfo
memory_info.argtypes = [wintypes.HANDLE, ctypes.POINTER(MemoryCounters), wintypes.DWORD]
memory_info.restype = wintypes.BOOL


def process_memory(pid: int) -> dict:
    process = psutil.Process(pid)
    started, parent, name = process.create_time(), process.ppid(), process.name()
    handle = win32api.OpenProcess(win32con.PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
    try:
        counters = MemoryCounters()
        counters.size = ctypes.sizeof(counters)
        if not memory_info(int(handle), ctypes.byref(counters), counters.size):
            raise ctypes.WinError(ctypes.get_last_error())
        if not process.is_running():
            raise psutil.NoSuchProcess(pid)
        return {
            "pid": pid, "ppid": parent, "created_unix_s": started, "process": name,
            "private_ws_bytes": counters.private_working, "ws_bytes": counters.working,
            "private_commit_bytes": counters.private_commit, "handles": process.num_handles(),
        }
    finally:
        handle.Close()


class Job:
    def __init__(self, executable: Path, profile: Path):
        self.handle = win32job.CreateJobObject(None, "")
        info_class = win32job.JobObjectExtendedLimitInformation
        limits = win32job.QueryInformationJobObject(self.handle, info_class)
        limits["BasicLimitInformation"]["LimitFlags"] = win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        win32job.SetInformationJobObject(self.handle, info_class, limits)
        args = subprocess.list2cmdline([str(executable), "--bench", str(profile)])
        process, thread, self.pid, _ = win32process.CreateProcess(
            str(executable), args, None, None, False,
            win32con.CREATE_SUSPENDED | win32con.CREATE_NO_WINDOW,
            None, str(executable.parent), win32process.STARTUPINFO(),
        )
        self.process = process
        self.profile = profile
        try:
            win32job.AssignProcessToJobObject(self.handle, process)
            self.launch_time = time.perf_counter()
            win32process.ResumeThread(thread)
        except Exception:
            win32api.TerminateProcess(process, 1)
            process.Close()
            self.handle.Close()
            raise
        finally:
            thread.Close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        try:
            win32job.TerminateJobObject(self.handle, 1)
            deadline = time.perf_counter() + 3
            while self.members() and time.perf_counter() < deadline:
                time.sleep(0.05)
        finally:
            self.handle.Close()
            self.process.Close()

    def exit_code(self) -> int:
        return win32process.GetExitCodeProcess(self.process)

    def members(self) -> set[int]:
        return set(win32job.QueryInformationJobObject(self.handle, win32job.JobObjectBasicProcessIdList))

    def snapshot(self) -> tuple[dict, list[dict]]:
        at = time.perf_counter()
        pids = self.members()
        summary = win32job.QueryInformationJobObject(self.handle, win32job.JobObjectBasicAccountingInformation)
        values, exited = [], []
        for pid in sorted(pids):
            try:
                values.append(process_memory(pid))
            except (OSError, psutil.Error, pywintypes.error):
                if pid in self.members():
                    raise
                exited.append(pid)
        row = {
            "at_s": at,
            "cpu_ticks_100ns": summary["TotalUserTime"] + summary["TotalKernelTime"],
            "total_processes": summary["TotalProcesses"],
            "processes": len(values),
            "missed_exits": len(exited),
            "owned_hwnds": len(windows_for(pids)),
            **{key: sum(value[key] for value in values)
               for key in ("private_ws_bytes", "ws_bytes", "private_commit_bytes", "handles")},
        }
        return row, values

    def check_profile(self) -> dict:
        """Cross-check surviving WebView2 browser and its children against the job."""
        members = self.members()
        expected = self.profile / "webview"
        roots, observed = set(), set()
        for process in psutil.process_iter(["name"]):
            if (process.info["name"] or "").lower() != "msedgewebview2.exe":
                continue
            try:
                args = process.cmdline()
                for arg in args:
                    if not arg.startswith(("--user-data-dir=", "--database=")):
                        continue
                    location = Path(os.path.normpath(arg.split("=", 1)[1].strip('"')))
                    if location.is_relative_to(expected):
                        observed.add(process.pid)
                        if arg.startswith("--user-data-dir=") and not any(a.startswith("--type=") for a in args):
                            roots.add(process.pid)
                            observed.update(child.pid for child in process.children(recursive=True))
            except psutil.NoSuchProcess:
                continue
        return {"job_pids": sorted(members), "profile_pids": sorted(observed),
                "browser_pids": sorted(roots), "outside_job": sorted(observed - members)}


def windows_for(pids: set[int], exact_title: str | None = None, visible=False) -> list[int]:
    matches = []

    def capture(window, _):
        _, pid = win32process.GetWindowThreadProcessId(window)
        if pid not in pids or (visible and not win32gui.IsWindowVisible(window)):
            return
        if exact_title is None or win32gui.GetWindowText(window) == exact_title:
            matches.append(window)

    win32gui.EnumWindows(capture, None)
    return matches
