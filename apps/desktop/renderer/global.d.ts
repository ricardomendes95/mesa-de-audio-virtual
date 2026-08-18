export {};

export interface EngineDeviceInfo {
  id: string;
  name: string;
  channels: number;
  defaultSampleRate: number;
  isDefault: boolean;
}

export interface HpfSnapshot {
  enabled: boolean;
  freqHz: number;
}

export interface EqBandSnapshot {
  enabled: boolean;
  freqHz: number;
  gainDb: number;
  q: number;
}

export interface GateSnapshot {
  enabled: boolean;
  thresholdDb: number;
  attackMs: number;
  holdMs: number;
  releaseMs: number;
  rangeDb: number;
}

export interface CompressorSnapshot {
  enabled: boolean;
  thresholdDb: number;
  ratio: number;
  attackMs: number;
  releaseMs: number;
  makeupDb: number;
}

export interface SendsSnapshot {
  reverb: number;
  delay: number;
  chorus: number;
}

export interface DenoiseSnapshot {
  enabled: boolean;
}

export interface ChannelDspSnapshot {
  denoise: DenoiseSnapshot;
  hpf: HpfSnapshot;
  eq: [EqBandSnapshot, EqBandSnapshot, EqBandSnapshot, EqBandSnapshot];
  gate: GateSnapshot;
  compressor: CompressorSnapshot;
  sends: SendsSnapshot;
}

export interface FxSnapshot {
  reverbRoomSize: number;
  reverbDamping: number;
  delayTimeMs: number;
  delayFeedback: number;
  delayHighCutHz: number;
  chorusRateHz: number;
  chorusDepthMs: number;
}

export interface EngineChannelSummary {
  id: string;
  name: string;
  deviceName: string;
  gainDb: number;
  muted: boolean;
  solo: boolean;
  dsp: ChannelDspSnapshot;
}

export type EngineEvent =
  | { type: "inputDevices"; devices: EngineDeviceInfo[] }
  | { type: "outputDevices"; devices: EngineDeviceInfo[] }
  | { type: "channels"; channels: EngineChannelSummary[] }
  | { type: "channelCreated"; channel: EngineChannelSummary }
  | { type: "channelRemoved"; channelId: string }
  | {
      type: "meters";
      channels: { id: string; peak: number; inPeak: number; gainReductionDb: number }[];
      masterPeak: number;
      recordingActive: boolean;
      recordingElapsedSeconds: number;
    }
  | { type: "outputDeviceChanged"; deviceName: string; monitorEnabled: boolean }
  | { type: "virtualOutputChanged"; deviceName: string | null; enabled: boolean }
  | { type: "masterGainChanged"; db: number }
  | { type: "latencyMeasuring" }
  | { type: "latencyMeasured"; ms: number }
  | { type: "latencyFailed"; message: string }
  | {
      type: "status";
      outputDeviceName: string;
      monitorEnabled: boolean;
      virtualOutputDeviceName: string | null;
      virtualOutputEnabled: boolean;
      masterGainDb: number;
    }
  | ({ type: "fxParams" } & FxSnapshot)
  | { type: "rta"; bands: number[] }
  | { type: "recordingStarted"; path: string }
  | { type: "recordingStopped" }
  | { type: "error"; message: string };

export interface PersistedChannelConfig {
  deviceId: string;
  name: string;
  gainDb: number;
  muted: boolean;
  dsp: ChannelDspSnapshot;
}

export interface PersistedSession {
  version: number;
  channels: PersistedChannelConfig[];
  outputDeviceId: string | null;
  monitorEnabled: boolean;
  virtualOutputEnabled: boolean;
  masterGainDb: number;
  fx: FxSnapshot;
}

export interface SceneRecord {
  id: string;
  name: string;
  data: Omit<PersistedSession, "version">;
  createdAt: string;
  updatedAt: string;
}

export interface SnapshotRecord {
  id: string;
  name: string;
  data: Omit<PersistedSession, "version">;
  createdAt: string;
}

declare global {
  interface Window {
    audioEngine?: {
      send: (message: unknown) => Promise<{ ok: boolean; error?: string }>;
      isConnected: () => Promise<{ connected: boolean }>;
      onEvent: (callback: (event: EngineEvent) => void) => () => void;
      onConnectionChange: (callback: (connected: boolean) => void) => () => void;
    };
    vbCable?: {
      /** Roda o instalador do driver VB-CABLE empacotado com o app (pede elevacao via UAC). */
      install: () => Promise<{ ok: boolean; error?: string; rebootRequired?: boolean }>;
    };
    mixerRecordings?: {
      getDir: () => Promise<{ ok: boolean; dir?: string; error?: string }>;
      chooseDir: () => Promise<{ ok: boolean; dir?: string; error?: string }>;
    };
    mixerSession?: {
      save: (session: Omit<PersistedSession, "version">) => Promise<{ ok: boolean; error?: string }>;
      load: () => Promise<{ ok: boolean; session: PersistedSession | null; error?: string }>;
    };
    mixerScenes?: {
      list: () => Promise<{ ok: boolean; result?: SceneRecord[]; error?: string }>;
      save: (name: string, data: unknown) => Promise<{ ok: boolean; result?: SceneRecord; error?: string }>;
      update: (id: string, data: unknown) => Promise<{ ok: boolean; error?: string }>;
      rename: (id: string, name: string) => Promise<{ ok: boolean; error?: string }>;
      delete: (id: string) => Promise<{ ok: boolean; error?: string }>;
    };
    mixerSnapshots?: {
      list: () => Promise<{ ok: boolean; result?: SnapshotRecord[]; error?: string }>;
      save: (name: string, data: unknown) => Promise<{ ok: boolean; result?: SnapshotRecord; error?: string }>;
      rename: (id: string, name: string) => Promise<{ ok: boolean; error?: string }>;
      delete: (id: string) => Promise<{ ok: boolean; error?: string }>;
    };
  }
}
