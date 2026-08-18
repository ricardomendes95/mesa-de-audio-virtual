"use client";

import type { EngineChannelSummary } from "../global";
import { useMixerStore } from "../store/mixerStore";

/** Paleta ciclica por canal, inspirada nas cores de scribble strip da Ui16. */
const CHANNEL_COLORS = [
  "#e67e22", // laranja
  "#3498db", // azul
  "#e74c3c", // vermelho
  "#9b59b6", // roxo
  "#2ecc71", // verde
  "#f1c40f", // amarelo
  "#1abc9c", // ciano
  "#e91e8c", // rosa
];

export function channelColor(index: number): string {
  return CHANNEL_COLORS[index % CHANNEL_COLORS.length];
}

function peakToPercent(peak: number): number {
  if (peak <= 0.0001) return 0;
  const db = 20 * Math.log10(peak);
  const clamped = Math.max(-60, Math.min(0, db));
  return ((clamped + 60) / 60) * 100;
}

export function ChannelStrip({
  channel,
  peak,
  index,
}: {
  channel: EngineChannelSummary;
  peak: number;
  index: number;
}) {
  const setGain = useMixerStore((s) => s.setGain);
  const setMute = useMixerStore((s) => s.setMute);
  const setSolo = useMixerStore((s) => s.setSolo);
  const setDenoise = useMixerStore((s) => s.setDenoise);
  const removeChannel = useMixerStore((s) => s.removeChannel);
  const setSelectedChannel = useMixerStore((s) => s.setSelectedChannel);
  const selectChannelForEdit = useMixerStore((s) => s.selectChannelForEdit);
  const selected = useMixerStore((s) => s.selectedChannelId === channel.id);
  const color = channelColor(index);

  return (
    <div
      className={`channel-strip ${selected ? "selected" : ""}`}
      style={{ borderTopColor: color }}
      onClick={() => setSelectedChannel(channel.id)}
    >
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
          onClick={(e) => e.stopPropagation()}
          onChange={(e) => setGain(channel.id, Number(e.target.value))}
        />
      </div>
      <div className="channel-buttons">
        <button
          className={`mute-btn ${channel.muted ? "active" : ""}`}
          onClick={(e) => {
            e.stopPropagation();
            setMute(channel.id, !channel.muted);
          }}
        >
          MUTE
        </button>
        <button
          className={`mute-btn solo-btn ${channel.solo ? "active" : ""}`}
          onClick={(e) => {
            e.stopPropagation();
            setSolo(channel.id, !channel.solo);
          }}
        >
          SOLO
        </button>
        <button
          className={`mute-btn ${channel.dsp.denoise.enabled ? "active" : ""}`}
          title="Cancelamento de ruido por IA (RNNoise)"
          onClick={(e) => {
            e.stopPropagation();
            setDenoise(channel.id, !channel.dsp.denoise.enabled);
          }}
        >
          NR
        </button>
        <button
          className="remove-btn"
          title="Remover canal"
          onClick={(e) => {
            e.stopPropagation();
            removeChannel(channel.id);
          }}
        >
          ✕
        </button>
      </div>
      <div
        className="channel-name"
        title={`${channel.deviceName} — clique para abrir EQ/DYN/FX`}
        style={{ background: color }}
        onClick={(e) => {
          e.stopPropagation();
          selectChannelForEdit(channel.id);
        }}
      >
        {channel.name}
      </div>
    </div>
  );
}
