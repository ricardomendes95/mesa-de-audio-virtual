export {};

export interface EngineDeviceInfo {
  id: string;
  name: string;
  channels: number;
  defaultSampleRate: number;
  isDefault: boolean;
}

export interface EngineChannelSummary {
  id: string;
  name: string;
  deviceName: string;
  gainDb: number;
  muted: boolean;
}

export type EngineEvent =
  | { type: "inputDevices"; devices: EngineDeviceInfo[] }
  | { type: "outputDevices"; devices: EngineDeviceInfo[] }
  | { type: "channels"; channels: EngineChannelSummary[] }
  | { type: "channelCreated"; channel: EngineChannelSummary }
  | { type: "channelRemoved"; channelId: string }
  | { type: "meters"; channels: { id: string; peak: number }[]; masterPeak: number }
  | { type: "outputDeviceChanged"; deviceName: string }
  | { type: "status"; outputDeviceName: string }
  | { type: "error"; message: string };

declare global {
  interface Window {
    audioEngine?: {
      send: (message: unknown) => Promise<{ ok: boolean; error?: string }>;
      onEvent: (callback: (event: EngineEvent) => void) => () => void;
      onConnectionChange: (callback: (connected: boolean) => void) => () => void;
    };
  }
}
