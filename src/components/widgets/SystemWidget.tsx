import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Cpu, MemoryStick } from "lucide-react";
import type { SystemStats } from "../../types/island";

interface SystemWidgetProps {
  active: boolean;
  isDark: boolean;
}

/**
 * Monitor estritamente sob demanda: só consulta CPU/RAM quando o painel
 * está expandido E a aba Sistema está visível (0% CPU em idle).
 */
export function SystemWidget({ active, isDark }: SystemWidgetProps) {
  const [stats, setStats] = useState<SystemStats | null>(null);

  useEffect(() => {
    if (!active) return;

    const fetchStats = () => {
      invoke<SystemStats>("get_system_stats")
        .then(setStats)
        .catch(() => {});
    };

    fetchStats();
    const id = window.setInterval(fetchStats, 1500);
    return () => window.clearInterval(id);
  }, [active]);

  const cardBg = isDark ? "bg-neutral-900" : "bg-neutral-100";
  const barBg = isDark ? "bg-neutral-800" : "bg-neutral-200";
  const subText = isDark ? "text-neutral-400" : "text-neutral-500";

  return (
    <div className="grid grid-cols-2 gap-3 h-full items-center">
      <div className={`p-3 rounded-xl ${cardBg}`}>
        <div className="flex items-center justify-between text-xs mb-1.5">
          <span className={`flex items-center gap-1.5 ${subText}`}>
            <Cpu className="w-3.5 h-3.5" /> CPU
          </span>
          <span className="font-mono font-semibold">
            {stats ? `${stats.cpu_percent.toFixed(1)}%` : "--"}
          </span>
        </div>
        <div className={`h-1.5 w-full rounded-full overflow-hidden ${barBg}`}>
          <div
            className="h-full bg-emerald-500 transition-transform duration-300 origin-left"
            style={{
              transform: `scaleX(${Math.min((stats?.cpu_percent ?? 0) / 100, 1)})`,
            }}
          />
        </div>
      </div>

      <div className={`p-3 rounded-xl ${cardBg}`}>
        <div className="flex items-center justify-between text-xs mb-1.5">
          <span className={`flex items-center gap-1.5 ${subText}`}>
            <MemoryStick className="w-3.5 h-3.5" /> RAM
          </span>
          <span className="font-mono font-semibold">
            {stats ? `${stats.ram_percent.toFixed(0)}%` : "--"}
          </span>
        </div>
        <div className={`h-1.5 w-full rounded-full overflow-hidden ${barBg}`}>
          <div
            className="h-full bg-sky-500 transition-transform duration-300 origin-left"
            style={{
              transform: `scaleX(${Math.min((stats?.ram_percent ?? 0) / 100, 1)})`,
            }}
          />
        </div>
        {stats && (
          <p className={`text-[10px] mt-1 font-mono ${subText}`}>
            {stats.ram_used_gb.toFixed(1)} / {stats.ram_total_gb.toFixed(1)} GB
          </p>
        )}
      </div>
    </div>
  );
}
