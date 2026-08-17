"use client";

import { useMixerStore } from "../store/mixerStore";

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
            {d.name}
            {d.isDefault ? " (padrao)" : ""}
          </option>
        ))}
      </select>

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
