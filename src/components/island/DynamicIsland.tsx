import { useCallback, useEffect, useMemo, useState } from "react";
import { LazyMotion, domAnimation, m, type Transition } from "framer-motion";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Moon, Sun, Monitor, Settings } from "lucide-react";
import { useSystemTheme } from "../../hooks/useSystemTheme";
import { loadSettings, saveSettings } from "../../utils/settings";
import { AudioBars } from "./AudioBars";
import { MediaWidget } from "../widgets/MediaWidget";
import { ClipboardWidget } from "../widgets/ClipboardWidget";
import { TimerWidget } from "../widgets/TimerWidget";
import { SystemWidget } from "../widgets/SystemWidget";
import { SettingsPanel } from "../settings/SettingsPanel";
import type {
  ClipboardItem,
  IslandSettings,
  IslandTab,
  MediaInfo,
} from "../../types/island";

type IslandMode = "collapsed" | "expanded" | "settings";

const SPRING_TRANSITION: Transition = {
  type: "spring",
  stiffness: 420,
  damping: 32,
  mass: 0.8,
};

// Container fixo: 440x360px (GPU-only via clip-path, sem animar width/height/border-radius)
// Recolhido:  184x36px  -> inset(0px 128px 324px 128px round 18px)
// Expandido:  440x188px -> inset(0px 0px 172px 0px round 28px)
// Settings:   440x360px -> inset(0px 0px 0px 0px round 28px)
const CLIP_VARIANTS = {
  collapsed: {
    clipPath: "inset(0px 128px 324px 128px round 18px)",
  },
  expanded: {
    clipPath: "inset(0px 0px 172px 0px round 28px)",
  },
  settings: {
    clipPath: "inset(0px 0px 0px 0px round 28px)",
  },
};

const ALL_TABS: { id: IslandTab; label: string }[] = [
  { id: "media", label: "Mídia" },
  { id: "clipboard", label: "Clipboard" },
  { id: "timer", label: "Timer" },
  { id: "system", label: "Sistema" },
];

