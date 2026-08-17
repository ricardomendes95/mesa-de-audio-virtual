"use client";

import { useMixerStore } from "../store/mixerStore";

function Field({
  label,
  value,
  unit,
  min,
  max,
  step,
  onChange,
}: {
  label: string;
  value: number;
  unit: string;
  min: number;
  max: number;
  step: number;
  onChange: (v: number) => void;
}) {
  return (
    <label className="edit-field">
      <span>
        {label}: {value.toFixed(1)}
        {unit}
      </span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
      />
    </label>
  );
}

function SectionToggle({ label, enabled, onToggle }: { label: string; enabled: boolean; onToggle: () => void }) {
  return (
    <div className="edit-section-header">
      <strong>{label}</strong>
      <button className={`mute-btn ${enabled ? "active" : ""}`} onClick={onToggle}>
        {enabled ? "ON" : "OFF"}
      </button>
    </div>
  );
}

export function ChannelEditPanel() {
  const editingChannelId = useMixerStore((s) => s.editingChannelId);
  const setEditingChannel = useMixerStore((s) => s.setEditingChannel);
  const channel = useMixerStore((s) => (editingChannelId ? s.channels[editingChannelId] : undefined));
  const setHpf = useMixerStore((s) => s.setHpf);
  const setEqBand = useMixerStore((s) => s.setEqBand);
  const setGate = useMixerStore((s) => s.setGate);
  const setCompressor = useMixerStore((s) => s.setCompressor);
  const setSends = useMixerStore((s) => s.setSends);

  if (!editingChannelId || !channel) return null;

  const { hpf, eq, gate, compressor, sends } = channel.dsp;
  const bandLabels = ["LOW", "LOW MID", "HIGH MID", "HIGH"];

  return (
    <div className="edit-overlay" onClick={() => setEditingChannel(null)}>
      <div className="edit-panel" onClick={(e) => e.stopPropagation()}>
        <div className="edit-panel-header">
          <strong>{channel.name} — EQ / DYN</strong>
          <button className="remove-btn" onClick={() => setEditingChannel(null)}>
            ✕ fechar
          </button>
        </div>

        <div className="edit-columns">
          <div className="edit-column">
            <SectionToggle
              label="HPF"
              enabled={hpf.enabled}
              onToggle={() => setHpf(channel.id, { enabled: !hpf.enabled })}
            />
            <Field
              label="Frequencia"
              value={hpf.freqHz}
              unit=" Hz"
              min={20}
              max={300}
              step={1}
              onChange={(v) => setHpf(channel.id, { freqHz: v })}
            />

            <h4>EQ Parametrico 4 Bandas</h4>
            {eq.map((band, i) => (
              <div key={i} className="eq-band">
                <SectionToggle
                  label={bandLabels[i]}
                  enabled={band.enabled}
                  onToggle={() => setEqBand(channel.id, i, { enabled: !band.enabled })}
                />
                <Field
                  label="Freq"
                  value={band.freqHz}
                  unit=" Hz"
                  min={20}
                  max={20000}
                  step={10}
                  onChange={(v) => setEqBand(channel.id, i, { freqHz: v })}
                />
                <Field
                  label="Gain"
                  value={band.gainDb}
                  unit=" dB"
                  min={-18}
                  max={18}
                  step={0.5}
                  onChange={(v) => setEqBand(channel.id, i, { gainDb: v })}
                />
                <Field
                  label="Q"
                  value={band.q}
                  unit=""
                  min={0.1}
                  max={10}
                  step={0.1}
                  onChange={(v) => setEqBand(channel.id, i, { q: v })}
                />
              </div>
            ))}
          </div>

          <div className="edit-column">
            <SectionToggle
              label="NOISE GATE"
              enabled={gate.enabled}
              onToggle={() => setGate(channel.id, { enabled: !gate.enabled })}
            />
            <Field
              label="Threshold"
              value={gate.thresholdDb}
              unit=" dB"
              min={-80}
              max={0}
              step={1}
              onChange={(v) => setGate(channel.id, { thresholdDb: v })}
            />
            <Field
              label="Attack"
              value={gate.attackMs}
              unit=" ms"
              min={0.1}
              max={500}
              step={1}
              onChange={(v) => setGate(channel.id, { attackMs: v })}
            />
            <Field
              label="Hold"
              value={gate.holdMs}
              unit=" ms"
              min={0}
              max={2000}
              step={10}
              onChange={(v) => setGate(channel.id, { holdMs: v })}
            />
            <Field
              label="Release"
              value={gate.releaseMs}
              unit=" ms"
              min={1}
              max={4000}
              step={10}
              onChange={(v) => setGate(channel.id, { releaseMs: v })}
            />
            <Field
              label="Range"
              value={gate.rangeDb}
              unit=" dB"
              min={-96}
              max={0}
              step={1}
              onChange={(v) => setGate(channel.id, { rangeDb: v })}
            />

            <h4 style={{ marginTop: 20 }}>COMPRESSOR</h4>
            <SectionToggle
              label="COMPRESSOR"
              enabled={compressor.enabled}
              onToggle={() => setCompressor(channel.id, { enabled: !compressor.enabled })}
            />
            <Field
              label="Threshold"
              value={compressor.thresholdDb}
              unit=" dB"
              min={-60}
              max={0}
              step={1}
              onChange={(v) => setCompressor(channel.id, { thresholdDb: v })}
            />
            <Field
              label="Ratio"
              value={compressor.ratio}
              unit=":1"
              min={1}
              max={20}
              step={0.5}
              onChange={(v) => setCompressor(channel.id, { ratio: v })}
            />
            <Field
              label="Attack"
              value={compressor.attackMs}
              unit=" ms"
              min={0.1}
              max={200}
              step={0.5}
              onChange={(v) => setCompressor(channel.id, { attackMs: v })}
            />
            <Field
              label="Release"
              value={compressor.releaseMs}
              unit=" ms"
              min={5}
              max={2000}
              step={5}
              onChange={(v) => setCompressor(channel.id, { releaseMs: v })}
            />
            <Field
              label="Makeup"
              value={compressor.makeupDb}
              unit=" dB"
              min={0}
              max={24}
              step={0.5}
              onChange={(v) => setCompressor(channel.id, { makeupDb: v })}
            />

            <h4 style={{ marginTop: 20 }}>FX SENDS</h4>
            <Field
              label="Reverb Send"
              value={sends.reverb * 100}
              unit="%"
              min={0}
              max={100}
              step={1}
              onChange={(v) => setSends(channel.id, { reverb: v / 100 })}
            />
            <Field
              label="Delay Send"
              value={sends.delay * 100}
              unit="%"
              min={0}
              max={100}
              step={1}
              onChange={(v) => setSends(channel.id, { delay: v / 100 })}
            />
            <Field
              label="Chorus Send"
              value={sends.chorus * 100}
              unit="%"
              min={0}
              max={100}
              step={1}
              onChange={(v) => setSends(channel.id, { chorus: v / 100 })}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
