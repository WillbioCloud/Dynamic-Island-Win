import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Pin, Clipboard as ClipboardIcon } from "lucide-react";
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
    await invoke("copy_clipboard_item", { id });
    setCopiedId(id);
    setTimeout(() => setCopiedId(null), 1200);
  };

  const handleTogglePin = async (e: React.MouseEvent, id: number) => {
    e.stopPropagation();
    await invoke("toggle_pin_clipboard_item", { id });
    onRefresh();
  };

  if (items.length === 0) {
    return (
      <div
        className={`flex items-center gap-2.5 h-full text-xs ${
          isDark ? "text-neutral-400" : "text-neutral-500"
        }`}
      >
        <ClipboardIcon className="w-4 h-4 opacity-70" />
        <span>Copie qualquer texto para aparecer aqui (zero polling).</span>
      </div>
    );
  }

  return (
    <div className="island-scroll flex flex-col gap-1.5 h-[108px] overflow-y-auto pr-1">
      {items.map((item) => (
        <div
          key={item.id}
          onClick={() => handleCopy(item.id)}
          className={`group flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg cursor-pointer transition-colors ${
            isDark
              ? "bg-neutral-900 hover:bg-neutral-800"
              : "bg-neutral-100 hover:bg-neutral-200"
          }`}
        >
          <span className="text-xs truncate flex-1">{item.content}</span>
          <div className="flex items-center gap-1 shrink-0">
            {copiedId === item.id && (
              <Check className="w-3.5 h-3.5 text-emerald-500" />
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
      ))}
    </div>
  );
}
