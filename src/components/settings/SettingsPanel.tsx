import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowLeft, Check, Monitor, Moon, Sun, Trash2 } from "lucide-react";
import type {
  IslandSettings,
  IslandTab,
  ThemePreference,
} from "../../types/island";

interface SettingsPanelProps {
  settings: IslandSettings;
  isDark: boolean;
  onUpdate: (next: IslandSettings) => void;
  onClose: () => void;
}

const TAB_ITEMS: { id: IslandTab; label: string }[] = [
  { id: "media", label: "Mídia" },
  { id: "clipboard", label: "Clipboard" },
  { id: "timer", label: "Timer" },
  { id: "system", label: "Sistema" },
];

export function SettingsPanel({
  settings,
  isDark,
  onUpdate,
  onClose,
}: SettingsPanelProps) {
  const [cleared, setCleared] = useState(false);

  const setTheme = (theme: ThemePreference) => {
    onUpdate({ ...settings, theme });
  };

  const toggleTab = (id: IslandTab) => {
    const activeCount = Object.values(settings.enabledTabs).filter(Boolean).length;
    if (settings.enabledTabs[id] && activeCount <= 1) return;
    onUpdate({
      ...settings,
      enabledTabs: {
        ...settings.enabledTabs,
        [id]: !settings.enabledTabs[id],
      },
    });
  };

  const handleOffset = (val: number) => {
    onUpdate({ ...settings, topOffset: val });
    invoke("set_island_top_offset", { offsetY: val }).catch(() => {});
  };

  const handleClearClipboard = async () => {
    await invoke("clear_clipboard_history").catch(() => {});
    setCleared(true);
    setTimeout(() => setCleared(false), 1400);
  };

  const cardBg = isDark ? "bg-neutral-900/90" : "bg-neutral-100";
  const subText = isDark ? "text-neutral-400" : "text-neutral-500";

  return (
    <div className="w-full h-full flex flex-col gap-2.5">
      {/* Cabeçalho integrado */}
      <div className="flex items-center justify-between">
        <button
          onClick={onClose}
          className={`flex items-center gap-1.5 text-xs font-medium px-2 py-1 -ml-2 rounded-full transition-colors ${
            isDark
              ? "text-neutral-300 hover:bg-neutral-900 hover:text-white"
              : "text-neutral-600 hover:bg-neutral-100 hover:text-black"
          }`}
        >
          <ArrowLeft className="w-3.5 h-3.5" />
          Voltar
        </button>
        <span className="text-xs font-semibold tracking-tight">
          Configurações
        </span>
        <span className={`text-[10px] font-mono ${subText}`}>v0.2</span>
      </div>

      {/* Tema */}
      <div className={`rounded-2xl p-2.5 ${cardBg}`}>
        <div className="grid grid-cols-3 gap-1.5">
          {(
            [
              { id: "system", label: "Auto", icon: Monitor },
              { id: "dark", label: "Preto", icon: Moon },
              { id: "light", label: "Branco", icon: Sun },
            ] as const
          ).map(({ id, label, icon: Icon }) => {
            const active = settings.theme === id;
            return (
              <button
                key={id}
                onClick={() => setTheme(id)}
                className={`flex items-center justify-center gap-1.5 py-1.5 rounded-xl text-[11px] font-medium transition-colors ${
                  active
                    ? isDark
                      ? "bg-white text-black"
                      : "bg-black text-white"
                    : isDark
                    ? "bg-white/5 hover:bg-white/10 text-neutral-300"
                    : "bg-black/5 hover:bg-black/10 text-neutral-700"
                }`}
              >
                <Icon className="w-3.5 h-3.5" />
                {label}
              </button>
            );
          })}
        </div>

        <label className="flex items-center justify-between mt-2.5 pt-2 border-t border-current/10 cursor-pointer">
          <span className="text-[11px] font-medium">
            Barrinhas de feedback de áudio
          </span>
          <input
            type="checkbox"
            checked={settings.showAudioBars}
            onChange={(e) =>
              onUpdate({ ...settings, showAudioBars: e.target.checked })
            }
            className="w-3.5 h-3.5 accent-emerald-500 cursor-pointer"
          />
        </label>
      </div>

      {/* Módulos Visíveis */}
      <div className={`rounded-2xl p-2.5 ${cardBg}`}>
        <p className={`text-[10px] font-semibold uppercase tracking-wider mb-1.5 ${subText}`}>
          Módulos Visíveis
        </p>
        <div className="grid grid-cols-4 gap-1.5">
          {TAB_ITEMS.map((tab) => {
            const enabled = settings.enabledTabs[tab.id];
            return (
              <button
                key={tab.id}
                onClick={() => toggleTab(tab.id)}
                className={`py-1.5 rounded-xl text-[11px] font-medium transition-colors ${
                  enabled
                    ? isDark
                      ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/30"
                      : "bg-emerald-500/15 text-emerald-700 border border-emerald-500/30"
                    : isDark
                    ? "bg-white/5 text-neutral-500"
                    : "bg-black/5 text-neutral-400"
                }`}
              >
                {tab.label}
              </button>
            );
          })}
        </div>
      </div>

      {/* Posição + Limpar Clipboard */}
      <div className={`rounded-2xl p-2.5 flex flex-col gap-2.5 ${cardBg}`}>
        <div>
          <div className="flex items-center justify-between text-[11px] mb-1">
            <span className="font-medium">Distância do topo</span>
            <span className="font-mono opacity-75">{settings.topOffset}px</span>
          </div>
          <input
            type="range"
            min={0}
            max={32}
            value={settings.topOffset}
            onChange={(e) => handleOffset(Number(e.target.value))}
            className="w-full h-1.5 accent-emerald-500 cursor-pointer"
          />
        </div>

        <div className="flex items-center justify-between pt-2 border-t border-current/10">
          <span className={`text-[11px] ${subText}`}>
            Histórico do Clipboard (não fixados)
          </span>
          <button
            onClick={handleClearClipboard}
            className={`flex items-center gap-1 px-2.5 py-1 rounded-lg text-[11px] font-medium transition-colors ${
              cleared
                ? "bg-emerald-500/20 text-emerald-400"
                : isDark
                ? "bg-red-500/15 text-red-400 hover:bg-red-500/25"
                : "bg-red-500/10 text-red-600 hover:bg-red-500/20"
            }`}
          >
            {cleared ? (
              <>
                <Check className="w-3 h-3" /> Limpo
              </>
            ) : (
              <>
                <Trash2 className="w-3 h-3" /> Limpar
              </>
            )}
          </button>
        </div>
      </div>
    </div>
  );
}
