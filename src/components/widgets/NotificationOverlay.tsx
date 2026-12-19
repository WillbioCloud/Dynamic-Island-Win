import {
  BellOff,
  ChevronUp,
  ExternalLink,
  MessageSquare,
  Phone,
  PhoneCall,
  PhoneOff,
  Trash2,
  Video,
  X,
} from "lucide-react";
import type {
  CbsHubRingingCall,
  IslandNotification,
  NotificationListenerStatus,
} from "../../types/island";

export type ActiveCallDescriptor =
  | {
      origin: "cbshub";
      direction: "incoming" | "outgoing";
      call: CbsHubRingingCall;
    }
  | {
      origin: "windows";
      direction: "incoming";
      notification: IslandNotification;
    };

interface CallOverlayProps {
  view: "call";
  callInfo: ActiveCallDescriptor;
  isDark: boolean;
  onAccept: () => void;
  onDecline: () => void;
  onOpenApp: () => void;
  onMinimize: () => void;
}

interface BannerOverlayProps {
  view: "banner";
  notification: IslandNotification;
  isDark: boolean;
  onFocusNotification: (id: string) => void;
  onDismissNotification: (id: string) => void;
}

interface DrawerOverlayProps {
  view: "drawer";
  notifications: IslandNotification[];
  status: NotificationListenerStatus | null;
  isDark: boolean;
  onFocusNotification: (id: string) => void;
  onDismissNotification: (id: string) => void;
  onClearAll: () => void;
}

export type NotificationOverlayProps =
  | CallOverlayProps
  | BannerOverlayProps
  | DrawerOverlayProps;

function formatRelativeTime(unixSecs: number): string {
  if (!unixSecs) return "agora";
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - unixSecs);
  if (diff < 45) return "agora";
  if (diff < 3600) return `${Math.floor(diff / 60)}m`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h`;
  return `${Math.floor(diff / 86400)}d`;
}

function NotificationIcon({
  item,
  isDark,
  size = "md",
}: {
  item: Pick<IslandNotification, "icon_base64" | "source" | "app_name">;
  isDark: boolean;
  size?: "sm" | "md";
}) {
  const dim = size === "sm" ? "w-7 h-7 rounded-[9px]" : "w-10 h-10 rounded-2xl";

  if (item.icon_base64) {
    return (
      <img
        src={`data:image/png;base64,${item.icon_base64}`}
        alt=""
        className={`${dim} object-cover shrink-0`}
      />
    );
  }

  if (item.source === "cbshub") {
    return (
      <div
        className={`${dim} flex items-center justify-center shrink-0 bg-[#34C759]/20 text-[#34C759] font-bold text-[11px]`}
      >
        CBS
      </div>
    );
  }

  const initials = (item.app_name || "W").slice(0, 2).toUpperCase();
  return (
    <div
      className={`${dim} flex items-center justify-center shrink-0 font-semibold text-[11px] ${
        isDark ? "bg-white/12 text-white" : "bg-black/8 text-black"
      }`}
    >
      {initials || <MessageSquare className="w-4 h-4" />}
    </div>
  );
}

