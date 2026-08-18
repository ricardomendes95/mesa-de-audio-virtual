"use client";

import { useMixerStore } from "../store/mixerStore";

function peakToPercent(peak: number): number {
  if (peak <= 0.0001) return 0;
  const db = 20 * Math.log10(peak);
  const clamped = Math.max(-60, Math.min(0, db));
  return ((clamped + 60) / 60) * 100;
}

export function MasterStrip() {
  const masterPeak = useMixerStore((s) => s.masterPeak);
  const masterGainDb = useMixerStore((s) => s.masterGainDb);
  const setMasterGain = useMixerStore((s) => s.setMasterGain);
  const outputDeviceName = useMixerStore((s) => s.outputDeviceName);
  const virtualOutputEnabled = useMixerStore((s) => s.virtualOutputEnabled);

  return (
    <div className="channel-strip master">
      <div className="gain-readout">{masterGainDb >= 0 ? `+${masterGainDb.toFixed(1)}` : masterGainDb.toFixed(1)} dB</div>
      <div className="strip-body">
        <div className="vu-meter" style={{ width: 16 }}>
          <div className="vu-meter-fill" style={{ height: `${peakToPercent(masterPeak)}%` }} />
        </div>
        <input
          className="fader"
          type="range"
          min={-96}
          max={12}
          step={0.5}
          value={masterGainDb}
          onChange={(e) => setMasterGain(Number(e.target.value))}
        />
      </div>
      <div className="channel-buttons" style={{ visibility: virtualOutputEnabled ? "visible" : "hidden" }}>
        <button className="mute-btn active" style={{ fontSize: 9, pointerEvents: "none" }}>
          MIC VIRTUAL
        </button>
      </div>
      <div className="channel-name" title={outputDeviceName}>
        {outputDeviceName || "sem saida"}
      </div>
    </div>
  );
}
