"""Run identical desktop lifecycle and resource probes without clicking the user's apps."""

import argparse
import csv
from datetime import datetime, timezone
from hashlib import file_digest
from importlib.metadata import version
import json
import math
import os
from pathlib import Path
import platform
import subprocess
import tempfile
import time
import winreg
from statistics import median

import psutil
import win32api
import win32con
import win32gui
import win32process

from metrics import Job, windows_for

ROOT = Path(__file__).resolve().parent
VARIANTS = {"win32": "Win32", "slint": "Slint", "tauri": "Tauri"}
TIMEMARKS = (5, 15, 30, 60)
HOST_COMMAND = win32con.WM_APP + 40
OPEN, BREAK, START, QUIT = (1, 4, 5, 7)


def wait_for(check, description, job, timeout=25):
    deadline = time.perf_counter() + timeout
    while time.perf_counter() < deadline:
        error = job.profile / "error.txt"
        if error.is_file():
            raise RuntimeError(error.read_text(encoding="utf-8"))
        if job.exit_code() != 259:
            raise RuntimeError(f"App exited while waiting for {description}: {job.exit_code()}")
        if result := check():
            return result
        time.sleep(0.05)
    raise TimeoutError(f"Missing {description}")


def events(profile):
    stream = profile / "events.csv"
    if not stream.is_file():
        return []
    with stream.open(encoding="utf-8", newline="") as file:
        return [(float(at), event, value) for at, event, value in csv.reader(file) if at and value]


def event_after(job, event, after):
    return wait_for(lambda: next(((at, data) for at, name, data in events(job.profile)
                                  if name == event and at >= after), None), event, job)


def write_csv(path, rows):
    with path.open("w", newline="", encoding="utf-8") as file:
        writer = csv.DictWriter(file, fieldnames=rows[0].keys())
        writer.writeheader()
        writer.writerows(rows)


def capture(job, phase, seconds, interval, rows, processes, closed=None):
    start = time.perf_counter()
    for index in range(math.floor(seconds / interval) + 1):
        deadline = start + index * interval
        time.sleep(max(0, deadline - time.perf_counter()))
        code = job.exit_code()
        if code != 259:
            raise RuntimeError(f"Unexpected exit during {phase}: {code}")
        sample, parts = job.snapshot()
        row_id = len(rows)
        stamp = sample["at_s"]
        rows.append({
            "sample": row_id, "phase": phase,
            "seconds_in_phase": stamp - start,
            "seconds_after_close": stamp - closed if closed is not None else "",
            **sample,
        })
        processes.extend({"sample": row_id, **part} for part in parts)


def summary_for(rows, cpus):
    result = {}
    for phase in ("before", "open", "after", "after_steady"):
        phase_rows = [row for row in rows if row["phase"] == ("after" if phase == "after_steady" else phase)]
        if phase == "after_steady":
            phase_rows = [row for row in phase_rows if row["seconds_after_close"] >= 60]
        valid = [row for row in phase_rows if not row["missed_exits"]]
        if not valid:
            continue
        first, last = phase_rows[0], phase_rows[-1]
        elapsed = last["at_s"] - first["at_s"]
        memory = sorted(row["private_ws_bytes"] for row in valid)
        result[phase] = {
            "samples": len(valid), "transient_misses": len(phase_rows) - len(valid),
            "seconds": elapsed,
            "cpu_percent_host": ((last["cpu_ticks_100ns"] - first["cpu_ticks_100ns"]) * 1e-5
                                 / (elapsed * cpus)) if elapsed else None,
            "private_ws_p50_bytes": median(memory),
            "private_ws_p95_bytes": memory[math.ceil(len(memory) * 0.95) - 1],
            "private_ws_peak_bytes": memory[-1],
            "ws_peak_bytes": max(row["ws_bytes"] for row in valid),
            "private_commit_peak_bytes": max(row["private_commit_bytes"] for row in valid),
            "process_range": [min(row["processes"] for row in valid), max(row["processes"] for row in valid)],
        }
    return result


