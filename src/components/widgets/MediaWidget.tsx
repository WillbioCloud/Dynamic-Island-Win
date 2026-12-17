import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Music, Pause, Play, SkipBack, SkipForward } from "lucide-react";
import { AudioBars } from "../island/AudioBars";
import type { MediaInfo } from "../../types/island";

interface MediaWidgetProps {
  media: MediaInfo | null;
  isDark: boolean;
  isExpanded: boolean;
  showAudioBars: boolean;
}

function formatTime(secs: number): string {
  if (!Number.isFinite(secs) || secs <= 0) return "0:00";
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return `${m}:${String(s).padStart(2, "0")}`;
}

export function MediaWidget({
  media,
  isDark,
  isExpanded,
  showAudioBars,
}: MediaWidgetProps) {
  const [localPos, setLocalPos] = useState(0);
  const barRef = useRef<HTMLDivElement | null>(null);

  // Sincroniza posição quando o GSMTC envia atualização
  useEffect(() => {
    setLocalPos(media?.position_secs ?? 0);
  }, [media?.position_secs, media?.title]);

  // Avança o contador visual de 1s em 1s APENAS quando o painel está aberto e tocando (0% CPU em idle)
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

  const mutedText = isDark ? "text-neutral-400" : "text-neutral-500";
  const btnHover = isDark ? "hover:bg-white/10" : "hover:bg-black/10";
  const primaryBtn = isDark
    ? "bg-white text-black hover:bg-neutral-200"
    : "bg-black text-white hover:bg-neutral-800";

  if (!media || !media.title) {
    return (
      <div className={`flex items-center gap-3 h-full ${mutedText}`}>
        <div
          className={`w-12 h-12 rounded-xl flex items-center justify-center ${
            isDark ? "bg-neutral-900" : "bg-neutral-100"
          }`}
        >
          <Music className="w-5 h-5 opacity-60" />
        </div>
        <div className="text-xs">
          <p className={`font-medium ${isDark ? "text-white" : "text-black"}`}>
            Nenhuma mídia ativa
          </p>
          <p className="opacity-80">Toque algo no Spotify ou navegador</p>
        </div>
      </div>
    );
  }

  const progressRatio =
    media.duration_secs > 0
      ? Math.min(Math.max(localPos / media.duration_secs, 0), 1)
      : 0;

  return (
    <div className="flex flex-col justify-between h-full">
      {/* Linha superior: Capa + Título/Artista + Waveform + Controles */}
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0">
          <div className="relative shrink-0">
            {media.thumbnail_base64 ? (
              <img
                src={`data:image/png;base64,${media.thumbnail_base64}`}
                alt={media.title}
                className="w-12 h-12 rounded-xl object-cover shadow-md"
              />
            ) : (
              <div
                className={`w-12 h-12 rounded-xl flex items-center justify-center ${
                  isDark ? "bg-neutral-900" : "bg-neutral-100"
                }`}
              >
                <Music className="w-5 h-5 opacity-70" />
              </div>
            )}
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <p className="text-sm font-semibold truncate leading-tight">
                {media.title}
              </p>
              {showAudioBars && (
                <AudioBars isPlaying={media.is_playing} isDark={isDark} compact />
              )}
            </div>
            <p className={`text-xs truncate mt-0.5 ${mutedText}`}>
              {media.artist || media.album || "Mídia do Windows"}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-1 shrink-0">
          <button
            onClick={() => sendAction("previous")}
            className={`p-1.5 rounded-full transition-colors ${btnHover}`}
            aria-label="Anterior"
          >
            <SkipBack className="w-4 h-4" />
          </button>
          <button
            onClick={() => sendAction("play_pause")}
            className={`p-2 rounded-full transition-colors ${primaryBtn}`}
            aria-label={media.is_playing ? "Pausar" : "Reproduzir"}
          >
            {media.is_playing ? (
              <Pause className="w-4 h-4 fill-current" />
            ) : (
              <Play className="w-4 h-4 fill-current ml-0.5" />
            )}
          </button>
          <button
            onClick={() => sendAction("next")}
            className={`p-1.5 rounded-full transition-colors ${btnHover}`}
            aria-label="Próxima"
          >
            <SkipForward className="w-4 h-4" />
          </button>
        </div>
      </div>

      {/* Barra de progresso interativa (Seekbar GPU-only via scaleX) */}
      <div className="flex items-center gap-2.5 mt-2">
        <span className={`text-[10px] font-mono tabular-nums w-8 ${mutedText}`}>
          {formatTime(localPos)}
        </span>
        <div
          ref={barRef}
          onClick={handleSeek}
          className="group relative flex-1 h-4 flex items-center cursor-pointer"
          title="Clique para avançar/voltar na faixa"
        >
          <div
            className={`w-full h-1.5 rounded-full overflow-hidden ${
              isDark ? "bg-neutral-800" : "bg-neutral-200"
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
        <span
          className={`text-[10px] font-mono tabular-nums w-8 text-right ${mutedText}`}
        >
          {formatTime(media.duration_secs)}
        </span>
      </div>
    </div>
  );
}
