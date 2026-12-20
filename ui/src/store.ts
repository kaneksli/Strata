import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import * as api from "./api";
import type { AppInfo, EngineStatus, FairPlayMode, Feature, GameMode, ModeInfo, Passport, Profile } from "./api";

export type PageId =
  | "dashboard"
  | "keyboard"
  | "mouse"
  | "games"
  | "profiles"
  | "macros"
  | "analytics"
  | "settings";

interface State {
  page: PageId;
  setPage: (p: PageId) => void;
  profile: Profile | null;
  features: Feature[];
  modes: ModeInfo[];
  info: AppInfo | null;
  engine: EngineStatus | null;
  devices: Passport[];
  devicesError: string | null;
  dirty: boolean;
  saving: boolean;
  error: string | null;
  editLayerId: string;
  selectedInput: string | null;
  init: () => Promise<void>;
  edit: (fn: (p: Profile) => void) => void;
  save: () => Promise<void>;
  addTemplate: (mode: GameMode) => Promise<void>;
  toggleEngine: () => Promise<void>;
  setEngineMode: (mode: FairPlayMode) => Promise<void>;
  setEditLayer: (id: string) => void;
  selectInput: (id: string | null) => void;
}

let listening = false;

const msg = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : String(e));

export const useStore = create<State>((set, get) => ({
  page: "dashboard",
  setPage: (page) => set({ page, selectedInput: null }),
  profile: null,
  features: [],
  modes: [],
  info: null,
  engine: null,
  devices: [],
  devicesError: null,
  dirty: false,
  saving: false,
  error: null,
  editLayerId: "base",
  selectedInput: null,

  init: async () => {
    // Устройства грузим отдельно: сбой HID не должен мешать редактору профилей.
    api.listDevices().then((devices) => set({ devices, devicesError: null })).catch((e) => set({ devicesError: msg(e) }));
    api.engineStatus().then((engine) => set({ engine })).catch((e) => set({ error: msg(e) }));
    if (!listening) {
      listening = true;
      void listen<EngineStatus>("engine-status", (e) => set({ engine: e.payload }));
      void listen<Passport[]>("devices-changed", (e) => set({ devices: e.payload, devicesError: null }));
    }
    try {
      const [profile, features, modes, info] = await Promise.all([
        api.loadProfile(),
        api.listFeatures(),
        api.listModes(),
        api.appInfo(),
      ]);
      set({ profile, features, modes, info, error: null });
    } catch (e) {
      set({ error: msg(e) });
    }
  },

  edit: (fn) => {
    const cur = get().profile;
    if (!cur) return;
    const next = structuredClone(cur);
    fn(next);
    const keep = next.layers.some((l) => l.id === get().editLayerId);
    set({ profile: next, dirty: true, error: null, ...(keep ? {} : { editLayerId: "base" }) });
  },

  save: async () => {
    const p = get().profile;
    if (!p) return;
    set({ saving: true });
    try {
      await api.saveProfile(p);
      set({ dirty: false, error: null });
    } catch (e) {
      set({ error: msg(e) });
    } finally {
      set({ saving: false });
    }
  },

  addTemplate: async (mode) => {
    const p = get().profile;
    if (!p) return;
    try {
      set({ profile: await api.addModeTemplate(p, mode), dirty: true, error: null });
    } catch (e) {
      set({ error: msg(e) });
    }
  },

  toggleEngine: async () => {
    const cur = get().engine;
    if (!cur) return;
    try {
      // После аварийного отключения кнопка «Вернуть управление» включает движок заново.
      set({ engine: await api.engineEnable(cur.panic ? true : !cur.enabled), error: null });
    } catch (e) {
      set({ error: msg(e) });
    }
  },

  setEngineMode: async (mode) => {
    try {
      set({ engine: await api.engineSetMode(mode), error: null });
    } catch (e) {
      set({ error: msg(e) });
    }
  },

  setEditLayer: (editLayerId) => set({ editLayerId, selectedInput: null }),
  selectInput: (selectedInput) => set({ selectedInput }),
}));
