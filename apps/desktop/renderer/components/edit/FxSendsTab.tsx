"use client";

import { useState } from "react";
import type { EngineChannelSummary } from "../../global";
import { useMixerStore } from "../../store/mixerStore";
import { VertSlider } from "./EqGraph";

type FxKind = "reverb" | "delay" | "chorus";

export function FxSendsTab({ channel }: { channel: EngineChannelSummary }) {
  const setSends = useMixerStore((s) => s.setSends);
  const fx = useMixerStore((s) => s.fx);
  const setReverb = useMixerStore((s) => s.setReverb);
  const setDelay = useMixerStore((s) => s.setDelay);
  const setChorus = useMixerStore((s) => s.setChorus);
  const [selected, setSelected] = useState<FxKind>("reverb");

  const { sends } = channel.dsp;

  return (
    <div className="fx-sends-layout">
      <div className="fx-sends-column">
        <div className="eq-side-title">FX SENDS: {channel.name.toUpperCase()}</div>
        <div className="fx-send-faders">
          <FxFader
            label="REVERB"
            value={sends.reverb}
            selected={selected === "reverb"}
            onSelect={() => setSelected("reverb")}
            onChange={(v) => setSends(channel.id, { reverb: v })}
          />
          <FxFader
            label="DELAY"
            value={sends.delay}
            selected={selected === "delay"}
            onSelect={() => setSelected("delay")}
            onChange={(v) => setSends(channel.id, { delay: v })}
          />
          <FxFader
            label="CHORUS"
            value={sends.chorus}
            selected={selected === "chorus"}
            onSelect={() => setSelected("chorus")}
            onChange={(v) => setSends(channel.id, { chorus: v })}
          />
        </div>
      </div>

      <div className="fx-sends-column">
        <div className="eq-side-title">FX {selected.toUpperCase()} — PARÂMETROS (GLOBAL)</div>
        {selected === "reverb" && (
          <div className="fx-params-row">
            <VertSlider label="ROOM SIZE" unit="" value={fx.reverbRoomSize} min={0} max={1} step={0.01} onChange={(v) => setReverb({ roomSize: v })} />
            <VertSlider label="DAMPING" unit="" value={fx.reverbDamping} min={0} max={1} step={0.01} onChange={(v) => setReverb({ damping: v })} />
          </div>
        )}
        {selected === "delay" && (
          <div className="fx-params-row">
            <VertSlider label="TIME" unit="ms" value={fx.delayTimeMs} min={1} max={2000} step={5} onChange={(v) => setDelay({ timeMs: v })} />
            <VertSlider label="FEEDBACK" unit="" value={fx.delayFeedback} min={0} max={0.95} step={0.01} onChange={(v) => setDelay({ feedback: v })} />
            <VertSlider label="HIGH CUT" unit="Hz" value={fx.delayHighCutHz} min={200} max={20000} step={100} onChange={(v) => setDelay({ highCutHz: v })} />
          </div>
        )}
        {selected === "chorus" && (
          <div className="fx-params-row">
            <VertSlider label="RATE" unit="Hz" value={fx.chorusRateHz} min={0.01} max={10} step={0.01} onChange={(v) => setChorus({ rateHz: v })} />
            <VertSlider label="DEPTH" unit="ms" value={fx.chorusDepthMs} min={0.1} max={20} step={0.1} onChange={(v) => setChorus({ depthMs: v })} />
          </div>
        )}
      </div>
    </div>
  );
}

function FxFader({
  label,
  value,
  selected,
  onSelect,
  onChange,
}: {
  label: string;
  value: number;
  selected: boolean;
  onSelect: () => void;
  onChange: (v: number) => void;
}) {
  return (
    <div className={`fx-fader ${selected ? "selected" : ""}`} onClick={onSelect}>
      <div className="fx-fader-value">{Math.round(value * 100)}%</div>
      <input
        className="fader"
        type="range"
        min={0}
        max={100}
        step={1}
        value={Math.round(value * 100)}
        onClick={(e) => e.stopPropagation()}
        onChange={(e) => onChange(Number(e.target.value) / 100)}
      />
      <div className="fx-fader-label">{label}</div>
    </div>
  );
}
