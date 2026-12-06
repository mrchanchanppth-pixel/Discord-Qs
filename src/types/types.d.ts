export interface GameExecutable {
  is_launcher: boolean;
  name: string;
  os: string;
  filename?: string;
  path?: string;
  segments?: number;
  is_running?: boolean;
  is_installed?: boolean;
}

export interface GameThirdPartySku {
  distributor: string;
  id: string | null;
}

export interface Game {
  uid?: string;
  id: string;
  name: string;
  executables: GameExecutable[];
  aliases?: string[];
  themes?: string[];
  third_party_skus?: GameThirdPartySku[];
  is_running?: boolean;
  is_installed?: boolean;
  is_custom?: boolean;
}

export interface GameActionsProvider {
  canPlayGame: (game: Game | null) => boolean;
  isGameInstalled: (game: Game | null) => boolean;
  isExecutableRunning: (executable: GameExecutable) => boolean;
  isGameExecutableInstalled: (executable: GameExecutable) => boolean;
}

export interface TokenStatus {
  has_token: boolean;
  masked_preview: string;
}

export type SpoofConnectionState =
  | 'disconnected'
  | 'connecting'
  | 'connected'
  | 'reconnecting'
  | 'error';

export interface Ps5SpoofStatus {
  state: SpoofConnectionState;
  is_active: boolean;
  app_id: string | null;
  game_name: string | null;
  started_at_ms: number | null;
  username: string | null;
  error: string | null;
}

export interface UpdateCheckInfo {
  update_available: boolean;
  current_version: string;
  latest_tag: string | null;
  latest_version: string | null;
  release_name: string | null;
  release_notes: string | null;
  release_url: string;
  published_at: string | null;
}
