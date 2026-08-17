"use client";

import type { EngineChannelSummary } from "../global";
import { useMixerStore } from "../store/mixerStore";

function peakToPercent(peak: number): number {
  if (peak <= 0.0001) return 0;
  const db = 20 * Math.log10(peak);
  const clamped = Math.max(-60, Math.min(0, db));
  return ((clamped + 60) / 60) * 100;
}

export function ChannelStrip({ channel, peak }: { channel: EngineChannelSummary; peak: number }) {
  const setGain = useMixerStore((s) => s.setGain);
  const setMute = useMixerStore((s) => s.setMute);
  const setSolo = useMixerStore((s) => s.setSolo);
  const removeChannel = useMixerStore((s) => s.removeChannel);
  const setEditingChannel = useMixerStore((s) => s.setEditingChannel);

  return (
    <div className="channel-strip">
      <div className="gain-readout">{channel.gainDb.toFixed(1)} dB</div>
      <div className="strip-body">
        <div className="vu-meter">
          <div className="vu-meter-fill" style={{ height: `${peakToPercent(peak)}%` }} />
        </div>
        <input
          className="fader"
          type="range"
          min={-60}
          max={24}
          step={0.5}
          value={channel.gainDb}
          onChange={(e) => setGain(channel.id, Number(e.target.value))}
        />
      </div>
      <div className="channel-buttons">
        <button
          className={`mute-btn ${channel.muted ? "active" : ""}`}
          onClick={() => setMute(channel.id, !channel.muted)}
        >
          MUTE
        </button>
        <button
          className={`mute-btn solo-btn ${channel.solo ? "active" : ""}`}
          onClick={() => setSolo(channel.id, !channel.solo)}
        >
          SOLO
        </button>
        <button className="remove-btn" title="Remover canal" onClick={() => removeChannel(channel.id)}>
          ✕
        </button>
      </div>
      <div
        className="channel-name"
        title={`${channel.deviceName} — clique para editar EQ/Gate/Compressor`}
        onClick={() => setEditingChannel(channel.id)}
        style={{ cursor: "pointer" }}
      >
        {channel.name}
      </div>
    </div>
  );
}
