import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Music } from "lucide-react";
import { AudioBars } from "../island/AudioBars";
import type { MediaInfo } from "../../types/island";

interface MediaWidgetProps {
  media: MediaInfo | null;
  isDark: boolean;
  isExpanded: boolean;
  showAudioBars: boolean;
  audioPeak: number;
}

function formatTime(secs: number): string {
  if (!Number.isFinite(secs) || secs <= 0) return "0:00";
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return `${m}:${String(s).padStart(2, "0")}`;
}

/** Ícones sólidos no estilo exato do player da Dynamic Island da Apple */
function AppleRewindIcon() {
  return (
    <svg width="24" height="18" viewBox="0 0 24 18" fill="currentColor">
      <path d="M11.6 1.8c.7-.4 1.4.1 1.4.9v4.6l8.6-5.5c.7-.4 1.4.1 1.4.9v12.6c0 .8-.7 1.3-1.4.9L13 10.7v4.6c0 .8-.7 1.3-1.4.9L1.6 9.9c-.6-.4-.6-1.4 0-1.8l10-6.3z" />
    </svg>
  );
}

function AppleForwardIcon() {
  return (
    <svg width="24" height="18" viewBox="0 0 24 18" fill="currentColor">
      <path d="M12.4 1.8c-.7-.4-1.4.1-1.4.9v4.6L2.4 1.8C1.7 1.4 1 1.9 1 2.7v12.6c0 .8.7 1.3 1.4.9L11 10.7v4.6c0 .8.7 1.3 1.4.9l10-6.3c.6-.4.6-1.4 0-1.8l-10-6.3z" />
    </svg>
  );
}

function ApplePauseIcon() {
  return (
    <svg width="22" height="22" viewBox="0 0 22 22" fill="currentColor">
      <rect x="4" y="2.5" width="5" height="17" rx="1.6" />
      <rect x="13" y="2.5" width="5" height="17" rx="1.6" />
    </svg>
  );
}

function ApplePlayIcon() {
  return (
    <svg width="22" height="22" viewBox="0 0 22 22" fill="currentColor">
      <path d="M5.5 3.2c0-1.1 1.2-1.8 2.1-1.2l11.5 7.8c.8.5.8 1.8 0 2.4L7.6 20c-.9.6-2.1-.1-2.1-1.2V3.2z" />
    </svg>
  );
}

