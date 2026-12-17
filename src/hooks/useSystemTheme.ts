import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { ThemePreference } from "../types/island";

/**
 * Lê o tema nativo do Windows (Dark/Light) via Tauri v2 + media query fallback,
 * permitindo também forçar preto sólido (Apple) ou branco sólido.
 */
export function useSystemTheme(preference: ThemePreference) {
  const [systemTheme, setSystemTheme] = useState<"dark" | "light">(() =>
    window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light"
  );

  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onMqChange = (e: MediaQueryListEvent) =>
      setSystemTheme(e.matches ? "dark" : "light");
    mq.addEventListener("change", onMqChange);

    let unlisten: (() => void) | undefined;
    const win = getCurrentWindow();

    win
      .theme()
      .then((t) => {
        if (t === "dark" || t === "light") setSystemTheme(t);
      })
      .catch(() => {});

    win
      .onThemeChanged(({ payload }) => {
        if (payload === "dark" || payload === "light") {
          setSystemTheme(payload);
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      mq.removeEventListener("change", onMqChange);
      if (unlisten) unlisten();
    };
  }, []);

  return preference === "system" ? systemTheme : preference;
}
