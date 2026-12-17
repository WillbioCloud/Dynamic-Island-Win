import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Moon, Sun, Monitor, Trash2, Check } from "lucide-react";
import { useSystemTheme } from "../../hooks/useSystemTheme";
import { loadSettings, saveSettings } from "../../utils/settings";
import type {
  IslandSettings,
  IslandTab,
  ThemePreference,
} from "../../types/island";

const TAB_LABELS: { id: IslandTab; label: string; desc: string }[] = [
  { id: "media", label: "Mídia (GSMTC)", desc: "Spotify, YouTube e players do Windows" },
  { id: "clipboard", label: "Clipboard", desc: "Histórico em memória sem polling" },
  { id: "timer", label: "Timer", desc: "Cronômetro rápido com presets" },
  { id: "system", label: "Sistema", desc: "CPU e RAM sob demanda" },
];

export function SettingsWindow() {
  const [settings, setSettings] = useState<IslandSettings>(() => loadSettings());
  const [cleared, setCleared] = useState(false);

  const resolvedTheme = useSystemTheme(settings.theme);
  const isDark = resolvedTheme === "dark";

  useEffect(() => {
    const unlisten = listen<IslandSettings>("settings-updated", (event) => {
      setSettings(event.payload);
      saveSettings(event.payload);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const applySettings = (next: IslandSettings) => {
    setSettings(next);
    saveSettings(next);
    invoke("broadcast_settings", { settings: next }).catch(() => {});
  };

  const setTheme = (theme: ThemePreference) => {
    applySettings({ ...settings, theme });
  };

  const toggleTab = (id: IslandTab) => {
    const activeCount = Object.values(settings.enabledTabs).filter(Boolean).length;
    if (settings.enabledTabs[id] && activeCount <= 1) return; // Mantém pelo menos 1 aba
    applySettings({
      ...settings,
      enabledTabs: {
        ...settings.enabledTabs,
        [id]: !settings.enabledTabs[id],
      },
    });
  };

  const handleOffsetChange = (val: number) => {
    const next = { ...settings, topOffset: val };
    applySettings(next);
    invoke("set_island_top_offset", { offsetY: val }).catch(() => {});
  };

  const handleClearClipboard = async () => {
    await invoke("clear_clipboard_history").catch(() => {});
    setCleared(true);
    setTimeout(() => setCleared(false), 1500);
  };

  const pageBg = isDark
    ? "bg-[#0c0c0e] text-white"
    : "bg-[#f5f5f7] text-neutral-900";
  const cardBg = isDark
    ? "bg-[#16161a] border border-white/8"
    : "bg-white border border-black/8";
  const subText = isDark ? "text-neutral-400" : "text-neutral-500";

  return (
    <div className={`min-h-screen w-full p-5 flex flex-col gap-4 overflow-y-auto ${pageBg}`}>
      <div>
        <h1 className="text-base font-semibold tracking-tight">
          Dynamic Island Win
        </h1>
        <p className={`text-xs mt-0.5 ${subText}`}>
          Alterações aplicadas em tempo real na pílula.
        </p>
      </div>

      {/* Aparência */}
      <section className={`rounded-2xl p-3.5 ${cardBg}`}>
        <h2 className="text-xs font-semibold uppercase tracking-wider opacity-60 mb-2.5">
          Aparência
        </h2>
        <div className="grid grid-cols-3 gap-2">
          {(
            [
              { id: "system", label: "Automático", icon: Monitor },
              { id: "dark", label: "Preto Apple", icon: Moon },
              { id: "light", label: "Branco", icon: Sun },
            ] as const
          ).map(({ id, label, icon: Icon }) => {
            const active = settings.theme === id;
            return (
              <button
                key={id}
                onClick={() => setTheme(id)}
                className={`flex flex-col items-center gap-1.5 py-2.5 px-2 rounded-xl text-xs font-medium transition-colors ${
                  active
                    ? isDark
                      ? "bg-white text-black"
                      : "bg-black text-white"
                    : isDark
                    ? "bg-white/5 hover:bg-white/10 text-neutral-300"
                    : "bg-black/5 hover:bg-black/10 text-neutral-700"
                }`}
              >
                <Icon className="w-4 h-4" />
                {label}
              </button>
            );
          })}
        </div>

        <label className="flex items-center justify-between mt-3 pt-3 border-t border-current/10 cursor-pointer">
          <div>
            <p className="text-xs font-medium">Barrinhas de áudio</p>
            <p className={`text-[11px] ${subText}`}>
              Feedback visual animado quando houver música tocando
            </p>
          </div>
          <input
            type="checkbox"
            checked={settings.showAudioBars}
            onChange={(e) =>
              applySettings({ ...settings, showAudioBars: e.target.checked })
            }
            className="w-4 h-4 accent-emerald-500 cursor-pointer"
          />
        </label>
      </section>

      {/* Posição */}
      <section className={`rounded-2xl p-3.5 ${cardBg}`}>
        <div className="flex items-center justify-between mb-2">
          <h2 className="text-xs font-semibold uppercase tracking-wider opacity-60">
            Posição no Topo
          </h2>
          <span className="text-xs font-mono font-medium">
            {settings.topOffset}px
          </span>
        </div>
        <input
          type="range"
          min={0}
          max={32}
          value={settings.topOffset}
          onChange={(e) => handleOffsetChange(Number(e.target.value))}
          className="w-full accent-emerald-500 cursor-pointer"
        />
      </section>

      {/* Módulos Visíveis */}
      <section className={`rounded-2xl p-3.5 ${cardBg}`}>
        <h2 className="text-xs font-semibold uppercase tracking-wider opacity-60 mb-2">
          Módulos Ativos
        </h2>
        <div className="flex flex-col divide-y divide-current/8">
          {TAB_LABELS.map((tab) => (
            <label
              key={tab.id}
              className="flex items-center justify-between py-2 first:pt-0 last:pb-0 cursor-pointer"
            >
              <div>
                <p className="text-xs font-medium">{tab.label}</p>
                <p className={`text-[11px] ${subText}`}>{tab.desc}</p>
              </div>
              <input
                type="checkbox"
                checked={settings.enabledTabs[tab.id]}
                onChange={() => toggleTab(tab.id)}
                className="w-4 h-4 accent-emerald-500 cursor-pointer"
              />
            </label>
          ))}
        </div>
      </section>

      {/* Clipboard */}
      <section className={`rounded-2xl p-3.5 flex items-center justify-between ${cardBg}`}>
        <div>
          <p className="text-xs font-medium">Limpar Clipboard</p>
          <p className={`text-[11px] ${subText}`}>
            Remove itens não fixados da memória
          </p>
        </div>
        <button
          onClick={handleClearClipboard}
          className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium transition-colors ${
            cleared
              ? "bg-emerald-500/20 text-emerald-400"
              : isDark
              ? "bg-red-500/15 text-red-400 hover:bg-red-500/25"
              : "bg-red-500/10 text-red-600 hover:bg-red-500/20"
          }`}
        >
          {cleared ? (
            <>
              <Check className="w-3.5 h-3.5" /> Limpo
            </>
          ) : (
            <>
              <Trash2 className="w-3.5 h-3.5" /> Limpar
            </>
          )}
        </button>
      </section>

      <footer className={`text-[10px] text-center mt-auto pt-1 ${subText}`}>
        Dynamic Island Win • Tauri v2 + Rust • Zero Polling
      </footer>
    </div>
  );
}
