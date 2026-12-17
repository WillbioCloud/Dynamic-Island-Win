import { invoke } from "@tauri-apps/api/core";
import {
  ExternalLink,
  HeadphoneOff,
  Headphones,
  MessageSquare,
  Mic,
  MicOff,
  PhoneOff,
  Radio,
} from "lucide-react";
import type { CbsHubState } from "../../types/island";

interface CbsHubWidgetProps {
  state: CbsHubState;
  isDark: boolean;
}

type CbsHubAction =
  | "toggle_mute"
  | "toggle_deafen"
  | "leave_call"
  | "focus_window";

export function CbsHubWidget({ state, isDark }: CbsHubWidgetProps) {
  const sendCommand = (action: CbsHubAction) => {
    invoke("cbshub_command", { action }).catch(() => {});
  };

  const mutedText = isDark ? "text-white/50" : "text-black/50";
  const pillBg = isDark ? "bg-white/8" : "bg-black/6";
  const btnNeutral = isDark
    ? "bg-white/10 hover:bg-white/16 text-white"
    : "bg-black/8 hover:bg-black/14 text-black";

  if (!state.connected) {
    return (
      <div className={`flex items-center justify-between gap-3 h-full ${mutedText}`}>
        <div className="flex items-center gap-3 min-w-0">
          <div
            className={`w-11 h-11 rounded-2xl flex items-center justify-center shrink-0 ${pillBg}`}
          >
            <Radio className="w-5 h-5 opacity-55" />
          </div>
          <div className="min-w-0">
            <p
              className={`text-[13px] font-semibold tracking-[-0.015em] ${
                isDark ? "text-white" : "text-black"
              }`}
            >
              cbsHUB desconectado
            </p>
            <p className="text-[11.5px] opacity-80 truncate">
              Abra o cbsHUB Desktop para sincronizar chamadas
            </p>
          </div>
        </div>
        <span
          className={`text-[10px] font-mono px-2 py-1 rounded-full shrink-0 ${pillBg}`}
        >
          :47821
        </span>
      </div>
    );
  }

  if (!state.in_call) {
    return (
      <div className="flex flex-col justify-between h-full py-0.5">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5 min-w-0">
            <span className="h-2.5 w-2.5 rounded-full bg-[#34C759] shrink-0" />
            <div className="min-w-0">
              <p className="text-[13px] font-semibold tracking-[-0.015em] leading-tight">
                cbsHUB online
              </p>
              <p className={`text-[11.5px] truncate ${mutedText}`}>
                Fora de chamada no momento
              </p>
            </div>
          </div>

          <button
            onClick={() => sendCommand("focus_window")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-full text-[11.5px] font-medium transition-colors shrink-0 ${btnNeutral}`}
          >
            <ExternalLink className="w-3.5 h-3.5" />
            Abrir
          </button>
        </div>

        {state.last_message && (
          <div
            className={`flex items-center gap-2 px-3 py-2 rounded-2xl ${pillBg}`}
          >
            <MessageSquare className={`w-3.5 h-3.5 shrink-0 ${mutedText}`} />
            <p className="text-[11.5px] truncate">
              <span className="font-semibold">{state.last_message.sender}:</span>{" "}
              <span className={mutedText}>{state.last_message.text}</span>
            </p>
          </div>
        )}
      </div>
    );
  }

  const visibleParticipants = state.participants.slice(0, 4);
  const extraCount = Math.max(state.participants.length - 4, 0);

  return (
    <div className="flex flex-col justify-between h-full pt-0.5">
      {/* Linha 1: Sala ativa + contagem + botão Focar */}
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0">
          <span className="h-2.5 w-2.5 rounded-full bg-[#34C759] shrink-0 shadow-[0_0_8px_rgba(52,199,89,0.75)]" />
          <p className="text-[13.5px] font-semibold tracking-[-0.02em] truncate">
            {state.room_name || "Chamada cbsHUB"}
          </p>
          <span
            className={`text-[10.5px] font-medium tabular-nums px-2 py-0.5 rounded-full shrink-0 ${pillBg} ${mutedText}`}
          >
            {state.participants.length || 1} na call
          </span>
        </div>

        <button
          onClick={() => sendCommand("focus_window")}
          className={`p-1.5 rounded-full transition-colors shrink-0 ${btnNeutral}`}
          title="Focar janela do cbsHUB"
          aria-label="Focar cbsHUB"
        >
          <ExternalLink className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Linha 2: Participantes na chamada (destaque verde para quem está falando) */}
      <div className="flex items-center gap-1.5 overflow-hidden my-1">
        {visibleParticipants.length > 0 ? (
          <>
            {visibleParticipants.map((p) => (
              <div
                key={p.id}
                className={`flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium min-w-0 transition-colors ${
                  p.speaking
                    ? "bg-[#34C759]/20 text-[#34C759] ring-1 ring-[#34C759]/60"
                    : `${pillBg} ${isDark ? "text-white/80" : "text-black/80"}`
                }`}
              >
                <span
                  className={`h-1.5 w-1.5 rounded-full shrink-0 ${
                    p.speaking
                      ? "bg-[#34C759]"
                      : p.muted
                      ? "bg-[#FF453A]"
                      : isDark
                      ? "bg-white/35"
                      : "bg-black/35"
                  }`}
                />
                <span className="truncate max-w-[74px]">{p.name}</span>
              </div>
            ))}
            {extraCount > 0 && (
              <span className={`text-[11px] font-medium px-1.5 ${mutedText}`}>
                +{extraCount}
              </span>
            )}
          </>
        ) : (
          <span className={`text-[11.5px] ${mutedText}`}>
            Conectado à sala de voz
          </span>
        )}
      </div>

      {/* Linha 3: Controles rápidos estilo iOS Call */}
      <div className="flex items-center justify-between gap-2 pb-0.5">
        <div className="flex items-center gap-2">
          <button
            onClick={() => sendCommand("toggle_mute")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-full text-[11.5px] font-medium transition-colors active:scale-95 ${
              state.muted
                ? "bg-[#FF453A] text-white"
                : btnNeutral
            }`}
            aria-label={state.muted ? "Ativar microfone" : "Silenciar microfone"}
          >
            {state.muted ? (
              <MicOff className="w-3.5 h-3.5" />
            ) : (
              <Mic className="w-3.5 h-3.5" />
            )}
            {state.muted ? "Mutado" : "Mic"}
          </button>

          <button
            onClick={() => sendCommand("toggle_deafen")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-full text-[11.5px] font-medium transition-colors active:scale-95 ${
              state.deafened
                ? "bg-[#FF9F0A] text-black"
                : btnNeutral
            }`}
            aria-label={state.deafened ? "Ativar áudio" : "Ensurdecer"}
          >
            {state.deafened ? (
              <HeadphoneOff className="w-3.5 h-3.5" />
            ) : (
              <Headphones className="w-3.5 h-3.5" />
            )}
            {state.deafened ? "Surdo" : "Áudio"}
          </button>
        </div>

        <button
          onClick={() => sendCommand("leave_call")}
          className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-full text-[11.5px] font-semibold bg-[#FF453A] hover:bg-[#FF3B30] text-white transition-colors active:scale-95"
          aria-label="Sair da chamada"
        >
          <PhoneOff className="w-3.5 h-3.5" />
          Sair
        </button>
      </div>
    </div>
  );
}