export function MediaWidget({
  media,
  isDark,
  isExpanded,
  showAudioBars,
  audioPeak,
}: MediaWidgetProps) {
  const [localPos, setLocalPos] = useState(0);
  const barRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setLocalPos(media?.position_secs ?? 0);
  }, [media?.position_secs, media?.title]);

  useEffect(() => {
    if (!isExpanded || !media?.is_playing || !media.duration_secs) return;
    const id = window.setInterval(() => {
      setLocalPos((prev) => Math.min(prev + 1, media.duration_secs));
    }, 1000);
    return () => window.clearInterval(id);
  }, [isExpanded, media?.is_playing, media?.duration_secs]);

  const sendAction = (action: "play_pause" | "next" | "previous") => {
    invoke("media_control", { action }).catch(() => {});
  };

  const handleSeek = (e: React.MouseEvent<HTMLDivElement>) => {
    if (!media || media.duration_secs <= 0 || !barRef.current) return;
    const rect = barRef.current.getBoundingClientRect();
    const ratio = Math.min(Math.max((e.clientX - rect.left) / rect.width, 0), 1);
    const targetSecs = ratio * media.duration_secs;
    setLocalPos(targetSecs);
    invoke("seek_media", { positionSecs: targetSecs }).catch(() => {});
  };

  const mutedText = isDark ? "text-white/50" : "text-black/50";

  if (!media || !media.title) {
    return (
      <div className={`flex items-center gap-3.5 h-full ${mutedText}`}>
        <div
          className={`w-12 h-12 rounded-2xl flex items-center justify-center ${
            isDark ? "bg-white/8" : "bg-black/6"
          }`}
        >
          <Music className="w-5 h-5 opacity-60" />
        </div>
        <div>
          <p className={`text-[13px] font-semibold tracking-tight ${isDark ? "text-white" : "text-black"}`}>
            Nenhuma mídia ativa
          </p>
          <p className="text-[12px] opacity-80">
            Reproduza algo no Spotify ou navegador
          </p>
        </div>
      </div>
    );
  }

  const progressRatio =
    media.duration_secs > 0
      ? Math.min(Math.max(localPos / media.duration_secs, 0), 1)
      : 0;
  const remainingSecs = Math.max(media.duration_secs - localPos, 0);

  return (
    <div className="flex flex-col justify-between h-full pt-0.5">
      {/* Linha 1: Capa 48px + Título/Artista + 6 barrinhas de áudio no canto direito (estilo Apple) */}
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0">
          {media.thumbnail_base64 ? (
            <img
              src={`data:image/png;base64,${media.thumbnail_base64}`}
              alt={media.title}
              className="w-12 h-12 rounded-[14px] object-cover shrink-0 shadow-lg"
            />
          ) : (
            <div
              className={`w-12 h-12 rounded-[14px] flex items-center justify-center shrink-0 ${
                isDark ? "bg-white/10" : "bg-black/8"
              }`}
            >
              <Music className="w-5 h-5 opacity-70" />
            </div>
          )}

          <div className="min-w-0">
            <p className="text-[14px] font-semibold tracking-[-0.02em] truncate leading-snug">
              {media.title}
            </p>
            <p className={`text-[12.5px] tracking-[-0.01em] truncate ${mutedText}`}>
              {media.artist || media.album || "Mídia do Windows"}
            </p>
          </div>
        </div>

        {showAudioBars && (
          <AudioBars isPlaying={media.is_playing} peak={audioPeak} />
        )}
      </div>

      {/* Linha 2: Barra de progresso full-width com tempo decorrido e restante negativo (-1:48) */}
      <div className="flex items-center gap-2.5 my-1">
        <span className={`text-[10.5px] font-medium tabular-nums w-8 ${mutedText}`}>
          {formatTime(localPos)}
        </span>
        <div
          ref={barRef}
          onClick={handleSeek}
          className="relative flex-1 h-4 flex items-center cursor-pointer group"
          title="Clique para avançar ou voltar"
        >
          <div
            className={`w-full h-[5px] rounded-full overflow-hidden transition-transform duration-150 group-hover:scale-y-125 ${
              isDark ? "bg-white/20" : "bg-black/15"
            }`}
          >
            <div
              className={`h-full w-full origin-left transition-transform duration-150 ${
                isDark ? "bg-white" : "bg-black"
              }`}
              style={{ transform: `scaleX(${progressRatio})` }}
            />
          </div>
        </div>
        <span className={`text-[10.5px] font-medium tabular-nums w-9 text-right ${mutedText}`}>
          -{formatTime(remainingSecs)}
        </span>
      </div>

      {/* Linha 3: Controles sólidos centralizados (exatamente como no iOS Dynamic Island) */}
      <div className="flex items-center justify-center gap-9 pb-0.5">
        <button
          onClick={() => sendAction("previous")}
          className="p-1.5 rounded-full opacity-90 hover:opacity-100 active:scale-90 transition-transform"
          aria-label="Anterior"
        >
          <AppleRewindIcon />
        </button>
        <button
          onClick={() => sendAction("play_pause")}
          className="p-1.5 rounded-full opacity-95 hover:opacity-100 active:scale-90 transition-transform"
          aria-label={media.is_playing ? "Pausar" : "Reproduzir"}
        >
          {media.is_playing ? <ApplePauseIcon /> : <ApplePlayIcon />}
        </button>
        <button
          onClick={() => sendAction("next")}
          className="p-1.5 rounded-full opacity-90 hover:opacity-100 active:scale-90 transition-transform"
          aria-label="Próxima"
        >
          <AppleForwardIcon />
        </button>
      </div>
    </div>
  );
}
