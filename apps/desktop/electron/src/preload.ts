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

export type AudioEngineBridge = typeof audioEngine;
