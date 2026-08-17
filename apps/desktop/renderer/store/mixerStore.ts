import { create } from "zustand";
import type { EngineChannelSummary, EngineDeviceInfo, EngineEvent } from "../global";

function send(message: unknown) {
  window.audioEngine?.send(message);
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

  setConnected: (connected: boolean) => void;
  handleEvent: (event: EngineEvent) => void;
  setEditingChannel: (channelId: string | null) => void;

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
}

export const useMixerStore = create<MixerState>((set) => ({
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

  setConnected: (connected) => set({ connected }),
  setEditingChannel: (channelId) => set({ editingChannelId: channelId }),

  handleEvent: (event) => {
    switch (event.type) {
      case "inputDevices":
        set({ inputDevices: event.devices });
        break;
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
        set((state) => ({
          channels: { ...state.channels, [ch.id]: ch },
          channelOrder: state.channelOrder.includes(ch.id)
            ? state.channelOrder
            : [...state.channelOrder, ch.id],
        }));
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
        set({ peaks, masterPeak: event.masterPeak });
        break;
      }
      case "outputDeviceChanged":
        set({ outputDeviceName: event.deviceName });
        break;
      case "status":
        set({ outputDeviceName: event.outputDeviceName });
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
}));
