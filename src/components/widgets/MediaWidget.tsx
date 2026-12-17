import { invoke } from "@tauri-apps/api/core";
import { Music, Pause, Play, SkipBack, SkipForward } from "lucide-react";
import type { MediaInfo } from "../../types/island";

interface MediaWidgetProps {
  media: MediaInfo | null;
  isDark: boolean;
}

export function MediaWidget({ media, isDark }: MediaWidgetProps) {
  const sendAction = (action: "play_pause" | "next" | "previous") => {
    invoke("media_control", { action }).catch(() => {});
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

  return (
    <div className="flex items-center justify-between gap-3 h-full">
      <div className="flex items-center gap-3 min-w-0">
        {media.thumbnail_base64 ? (
          <img
            src={`data:image/png;base64,${media.thumbnail_base64}`}
            alt={media.title}
            className="w-12 h-12 rounded-xl object-cover shrink-0"
          />
        ) : (
          <div
            className={`w-12 h-12 rounded-xl flex items-center justify-center shrink-0 ${
              isDark ? "bg-neutral-900" : "bg-neutral-100"
            }`}
          >
            <Music className="w-5 h-5 opacity-70" />
          </div>
        )}
        <div className="min-w-0">
          <p className="text-sm font-semibold truncate leading-tight">
            {media.title}
          </p>
          <p className={`text-xs truncate mt-0.5 ${mutedText}`}>
            {media.artist || media.album || "Mídia do Windows"}
          </p>
        </div>
      </div>

      <div className="flex items-center gap-1.5 shrink-0">
        <button
          onClick={() => sendAction("previous")}
          className={`p-2 rounded-full transition-colors ${btnHover}`}
          aria-label="Anterior"
        >
          <SkipBack className="w-4 h-4" />
        </button>
        <button
          onClick={() => sendAction("play_pause")}
          className={`p-2.5 rounded-full transition-colors ${primaryBtn}`}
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
          className={`p-2 rounded-full transition-colors ${btnHover}`}
          aria-label="Próxima"
        >
          <SkipForward className="w-4 h-4" />
        </button>
      </div>
    </div>
  );
}
