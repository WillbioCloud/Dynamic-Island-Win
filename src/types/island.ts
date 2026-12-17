export type IslandTab = "media" | "clipboard" | "timer" | "system";
export type ThemePreference = "system" | "dark" | "light";

export interface MediaInfo {
  title: string;
  artist: string;
  album: string;
  is_playing: boolean;
  app_id: string;
  thumbnail_base64: string | null;
  position_secs: number;
  duration_secs: number;
}

export interface ClipboardItem {
  id: number;
  content: string;
  pinned: boolean;
}

export interface SystemStats {
  cpu_percent: number;
  ram_used_gb: number;
  ram_total_gb: number;
  ram_percent: number;
}

export interface IslandSettings {
  theme: ThemePreference;
  enabledTabs: Record<IslandTab, boolean>;
  topOffset: number;
  showAudioBars: boolean;
}
