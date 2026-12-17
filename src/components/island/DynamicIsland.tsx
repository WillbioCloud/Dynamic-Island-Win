import { useCallback, useEffect, useState } from "react";
import { LazyMotion, domAnimation, m, type Transition } from "framer-motion";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Moon, Sun, Monitor } from "lucide-react";
import { useSystemTheme } from "../../hooks/useSystemTheme";
import { MediaWidget } from "../widgets/MediaWidget";
import { ClipboardWidget } from "../widgets/ClipboardWidget";
import { TimerWidget } from "../widgets/TimerWidget";
import { SystemWidget } from "../widgets/SystemWidget";
import type {
  ClipboardItem,
  IslandTab,
  MediaInfo,
  ThemePreference,
} from "../../types/island";

type IslandMode = "collapsed" | "expanded";

const SPRING_TRANSITION: Transition = {
  type: "spring",
  stiffness: 420,
  damping: 32,
  mass: 0.8,
};

// Container fixo: 440x188px (GPU-only via clip-path, sem animar width/height/border-radius)
// Recolhido: pílula centralizada de 172x36px -> inset(0px 134px 152px 134px round 18px)
// Expandido: painel completo de 440x188px   -> inset(0px 0px 0px 0px round 28px)
const CLIP_VARIANTS = {
  collapsed: {
    clipPath: "inset(0px 134px 152px 134px round 18px)",
  },
  expanded: {
    clipPath: "inset(0px 0px 0px 0px round 28px)",
  },
};

const TABS: { id: IslandTab; label: string }[] = [
  { id: "media", label: "Mídia" },
  { id: "clipboard", label: "Clipboard" },
  { id: "timer", label: "Timer" },
  { id: "system", label: "Sistema" },
];

export function DynamicIsland() {
  const [mode, setMode] = useState<IslandMode>("collapsed");
  const [activeTab, setActiveTab] = useState<IslandTab>("media");
  const [themePref, setThemePref] = useState<ThemePreference>("system");
  const [isAnimating, setIsAnimating] = useState(false);

  const [media, setMedia] = useState<MediaInfo | null>(null);
  const [clipboardItems, setClipboardItems] = useState<ClipboardItem[]>([]);

  const resolvedTheme = useSystemTheme(themePref);
  const isDark = resolvedTheme === "dark";

  const refreshClipboard = useCallback(() => {
    invoke<ClipboardItem[]>("get_clipboard_history")
      .then(setClipboardItems)
      .catch(() => {});
  }, []);

  // Sincroniza estado expandido com o hit-test nativo do Rust (WH_MOUSE_LL)
  useEffect(() => {
    invoke("set_island_expanded", { expanded: mode === "expanded" }).catch(
      () => {}
    );
  }, [mode]);

  useEffect(() => {
    // Carrega snapshot inicial
    invoke<MediaInfo | null>("get_current_media")
      .then(setMedia)
      .catch(() => {});
    refreshClipboard();

    // Escuta eventos nativos push do Rust (zero polling)
    const unlistenHover = listen<boolean>("island-hover", (event) => {
      setMode(event.payload ? "expanded" : "collapsed");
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

  const cycleTheme = () => {
    setThemePref((prev) =>
      prev === "system" ? "dark" : prev === "dark" ? "light" : "system"
    );
  };

  // Superfície 100% opaca: Preto Apple (#000000) ou Branco sólido (#FFFFFF)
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
          onMouseEnter={() => setMode("expanded")}
          onMouseLeave={() => setMode("collapsed")}
          style={{
            willChange: isAnimating ? "clip-path, transform" : "auto",
          }}
          className={`pointer-events-auto relative w-[440px] h-[188px] overflow-hidden transition-colors duration-200 ${surfaceClass}`}
        >
          {/* Estado Recolhido (faixa superior centralizada de 172x36px) */}
          <m.div
            animate={{
              opacity: mode === "collapsed" ? 1 : 0,
              scale: mode === "collapsed" ? 1 : 0.92,
            }}
            transition={{ duration: 0.14 }}
            className="absolute top-0 left-[134px] w-[172px] h-[36px] flex items-center justify-between px-3.5"
          >
            <div className="flex items-center gap-2 min-w-0">
              <span
                className={`h-2 w-2 rounded-full shrink-0 ${
                  media?.is_playing ? "bg-emerald-500" : "bg-neutral-500"
                }`}
              />
              <span className="text-[11px] font-medium tracking-tight truncate">
                {media?.title ? media.title : "Dynamic Island"}
              </span>
            </div>
            {media?.is_playing && (
              <span className="text-[10px] font-mono opacity-60 shrink-0">
                ♫
              </span>
            )}
          </m.div>

          {/* Estado Expandido (GPU-only: opacity + transform) */}
          <m.div
            animate={{
              opacity: mode === "expanded" ? 1 : 0,
              scale: mode === "expanded" ? 1 : 0.96,
              y: mode === "expanded" ? 0 : -6,
            }}
            transition={SPRING_TRANSITION}
            className="w-full h-full p-4 flex flex-col justify-between"
            style={{
              pointerEvents: mode === "expanded" ? "auto" : "none",
            }}
          >
            {/* Cabeçalho + Abas + Seletor de Tema */}
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-1">
                {TABS.map((tab) => {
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

              <button
                onClick={cycleTheme}
                className={`p-1.5 rounded-full transition-colors ${
                  isDark
                    ? "text-neutral-400 hover:bg-neutral-900 hover:text-white"
                    : "text-neutral-500 hover:bg-neutral-100 hover:text-black"
                }`}
                title={`Tema: ${themePref} (clique para alternar)`}
              >
                {themePref === "system" ? (
                  <Monitor className="w-3.5 h-3.5" />
                ) : themePref === "dark" ? (
                  <Moon className="w-3.5 h-3.5" />
                ) : (
                  <Sun className="w-3.5 h-3.5" />
                )}
              </button>
            </div>

            {/* Corpo do Widget Ativo */}
            <div className="flex-1 mt-3 min-h-0">
              {activeTab === "media" && (
                <MediaWidget media={media} isDark={isDark} />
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
        </m.div>
      </div>
    </LazyMotion>
  );
}
