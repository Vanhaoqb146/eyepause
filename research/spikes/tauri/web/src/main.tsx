import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "./style.css";

type Snapshot = [time: string, status: string, pause: string, fraction: number, completed: number];

function Dashboard() {
  const [[time, status, pause, fraction, completed], setSnapshot] = useState<Snapshot>(
    ["20:00", "Đang làm việc", "Tạm dừng", 1, 0],
  );
  const [error, setError] = useState("");

  function send(action: "ready" | "break" | "pause") {
    invoke("probe_action", { action }).catch(() => setError("Không kết nối được với bộ đếm."));
  }

  useEffect(() => {
    let cancelled = false;
    const subscription = listen<Snapshot>("probe-snapshot", ({ payload }) => setSnapshot(payload));
    subscription.then(() => {
      requestAnimationFrame(() => requestAnimationFrame(() => {
        if (!cancelled) send("ready");
      }));
    }).catch(() => setError("Không nhận được trạng thái bộ đếm."));
    return () => {
      cancelled = true;
      void subscription.then((unlisten) => unlisten(), () => undefined);
    };
  }, []);

  return (
    <main className="grid min-h-screen grid-rows-[60px_1fr_53px]">
      <header className="px-6 pt-4 text-[21px] font-semibold">EyePause</header>
      <section className="grid grid-cols-[240px_1fr] gap-6 px-6 pt-[26px]">
        <div className="timer relative ml-[26px] grid size-[189px] place-items-center">
          <svg viewBox="0 0 189 189" className="absolute inset-0 size-full" aria-hidden="true">
            <circle cx="94.5" cy="94.5" r="90.5" fill="none" stroke="#d1e2d6" strokeWidth="8" />
            <circle cx="94.5" cy="94.5" r="90.5" fill="none" stroke="#21624d" strokeWidth="8"
              pathLength="1" strokeDasharray={`${fraction} 1`} transform="rotate(-90 94.5 94.5)" />
          </svg>
          <span className="text-5xl font-semibold tabular-nums" aria-label={`Còn lại ${time}`}>{time}</span>
        </div>
        <div className="pt-7">
          <p className="text-[15px] font-semibold text-[#21624d]">{status}</p>
          <h1 className="mt-2 text-[25px] font-semibold">Lần nghỉ tiếp theo</h1>
          <div className="mt-[20px] flex gap-[11px]">
            <button className="primary" onClick={() => send("break")}>Nghỉ ngay</button>
            <button onClick={() => send("pause")}>{pause}</button>
          </div>
          {error && <p className="mt-2 text-sm" role="status">{error}</p>}
        </div>
      </section>
      <footer className="bg-[#e0ebe2] px-6 pt-3.5 text-sm">Hôm nay · {completed} lượt nghỉ hoàn thành</footer>
    </main>
  );
}

const root = document.getElementById("root");
if (!root) throw new Error("Root not found");
createRoot(root).render(<Dashboard />);
