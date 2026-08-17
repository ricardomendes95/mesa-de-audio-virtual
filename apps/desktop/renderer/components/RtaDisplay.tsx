"use client";

import { useMixerStore } from "../store/mixerStore";

export function RtaDisplay() {
  const bands = useMixerStore((s) => s.rtaBands);

  if (bands.length === 0) return null;

  return (
    <div className="rta-display">
      {bands.map((db, i) => {
        const pct = Math.max(0, Math.min(100, ((db + 90) / 90) * 100));
        return <div key={i} className="rta-bar" style={{ height: `${pct}%` }} />;
      })}
    </div>
  );
}
