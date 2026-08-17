"use client";

import { useMixerStore } from "../store/mixerStore";

function formatElapsed(totalSeconds: number): string {
  const h = Math.floor(totalSeconds / 3600);
  const m = Math.floor((totalSeconds % 3600) / 60);
  const s = totalSeconds % 60;
  return [h, m, s].map((n) => String(n).padStart(2, "0")).join(":");
}

export function RecordButton() {
  const active = useMixerStore((s) => s.recordingActive);
  const elapsed = useMixerStore((s) => s.recordingElapsedSeconds);
  const start = useMixerStore((s) => s.startRecording);
  const stop = useMixerStore((s) => s.stopRecording);

  return (
    <button
      className={`topbar-btn record-btn ${active ? "active" : ""}`}
      onClick={() => (active ? stop() : start())}
      title="Grava o Master Mix em WAV"
    >
      {active ? `⏺ REC ${formatElapsed(elapsed)}` : "⏺ GRAVAR"}
    </button>
  );
}
