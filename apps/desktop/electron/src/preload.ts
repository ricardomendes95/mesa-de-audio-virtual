import { contextBridge, ipcRenderer } from "electron";

const audioEngine = {
  send: (message: unknown) => ipcRenderer.invoke("engine:send", message),
  isConnected: () => ipcRenderer.invoke("engine:isConnected") as Promise<{ connected: boolean }>,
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

const vbCable = {
  install: () => ipcRenderer.invoke("vbcable:install"),
};

contextBridge.exposeInMainWorld("vbCable", vbCable);

const recordings = {
  getDir: () => ipcRenderer.invoke("recordings:getDir"),
  chooseDir: () => ipcRenderer.invoke("recordings:chooseDir"),
};

contextBridge.exposeInMainWorld("mixerRecordings", recordings);

const scenes = {
  list: () => ipcRenderer.invoke("scenes:list"),
  save: (name: string, data: unknown) => ipcRenderer.invoke("scenes:save", name, data),
  update: (id: string, data: unknown) => ipcRenderer.invoke("scenes:update", id, data),
  rename: (id: string, name: string) => ipcRenderer.invoke("scenes:rename", id, name),
  delete: (id: string) => ipcRenderer.invoke("scenes:delete", id),
};

const snapshots = {
  list: () => ipcRenderer.invoke("snapshots:list"),
  save: (name: string, data: unknown) => ipcRenderer.invoke("snapshots:save", name, data),
  rename: (id: string, name: string) => ipcRenderer.invoke("snapshots:rename", id, name),
  delete: (id: string) => ipcRenderer.invoke("snapshots:delete", id),
};

contextBridge.exposeInMainWorld("mixerScenes", scenes);
contextBridge.exposeInMainWorld("mixerSnapshots", snapshots);

export type AudioEngineBridge = typeof audioEngine;
export type VbCableBridge = typeof vbCable;
export type MixerSessionBridge = typeof session;
export type MixerScenesBridge = typeof scenes;
export type MixerSnapshotsBridge = typeof snapshots;
