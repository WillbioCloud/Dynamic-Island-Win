import { useEffect, useState } from "react";
import { Pause, Play, RotateCcw } from "lucide-react";

interface TimerWidgetProps {
  isDark: boolean;
}

const PRESETS = [
  { label: "1m", seconds: 60 },
  { label: "5m", seconds: 300 },
  { label: "15m", seconds: 900 },
  { label: "25m", seconds: 1500 },
];

export function TimerWidget({ isDark }: TimerWidgetProps) {
  const [seconds, setSeconds] = useState(300);
  const [running, setRunning] = useState(false);

  // Só ativa o intervalo quando o usuário realmente inicia o timer
  useEffect(() => {
    if (!running) return;
    const id = window.setInterval(() => {
      setSeconds((prev) => {
        if (prev <= 1) {
          setRunning(false);
          return 0;
        }
        return prev - 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [running]);

  const mins = String(Math.floor(seconds / 60)).padStart(2, "0");
  const secs = String(seconds % 60).padStart(2, "0");

  const chipClass = isDark
    ? "bg-neutral-900 hover:bg-neutral-800 text-neutral-300"
    : "bg-neutral-100 hover:bg-neutral-200 text-neutral-700";

  return (
    <div className="flex items-center justify-between h-full">
      <div>
        <div className="text-3xl font-mono font-semibold tracking-tight tabular-nums">
          {mins}:{secs}
        </div>
        <div className="flex gap-1.5 mt-2">
          {PRESETS.map((p) => (
            <button
              key={p.label}
              onClick={() => {
                setRunning(false);
                setSeconds(p.seconds);
              }}
              className={`px-2 py-0.5 rounded-md text-[11px] font-medium transition-colors ${chipClass}`}
            >
              {p.label}
            </button>
          ))}
        </div>
      </div>

      <div className="flex items-center gap-2">
        <button
          onClick={() => {
            setRunning(false);
            setSeconds(300);
          }}
          className={`p-2 rounded-full transition-colors ${chipClass}`}
          aria-label="Resetar"
        >
          <RotateCcw className="w-4 h-4" />
        </button>
        <button
          onClick={() => setRunning((r) => !r)}
          className={`p-2.5 rounded-full transition-colors ${
            isDark
              ? "bg-white text-black hover:bg-neutral-200"
              : "bg-black text-white hover:bg-neutral-800"
          }`}
          aria-label={running ? "Pausar" : "Iniciar"}
        >
          {running ? (
            <Pause className="w-4 h-4 fill-current" />
          ) : (
            <Play className="w-4 h-4 fill-current ml-0.5" />
          )}
        </button>
      </div>
    </div>
  );
}
