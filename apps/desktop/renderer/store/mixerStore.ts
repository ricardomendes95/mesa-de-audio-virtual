import { create } from "zustand";
import type {
  EngineChannelSummary,
  EngineDeviceInfo,
  EngineEvent,
  FxSnapshot,
  PersistedChannelConfig,
  PersistedSession,
  SceneRecord,
  SnapshotRecord,
} from "../global";

type SessionData = Omit<PersistedSession, "version">;

const DEFAULT_FX: FxSnapshot = {
  reverbRoomSize: 0.5,
  reverbDamping: 0.5,
  delayTimeMs: 350,
  delayFeedback: 0.35,
  delayHighCutHz: 5000,
  chorusRateHz: 0.8,
  chorusDepthMs: 3,
};

function send(message: unknown) {
  window.audioEngine?.send(message);
}

/** Reaplica no canal recem-criado (novo id) os parametros salvos na sessao. */
function applyRestoredParams(channelId: string, saved: PersistedChannelConfig) {
  send({ type: "setGain", channelId, db: saved.gainDb });
  send({ type: "setMute", channelId, muted: saved.muted });
  const { denoise, hpf, eq, gate, compressor, sends } = saved.dsp;
  send({ type: "setDenoise", channelId, enabled: denoise.enabled });
  send({ type: "setHpf", channelId, enabled: hpf.enabled, freqHz: hpf.freqHz });
  eq.forEach((band, i) => {
    send({
      type: "setEqBand",
      channelId,
      band: i,
      enabled: band.enabled,
      freqHz: band.freqHz,
      gainDb: band.gainDb,
      q: band.q,
    });
  });
  send({
    type: "setGate",
    channelId,
    enabled: gate.enabled,
    thresholdDb: gate.thresholdDb,
    attackMs: gate.attackMs,
    holdMs: gate.holdMs,
    releaseMs: gate.releaseMs,
    rangeDb: gate.rangeDb,
  });
  send({
    type: "setCompressor",
    channelId,
    enabled: compressor.enabled,
    thresholdDb: compressor.thresholdDb,
    ratio: compressor.ratio,
    attackMs: compressor.attackMs,
    releaseMs: compressor.releaseMs,
    makeupDb: compressor.makeupDb,
  });
  send({ type: "setSends", channelId, reverb: sends.reverb, delay: sends.delay, chorus: sends.chorus });
}

interface MixerState {
  connected: boolean;
  inputDevices: EngineDeviceInfo[];
  outputDevices: EngineDeviceInfo[];
  channels: Record<string, EngineChannelSummary>;
  channelOrder: string[];
  peaks: Record<string, number>;
  inPeaks: Record<string, number>;
  gainReductions: Record<string, number>;
  masterPeak: number;
  masterGainDb: number;
  outputDeviceName: string;
  monitorEnabled: boolean;
  virtualOutputDeviceName: string | null;
  virtualOutputEnabled: boolean;
  lastError: string | null;
  selectedChannelId: string | null;
  viewMode: "mixer" | "edit";
  editTab: "eq" | "dyn" | "fx";
  fx: FxSnapshot;
  rtaBands: number[];
  recordingActive: boolean;
  recordingElapsedSeconds: number;
  lastRecordingPath: string | null;
  recordingsDir: string;
  nextRecordingName: string;
  setNextRecordingName: (name: string) => void;
  refreshRecordingsDir: () => Promise<void>;
  chooseRecordingsDir: () => Promise<void>;
  measuringLatency: boolean;
  lastLatencyMs: number | null;
  lastLatencyError: string | null;
  measureLatency: (channelId: string) => void;
  /** Canais salvos cujo dispositivo nao foi encontrado ao restaurar a sessao (secao 41 do doc). */
  offlineChannels: PersistedChannelConfig[];
  /** deviceId -> fila de configs salvas aguardando o evento channelCreated correspondente. */
  pendingRestorations: Record<string, PersistedChannelConfig[]>;
  hasRestoredSession: boolean;
  scenes: SceneRecord[];
  snapshots: SnapshotRecord[];
  scenesPanelOpen: boolean;

