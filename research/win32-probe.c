#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#include <psapi.h>
#include <stdint.h>
#include <stdio.h>
#include <wtsapi32.h>

static unsigned samples;
static unsigned input_reads;
static unsigned memory_reads;
static unsigned session_events;
static unsigned power_events;
static unsigned long long working_set_sum;
static size_t working_set_peak;

static LRESULT CALLBACK dispatch(HWND window, UINT message, WPARAM wparam, LPARAM lparam) {
    if (message == WM_WTSSESSION_CHANGE) {
        ++session_events;
        return 0;
    }
    if (message == WM_POWERBROADCAST) {
        ++power_events;
        return TRUE;
    }
    if (message != WM_TIMER || wparam != 1) {
        return DefWindowProcW(window, message, wparam, lparam);
    }

    LASTINPUTINFO input = {.cbSize = sizeof(input)};
    if (GetLastInputInfo(&input)) {
        ++input_reads;
    }
    PROCESS_MEMORY_COUNTERS_EX memory = {.cb = sizeof(memory)};
    if (GetProcessMemoryInfo(GetCurrentProcess(), (PROCESS_MEMORY_COUNTERS *)&memory, sizeof(memory))) {
        ++memory_reads;
        working_set_sum += memory.WorkingSetSize;
        if (working_set_peak < memory.WorkingSetSize) {
            working_set_peak = memory.WorkingSetSize;
        }
    }
    if (++samples == 30) {
        PostQuitMessage(0);
    }
    return 0;
}

static unsigned long long ticks(FILETIME value) {
    return ((unsigned long long)value.dwHighDateTime << 32) | value.dwLowDateTime;
}

static unsigned long long cpu_ticks(void) {
    FILETIME creation, exit, kernel, user;
    if (!GetProcessTimes(GetCurrentProcess(), &creation, &exit, &kernel, &user)) {
        return UINT64_MAX;
    }
    return ticks(kernel) + ticks(user);
}

int main(void) {
    const wchar_t class_name[] = L"EyePauseFoundationProbe";
    HINSTANCE instance = GetModuleHandleW(NULL);
    WNDCLASSW window_class = {.lpfnWndProc = dispatch, .hInstance = instance, .lpszClassName = class_name};
    if (!RegisterClassW(&window_class)) {
        fprintf(stderr, "RegisterClassW failed: %lu\n", GetLastError());
        return 1;
    }
    HWND window = CreateWindowExW(0, class_name, L"", WS_OVERLAPPED, 0, 0, 1, 1,
                                  NULL, NULL, instance, NULL);
    if (!window) {
        fprintf(stderr, "CreateWindowExW failed: %lu\n", GetLastError());
        return 1;
    }

    BOOL registered = WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION);
    DWORD registration_error = registered ? 0 : GetLastError();
    ULONGLONG awake_start = 0, awake_end = 0;
    unsigned long long cpu_start = cpu_ticks();
    BOOL started = QueryUnbiasedInterruptTime(&awake_start) && SetTimer(window, 1, 2000, NULL);
    int message_status = -1;
    if (started) {
        MSG message;
        while ((message_status = GetMessageW(&message, NULL, 0, 0)) > 0) {
            DispatchMessageW(&message);
        }
        KillTimer(window, 1);
    }
    unsigned long long cpu_end = cpu_ticks();
    BOOL clock_ok = QueryUnbiasedInterruptTime(&awake_end) && awake_end > awake_start;
    BOOL unregistered = registered && WTSUnRegisterSessionNotification(window);
    DestroyWindow(window);

    if (!started || !clock_ok || cpu_start == UINT64_MAX || cpu_end < cpu_start ||
        message_status != 0 || samples != 30 || memory_reads == 0) {
        fputs("Probe did not obtain a complete measurement.\n", stderr);
        return 1;
    }
    SYSTEM_INFO system_info;
    GetSystemInfo(&system_info);
    double awake_seconds = (awake_end - awake_start) / 10000000.0;
    double cpu_seconds = (cpu_end - cpu_start) / 10000000.0;
    printf("{\"awake_s\":%.3f,\"cpu_s\":%.6f,\"logical_cpus\":%lu,\"input_reads\":%u,"
           "\"samples\":%u,\"memory_reads\":%u,\"mean_working_set_bytes\":%llu,"
           "\"peak_working_set_bytes\":%llu,\"wts_registered\":%s,\"wts_error\":%lu,"
           "\"wts_unregistered\":%s,\"session_events\":%u,\"power_events\":%u}\n",
           awake_seconds, cpu_seconds, system_info.dwNumberOfProcessors, input_reads,
           samples, memory_reads, working_set_sum / memory_reads, (unsigned long long)working_set_peak,
           registered ? "true" : "false", registration_error, unregistered ? "true" : "false",
           session_events, power_events);
    return !(registered && unregistered && input_reads == samples && memory_reads == samples);
}
