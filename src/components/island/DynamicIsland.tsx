import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { LazyMotion, domAnimation, m, type Transition } from "framer-motion";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Bell,
  MicOff,
  Monitor,
  Moon,
  Phone,
  PhoneCall,
  Settings,
  Sun,
} from "lucide-react";
import { useSystemTheme } from "../../hooks/useSystemTheme";
import { loadSettings, saveSettings } from "../../utils/settings";
import { AudioBars } from "./AudioBars";
import { MediaWidget } from "../widgets/MediaWidget";
import { CbsHubWidget } from "../widgets/CbsHubWidget";
import { ClipboardWidget } from "../widgets/ClipboardWidget";
import { TimerWidget } from "../widgets/TimerWidget";
import { SystemWidget } from "../widgets/SystemWidget";
import {
  NotificationOverlay,
  type ActiveCallDescriptor,
} from "../widgets/NotificationOverlay";
import { SettingsPanel } from "../settings/SettingsPanel";
import type {
  CbsHubState,
  ClipboardItem,
  IslandNotification,
  IslandSettings,
  IslandTab,
  MediaInfo,
  NotificationListenerStatus,
} from "../../types/island";

type IslandMode = "collapsed" | "expanded" | "settings";

const SPRING_TRANSITION: Transition = {
  type: "spring",
  stiffness: 420,
  damping: 32,
  mass: 0.8,
};

const BANNER_AUTO_DISMISS_MS = 5200;

// Container fixo: 440x378px (GPU-only via clip-path, sem animar width/height/border-radius)
// Recolhido:  188x36px  -> inset(0px 126px 342px 126px round 18px)
// Expandido:  440x204px -> inset(0px 0px 174px 0px round 32px)
// Settings:   440x378px -> inset(0px 0px 0px 0px round 32px)
const CLIP_VARIANTS = {
  collapsed: {
    clipPath: "inset(0px 126px 342px 126px round 18px)",
  },
  expanded: {
    clipPath: "inset(0px 0px 174px 0px round 32px)",
  },
  settings: {
    clipPath: "inset(0px 0px 0px 0px round 32px)",
  },
};

const ALL_TABS: { id: IslandTab; label: string }[] = [
  { id: "media", label: "Mídia" },
  { id: "cbshub", label: "cbsHUB" },
  { id: "clipboard", label: "Clipboard" },
  { id: "timer", label: "Timer" },
  { id: "system", label: "Sistema" },
];

const EMPTY_CBSHUB: CbsHubState = {
  connected: false,
  in_call: false,
  room_name: "",
  muted: false,
  deafened: false,
  screen_sharing: false,
  participants: [],
  last_message: null,
  incoming_call: null,
  outgoing_call: null,
};

