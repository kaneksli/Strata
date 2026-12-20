import { invoke } from "@tauri-apps/api/core";

export type Action =
  | { kind: "Transparent" }
  | { kind: "Block" }
  | { kind: "Key"; value: string }
  | { kind: "Chord"; value: string[] }
  | { kind: "RunMacro"; value: string }
  | { kind: "ToggleLayer"; value: string }
  | { kind: "HoldLayer"; value: string };

export type Gesture = "tap" | "hold" | "double_tap";
export type GameMode = "fps" | "moba" | "rpg" | "rts" | "work";

export interface Binding {
  input: string;
  tap: Action;
  hold: Action;
  double_tap: Action;
}
export interface PointerSettings {
  speed: number;
  enhance_precision: boolean;
}
export interface Layer {
  id: string;
  name: string;
  priority: number;
  bindings: Binding[];
  pointer: PointerSettings | null;
}
export interface Matcher {
  process: string | null;
  window_title_contains: string | null;
  mode: GameMode | null;
}
export interface ContextRule {
  layer: string;
  when: Matcher;
}
export interface Profile {
  name: string;
  layers: Layer[];
  rules: ContextRule[];
}
export interface Feature {
  id: string;
  title: string;
  description: string;
  priority: "must_have" | "advanced" | "experimental";
  scope: "keyboard" | "mouse" | "both";
  needs_device_support: boolean;
  stage: number;
}
export interface ModeInfo {
  mode: GameMode;
  title: string;
  description: string;
  layer_id: string;
}
export interface AppInfo {
  version: string;
  stage: number;
  profile_path: string;
}
export interface ContextDto {
  process: string | null;
  window_title: string | null;
  mode: GameMode | null;
  manual_layers: string[];
}
export interface Resolved {
  action: Action;
  layer_id: string;
}

export interface CapabilityEntry {
  id: string;
  title: string;
  available: boolean;
  experimental: boolean;
  reason: string | null;
}
export interface InterfaceSummary {
  interface_number: number | null;
  usage_page: number;
  usage: number;
  role: string;
}
export interface Passport {
  id: string;
  vendor_id: number;
  product_id: number;
  kind: "keyboard" | "mouse";
  display_name: string;
  manufacturer: string | null;
  product: string | null;
  adapter: string;
  capabilities: CapabilityEntry[];
  interfaces: InterfaceSummary[];
}
export interface ProbeReport {
  id: string;
  display_name: string;
  text: string;
}

export const appInfo = () => invoke<AppInfo>("app_info");
export const listFeatures = () => invoke<Feature[]>("list_features");
export const listModes = () => invoke<ModeInfo[]>("list_modes");
export const loadProfile = () => invoke<Profile>("load_profile");
export const saveProfile = (profile: Profile) => invoke<void>("save_profile", { profile });
export const addModeTemplate = (profile: Profile, mode: GameMode) =>
  invoke<Profile>("add_mode_template", { profile, mode });
export const previewLayers = (profile: Profile, ctx: ContextDto) =>
  invoke<string[]>("preview_layers", { profile, ctx });
export const resolveInput = (profile: Profile, ctx: ContextDto, input: string, gesture: Gesture) =>
  invoke<Resolved | null>("resolve_input", { profile, ctx, input, gesture });
export const listDevices = () => invoke<Passport[]>("list_devices");
export const probeDevice = (vendorId: number, productId: number) =>
  invoke<ProbeReport>("probe_device", { vendorId, productId });

export type FairPlayMode = "active" | "passive";
export interface EngineStatus {
  supported: boolean;
  enabled: boolean;
  mode: FairPlayMode;
  hooks_active: boolean;
  process: string | null;
  window_title: string | null;
  active_layers: string[];
  panic: boolean;
  error: string | null;
}
export const engineStatus = () => invoke<EngineStatus>("engine_status");
export const engineEnable = (enabled: boolean) => invoke<EngineStatus>("engine_enable", { enabled });
export const engineSetMode = (mode: FairPlayMode) => invoke<EngineStatus>("engine_set_mode", { mode });

export type LightingEffect = "static" | "breathe" | "wave" | "neon" | "snake" | "reactive" | "aurora" | "ripple";
export interface Rgb {
  r: number;
  g: number;
  b: number;
}
export interface LightingRequest {
  effect: LightingEffect;
  brightness: number;
  speed: number;
  direction: number;
  full_color: boolean;
  color: Rgb;
  background: Rgb;
}
export const setLighting = (vendorId: number, productId: number, request: LightingRequest) =>
  invoke<void>("set_lighting", { vendorId, productId, request });
