import type { IslandSettings } from "../types/island";

const STORAGE_KEY = "dynamic-island-settings-v1";

export const DEFAULT_SETTINGS: IslandSettings = {
  theme: "system",
  enabledTabs: {
    media: true,
    cbshub: true,
    clipboard: true,
    timer: true,
    system: true,
  },
  topOffset: 8,
  showAudioBars: true,
  enableNotifications: true,
};

export function loadSettings(): IslandSettings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_SETTINGS;
    const parsed = JSON.parse(raw) as Partial<IslandSettings>;
    return {
      ...DEFAULT_SETTINGS,
      ...parsed,
      enabledTabs: {
        ...DEFAULT_SETTINGS.enabledTabs,
        ...(parsed.enabledTabs ?? {}),
      },
    };
  } catch {
    return DEFAULT_SETTINGS;
  }
}

export function saveSettings(settings: IslandSettings): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // ignore storage quota errors
  }
}
