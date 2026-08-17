"use client";

import { useEffect } from "react";
import { useMixerStore } from "../store/mixerStore";
import { ChannelStrip } from "../components/ChannelStrip";
import { MasterStrip } from "../components/MasterStrip";
import { SidePanel } from "../components/SidePanel";
import { ChannelEditPanel } from "../components/ChannelEditPanel";
import { FxEditorPanel } from "../components/FxEditorPanel";
import { RtaDisplay } from "../components/RtaDisplay";
import { OfflineChannelsBanner } from "../components/OfflineChannelsBanner";
import { RecordButton } from "../components/RecordButton";
import { ScenesPanel } from "../components/ScenesPanel";
import { setupAutoSave } from "../store/persistence";

export default function MixerPage() {
  const connected = useMixerStore((s) => s.connected);
  const setConnected = useMixerStore((s) => s.setConnected);
  const handleEvent = useMixerStore((s) => s.handleEvent);
  const refreshAll = useMixerStore((s) => s.refreshAll);
  const channelOrder = useMixerStore((s) => s.channelOrder);
  const channels = useMixerStore((s) => s.channels);
  const peaks = useMixerStore((s) => s.peaks);
  const setFxEditorOpen = useMixerStore((s) => s.setFxEditorOpen);
  const setScenesPanelOpen = useMixerStore((s) => s.setScenesPanelOpen);

  useEffect(() => {
    if (!window.audioEngine) {
      console.warn("window.audioEngine indisponivel — rodando fora do Electron?");
      return;
    }

    const applyConnectionState = (isConnected: boolean) => {
      setConnected(isConnected);
      if (isConnected) refreshAll();
    };

    const offEvent = window.audioEngine.onEvent(handleEvent);
    const offConn = window.audioEngine.onConnectionChange(applyConnectionState);

    // O evento "engine:connection" empurrado pelo main process pode
    // chegar antes deste efeito rodar (React ainda montando/hidratando) e
    // se perde, deixando o badge preso em "desconectado" mesmo com tudo
    // conectado por baixo. Por isso tambem consultamos o estado atual
    // ativamente assim que os listeners acima ja estao registrados.
    void window.audioEngine.isConnected().then((result) => applyConnectionState(result.connected));

    return () => {
      offEvent();
      offConn();
    };
  }, [handleEvent, setConnected, refreshAll]);

  useEffect(() => setupAutoSave(), []);

  return (
    <>
      <div className="topbar">
        <strong>Mesa de Audio Virtual</strong>
        <div className="topbar-right">
          <RtaDisplay />
          <RecordButton />
          <button className="topbar-btn" onClick={() => setFxEditorOpen(true)}>
            FX SENDS
          </button>
          <button className="topbar-btn" onClick={() => setScenesPanelOpen(true)}>
            SCENES
          </button>
          <span className={`status ${connected ? "connected" : "disconnected"}`}>
            {connected ? "Audio Engine conectado" : "Audio Engine desconectado"}
          </span>
        </div>
      </div>
      <OfflineChannelsBanner />
      <div className="layout">
        <SidePanel />
        <div className="mixer">
          {channelOrder.map((id) => (
            <ChannelStrip key={id} channel={channels[id]} peak={peaks[id] ?? 0} />
          ))}
          <MasterStrip />
        </div>
      </div>
      <ChannelEditPanel />
      <FxEditorPanel />
      <ScenesPanel />
    </>
  );
}
