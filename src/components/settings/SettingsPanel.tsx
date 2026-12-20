import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronLeft, Check, Monitor, Moon, Sun, Trash2 } from "lucide-react";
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

const PERMANENT_TABS: IslandTab[] = ["media", "clipboard", "timer", "system"];

const TAB_ITEMS: { id: IslandTab; label: string }[] = [
  { id: "media", label: "Mídia" },
  { id: "cbshub", label: "cbsHUB" },
  { id: "clipboard", label: "Clipboard" },
  { id: "timer", label: "Timer" },
  { id: "system", label: "Sistema" },
];

/** Chave estilo pílula autêntica do iOS/macOS (GPU-only translateX) */
function AppleSwitch({
  checked,
  onChange,
  isDark,
}: {
  checked: boolean;
  onChange: () => void;
  isDark: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      onClick={onChange}
      className={`relative w-[36px] h-[20px] rounded-full transition-colors duration-200 shrink-0 cursor-pointer ${
        checked
          ? "bg-[#34C759]"
          : isDark
          ? "bg-white/18"
          : "bg-black/15"
      }`}
    >
      <span
        className="block w-[16px] h-[16px] rounded-full bg-white shadow-sm transition-transform duration-200"
        style={{
          transform: checked ? "translateX(18px)" : "translateX(2px)",
        }}
      />
    </button>
  );
}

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
    if (PERMANENT_TABS.includes(id)) {
      const permanentActiveCount = PERMANENT_TABS.filter(
        (t) => settings.enabledTabs[t]
      ).length;
      if (settings.enabledTabs[id] && permanentActiveCount <= 1) return;
    }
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

  const groupBg = isDark ? "bg-[#1C1C1E]" : "bg-[#F2F2F7]";
  const divider = isDark ? "border-white/8" : "border-black/8";
  const subText = isDark ? "text-white/50" : "text-black/50";

  return (
    <div className="w-full h-full flex flex-col gap-1.5">
      {/* Navegação estilo iOS Settings */}
      <div className="relative flex items-center justify-between h-6">
        <button
          onClick={onClose}
          className="flex items-center gap-0.5 text-[12px] font-medium text-[#0A84FF] hover:opacity-80 transition-opacity -ml-1"
        >
          <ChevronLeft className="w-4 h-4" />
          Voltar
        </button>
        <span className="absolute left-1/2 -translate-x-1/2 text-[13px] font-semibold tracking-[-0.02em]">
          Ajustes
        </span>
        <span className={`text-[10.5px] font-medium ${subText}`}>v0.5</span>
      </div>

      {/* Grupo 1: Aparência e Alertas */}
      <div className={`rounded-[16px] px-3 py-2 ${groupBg}`}>
        <div
          className={`grid grid-cols-3 gap-1 p-0.5 rounded-[11px] ${
            isDark ? "bg-black/45" : "bg-black/6"
          }`}
        >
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
                className={`flex items-center justify-center gap-1.5 py-1 rounded-[9px] text-[11.5px] font-medium transition-colors ${
                  active
                    ? isDark
                      ? "bg-[#3A3A3C] text-white shadow-sm"
                      : "bg-white text-black shadow-sm"
                    : isDark
                    ? "text-white/60 hover:text-white"
                    : "text-black/60 hover:text-black"
                }`}
              >
                <Icon className="w-3.5 h-3.5" />
                {label}
              </button>
            );
          })}
        </div>

        <div className={`flex items-center justify-between mt-1.5 pt-1.5 border-t ${divider}`}>
          <span className="text-[11.5px] font-medium tracking-[-0.01em]">
            Barrinhas sincronizadas com áudio
          </span>
          <AppleSwitch
            checked={settings.showAudioBars}
            onChange={() =>
              onUpdate({ ...settings, showAudioBars: !settings.showAudioBars })
            }
            isDark={isDark}
          />
        </div>

        <div className={`flex items-center justify-between mt-1.5 pt-1.5 border-t ${divider}`}>
          <span className="text-[11.5px] font-medium tracking-[-0.01em]">
            Notificações e chamadas na Ilha
          </span>
          <AppleSwitch
            checked={settings.enableNotifications}
            onChange={() =>
              onUpdate({
                ...settings,
                enableNotifications: !settings.enableNotifications,
              })
            }
            isDark={isDark}
          />
        </div>
      </div>

      {/* Grupo 2: Módulos em lista agrupada com chaves estilo pílula */}
      <div className={`rounded-[16px] px-3 py-2 ${groupBg}`}>
        <div className="grid grid-cols-2 gap-x-5 gap-y-1">
          {TAB_ITEMS.map((tab) => (
            <div
              key={tab.id}
              className="flex items-center justify-between py-0.5"
            >
              <span className="text-[12px] font-medium tracking-[-0.01em]">
                {tab.label}
              </span>
              <AppleSwitch
                checked={settings.enabledTabs[tab.id]}
                onChange={() => toggleTab(tab.id)}
                isDark={isDark}
              />
            </div>
          ))}
        </div>
      </div>

      {/* Grupo 3: Posição (slider branco Apple) + Limpar Clipboard */}
      <div className={`rounded-[16px] px-3 py-2 flex flex-col gap-1.5 ${groupBg}`}>
        <div>
          <div className="flex items-center justify-between text-[12px] mb-1">
            <span className="font-medium tracking-[-0.01em]">
              Distância do topo
            </span>
            <span className={`text-[11px] tabular-nums ${subText}`}>
              {settings.topOffset}px
            </span>
          </div>
          <input
            type="range"
            min={0}
            max={32}
            value={settings.topOffset}
            onChange={(e) => handleOffset(Number(e.target.value))}
            className="apple-slider w-full"
            style={{
              background: isDark
                ? `linear-gradient(to right, #ffffff ${(settings.topOffset / 32) * 100}%, rgba(255,255,255,0.18) ${(settings.topOffset / 32) * 100}%)`
                : `linear-gradient(to right, #000000 ${(settings.topOffset / 32) * 100}%, rgba(0,0,0,0.14) ${(settings.topOffset / 32) * 100}%)`,
            }}
          />
        </div>

        <div className={`flex items-center justify-between pt-1.5 border-t ${divider}`}>
          <span className={`text-[11.5px] ${subText}`}>
            Clipboard (não fixados)
          </span>
          <button
            onClick={handleClearClipboard}
            className={`flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-medium transition-colors ${
              cleared
                ? "bg-[#34C759]/20 text-[#34C759]"
                : "bg-[#FF453A]/15 text-[#FF453A] hover:bg-[#FF453A]/25"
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