  setConnected: (connected: boolean) => void;
  handleEvent: (event: EngineEvent) => void;
  setSelectedChannel: (channelId: string | null) => void;
  selectChannelForEdit: (channelId: string) => void;
  setViewMode: (mode: "mixer" | "edit") => void;
  setEditTab: (tab: "eq" | "dyn" | "fx") => void;
  setScenesPanelOpen: (open: boolean) => void;
  restoreSession: () => Promise<void>;
  retryOfflineChannel: (deviceId: string) => void;
  applySessionData: (data: SessionData, opts?: { removeExisting?: boolean }) => void;
  currentSessionData: () => SessionData;

  refreshScenes: () => Promise<void>;
  saveScene: (name: string) => Promise<void>;
  loadScene: (id: string) => void;
  renameScene: (id: string, name: string) => Promise<void>;
  deleteScene: (id: string) => Promise<void>;

  refreshSnapshots: () => Promise<void>;
  saveSnapshot: (name: string) => Promise<void>;
  loadSnapshot: (id: string) => void;
  renameSnapshot: (id: string, name: string) => Promise<void>;
  deleteSnapshot: (id: string) => Promise<void>;

  refreshAll: () => void;
  createChannel: (deviceId: string, name?: string) => void;
  removeChannel: (channelId: string) => void;
  setGain: (channelId: string, db: number) => void;
  setMasterGain: (db: number) => void;
  setDenoise: (channelId: string, enabled: boolean) => void;
  setMute: (channelId: string, muted: boolean) => void;
  setSolo: (channelId: string, solo: boolean) => void;
  setOutputDevice: (deviceId: string) => void;
  setMonitorEnabled: (enabled: boolean) => void;
  setVirtualOutputEnabled: (enabled: boolean) => void;
  installVBCable: () => Promise<{ ok: boolean; error?: string }>;
  setHpf: (channelId: string, patch: { enabled?: boolean; freqHz?: number }) => void;
  setEqBand: (
    channelId: string,
    band: number,
    patch: { enabled?: boolean; freqHz?: number; gainDb?: number; q?: number }
  ) => void;
  setGate: (
    channelId: string,
    patch: {
      enabled?: boolean;
      thresholdDb?: number;
      attackMs?: number;
      holdMs?: number;
      releaseMs?: number;
      rangeDb?: number;
    }
  ) => void;
  setCompressor: (
    channelId: string,
    patch: {
      enabled?: boolean;
      thresholdDb?: number;
      ratio?: number;
      attackMs?: number;
      releaseMs?: number;
      makeupDb?: number;
    }
  ) => void;
  setSends: (channelId: string, patch: { reverb?: number; delay?: number; chorus?: number }) => void;
  setReverb: (patch: { roomSize?: number; damping?: number }) => void;
  setDelay: (patch: { timeMs?: number; feedback?: number; highCutHz?: number }) => void;
  setChorus: (patch: { rateHz?: number; depthMs?: number }) => void;
  startRecording: () => void;
  stopRecording: () => void;
}

