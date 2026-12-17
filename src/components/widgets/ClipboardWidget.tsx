import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Pin, Clipboard as ClipboardIcon, Image as ImageIcon } from "lucide-react";
import type { ClipboardItem } from "../../types/island";

interface ClipboardWidgetProps {
  items: ClipboardItem[];
  onRefresh: () => void;
  isDark: boolean;
}

export function ClipboardWidget({
  items,
  onRefresh,
  isDark,
}: ClipboardWidgetProps) {
  const [copiedId, setCopiedId] = useState<number | null>(null);

  const handleCopy = async (id: number) => {
    await invoke("copy_clipboard_item", { id }).catch(() => {});
    setCopiedId(id);
    setTimeout(() => setCopiedId(null), 1200);
  };

  const handleTogglePin = async (e: React.MouseEvent, id: number) => {
    e.stopPropagation();
    await invoke("toggle_pin_clipboard_item", { id }).catch(() => {});
    onRefresh();
  };

  if (items.length === 0) {
    return (
      <div
        className={`flex items-center gap-2.5 h-full text-xs ${
          isDark ? "text-neutral-400" : "text-neutral-500"
        }`}
      >
        <ClipboardIcon className="w-4 h-4 opacity-70 shrink-0" />
        <span>Copie qualquer texto ou imagem para aparecer aqui (zero polling).</span>
      </div>
    );
  }

  return (
    <div className="island-scroll flex flex-col gap-1.5 h-[132px] overflow-y-auto pr-1">
      {items.map((item) => {
        const isImage = item.kind === "image" && Boolean(item.image_data_url);
        return (
          <div
            key={item.id}
            onClick={() => handleCopy(item.id)}
            className={`group flex items-center justify-between gap-2.5 px-2.5 py-1.5 rounded-xl cursor-pointer transition-colors ${
              isDark
                ? "bg-white/7 hover:bg-white/12"
                : "bg-black/5 hover:bg-black/10"
            }`}
          >
            {isImage ? (
              <div className="flex items-center gap-2.5 min-w-0 flex-1">
                <img
                  src={item.image_data_url!}
                  alt={item.content}
                  className="w-12 h-8 rounded-md object-cover shrink-0 border border-white/10 bg-black/30"
                />
                <div className="min-w-0 flex flex-col">
                  <span className="text-[11.5px] font-medium truncate flex items-center gap-1">
                    <ImageIcon className="w-3 h-3 opacity-60 shrink-0" />
                    {item.content}
                  </span>
                  <span
                    className={`text-[10px] ${
                      isDark ? "text-white/45" : "text-black/45"
                    }`}
                  >
                    Clique para copiar imagem
                  </span>
                </div>
              </div>
            ) : (
              <span className="text-xs truncate flex-1">{item.content}</span>
            )}

            <div className="flex items-center gap-1 shrink-0">
              {copiedId === item.id && (
                <Check className="w-3.5 h-3.5 text-[#34C759]" />
              )}
              <button
                onClick={(e) => handleTogglePin(e, item.id)}
                className={`p-1 rounded transition-colors ${
                  item.pinned
                    ? "text-amber-400"
                    : isDark
                    ? "text-neutral-500 hover:text-white"
                    : "text-neutral-400 hover:text-black"
                }`}
                title={item.pinned ? "Desafixar" : "Fixar"}
              >
                <Pin className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        );
      })}
    </div>
  );
}
