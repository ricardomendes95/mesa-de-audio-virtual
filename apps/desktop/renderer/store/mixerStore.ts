import { create } from "zustand";
import type {
  EngineChannelSummary,
  EngineDeviceInfo,
  EngineEvent,
  FxSnapshot,
  PersistedChannelConfig,
} from "../global";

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
  const { hpf, eq, gate, compressor, sends } = saved.dsp;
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
  masterPeak: number;
  outputDeviceName: string;
  lastError: string | null;
  editingChannelId: string | null;
  fxEditorOpen: boolean;
  fx: FxSnapshot;
  rtaBands: number[];
  recordingActive: boolean;
  recordingElapsedSeconds: number;
  lastRecordingPath: string | null;
  /** Canais salvos cujo dispositivo nao foi encontrado ao restaurar a sessao (secao 41 do doc). */
  offlineChannels: PersistedChannelConfig[];
  /** deviceId -> fila de configs salvas aguardando o evento channelCreated correspondente. */
  pendingRestorations: Record<string, PersistedChannelConfig[]>;
  hasRestoredSession: boolean;

  setConnected: (connected: boolean) => void;
  handleEvent: (event: EngineEvent) => void;
  setEditingChannel: (channelId: string | null) => void;
  setFxEditorOpen: (open: boolean) => void;
  restoreSession: () => Promise<void>;
  retryOfflineChannel: (deviceId: string) => void;

  refreshAll: () => void;
  createChannel: (deviceId: string, name?: string) => void;
  removeChannel: (channelId: string) => void;
  setGain: (channelId: string, db: number) => void;
  setMute: (channelId: string, muted: boolean) => void;
  setOutputDevice: (deviceId: string) => void;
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
  masterPeak: 0,
  outputDeviceName: "",
  lastError: null,
  editingChannelId: null,
  fxEditorOpen: false,
  fx: DEFAULT_FX,
  rtaBands: [],
  recordingActive: false,
  recordingElapsedSeconds: 0,
  lastRecordingPath: null,
  offlineChannels: [],
  pendingRestorations: {},
  hasRestoredSession: false,

  setConnected: (connected) => set({ connected }),
  setEditingChannel: (channelId) => set({ editingChannelId: channelId }),
  setFxEditorOpen: (open) => set({ fxEditorOpen: open }),

  restoreSession: async () => {
    const result = await window.mixerSession?.load();
    if (!result?.ok || !result.session) return;
    const session = result.session;
    const availableIds = new Set(get().inputDevices.map((d) => d.id));
    const offline: PersistedChannelConfig[] = [];

    for (const saved of session.channels) {
      if (!availableIds.has(saved.deviceId)) {
        offline.push(saved);
        continue;
      }
      set((state) => ({
        pendingRestorations: {
          ...state.pendingRestorations,
          [saved.deviceId]: [...(state.pendingRestorations[saved.deviceId] ?? []), saved],
        },
      }));
      send({ type: "createChannel", deviceId: saved.deviceId, name: saved.name });
    }

    if (session.outputDeviceId) {
      send({ type: "setOutputDevice", deviceId: session.outputDeviceId });
    }
    if (session.fx) {
      send({ type: "setReverb", roomSize: session.fx.reverbRoomSize, damping: session.fx.reverbDamping });
      send({ type: "setDelay", timeMs: session.fx.delayTimeMs, feedback: session.fx.delayFeedback, highCutHz: session.fx.delayHighCutHz });
      send({ type: "setChorus", rateHz: session.fx.chorusRateHz, depthMs: session.fx.chorusDepthMs });
    }

    set({ offlineChannels: offline });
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
        for (const m of event.channels) peaks[m.id] = m.peak;
        set({
          peaks,
          masterPeak: event.masterPeak,
          recordingActive: event.recordingActive,
          recordingElapsedSeconds: event.recordingElapsedSeconds,
        });
        break;
      }
      case "outputDeviceChanged":
        set({ outputDeviceName: event.deviceName });
        break;
      case "status":
        set({ outputDeviceName: event.outputDeviceName });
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
  setMute: (channelId, muted) => send({ type: "setMute", channelId, muted }),
  setOutputDevice: (deviceId) => send({ type: "setOutputDevice", deviceId }),
  setHpf: (channelId, patch) => send({ type: "setHpf", channelId, ...patch }),
  setEqBand: (channelId, band, patch) => send({ type: "setEqBand", channelId, band, ...patch }),
  setGate: (channelId, patch) => send({ type: "setGate", channelId, ...patch }),
  setCompressor: (channelId, patch) => send({ type: "setCompressor", channelId, ...patch }),
  setSends: (channelId, patch) => send({ type: "setSends", channelId, ...patch }),
  setReverb: (patch) => send({ type: "setReverb", ...patch }),
  setDelay: (patch) => send({ type: "setDelay", ...patch }),
  setChorus: (patch) => send({ type: "setChorus", ...patch }),
  startRecording: () => send({ type: "startRecording" }),
  stopRecording: () => send({ type: "stopRecording" }),
}));
