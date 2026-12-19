export type IslandTab = "media" | "cbshub" | "clipboard" | "timer" | "system";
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
  kind: "text" | "image";
  content: string;
  image_data_url?: string | null;
  width?: number | null;
  height?: number | null;
  pinned: boolean;
}

export interface SystemStats {
  cpu_percent: number;
  ram_used_gb: number;
  ram_total_gb: number;
  ram_percent: number;
}

export interface CbsHubParticipant {
  id: string;
  name: string;
  avatar: string | null;
  speaking: boolean;
  muted: boolean;
  deafened: boolean;
  screen_sharing: boolean;
}

export interface CbsHubRingingCall {
  id: string;
  peer_name: string;
  avatar_color: string | null;
  with_video: boolean;
  channel_id: string | null;
}

export interface CbsHubMessagePreview {
  sender: string;
  text: string;
  channel: string | null;
  timestamp: number;
}

export interface CbsHubState {
  connected: boolean;
  in_call: boolean;
  room_name: string;
  muted: boolean;
  deafened: boolean;
  screen_sharing: boolean;
  participants: CbsHubParticipant[];
  last_message: CbsHubMessagePreview | null;
  incoming_call: CbsHubRingingCall | null;
  outgoing_call: CbsHubRingingCall | null;
}

export interface IslandNotification {
  id: string;
  winrt_id: number | null;
  source: "windows" | "cbshub";
  kind: "notification" | "call";
  app_name: string;
  aumid: string;
  title: string;
  body: string;
  icon_base64: string | null;
  timestamp: number;
  can_accept_decline: boolean;
  accept_label: string | null;
  decline_label: string | null;
}

export interface NotificationListenerStatus {
  engine: string;
  winrt_access: string;
  uia_active: boolean;
}

export interface IslandSettings {
  theme: ThemePreference;
  enabledTabs: Record<IslandTab, boolean>;
  topOffset: number;
  showAudioBars: boolean;
  enableNotifications: boolean;
}