export function DynamicIsland() {
  const [mode, setMode] = useState<IslandMode>("collapsed");
  const [settings, setSettings] = useState<IslandSettings>(() => loadSettings());
  const [activeTab, setActiveTab] = useState<IslandTab>("media");
  const [isAnimating, setIsAnimating] = useState(false);

  const [media, setMedia] = useState<MediaInfo | null>(null);
  const [clipboardItems, setClipboardItems] = useState<ClipboardItem[]>([]);

  const resolvedTheme = useSystemTheme(settings.theme);
  const isDark = resolvedTheme === "dark";

  const visibleTabs = useMemo(
    () => ALL_TABS.filter((t) => settings.enabledTabs[t.id]),
    [settings.enabledTabs]
  );

  useEffect(() => {
    if (visibleTabs.length > 0 && !settings.enabledTabs[activeTab]) {
      setActiveTab(visibleTabs[0].id);
    }
  }, [visibleTabs, settings.enabledTabs, activeTab]);

  // Sincroniza o modo atual com o retângulo de hit-test do Rust (0=collapsed, 1=expanded, 2=settings)
  useEffect(() => {
    const modeCode = mode === "settings" ? 2 : mode === "expanded" ? 1 : 0;
    invoke("set_island_mode", { mode: modeCode }).catch(() => {});
  }, [mode]);

  useEffect(() => {
    invoke("set_island_top_offset", { offsetY: settings.topOffset }).catch(
      () => {}
    );
  }, [settings.topOffset]);

  const refreshClipboard = useCallback(() => {
    invoke<ClipboardItem[]>("get_clipboard_history")
      .then(setClipboardItems)
      .catch(() => {});
  }, []);

  useEffect(() => {
    invoke<MediaInfo | null>("get_current_media")
      .then(setMedia)
      .catch(() => {});
    refreshClipboard();

    const unlistenHover = listen<boolean>("island-hover", (event) => {
      if (event.payload) {
        setMode((prev) => (prev === "settings" ? "settings" : "expanded"));
      } else {
        setMode("collapsed");
      }
    });

    const unlistenClip = listen<ClipboardItem[]>(
      "clipboard-updated",
      (event) => {
        setClipboardItems(event.payload);
      }
    );

    const unlistenMedia = listen<MediaInfo | null>("media-updated", (event) => {
      setMedia(event.payload);
    });

    return () => {
      unlistenHover.then((fn) => fn());
      unlistenClip.then((fn) => fn());
      unlistenMedia.then((fn) => fn());
    };
  }, [refreshClipboard]);

  const updateSettings = (next: IslandSettings) => {
    setSettings(next);
    saveSettings(next);
  };

  const cycleTheme = () => {
    const nextTheme =
      settings.theme === "system"
        ? "dark"
        : settings.theme === "dark"
        ? "light"
        : "system";
    updateSettings({ ...settings, theme: nextTheme });
  };

  const surfaceClass = isDark
    ? "bg-black text-white border border-white/12 shadow-[0_12px_36px_rgba(0,0,0,0.65)]"
    : "bg-white text-neutral-950 border border-black/10 shadow-[0_12px_36px_rgba(0,0,0,0.18)]";

  return (
    <LazyMotion features={domAnimation} strict>
      <div className="w-screen h-screen flex justify-center items-start pt-2 pointer-events-none">
        <m.div
          variants={CLIP_VARIANTS}
          initial="collapsed"
          animate={mode}
          transition={SPRING_TRANSITION}
          onAnimationStart={() => setIsAnimating(true)}
          onAnimationComplete={() => setIsAnimating(false)}
          style={{
            willChange: isAnimating ? "clip-path, transform" : "auto",
          }}
          className={`pointer-events-auto relative w-[440px] h-[360px] overflow-hidden transition-colors duration-200 ${surfaceClass}`}
        >
          {/* Estado Recolhido — Essência Apple: mini capa na esquerda + waveform na direita */}
          <m.div
            animate={{
              opacity: mode === "collapsed" ? 1 : 0,
              scale: mode === "collapsed" ? 1 : 0.92,
            }}
            transition={{ duration: 0.14 }}
            className="absolute top-0 left-[128px] w-[184px] h-[36px] flex items-center justify-between gap-2 px-3"
            style={{ pointerEvents: mode === "collapsed" ? "auto" : "none" }}
          >
            <div className="flex items-center gap-2 min-w-0">
              {media?.thumbnail_base64 ? (
                <img
                  src={`data:image/png;base64,${media.thumbnail_base64}`}
                  alt=""
                  className="w-5 h-5 rounded-full object-cover shrink-0"
                />
              ) : (
                <span
                  className={`h-2 w-2 rounded-full shrink-0 ${
                    media?.is_playing ? "bg-emerald-500" : "bg-neutral-500"
                  }`}
                />
              )}
              <span className="text-[11px] font-medium tracking-tight truncate">
                {media?.title ? media.title : "Dynamic Island"}
              </span>
            </div>

            {settings.showAudioBars && media?.title && (
              <AudioBars isPlaying={media.is_playing} isDark={isDark} compact />
            )}
          </m.div>

          {/* Estado Expandido (440x188px) */}
          <m.div
            animate={{
              opacity: mode === "expanded" ? 1 : 0,
              scale: mode === "expanded" ? 1 : 0.96,
              y: mode === "expanded" ? 0 : -6,
            }}
            transition={SPRING_TRANSITION}
            className="absolute top-0 left-0 w-[440px] h-[188px] p-4 flex flex-col justify-between"
            style={{
              pointerEvents: mode === "expanded" ? "auto" : "none",
            }}
          >
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-1">
                {visibleTabs.map((tab) => {
                  const isActive = activeTab === tab.id;
                  return (
                    <button
                      key={tab.id}
                      onClick={() => setActiveTab(tab.id)}
                      className={`px-2.5 py-1 rounded-full text-[11px] font-medium transition-colors ${
                        isActive
                          ? isDark
                            ? "bg-white text-black"
                            : "bg-black text-white"
                          : isDark
                          ? "text-neutral-400 hover:bg-neutral-900 hover:text-white"
                          : "text-neutral-500 hover:bg-neutral-100 hover:text-black"
                      }`}
                    >
                      {tab.label}
                    </button>
                  );
                })}
              </div>

              <div className="flex items-center gap-0.5">
                <button
                  onClick={cycleTheme}
                  className={`p-1.5 rounded-full transition-colors ${
                    isDark
                      ? "text-neutral-400 hover:bg-neutral-900 hover:text-white"
                      : "text-neutral-500 hover:bg-neutral-100 hover:text-black"
                  }`}
                  title={`Tema: ${settings.theme} (clique para alternar)`}
                >
                  {settings.theme === "system" ? (
                    <Monitor className="w-3.5 h-3.5" />
                  ) : settings.theme === "dark" ? (
                    <Moon className="w-3.5 h-3.5" />
                  ) : (
                    <Sun className="w-3.5 h-3.5" />
                  )}
                </button>
                <button
                  onClick={() => setMode("settings")}
                  className={`p-1.5 rounded-full transition-colors ${
                    isDark
                      ? "text-neutral-400 hover:bg-neutral-900 hover:text-white"
                      : "text-neutral-500 hover:bg-neutral-100 hover:text-black"
                  }`}
                  title="Configurações"
                >
                  <Settings className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>

            <div className="flex-1 mt-2.5 min-h-0">
              {activeTab === "media" && (
                <MediaWidget
                  media={media}
                  isDark={isDark}
                  isExpanded={mode === "expanded"}
                  showAudioBars={settings.showAudioBars}
                />
              )}
              {activeTab === "clipboard" && (
                <ClipboardWidget
                  items={clipboardItems}
                  onRefresh={refreshClipboard}
                  isDark={isDark}
                />
              )}
              {activeTab === "timer" && <TimerWidget isDark={isDark} />}
              {activeTab === "system" && (
                <SystemWidget
                  active={mode === "expanded" && activeTab === "system"}
                  isDark={isDark}
                />
              )}
            </div>
          </m.div>

          {/* Estado Configurações Integrado (440x360px — mesmo WebView2, zero RAM extra) */}
          <m.div
            animate={{
              opacity: mode === "settings" ? 1 : 0,
              scale: mode === "settings" ? 1 : 0.96,
              y: mode === "settings" ? 0 : 8,
            }}
            transition={SPRING_TRANSITION}
            className="absolute top-0 left-0 w-[440px] h-[360px] p-4"
            style={{
              pointerEvents: mode === "settings" ? "auto" : "none",
            }}
          >
            {mode === "settings" && (
              <SettingsPanel
                settings={settings}
                isDark={isDark}
                onUpdate={updateSettings}
                onClose={() => setMode("expanded")}
              />
            )}
          </m.div>
        </m.div>
      </div>
    </LazyMotion>
  );
}
