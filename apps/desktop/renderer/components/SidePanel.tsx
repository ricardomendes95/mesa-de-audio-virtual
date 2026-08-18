"use client";

import { useMixerStore } from "../store/mixerStore";

/**
 * Deteccao heuristica de dispositivos de audio virtual (VB-CABLE e
 * similares) para sugerir/destacar candidatos ao usuario tanto no monitor
 * quanto na saida virtual dedicada (RF-16, Estrategia A do doc de
 * requisitos: driver virtual externo ja instalado).
 */
function isVirtualDevice(name: string): boolean {
  const n = name.toLowerCase();
  return n.includes("cable") || n.includes("vb-audio") || n.includes("virtual");
}

export function SidePanel() {
  const inputDevices = useMixerStore((s) => s.inputDevices);
  const outputDevices = useMixerStore((s) => s.outputDevices);
  const outputDeviceName = useMixerStore((s) => s.outputDeviceName);
  const createChannel = useMixerStore((s) => s.createChannel);
  const setOutputDevice = useMixerStore((s) => s.setOutputDevice);
  const virtualOutputDeviceName = useMixerStore((s) => s.virtualOutputDeviceName);
  const virtualOutputEnabled = useMixerStore((s) => s.virtualOutputEnabled);
  const setVirtualOutputDevice = useMixerStore((s) => s.setVirtualOutputDevice);
  const setVirtualOutputEnabled = useMixerStore((s) => s.setVirtualOutputEnabled);

  return (
    <div className="side-panel">
      <h3>🎧 Ouvir saida (monitor)</h3>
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

      <h3>🎙️ Saida virtual (mic virtual)</h3>
      <select
        className="output-select"
        value={virtualOutputDeviceName ?? ""}
        onChange={(e) => setVirtualOutputDevice(e.target.value)}
      >
        <option value="" disabled>
          Selecione...
        </option>
        {outputDevices.map((d) => (
          <option key={d.id} value={d.id}>
            {isVirtualDevice(d.name) ? "🔌 " : ""}
            {d.name}
          </option>
        ))}
      </select>
      <button
        className={`mute-btn ${virtualOutputEnabled ? "active" : ""}`}
        style={{ width: "100%", marginTop: 4, marginBottom: 4 }}
        disabled={!virtualOutputDeviceName}
        onClick={() => setVirtualOutputEnabled(!virtualOutputEnabled)}
      >
        {virtualOutputEnabled ? "SAIDA VIRTUAL: ON" : "SAIDA VIRTUAL: OFF"}
      </button>
      <p style={{ fontSize: 11, color: "#7de79c", marginTop: 0, marginBottom: 8 }}>
        Rota o Master para um dispositivo separado, ao mesmo tempo em que o monitor continua tocando. Em
        OBS/Discord/Zoom/Teams, selecione a entrada correspondente como microfone. Se nenhum dispositivo do tipo
        🔌 aparecer na lista, instale um driver de cabo de audio virtual (ex. VB-CABLE) manualmente.
      </p>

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