def smoke(job, host, dashboard_title, executable):
    note = {}
    requested_open = time.perf_counter()
    candidate = subprocess.Popen([str(executable)], creationflags=win32con.CREATE_NO_WINDOW)
    try:
        ready, _ = event_after(job, "ui_ready", requested_open)
        note["duplicate_exit"] = candidate.wait(timeout=12)
        windows = windows_for({job.pid}, dashboard_title, visible=True)
        if note["duplicate_exit"] != 0 or len(windows) != 1:
            raise RuntimeError("Second instance did not reopen the first dashboard")
        win32gui.PostMessage(windows[0], win32con.WM_CLOSE, 0, 0)
        event_after(job, "ui_closed", ready)
    finally:
        if candidate.poll() is None:
            candidate.terminate()
            candidate.wait(timeout=5)
    before = time.perf_counter()
    foreground = win32gui.GetForegroundWindow()
    win32gui.PostMessage(host, HOST_COMMAND, BREAK, 0)
    shown, unchanged = event_after(job, "reminder_shown", before)
    note["reminder_unchanged_foreground"] = (
        unchanged == "1" and foreground != 0 and foreground == win32gui.GetForegroundWindow()
    )
    note["reminder_start_requested_s"] = time.perf_counter()
    win32gui.PostMessage(host, HOST_COMMAND, START, 0)
    closed, count = event_after(job, "reminder_closed", shown)
    note["rest_elapsed_s"] = closed - note.pop("reminder_start_requested_s")
    note["completed"] = int(count)
    if note["completed"] != 1:
        raise RuntimeError("Rest did not complete")
    return note