export const useMixerStore = create<MixerState>((set, get) => ({
  connected: false,
  inputDevices: [],
  outputDevices: [],
  channels: {},
  channelOrder: [],
  peaks: {},
  inPeaks: {},
  gainReductions: {},
  masterPeak: 0,
  masterGainDb: 0,
  outputDeviceName: "",
  monitorEnabled: false,
  virtualOutputDeviceName: null,
  virtualOutputEnabled: false,
  lastError: null,
  selectedChannelId: null,
  viewMode: "mixer",
  editTab: "eq",
  fx: DEFAULT_FX,
  rtaBands: [],
  recordingActive: false,
  recordingElapsedSeconds: 0,
  lastRecordingPath: null,
  recordingsDir: "",
  nextRecordingName: "",
  measuringLatency: false,
  lastLatencyMs: null,
  lastLatencyError: null,
  offlineChannels: [],
  pendingRestorations: {},
  hasRestoredSession: false,
  scenes: [],
  snapshots: [],
  scenesPanelOpen: false,

  setConnected: (connected) => set({ connected }),
  setSelectedChannel: (channelId) => set({ selectedChannelId: channelId }),
  selectChannelForEdit: (channelId) => set({ selectedChannelId: channelId, viewMode: "edit" }),
  setViewMode: (mode) => set({ viewMode: mode }),
  setEditTab: (tab) => set({ editTab: tab }),
  setScenesPanelOpen: (open) => set({ scenesPanelOpen: open }),

  currentSessionData: () => {
    const state = get();
    return {
      channels: state.channelOrder
        .map((id) => state.channels[id])
        .filter((ch): ch is EngineChannelSummary => Boolean(ch))
        .map((ch) => ({
          deviceId: ch.deviceName,
          name: ch.name,
          gainDb: ch.gainDb,
          muted: ch.muted,
          dsp: ch.dsp,
        })),
      outputDeviceId: state.outputDeviceName || null,
      monitorEnabled: state.monitorEnabled,
      virtualOutputEnabled: state.virtualOutputEnabled,
      masterGainDb: state.masterGainDb,
      fx: state.fx,
    };
  },

  /**
   * Aplica um estado de mesa completo (CURRENT_SESSION, Scene ou
   * Snapshot -- todos tem o mesmo formato). Com `removeExisting`, derruba
   * os canais atuais antes (usado ao carregar Scene/Snapshot por cima de
   * uma mesa ja em uso; a restauracao inicial nao precisa disso pois comeca
   * sem canais).
   */
  applySessionData: (data, opts) => {
    const state = get();
    if (opts?.removeExisting) {
      for (const id of state.channelOrder) {
        send({ type: "removeChannel", channelId: id });
      }
    }

    const availableIds = new Set(state.inputDevices.map((d) => d.id));
    const offline: PersistedChannelConfig[] = [];

    for (const saved of data.channels) {
      if (!availableIds.has(saved.deviceId)) {
        offline.push(saved);
        continue;
      }
      set((s) => ({
        pendingRestorations: {
          ...s.pendingRestorations,
          [saved.deviceId]: [...(s.pendingRestorations[saved.deviceId] ?? []), saved],
        },
      }));
      send({ type: "createChannel", deviceId: saved.deviceId, name: saved.name });
    }

    if (data.outputDeviceId) {
      send({ type: "setOutputDevice", deviceId: data.outputDeviceId });
    }
    if (data.monitorEnabled === false) {
      send({ type: "setMonitorEnabled", enabled: false });
    }
    if (data.virtualOutputEnabled) {
      send({ type: "setVirtualOutputEnabled", enabled: true });
    }
    if (typeof data.masterGainDb === "number") {
      send({ type: "setMasterGain", db: data.masterGainDb });
    }
    if (data.fx) {
      send({ type: "setReverb", roomSize: data.fx.reverbRoomSize, damping: data.fx.reverbDamping });
      send({ type: "setDelay", timeMs: data.fx.delayTimeMs, feedback: data.fx.delayFeedback, highCutHz: data.fx.delayHighCutHz });
      send({ type: "setChorus", rateHz: data.fx.chorusRateHz, depthMs: data.fx.chorusDepthMs });
    }

    set({ offlineChannels: offline, channels: opts?.removeExisting ? {} : state.channels, channelOrder: opts?.removeExisting ? [] : state.channelOrder });
  },

  restoreSession: async () => {
    const result = await window.mixerSession?.load();
    if (!result?.ok || !result.session) return;
    get().applySessionData(result.session);
  },

  refreshScenes: async () => {
    const result = await window.mixerScenes?.list();
    if (result?.ok && result.result) set({ scenes: result.result });
  },
  saveScene: async (name) => {
    const data = get().currentSessionData();
    await window.mixerScenes?.save(name, data);
    await get().refreshScenes();
  },
  loadScene: (id) => {
    const scene = get().scenes.find((s) => s.id === id);
    if (!scene) return;
    get().applySessionData(scene.data, { removeExisting: true });
  },
  renameScene: async (id, name) => {
    await window.mixerScenes?.rename(id, name);
    await get().refreshScenes();
  },
  deleteScene: async (id) => {
    await window.mixerScenes?.delete(id);
    await get().refreshScenes();
  },

  refreshSnapshots: async () => {
    const result = await window.mixerSnapshots?.list();
    if (result?.ok && result.result) set({ snapshots: result.result });
  },
  saveSnapshot: async (name) => {
    const data = get().currentSessionData();
    await window.mixerSnapshots?.save(name, data);
    await get().refreshSnapshots();
  },
  loadSnapshot: (id) => {
    const snapshot = get().snapshots.find((s) => s.id === id);
    if (!snapshot) return;
    get().applySessionData(snapshot.data, { removeExisting: true });
  },
  renameSnapshot: async (id, name) => {
    await window.mixerSnapshots?.rename(id, name);
    await get().refreshSnapshots();
  },
  deleteSnapshot: async (id) => {
    await window.mixerSnapshots?.delete(id);
    await get().refreshSnapshots();
  },

  retryOfflineChannel: (deviceId) => {
    const state = get();
    const saved = state.offlineChannels.find((c) => c.deviceId === deviceId);
    const stillAvailable = state.inputDevices.some((d) => d.id === deviceId);
    if (!saved || !stillAvailable) return;
    set({ offlineChannels: state.offlineChannels.filter((c) => c.deviceId !== deviceId) });
    set((s) => ({
      pendingRestorations: {
        ...s.pendingRestorations,
        [deviceId]: [...(s.pendingRestorations[deviceId] ?? []), saved],
      },
    }));
    send({ type: "createChannel", deviceId: saved.deviceId, name: saved.name });
  },

  handleEvent: (event) => {
    switch (event.type) {
      case "inputDevices": {
        set({ inputDevices: event.devices });
        const state = get();
        if (!state.hasRestoredSession) {
          set({ hasRestoredSession: true });
          void state.restoreSession();
        }
        break;
      }
      case "outputDevices":
        set({ outputDevices: event.devices });
        break;
      case "channels": {
        const channels: Record<string, EngineChannelSummary> = {};
        const order: string[] = [];
        for (const ch of event.channels) {
          channels[ch.id] = ch;
          order.push(ch.id);
        }
        set((state) => ({
          channels,
          channelOrder: order.length > 0 ? order : state.channelOrder,
        }));
        break;
      }
      case "channelCreated": {
        const ch = event.channel;
        let restoredConfig: PersistedChannelConfig | undefined;
        set((state) => {
          const queue = state.pendingRestorations[ch.deviceName];
          let pendingRestorations = state.pendingRestorations;
          if (queue && queue.length > 0) {
            const [saved, ...rest] = queue;
            restoredConfig = saved;
            pendingRestorations = { ...pendingRestorations, [ch.deviceName]: rest };
          }
          return {
            channels: { ...state.channels, [ch.id]: ch },
            channelOrder: state.channelOrder.includes(ch.id)
              ? state.channelOrder
              : [...state.channelOrder, ch.id],
            pendingRestorations,
          };
        });
        if (restoredConfig) applyRestoredParams(ch.id, restoredConfig);
        break;
      }
      case "channelRemoved": {
        const id = event.channelId;
        set((state) => {
          const channels = { ...state.channels };
          delete channels[id];
          return { channels, channelOrder: state.channelOrder.filter((c) => c !== id) };
        });
        break;
      }
      case "meters": {
        const peaks: Record<string, number> = {};
        const inPeaks: Record<string, number> = {};
        const gainReductions: Record<string, number> = {};
        for (const m of event.channels) {
          peaks[m.id] = m.peak;
          inPeaks[m.id] = m.inPeak;
          gainReductions[m.id] = m.gainReductionDb;
        }
        set({
          peaks,
          inPeaks,
          gainReductions,
          masterPeak: event.masterPeak,
          recordingActive: event.recordingActive,
          recordingElapsedSeconds: event.recordingElapsedSeconds,
        });
        break;
      }
      case "outputDeviceChanged":
        set({ outputDeviceName: event.deviceName, monitorEnabled: event.monitorEnabled });
        break;
      case "virtualOutputChanged":
        set({ virtualOutputDeviceName: event.deviceName, virtualOutputEnabled: event.enabled });
        break;
      case "masterGainChanged":
        set({ masterGainDb: event.db });
        break;
      case "latencyMeasuring":
        set({ measuringLatency: true, lastLatencyMs: null, lastLatencyError: null });
        break;
      case "latencyMeasured":
        set({ measuringLatency: false, lastLatencyMs: event.ms, lastLatencyError: null });
        break;
      case "latencyFailed":
        set({ measuringLatency: false, lastLatencyMs: null, lastLatencyError: event.message });
        break;
      case "status":
        set({
          outputDeviceName: event.outputDeviceName,
          monitorEnabled: event.monitorEnabled,
          virtualOutputDeviceName: event.virtualOutputDeviceName,
          virtualOutputEnabled: event.virtualOutputEnabled,
          masterGainDb: event.masterGainDb,
        });
        break;
      case "fxParams":
        set({
          fx: {
            reverbRoomSize: event.reverbRoomSize,
            reverbDamping: event.reverbDamping,
            delayTimeMs: event.delayTimeMs,
            delayFeedback: event.delayFeedback,
            delayHighCutHz: event.delayHighCutHz,
            chorusRateHz: event.chorusRateHz,
            chorusDepthMs: event.chorusDepthMs,
          },
        });
        break;
      case "rta":
        set({ rtaBands: event.bands });
        break;
      case "recordingStarted":
        set({ recordingActive: true, lastRecordingPath: event.path });
        break;
      case "recordingStopped":
        set({ recordingActive: false });
        break;
      case "error":
        set({ lastError: event.message });
        console.error("[audio-engine]", event.message);
        break;
    }
  },

  refreshAll: () => {
    send({ type: "listInputDevices" });
    send({ type: "listOutputDevices" });
    send({ type: "listChannels" });
    send({ type: "getStatus" });
    send({ type: "getFxParams" });
  },
  createChannel: (deviceId, name) => send({ type: "createChannel", deviceId, name }),
  removeChannel: (channelId) => send({ type: "removeChannel", channelId }),
  setGain: (channelId, db) => send({ type: "setGain", channelId, db }),
  setMasterGain: (db) => send({ type: "setMasterGain", db }),
  setDenoise: (channelId, enabled) => send({ type: "setDenoise", channelId, enabled }),
  setMute: (channelId, muted) => send({ type: "setMute", channelId, muted }),
  setSolo: (channelId, solo) => send({ type: "setSolo", channelId, solo }),
  setOutputDevice: (deviceId) => send({ type: "setOutputDevice", deviceId }),
  setMonitorEnabled: (enabled) => send({ type: "setMonitorEnabled", enabled }),
  setVirtualOutputEnabled: (enabled) => send({ type: "setVirtualOutputEnabled", enabled }),
  installVBCable: async () => {
    const result = await window.vbCable?.install();
    if (!result) return { ok: false, error: "vbCable indisponivel" };
    return result;
  },
  setHpf: (channelId, patch) => send({ type: "setHpf", channelId, ...patch }),
  setEqBand: (channelId, band, patch) => send({ type: "setEqBand", channelId, band, ...patch }),
  setGate: (channelId, patch) => send({ type: "setGate", channelId, ...patch }),
  setCompressor: (channelId, patch) => send({ type: "setCompressor", channelId, ...patch }),
  setSends: (channelId, patch) => send({ type: "setSends", channelId, ...patch }),
  setReverb: (patch) => send({ type: "setReverb", ...patch }),
  setDelay: (patch) => send({ type: "setDelay", ...patch }),
  setChorus: (patch) => send({ type: "setChorus", ...patch }),
  setNextRecordingName: (name) => set({ nextRecordingName: name }),
  refreshRecordingsDir: async () => {
    const result = await window.mixerRecordings?.getDir();
    if (result?.ok && result.dir) set({ recordingsDir: result.dir });
  },
  chooseRecordingsDir: async () => {
    const result = await window.mixerRecordings?.chooseDir();
    if (result?.ok && result.dir) set({ recordingsDir: result.dir });
  },
  startRecording: () => {
    const name = get().nextRecordingName.trim();
    send({ type: "startRecording", name: name || undefined });
  },
  stopRecording: () => send({ type: "stopRecording" }),
  measureLatency: (channelId) => send({ type: "measureLatency", channelId }),
}));
