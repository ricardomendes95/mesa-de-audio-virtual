import { contextBridge, ipcRenderer } from "electron";

const audioEngine = {
  send: (message: unknown) => ipcRenderer.invoke("engine:send", message),
  onEvent: (callback: (event: unknown) => void) => {
    const listener = (_electronEvent: unknown, data: unknown) => callback(data);
    ipcRenderer.on("engine:event", listener);
    return () => ipcRenderer.removeListener("engine:event", listener);
  },
  onConnectionChange: (callback: (connected: boolean) => void) => {
    const listener = (_electronEvent: unknown, data: { connected: boolean }) =>
      callback(data.connected);
    ipcRenderer.on("engine:connection", listener);
    return () => ipcRenderer.removeListener("engine:connection", listener);
  },
};

contextBridge.exposeInMainWorld("audioEngine", audioEngine);

const session = {
  save: (session: unknown) => ipcRenderer.invoke("session:save", session),
  load: () => ipcRenderer.invoke("session:load"),
};

contextBridge.exposeInMainWorld("mixerSession", session);

export type AudioEngineBridge = typeof audioEngine;
export type MixerSessionBridge = typeof session;