export function NotificationOverlay(props: NotificationOverlayProps) {
  const { isDark } = props;
  const mutedText = isDark ? "text-white/55" : "text-black/55";
  const cardBg = isDark ? "bg-white/[0.07]" : "bg-black/[0.05]";
  const hoverCardBg = isDark
    ? "hover:bg-white/[0.12]"
    : "hover:bg-black/[0.08]";
  const btnNeutral = isDark
    ? "bg-white/10 hover:bg-white/18 text-white"
    : "bg-black/8 hover:bg-black/14 text-black";

  if (props.view === "call") {
    const { callInfo, onAccept, onDecline, onOpenApp, onMinimize } = props;
    const isIncoming = callInfo.direction === "incoming";

    const callerName =
      callInfo.origin === "cbshub"
        ? callInfo.call.peer_name
        : callInfo.notification.title || callInfo.notification.app_name;

    const subtitle =
      callInfo.origin === "cbshub"
        ? isIncoming
          ? callInfo.call.with_video
            ? "cbsHUB • Chamada de vídeo recebida"
            : "cbsHUB • Chamada de voz recebida"
          : "cbsHUB • Chamando…"
        : `${callInfo.notification.app_name || "Windows"} • ${
            callInfo.notification.body || "Chamada recebida"
          }`;

    const avatarColor =
      callInfo.origin === "cbshub" && callInfo.call.avatar_color
        ? callInfo.call.avatar_color
        : "#34C759";

    const initials = callerName.slice(0, 2).toUpperCase();
    const withVideo =
      callInfo.origin === "cbshub" && Boolean(callInfo.call.with_video);

    const acceptLabel =
      callInfo.origin === "windows" && callInfo.notification.accept_label
        ? callInfo.notification.accept_label
        : "Atender";

    const declineLabel =
      callInfo.origin === "windows" && callInfo.notification.decline_label
        ? callInfo.notification.decline_label
        : isIncoming
        ? "Recusar"
        : "Cancelar";

    return (
      <div className="flex flex-col justify-between h-full py-0.5">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-3 min-w-0">
            <div className="relative shrink-0">
              {callInfo.origin === "windows" &&
              callInfo.notification.icon_base64 ? (
                <img
                  src={`data:image/png;base64,${callInfo.notification.icon_base64}`}
                  alt=""
                  className="w-11 h-11 rounded-full object-cover ring-2 ring-[#34C759]/60"
                />
              ) : (
                <div
                  className="w-11 h-11 rounded-full flex items-center justify-center text-white font-bold text-[13px] shadow-md ring-2 ring-[#34C759]/60"
                  style={{ backgroundColor: avatarColor }}
                >
                  {initials}
                </div>
              )}
              <span className="absolute -bottom-0.5 -right-0.5 w-3.5 h-3.5 rounded-full bg-[#34C759] flex items-center justify-center">
                <PhoneCall className="w-2 h-2 text-black" />
              </span>
            </div>

            <div className="min-w-0">
              <p className="text-[14px] font-semibold tracking-[-0.02em] truncate leading-tight">
                {callerName}
              </p>
              <p className={`text-[11.5px] truncate mt-0.5 ${mutedText}`}>
                {subtitle}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-1 shrink-0">
            <button
              type="button"
              onClick={onOpenApp}
              className={`p-1.5 rounded-full transition-colors ${btnNeutral}`}
              title="Abrir aplicativo"
              aria-label="Abrir aplicativo"
            >
              <ExternalLink className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onClick={onMinimize}
              className={`p-1.5 rounded-full transition-colors ${btnNeutral}`}
              title="Recolher para a pílula"
              aria-label="Recolher chamada"
            >
              <ChevronUp className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        <div className="flex items-center gap-2.5 pt-1">
          <button
            type="button"
            onClick={onDecline}
            className="flex-1 flex items-center justify-center gap-1.5 py-2 rounded-full text-[12px] font-semibold bg-[#FF453A] hover:bg-[#FF3B30] text-white transition-transform active:scale-[0.98] cursor-pointer"
          >
            <PhoneOff className="w-3.5 h-3.5" />
            <span className="truncate">{declineLabel}</span>
          </button>

          {isIncoming && (
            <button
              type="button"
              onClick={onAccept}
              className="flex-1 flex items-center justify-center gap-1.5 py-2 rounded-full text-[12px] font-semibold bg-[#34C759] hover:bg-[#2FB850] text-white transition-transform active:scale-[0.98] cursor-pointer"
            >
              {withVideo ? (
                <Video className="w-3.5 h-3.5" />
              ) : (
                <Phone className="w-3.5 h-3.5" />
              )}
              <span className="truncate">{acceptLabel}</span>
            </button>
          )}
        </div>
      </div>
    );
  }

  if (props.view === "banner") {
    const { notification, onFocusNotification, onDismissNotification } = props;
    return (
      <div className="h-full flex flex-col justify-center">
        <div
          role="button"
          tabIndex={0}
          onClick={() => onFocusNotification(notification.id)}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              onFocusNotification(notification.id);
            }
          }}
          className={`group relative w-full h-full rounded-[20px] p-3 flex items-center gap-3 transition-colors cursor-pointer ${cardBg} ${hoverCardBg}`}
        >
          <NotificationIcon item={notification} isDark={isDark} size="md" />

          <div className="min-w-0 flex-1">
            <div className="flex items-center justify-between gap-2">
              <span
                className={`text-[10.5px] font-semibold uppercase tracking-[0.03em] truncate ${mutedText}`}
              >
                {notification.app_name || "Notificação"}
              </span>
              <span className={`text-[10px] tabular-nums shrink-0 ${mutedText}`}>
                {formatRelativeTime(notification.timestamp)}
              </span>
            </div>

            <p className="text-[13px] font-semibold tracking-[-0.015em] truncate mt-0.5">
              {notification.title}
            </p>

            {notification.body ? (
              <p className={`text-[11.5px] line-clamp-2 leading-snug mt-0.5 ${mutedText}`}>
                {notification.body}
              </p>
            ) : (
              <p className={`text-[11px] mt-0.5 ${mutedText}`}>
                Clique para focar o aplicativo
              </p>
            )}
          </div>

          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onDismissNotification(notification.id);
            }}
            className={`p-1.5 rounded-full shrink-0 opacity-70 hover:opacity-100 transition-opacity ${btnNeutral}`}
            title="Dispensar"
            aria-label="Dispensar notificação"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    );
  }

  // view === "drawer" (acessado pelo ícone de sino no cabeçalho do modo expandido, sem nova aba)
  const {
    notifications,
    status,
    onFocusNotification,
    onDismissNotification,
    onClearAll,
  } = props;

  return (
    <div className="flex flex-col h-full min-h-0">
      <div className="flex items-center justify-between gap-2 mb-1.5 shrink-0">
        <div className="flex items-center gap-2 min-w-0">
          <span className="text-[11.5px] font-semibold tracking-[-0.01em]">
            Notificações recentes
          </span>
          {status && (
            <span
              className={`text-[9.5px] px-1.5 py-0.5 rounded-full font-medium ${cardBg} ${mutedText}`}
            >
              {status.engine === "winrt+uia" ? "WinRT + UIA" : "Live UIA"}
            </span>
          )}
        </div>

        {notifications.length > 0 && (
          <button
            type="button"
            onClick={onClearAll}
            className={`flex items-center gap-1 px-2 py-0.5 rounded-full text-[10.5px] font-medium transition-colors cursor-pointer ${btnNeutral}`}
          >
            <Trash2 className="w-3 h-3" />
            Limpar
          </button>
        )}
      </div>

      {notifications.length === 0 ? (
        <div
          className={`flex-1 flex items-center justify-center gap-2 rounded-2xl ${cardBg} ${mutedText}`}
        >
          <BellOff className="w-4 h-4 opacity-65" />
          <span className="text-[11.5px]">Nenhuma notificação recente</span>
        </div>
      ) : (
        <div className="flex-1 overflow-y-auto space-y-1 pr-0.5 min-h-0">
          {notifications.map((item) => (
            <div
              key={item.id}
              role="button"
              tabIndex={0}
              onClick={() => onFocusNotification(item.id)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  onFocusNotification(item.id);
                }
              }}
              className={`flex items-center gap-2.5 px-2.5 py-1.5 rounded-xl transition-colors cursor-pointer ${cardBg} ${hoverCardBg}`}
            >
              <NotificationIcon item={item} isDark={isDark} size="sm" />

              <div className="min-w-0 flex-1">
                <div className="flex items-center justify-between gap-1.5">
                  <span className="text-[11.5px] font-semibold truncate">
                    {item.title}
                  </span>
                  <span
                    className={`text-[9.5px] tabular-nums shrink-0 ${mutedText}`}
                  >
                    {formatRelativeTime(item.timestamp)}
                  </span>
                </div>
                <p className={`text-[10.5px] truncate ${mutedText}`}>
                  {item.body ? `${item.app_name} • ${item.body}` : item.app_name}
                </p>
              </div>

              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onDismissNotification(item.id);
                }}
                className={`p-1 rounded-full shrink-0 opacity-60 hover:opacity-100 ${btnNeutral}`}
                title="Remover"
                aria-label="Remover notificação"
              >
                <X className="w-3 h-3" />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
