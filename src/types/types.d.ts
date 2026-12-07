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
  cover_image_hash?: string;
  icon_hash?: string;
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

export type BadgeLevelingMode = 'game_variety' | 'game_time' | 'streaming_time';

export type BadgeLevelingState =
  | 'idle'
  | 'connecting'
  | 'running'
  | 'reconnecting'
  | 'completed'
  | 'stopped'
  | 'error';

export type HypeSquadHouseKey = 'none' | 'bravery' | 'brilliance' | 'balance';

export interface HypeSquadStatus {
  house: HypeSquadHouseKey;
  house_id: number | null;
  house_name: string;
  username: string | null;
}

export interface VerifiedGameEntry {
  app_id: string;
  name: string;
}

export interface HoursTierPreset {
  tier: number;
  name: string;
  hours: number;
}

export interface VarietyTierPreset {
  tier: number;
  name: string;
  games_required: number;
}

export interface HypeSquadHousePreset {
  id: number;
  key: HypeSquadHouseKey;
  name: string;
}

export interface BadgeKitPresets {
  verified_games: VerifiedGameEntry[];
  default_game_time_games: VerifiedGameEntry[];
  game_variety_tiers: VarietyTierPreset[];
  game_time_tiers: HoursTierPreset[];
  streaming_tiers: HoursTierPreset[];
  hypesquad_houses: HypeSquadHousePreset[];
  default_stream_url: string;
  default_stream_name: string;
}

export interface BadgeLevelingProgress {
  mode: BadgeLevelingMode | null;
  state: BadgeLevelingState;
  is_active: boolean;
  current_step: number;
  total_steps: number;
  current_label: string | null;
  active_app_ids: string[];
  elapsed_seconds: number;
  target_seconds: number;
  effective_elapsed_seconds: number;
  target_effective_seconds: number;
  multiplier: number;
  percentage: number;
  tier: number | null;
  tier_name: string | null;
  target_hours: number | null;
  started_at_ms: number | null;
  username: string | null;
  error: string | null;
}
