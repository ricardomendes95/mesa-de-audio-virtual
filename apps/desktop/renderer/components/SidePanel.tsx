"use client";

import { useEffect, useState } from "react";
import { useMixerStore } from "../store/mixerStore";

/**
 * Deteccao heuristica de dispositivos de audio virtual (VB-CABLE e
 * similares) para sugerir/destacar candidatos ao usuario no monitor e para
 * saber se o driver da saida virtual ja esta instalado (RF-16).
 */
function isVirtualDevice(name: string): boolean {
  const n = name.toLowerCase();
  return n.includes("cable") || n.includes("vb-audio") || n.includes("virtual");
}

export function SidePanel() {
  const inputDevices = useMixerStore((s) => s.inputDevices);
  const outputDevices = useMixerStore((s) => s.outputDevices);
  const outputDeviceName = useMixerStore((s) => s.outputDeviceName);
  const monitorEnabled = useMixerStore((s) => s.monitorEnabled);
  const createChannel = useMixerStore((s) => s.createChannel);
  const setOutputDevice = useMixerStore((s) => s.setOutputDevice);
  const setMonitorEnabled = useMixerStore((s) => s.setMonitorEnabled);
  const virtualOutputEnabled = useMixerStore((s) => s.virtualOutputEnabled);
  const setVirtualOutputEnabled = useMixerStore((s) => s.setVirtualOutputEnabled);
  const installVBCable = useMixerStore((s) => s.installVBCable);
  const refreshAll = useMixerStore((s) => s.refreshAll);
  const recordingsDir = useMixerStore((s) => s.recordingsDir);
  const nextRecordingName = useMixerStore((s) => s.nextRecordingName);
  const setNextRecordingName = useMixerStore((s) => s.setNextRecordingName);
  const refreshRecordingsDir = useMixerStore((s) => s.refreshRecordingsDir);
  const chooseRecordingsDir = useMixerStore((s) => s.chooseRecordingsDir);

  const [installing, setInstalling] = useState(false);
  const [installError, setInstallError] = useState<string | null>(null);

  useEffect(() => {
    void refreshRecordingsDir();
  }, [refreshRecordingsDir]);

  const vbCableDetected = outputDevices.some((d) => isVirtualDevice(d.name));

  async function handleToggleVirtual() {
    if (!virtualOutputEnabled && !vbCableDetected) {
      setInstalling(true);
      setInstallError(null);
      const result = await installVBCable();
      setInstalling(false);
      if (!result.ok) {
        setInstallError(result.error ?? "Falha desconhecida ao instalar o driver.");
        return;
      }
      // O driver so fica disponivel apos reiniciar o computador (exigencia
      // do proprio instalador WDM) -- avisamos e nao tentamos ligar ainda.
      setInstallError(
        "Driver instalado. Reinicie o computador para o Windows reconhecer o novo dispositivo e depois clique em ativar de novo."
      );
      refreshAll();
      return;
    }
    setVirtualOutputEnabled(!virtualOutputEnabled);
  }

  return (
    <div className="side-panel">
      <h3>🎧 Saida de audio (monitor)</h3>
      <select
        className="output-select"
        value={outputDeviceName}
        onChange={(e) => setOutputDevice(e.target.value)}
      >
        {!outputDevices.some((d) => d.name === outputDeviceName) && (
          <option value={outputDeviceName}>{outputDeviceName || "Selecione..."}</option>
        )}
        {outputDevices.map((d) => (
          <option key={d.id} value={d.id}>
            {isVirtualDevice(d.name) ? "🔌 " : ""}
            {d.name}
            {d.isDefault ? " (padrao)" : ""}
          </option>
        ))}
      </select>
      <button
        className={`mute-btn ${monitorEnabled ? "active" : ""}`}
        style={{ width: "100%", marginTop: 4, marginBottom: 8 }}
        onClick={() => setMonitorEnabled(!monitorEnabled)}
      >
        {monitorEnabled ? "MONITOR: ON" : "MONITOR: OFF"}
      </button>

      <h3>🎙️ Mic virtual</h3>
      <button
        className={`mute-btn ${virtualOutputEnabled ? "active" : ""}`}
        style={{ width: "100%", marginTop: 4, marginBottom: 4 }}
        disabled={installing}
        onClick={handleToggleVirtual}
      >
        {installing
          ? "INSTALANDO DRIVER..."
          : virtualOutputEnabled
            ? "MIC VIRTUAL: ON"
            : vbCableDetected
              ? "MIC VIRTUAL: OFF"
              : "INSTALAR E ATIVAR"}
      </button>
      {installError && (
        <p style={{ fontSize: 11, color: installError.startsWith("Driver instalado") ? "#7de79c" : "#ff8080", marginTop: 0, marginBottom: 8 }}>
          {installError}
        </p>
      )}
      <p style={{ fontSize: 11, color: "#7de79c", marginTop: 0, marginBottom: 8 }}>
        Cria um microfone virtual com o Master do mixer, ao mesmo tempo em que o monitor continua tocando
        normalmente (as duas saidas sao independentes). Em OBS/Discord/Zoom/Teams, selecione &quot;CABLE Output
        (VB-Audio Virtual Cable)&quot; como microfone. Driver: VB-Audio VB-CABLE (vb-cable.com), doacao bem-vinda.
      </p>

      <h3>💾 Gravação</h3>
      <div style={{ display: "flex", gap: 4, marginBottom: 4 }}>
        <span
          title={recordingsDir}
          style={{
            flex: 1,
            fontSize: 11,
            color: "#aaa",
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
            alignSelf: "center",
          }}
        >
          {recordingsDir || "carregando..."}
        </span>
        <button className="topbar-btn" style={{ fontSize: 10, padding: "3px 6px" }} onClick={() => chooseRecordingsDir()}>
          Escolher pasta
        </button>
      </div>
      <input
        type="text"
        placeholder="Nome do arquivo (opcional)"
        value={nextRecordingName}
        onChange={(e) => setNextRecordingName(e.target.value)}
        className="output-select"
        style={{ marginBottom: 8 }}
      />

      <h3>Entradas disponiveis</h3>
      {inputDevices.length === 0 && <p style={{ fontSize: 12, color: "#666" }}>Nenhum dispositivo detectado.</p>}
      {inputDevices.map((d) => (
        <div className="device-row" key={d.id}>
          <span title={d.name}>
            {d.isDefault ? "🎙 " : ""}
            {d.name.length > 26 ? d.name.slice(0, 24) + "…" : d.name}
          </span>
          <button onClick={() => createChannel(d.id)}>+ Canal</button>
        </div>
      ))}
    </div>
  );
}