def run_probe(variant, trial, args):
    destination = args.output / f"{trial:02}-{variant}"
    destination.mkdir()
    executable = ROOT / "target" / "release" / f"eyepause-{variant}-probe.exe"
    title = f"EyePause · {VARIANTS[variant]}"
    records, processes = [], []
    with tempfile.TemporaryDirectory(prefix=f"eyepause-{variant}-", ignore_cleanup_errors=True) as profile_dir:
        profile = Path(profile_dir).resolve()
        with Job(executable, profile) as job:
            try:
                tray_at, wts = event_after(job, "tray_ready", job.launch_time)
                host = wait_for(lambda: win32gui.FindWindow("EyePauseProbeHost", f"EyePause.Probe.{variant}"), "tray HWND", job)
                if win32process.GetWindowThreadProcessId(host)[1] != job.pid:
                    raise RuntimeError("Tray belongs to a different instance")
                print(f"{trial:02} {variant}: tray ready, sampling", flush=True)
                capture(job, "before", args.before, args.interval, records, processes)
                if any(name in {"ui_ready", "ui_closed", "reminder_shown"} for _, name, _ in events(profile)):
                    raise RuntimeError("A dashboard or reminder appeared during the tray-only baseline")
                links = {"before": job.check_profile()} if variant == "tauri" else {}
                open_request = time.perf_counter()
                win32gui.PostMessage(host, HOST_COMMAND, OPEN, 0)
                ready_at, _ = event_after(job, "ui_ready", open_request)
                visible = wait_for(lambda: windows_for({job.pid}, title, visible=True), "visible dashboard", job)
                if len(visible) != 1:
                    raise RuntimeError("Unexpected number of dashboards")
                capture(job, "open", args.open, args.interval, records, processes)
                if variant == "tauri":
                    links["open"] = job.check_profile()
                    if not links["open"]["browser_pids"]:
                        raise RuntimeError("No WebView2 process with the sample's profile was observed")
                requested_close = time.perf_counter()
                win32gui.PostMessage(visible[0], win32con.WM_CLOSE, 0, 0)
                closed_at, _ = event_after(job, "ui_closed", requested_close)
                leftovers = windows_for({job.pid}, title)
                if leftovers:
                    raise RuntimeError("The dashboard HWND remains after the close event")
                capture(job, "after", args.after, args.interval, records, processes, closed_at)
                if variant == "tauri":
                    links["after"] = job.check_profile()
                    if any(phase["outside_job"] for phase in links.values()):
                        raise RuntimeError("Profile descendants exist outside job accounting")
                functional = (smoke(job, host, title, executable)
                              if args.smoke and trial == 1 else {})
                win32gui.PostMessage(host, HOST_COMMAND, QUIT, 0)
                deadline = time.perf_counter() + 15
                while job.exit_code() == 259 and time.perf_counter() < deadline:
                    time.sleep(0.05)
                if job.exit_code() != 0:
                    raise RuntimeError(f"Tray quit failed with code {job.exit_code()}")
                deadline = time.perf_counter() + 10
                while job.members() and time.perf_counter() < deadline:
                    time.sleep(0.05)
                if job.members():
                    raise RuntimeError("Owned processes still alive 10 seconds after exit")
                checkpoints = {}
                after = [row for row in records if row["phase"] == "after" and not row["missed_exits"]]
                for mark in TIMEMARKS:
                    sample = min(after, key=lambda row: abs(row["seconds_after_close"] - mark))
                    if abs(sample["seconds_after_close"] - mark) <= args.interval:
                        checkpoints[str(mark)] = sample
                last = records[-1]["seconds_after_close"]
                report = {
                    "variant": variant, "trial": trial, "exe_bytes": executable.stat().st_size,
                    "root_pid": job.pid, "tray_ready_s": tray_at - job.launch_time,
                    "from_tray_open_s": ready_at - open_request, "wts_register_ok": wts == "1",
                    "real_close_s": closed_at - requested_close, "checked_until_s": last,
                    "profile_crosscheck": links, "functional": functional,
                    "statistics": summary_for(records, os.cpu_count()), "after_checkpoints": checkpoints,
                }
                (destination / "summary.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
                print(f"{trial:02} {variant}: complete", flush=True)
                return report
            finally:
                if records:
                    write_csv(destination / "samples.csv", records)
                if processes:
                    write_csv(destination / "processes.csv", processes)
                for name in ("events.csv", "error.txt"):
                    path = profile / name
                    if path.is_file():
                        (destination / name).write_bytes(path.read_bytes())


def metadata(args):
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0") as key:
        cpu = winreg.QueryValueEx(key, "ProcessorNameString")[0]
    runtime = Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)"))
    versions = sorted(f.name for f in (runtime / "Microsoft/EdgeWebView/Application").glob("[0-9]*"))
    power = psutil.sensors_battery()
    display = win32api.EnumDisplaySettings(None, win32con.ENUM_CURRENT_SETTINGS)
    binaries = {}
    for variant in args.variants:
        file = ROOT / "target" / "release" / f"eyepause-{variant}-probe.exe"
        with file.open("rb") as stream:
            binaries[variant] = {"bytes": file.stat().st_size, "sha256": file_digest(stream, "sha256").hexdigest()}
    return {
        "started_utc": datetime.now(timezone.utc).isoformat(),
        "machine": {"os": platform.version(), "cpu": cpu, "logical_cpus": os.cpu_count(),
                    "total_ram_bytes": psutil.virtual_memory().total, "webview2_versions": versions,
                    "on_ac": power.power_plugged if power else None,
                    "display": [display.PelsWidth, display.PelsHeight, display.DisplayFrequency]},
        "dependencies": {name: version(name) for name in ("pywin32", "psutil")},
        "binaries": binaries,
        "interval_s": args.interval, "before_s": args.before, "open_s": args.open, "after_s": args.after,
        "trials": args.trials, "variants": args.variants,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--variants", nargs="+", choices=VARIANTS, default=list(VARIANTS))
    parser.add_argument("--trials", type=int, default=3)
    parser.add_argument("--before", type=float, default=15)
    parser.add_argument("--open", type=float, default=25)
    parser.add_argument("--after", type=float, default=76)
    parser.add_argument("--interval", type=float, default=1)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    if args.trials < 1 or min(args.before, args.open, args.after) < args.interval or args.interval < 0.1:
        parser.error("Require positive trials and at least one sample interval per phase")
    args.output.mkdir(parents=True)
    (args.output / "metadata.json").write_text(json.dumps(metadata(args), indent=2), encoding="utf-8")
    for trial in range(1, args.trials + 1):
        offset = (trial - 1) % len(args.variants)
        order = args.variants[offset:] + args.variants[:offset]
        for variant in order:
            run_probe(variant, trial, args)


if __name__ == "__main__":
    main()