export function DynamicIsland() {
  const [mode, setMode] = useState<IslandMode>("collapsed");
  const [settings, setSettings] = useState<IslandSettings>(() => loadSettings());
  const [activeTab, setActiveTab] = useState<IslandTab>("media");
  const [isAnimating, setIsAnimating] = useState(false);

  const [media, setMedia] = useState<MediaInfo | null>(null);
  const [audioPeak, setAudioPeak] = useState(0);
  const [clipboardItems, setClipboardItems] = useState<ClipboardItem[]>([]);
  const [cbshub, setCbshub] = useState<CbsHubState>(EMPTY_CBSHUB);

  const [notifications, setNotifications] = useState<IslandNotification[]>([]);
  const [listenerStatus, setListenerStatus] =
    useState<NotificationListenerStatus | null>(null);
  const [activeBanner, setActiveBanner] = useState<IslandNotification | null>(
    null
  );
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [minimizedCallKey, setMinimizedCallKey] = useState<string | null>(null);
  const [isHovered, setIsHovered] = useState(false);

  const prevInCallRef = useRef(false);
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const isHoveredRef = useRef(false);

  const resolvedTheme = useSystemTheme(settings.theme);
  const isDark = resolvedTheme === "dark";

  const hasActiveCbsHubCall =
    settings.enabledTabs.cbshub && cbshub.connected && cbshub.in_call;

  // Resolve chamada tocando (cbsHUB :47821 ou notificação de chamada do Windows)
  const windowsCallNotification = useMemo(
    () => notifications.find((n) => n.kind === "call") ?? null,
    [notifications]
  );

  const activeCall = useMemo<ActiveCallDescriptor | null>(() => {
    if (!settings.enableNotifications) return null;
    if (cbshub.connected && cbshub.incoming_call) {
      return {
        origin: "cbshub",
        direction: "incoming",
        call: cbshub.incoming_call,
      };
    }
    if (cbshub.connected && cbshub.outgoing_call) {
      return {
        origin: "cbshub",
        direction: "outgoing",
        call: cbshub.outgoing_call,
      };
    }
    if (windowsCallNotification) {
      return {
        origin: "windows",
        direction: "incoming",
        notification: windowsCallNotification,
      };
    }
    return null;
  }, [
    settings.enableNotifications,
    cbshub.connected,
    cbshub.incoming_call,
    cbshub.outgoing_call,
    windowsCallNotification,
  ]);

  const currentCallKey = useMemo(() => {
    if (!activeCall) return null;
    return activeCall.origin === "cbshub"
      ? `cbs-${activeCall.direction}-${activeCall.call.id}`
      : `win-${activeCall.notification.id}`;
  }, [activeCall]);

  useEffect(() => {
    if (!currentCallKey) {
      setMinimizedCallKey(null);
    }
  }, [currentCallKey]);

  const showExpandedCall = Boolean(
    activeCall && (minimizedCallKey !== currentCallKey || isHovered)
  );
  const isPinnedExpanded = Boolean(
    (activeCall && minimizedCallKey !== currentCallKey) || activeBanner
  );
  const isPinnedRef = useRef(false);
  isPinnedRef.current = isPinnedExpanded;

  // Auto-expande quando chegar chamada ou banner de notificação
  useEffect(() => {
    if (!isPinnedExpanded) return;
    invoke<boolean>("check_fullscreen")
      .then((fullscreen) => {
        if (!fullscreen) {
          setMode((prev) => (prev === "settings" ? "settings" : "expanded"));
        }
      })
      .catch(() => {
        setMode((prev) => (prev === "settings" ? "settings" : "expanded"));
      });
  }, [isPinnedExpanded, currentCallKey, activeBanner?.id]);

  // Quando o alerta temporário ou chamada terminar e o mouse estiver fora, recolhe suavemente
  useEffect(() => {
    if (!isPinnedExpanded && !isHovered) {
      setMode((prev) => (prev === "settings" ? "settings" : "collapsed"));
    }
  }, [isPinnedExpanded, isHovered]);

  // Timer do banner de notificação (pausa enquanto o mouse estiver sobre a Ilha)
  useEffect(() => {
    if (!activeBanner || isHovered) return;
    const timer = window.setTimeout(() => {
      setActiveBanner(null);
    }, BANNER_AUTO_DISMISS_MS);
    return () => window.clearTimeout(timer);
  }, [activeBanner, isHovered]);

  // A aba cbsHUB só aparece na barra quando houver uma ligação ativa (sem criar aba de notificações)
  const visibleTabs = useMemo(
    () =>
      ALL_TABS.filter((t) =>
        t.id === "cbshub" ? hasActiveCbsHubCall : settings.enabledTabs[t.id]
      ),
    [settings.enabledTabs, hasActiveCbsHubCall]
  );

  // Ao iniciar uma chamada, foca automaticamente a aba cbsHUB; ao encerrar, volta para a primeira aba visível
  useEffect(() => {
    if (hasActiveCbsHubCall && !prevInCallRef.current) {
      setActiveTab("cbshub");
      setDrawerOpen(false);
      setActiveBanner(null);
    }
    prevInCallRef.current = hasActiveCbsHubCall;
  }, [hasActiveCbsHubCall]);

  useEffect(() => {
    const isStillVisible = visibleTabs.some((t) => t.id === activeTab);
    if (visibleTabs.length > 0 && !isStillVisible) {
      setActiveTab(visibleTabs[0].id);
    }
  }, [visibleTabs, activeTab]);

  useEffect(() => {
    const modeCode = mode === "settings" ? 2 : mode === "expanded" ? 1 : 0;
    invoke("set_island_mode", { mode: modeCode }).catch(() => {});
  }, [mode]);

  // Liga o medidor WASAPI no Rust SOMENTE quando houver música tocando e barrinhas ativas (0% CPU em idle)
  useEffect(() => {
    const shouldMeter = Boolean(media?.is_playing && settings.showAudioBars);
    invoke("set_audio_meter_active", { active: shouldMeter }).catch(() => {});
    if (!shouldMeter) setAudioPeak(0);
  }, [media?.is_playing, settings.showAudioBars]);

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
    invoke<CbsHubState>("get_cbshub_state")
      .then(setCbshub)
      .catch(() => {});
    invoke<IslandNotification[]>("get_notifications")
      .then(setNotifications)
      .catch(() => {});
    invoke<NotificationListenerStatus>("get_notification_listener_status")
      .then(setListenerStatus)
      .catch(() => {});
    refreshClipboard();

    const unlistenHover = listen<boolean>("island-hover", (event) => {
      isHoveredRef.current = event.payload;
      setIsHovered(event.payload);
      if (event.payload) {
        setMode((prev) => (prev === "settings" ? "settings" : "expanded"));
      } else if (!isPinnedRef.current) {
        setDrawerOpen(false);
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

    const unlistenPeak = listen<number>("audio-peak", (event) => {
      setAudioPeak(event.payload);
    });

    const unlistenCbsHub = listen<CbsHubState>("cbshub-updated", (event) => {
      setCbshub(event.payload);
    });

    const unlistenNotifList = listen<IslandNotification[]>(
      "notifications-updated",
      (event) => {
        setNotifications(event.payload);
      }
    );

    const unlistenNotifReceived = listen<IslandNotification>(
      "notification-received",
      (event) => {
        if (!settingsRef.current.enableNotifications) return;
        const incoming = event.payload;
        if (incoming.kind !== "call") {
          setActiveBanner(incoming);
        }
      }
    );

    const unlistenNotifRemoved = listen<string>(
      "notification-removed",
      (event) => {
        setActiveBanner((prev) => (prev?.id === event.payload ? null : prev));
      }
    );

    return () => {
      unlistenHover.then((fn) => fn());
      unlistenClip.then((fn) => fn());
      unlistenMedia.then((fn) => fn());
      unlistenPeak.then((fn) => fn());
      unlistenCbsHub.then((fn) => fn());
      unlistenNotifList.then((fn) => fn());
      unlistenNotifReceived.then((fn) => fn());
      unlistenNotifRemoved.then((fn) => fn());
    };
  }, [refreshClipboard]);

  const updateSettings = (next: IslandSettings) => {
    setSettings(next);
    saveSettings(next);
    if (!next.enableNotifications) {
      setActiveBanner(null);
      setDrawerOpen(false);
    }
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

  const handleFocusNotification = useCallback((id: string) => {
    setActiveBanner((prev) => (prev?.id === id ? null : prev));
    setDrawerOpen(false);
    invoke("focus_notification", { id }).catch(() => {});
    if (!isHoveredRef.current) {
      setMode("collapsed");
    }
  }, []);

  const handleDismissNotification = useCallback((id: string) => {
    setActiveBanner((prev) => (prev?.id === id ? null : prev));
    invoke("dismiss_notification", { id }).catch(() => {});
  }, []);

  const handleClearNotifications = useCallback(() => {
    setActiveBanner(null);
    invoke("clear_notifications").catch(() => {});
  }, []);

  const handleAcceptCall = useCallback(() => {
    if (!activeCall) return;
    if (activeCall.origin === "cbshub") {
      invoke("cbshub_command", { action: "accept_call" }).catch(() => {});
    } else {
      invoke("trigger_notification_action", {
        id: activeCall.notification.id,
        action: "accept",
      }).catch(() => {});
    }
  }, [activeCall]);

  const handleDeclineCall = useCallback(() => {
    if (!activeCall) return;
    if (activeCall.origin === "cbshub") {
      const action =
        activeCall.direction === "incoming" ? "reject_call" : "cancel_call";
      invoke("cbshub_command", { action }).catch(() => {});
    } else {
      invoke("trigger_notification_action", {
        id: activeCall.notification.id,
        action: "decline",
      }).catch(() => {});
    }
  }, [activeCall]);

  const handleOpenCallApp = useCallback(() => {
    if (!activeCall) return;
    if (activeCall.origin === "cbshub") {
      invoke("cbshub_command", { action: "focus_window" }).catch(() => {});
    } else {
      invoke("focus_notification", { id: activeCall.notification.id }).catch(
        () => {}
      );
    }
  }, [activeCall]);

  const handleMinimizeCall = useCallback(() => {
    if (currentCallKey) {
      setMinimizedCallKey(currentCallKey);
      setMode("collapsed");
    }
  }, [currentCallKey]);

  const activeSpeaker = cbshub.participants.find((p) => p.speaking);
  const overlayActive = Boolean(showExpandedCall || activeBanner || drawerOpen);

  const surfaceClass = isDark
    ? "bg-black text-white border border-white/10 shadow-[0_14px_40px_rgba(0,0,0,0.7)]"
    : "bg-white text-neutral-950 border border-black/10 shadow-[0_14px_40px_rgba(0,0,0,0.18)]";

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
          className={`pointer-events-auto relative w-[440px] h-[378px] overflow-hidden transition-colors duration-200 ${surfaceClass}`}
        >
          {/* Estado Recolhido — Prioridade: Chamada tocando > Chamada ativa cbsHUB > Mídia */}
          <m.div
            animate={{
              opacity: mode === "collapsed" ? 1 : 0,
              scale: mode === "collapsed" ? 1 : 0.92,
            }}
            transition={{ duration: 0.14 }}
            className="absolute top-0 left-[126px] w-[188px] h-[36px] flex items-center justify-between gap-2 px-3"
            style={{ pointerEvents: mode === "collapsed" ? "auto" : "none" }}
          >
            {activeCall ? (
              <>
                <div className="flex items-center gap-2 min-w-0">
                  <PhoneCall className="w-3.5 h-3.5 text-[#34C759] shrink-0 animate-pulse" />
                  <span className="text-[11.5px] font-medium tracking-[-0.015em] truncate">
                    {activeCall.origin === "cbshub"
                      ? activeCall.call.peer_name
                      : activeCall.notification.title}
                  </span>
                </div>
                <span className="text-[10px] font-semibold text-[#34C759] shrink-0">
                  {activeCall.direction === "incoming" ? "Atender" : "Chamando"}
                </span>
              </>
            ) : hasActiveCbsHubCall ? (
              <>
                <div className="flex items-center gap-2 min-w-0">
                  {cbshub.muted ? (
                    <MicOff className="w-3.5 h-3.5 text-[#FF453A] shrink-0" />
                  ) : (
                    <Phone className="w-3.5 h-3.5 text-[#34C759] shrink-0" />
                  )}
                  <span className="text-[11.5px] font-medium tracking-[-0.015em] truncate">
                    {activeSpeaker
                      ? activeSpeaker.name
                      : cbshub.room_name || "cbsHUB"}
                  </span>
                </div>
                <div className="flex items-center gap-1.5 shrink-0">
                  {activeSpeaker && (
                    <span className="h-2 w-2 rounded-full bg-[#34C759]" />
                  )}
                  <span className="text-[10.5px] font-semibold tabular-nums text-[#34C759]">
                    {cbshub.participants.length || 1}
                  </span>
                </div>
              </>
            ) : (
              <>
                <div className="flex items-center gap-2 min-w-0">
                  {media?.thumbnail_base64 ? (
                    <img
                      src={`data:image/png;base64,${media.thumbnail_base64}`}
                      alt=""
                      className="w-5 h-5 rounded-[6px] object-cover shrink-0"
                    />
                  ) : (
                    <span
                      className={`h-2 w-2 rounded-full shrink-0 ${
                        media?.is_playing
                          ? "bg-[#34C759]"
                          : notifications.length > 0 &&
                            settings.enableNotifications
                          ? "bg-[#0A84FF]"
                          : "bg-neutral-500"
                      }`}
                    />
                  )}
                  <span className="text-[11.5px] font-medium tracking-[-0.015em] truncate">
                    {media?.title ? media.title : "Dynamic Island"}
                  </span>
                </div>

                <div className="flex items-center gap-1.5 shrink-0">
                  {notifications.length > 0 &&
                    settings.enableNotifications &&
                    Boolean(media?.thumbnail_base64) && (
                      <span className="h-1.5 w-1.5 rounded-full bg-[#0A84FF]" />
                    )}
                  {settings.showAudioBars && media?.title && (
                    <AudioBars
                      isPlaying={media.is_playing}
                      peak={audioPeak}
                      compact
                    />
                  )}
                </div>
              </>
            )}
          </m.div>

          {/* Estado Expandido (440x204px) */}
          <m.div
            animate={{
              opacity: mode === "expanded" ? 1 : 0,
              scale: mode === "expanded" ? 1 : 0.96,
              y: mode === "expanded" ? 0 : -6,
            }}
            transition={SPRING_TRANSITION}
            className="absolute top-0 left-0 w-[440px] h-[204px] px-4 pt-3.5 pb-3.5 flex flex-col justify-between"
            style={{
              pointerEvents: mode === "expanded" ? "auto" : "none",
            }}
          >
            <div className="flex items-center justify-between gap-1.5">
              <div className="flex items-center gap-1">
                {visibleTabs.map((tab) => {
                  const isActive = !overlayActive && activeTab === tab.id;
                  const showLiveDot = tab.id === "cbshub" && hasActiveCbsHubCall;
                  return (
                    <button
                      key={tab.id}
                      onClick={() => {
                        setActiveTab(tab.id);
                        setDrawerOpen(false);
                        setActiveBanner(null);
                      }}
                      className={`flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium tracking-[-0.01em] transition-colors ${
                        isActive
                          ? isDark
                            ? "bg-white text-black"
                            : "bg-black text-white"
                          : isDark
                          ? "text-white/55 hover:bg-white/10 hover:text-white"
                          : "text-black/55 hover:bg-black/8 hover:text-black"
                      }`}
                    >
                      {showLiveDot && (
                        <span className="h-1.5 w-1.5 rounded-full bg-[#34C759]" />
                      )}
                      {tab.label}
                    </button>
                  );
                })}
              </div>

              <div className="flex items-center gap-0.5">
                {settings.enableNotifications && (
                  <button
                    onClick={() => {
                      setActiveBanner(null);
                      setDrawerOpen((prev) => !prev);
                      invoke<NotificationListenerStatus>(
                        "get_notification_listener_status"
                      )
                        .then(setListenerStatus)
                        .catch(() => {});
                    }}
                    className={`relative p-1.5 rounded-full transition-colors ${
                      drawerOpen
                        ? isDark
                          ? "bg-white text-black"
                          : "bg-black text-white"
                        : isDark
                        ? "text-white/55 hover:bg-white/10 hover:text-white"
                        : "text-black/55 hover:bg-black/8 hover:text-black"
                    }`}
                    title={
                      notifications.length > 0
                        ? `Notificações (${notifications.length})`
                        : "Notificações recentes"
                    }
                    aria-label="Notificações recentes"
                  >
                    <Bell className="w-3.5 h-3.5" />
                    {notifications.length > 0 && !drawerOpen && (
                      <span className="absolute top-1 right-1 w-1.5 h-1.5 rounded-full bg-[#0A84FF]" />
                    )}
                  </button>
                )}

                <button
                  onClick={cycleTheme}
                  className={`p-1.5 rounded-full transition-colors ${
                    isDark
                      ? "text-white/55 hover:bg-white/10 hover:text-white"
                      : "text-black/55 hover:bg-black/8 hover:text-black"
                  }`}
                  title={`Tema: ${settings.theme}`}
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
                      ? "text-white/55 hover:bg-white/10 hover:text-white"
                      : "text-black/55 hover:bg-black/8 hover:text-black"
                  }`}
                  title="Ajustes"
                >
                  <Settings className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>

            <div className="flex-1 mt-2 min-h-0">
              {showExpandedCall && activeCall ? (
                <NotificationOverlay
                  view="call"
                  callInfo={activeCall}
                  isDark={isDark}
                  onAccept={handleAcceptCall}
                  onDecline={handleDeclineCall}
                  onOpenApp={handleOpenCallApp}
                  onMinimize={handleMinimizeCall}
                />
              ) : activeBanner ? (
                <NotificationOverlay
                  view="banner"
                  notification={activeBanner}
                  isDark={isDark}
                  onFocusNotification={handleFocusNotification}
                  onDismissNotification={handleDismissNotification}
                />
              ) : drawerOpen ? (
                <NotificationOverlay
                  view="drawer"
                  notifications={notifications}
                  status={listenerStatus}
                  isDark={isDark}
                  onFocusNotification={handleFocusNotification}
                  onDismissNotification={handleDismissNotification}
                  onClearAll={handleClearNotifications}
                />
              ) : (
                <>
                  {activeTab === "media" && (
                    <MediaWidget
                      media={media}
                      isDark={isDark}
                      isExpanded={mode === "expanded"}
                      showAudioBars={settings.showAudioBars}
                      audioPeak={audioPeak}
                    />
                  )}
                  {activeTab === "cbshub" && hasActiveCbsHubCall && (
                    <CbsHubWidget state={cbshub} isDark={isDark} />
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
                </>
              )}
            </div>
          </m.div>

          {/* Estado Ajustes Integrado (440x378px) */}
          <m.div
            animate={{
              opacity: mode === "settings" ? 1 : 0,
              scale: mode === "settings" ? 1 : 0.96,
              y: mode === "settings" ? 0 : 8,
            }}
            transition={SPRING_TRANSITION}
            className="absolute top-0 left-0 w-[440px] h-[378px] p-4"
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
