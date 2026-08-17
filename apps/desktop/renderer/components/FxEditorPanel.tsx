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
        {label}: {value.toFixed(2)}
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

export function FxEditorPanel() {
  const open = useMixerStore((s) => s.fxEditorOpen);
  const setOpen = useMixerStore((s) => s.setFxEditorOpen);
  const fx = useMixerStore((s) => s.fx);
  const setReverb = useMixerStore((s) => s.setReverb);
  const setDelay = useMixerStore((s) => s.setDelay);
  const setChorus = useMixerStore((s) => s.setChorus);

  if (!open) return null;

  return (
    <div className="edit-overlay" onClick={() => setOpen(false)}>
      <div className="edit-panel" onClick={(e) => e.stopPropagation()}>
        <div className="edit-panel-header">
          <strong>Efeitos Globais (Reverb / Delay / Chorus)</strong>
          <button className="remove-btn" onClick={() => setOpen(false)}>
            ✕ fechar
          </button>
        </div>
        <div className="edit-columns" style={{ gridTemplateColumns: "1fr 1fr 1fr" }}>
          <div className="edit-column">
            <h4>FX 1 — REVERB</h4>
            <Field
              label="Room Size"
              value={fx.reverbRoomSize}
              unit=""
              min={0}
              max={1}
              step={0.01}
              onChange={(v) => setReverb({ roomSize: v })}
            />
            <Field
              label="Damping"
              value={fx.reverbDamping}
              unit=""
              min={0}
              max={1}
              step={0.01}
              onChange={(v) => setReverb({ damping: v })}
            />
          </div>
          <div className="edit-column">
            <h4>FX 2 — DELAY</h4>
            <Field
              label="Time"
              value={fx.delayTimeMs}
              unit=" ms"
              min={1}
              max={2000}
              step={5}
              onChange={(v) => setDelay({ timeMs: v })}
            />
            <Field
              label="Feedback"
              value={fx.delayFeedback}
              unit=""
              min={0}
              max={0.95}
              step={0.01}
              onChange={(v) => setDelay({ feedback: v })}
            />
            <Field
              label="High Cut"
              value={fx.delayHighCutHz}
              unit=" Hz"
              min={200}
              max={20000}
              step={100}
              onChange={(v) => setDelay({ highCutHz: v })}
            />
          </div>
          <div className="edit-column">
            <h4>FX 3 — CHORUS</h4>
            <Field
              label="Rate"
              value={fx.chorusRateHz}
              unit=" Hz"
              min={0.01}
              max={10}
              step={0.01}
              onChange={(v) => setChorus({ rateHz: v })}
            />
            <Field
              label="Depth"
              value={fx.chorusDepthMs}
              unit=" ms"
              min={0.1}
              max={20}
              step={0.1}
              onChange={(v) => setChorus({ depthMs: v })}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
