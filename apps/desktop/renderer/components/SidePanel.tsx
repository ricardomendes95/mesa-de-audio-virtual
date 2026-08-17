"use client";

import { useMixerStore } from "../store/mixerStore";

/**
 * Deteccao heuristica de dispositivos de audio virtual (VB-CABLE e
 * similares) para orientar o usuario a rotear o Master para eles (RF-16,
 * Estrategia A do doc de requisitos: driver virtual externo ja instalado).
 * Nao ha suporte a saida dupla (monitor + virtual simultaneos) ainda — ver
 * docs/context/PROGRESS.md.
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

  return (
    <div className="side-panel">
      <h3>🎧 Ouvir saida</h3>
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
      {isVirtualDevice(outputDeviceName) && (
        <p style={{ fontSize: 11, color: "#7de79c", marginTop: -4, marginBottom: 8 }}>
          🔌 Saida virtual ativa — outros apps podem usar a entrada correspondente como microfone.
        </p>
      )}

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
