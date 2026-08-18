"use client";

import { useRef, type PointerEvent as ReactPointerEvent } from "react";
import type { EngineChannelSummary } from "../../global";
import { useMixerStore } from "../../store/mixerStore";
import { VertSlider } from "./EqGraph";

const AXIS_MIN = -80;
const AXIS_MAX = 0;
const AXIS_MARKS = [-80, -60, -40, -20, 0];

function toPct(v: number) {
  return ((Math.max(AXIS_MIN, Math.min(AXIS_MAX, v)) - AXIS_MIN) / (AXIS_MAX - AXIS_MIN)) * 100;
}
function fromPctX(xPct: number) {
  const t = Math.max(0, Math.min(100, xPct)) / 100;
  return AXIS_MIN + t * (AXIS_MAX - AXIS_MIN);
}

function transferCurve(threshold: number, ratio: number) {
  const points: string[] = [];
  for (let x = AXIS_MIN; x <= AXIS_MAX; x += 2) {
    const y = x <= threshold ? x : threshold + (x - threshold) / Math.max(1, ratio);
    points.push(`${toPct(x)},${100 - toPct(y)}`);
  }
  return `M${points.join(" L")}`;
}

/** Mapeia um nivel linear (0..1, ja em escala de picos do motor) para % de
 * altura de barra, na mesma faixa -60..0dB usada pelos VU meters da mesa. */
function levelToPercent(level: number): number {
  if (level <= 0.0001) return 0;
  const db = 20 * Math.log10(level);
  const clamped = Math.max(-60, Math.min(0, db));
  return ((clamped + 60) / 60) * 100;
}

/** Reducao de ganho do compressor (0..24dB) para % de altura de barra. */
function gainReductionToPercent(db: number): number {
  return Math.max(0, Math.min(100, (db / 24) * 100));
}

export function DynGraph({ channel }: { channel: EngineChannelSummary }) {
  const setGate = useMixerStore((s) => s.setGate);
  const setCompressor = useMixerStore((s) => s.setCompressor);
  const inPeak = useMixerStore((s) => s.inPeaks[channel.id] ?? 0);
  const outPeak = useMixerStore((s) => s.peaks[channel.id] ?? 0);
  const gainReductionDb = useMixerStore((s) => s.gainReductions[channel.id] ?? 0);
  const plotRef = useRef<HTMLDivElement>(null);
  const dragging = useRef<"threshold" | "gate" | null>(null);

  const { gate, compressor } = channel.dsp;

  function xFromEvent(e: { clientX: number }) {
    const rect = plotRef.current?.getBoundingClientRect();
    if (!rect) return null;
    return fromPctX(((e.clientX - rect.left) / rect.width) * 100);
  }

  // O ponto G se move de baixo pra cima (quanto mais alto, maior o gate),
  // igual ao slider vertical -- diferente do T (threshold do compressor),
  // que continua deslizando ao longo da curva diagonal (eixo X).
  function yFromEvent(e: { clientY: number }) {
    const rect = plotRef.current?.getBoundingClientRect();
    if (!rect) return null;
    const topPct = ((e.clientY - rect.top) / rect.height) * 100;
    return fromPctX(100 - topPct);
  }

  function startDrag(kind: "threshold" | "gate") {
    return (e: ReactPointerEvent) => {
      e.stopPropagation();
      dragging.current = kind;
      const move = (ev: PointerEvent) => {
        if (dragging.current === null) return;
        if (dragging.current === "threshold") {
          const x = xFromEvent(ev);
          if (x === null) return;
          setCompressor(channel.id, { thresholdDb: Math.max(-60, Math.round(x)) });
        } else {
          const y = yFromEvent(ev);
          if (y === null) return;
          setGate(channel.id, { thresholdDb: Math.round(y) });
        }
      };
      const up = () => {
        dragging.current = null;
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", up);
      };
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", up);
    };
  }

  const curvePath = transferCurve(compressor.thresholdDb, compressor.ratio);

  return (
    <div className="dyn-layout">
      <div className="dyn-plot" ref={plotRef}>
        <div className="dyn-gate-zone" style={{ height: `${toPct(gate.thresholdDb)}%`, opacity: gate.enabled ? 1 : 0.25 }} />
        {AXIS_MARKS.map((v) => (
          <div key={`x${v}`} className="eq-vline" style={{ left: `${toPct(v)}%` }}>
            <span>{v}</span>
          </div>
        ))}
        {AXIS_MARKS.map((v) => (
          <div key={`y${v}`} className={`eq-hline ${v === 0 ? "zero" : ""}`} style={{ top: `${100 - toPct(v)}%` }}>
            <span>{v}</span>
          </div>
        ))}
        <svg className="eq-curve-svg" viewBox="0 0 100 100" preserveAspectRatio="none">
          <line x1="0" y1="100" x2="100" y2="0" stroke="#3a3e48" strokeWidth="0.4" vectorEffect="non-scaling-stroke" />
          <path
            d={curvePath}
            fill="none"
            stroke={compressor.enabled ? "#6fd0ff" : "#555"}
            strokeWidth="0.8"
            vectorEffect="non-scaling-stroke"
          />
        </svg>

        <div
          className="eq-point gate-point"
          style={{ left: "6%", top: `${100 - toPct(gate.thresholdDb)}%`, opacity: gate.enabled ? 1 : 0.4 }}
          onPointerDown={startDrag("gate")}
        >
          G
        </div>
        <div
          className="eq-point threshold-point"
          style={{
            left: `${toPct(compressor.thresholdDb)}%`,
            top: `${100 - toPct(compressor.thresholdDb)}%`,
            opacity: compressor.enabled ? 1 : 0.4,
          }}
          onPointerDown={startDrag("threshold")}
        >
          T
        </div>
      </div>

      <div className="dyn-meters">
        <div className="dyn-meter-col">
          <div className="vu-meter dyn-meter-bar">
            <div className="vu-meter-fill" style={{ height: `${levelToPercent(inPeak)}%` }} />
          </div>
          <span className="dyn-meter-label">IN</span>
        </div>
        <div className="dyn-meter-col">
          <div className="vu-meter dyn-meter-bar">
            <div className="vu-meter-fill" style={{ height: `${levelToPercent(outPeak)}%` }} />
          </div>
          <span className="dyn-meter-label">OUT</span>
        </div>
        <div className="dyn-meter-col">
          <div className="vu-meter dyn-meter-bar comp">
            <div className="vu-meter-fill comp-fill" style={{ height: `${gainReductionToPercent(gainReductionDb)}%` }} />
          </div>
          <span className="dyn-meter-label">COMP</span>
        </div>
      </div>

      <div className="dyn-side">
        <div className="dyn-slider-row">
          <VertSlider label="GATE" unit="dB" value={gate.thresholdDb} min={-80} max={0} onChange={(v) => setGate(channel.id, { thresholdDb: v })} />
          <VertSlider label="RATIO" unit=":1" value={compressor.ratio} min={1} max={20} step={0.5} onChange={(v) => setCompressor(channel.id, { ratio: v })} />
          <VertSlider label="ATTACK" unit="ms" value={compressor.attackMs} min={0.1} max={200} step={0.5} onChange={(v) => setCompressor(channel.id, { attackMs: v })} />
          <VertSlider label="RELEASE" unit="ms" value={compressor.releaseMs} min={5} max={2000} step={5} onChange={(v) => setCompressor(channel.id, { releaseMs: v })} />
          <VertSlider label="GAIN" unit="dB" value={compressor.makeupDb} min={0} max={24} step={0.5} onChange={(v) => setCompressor(channel.id, { makeupDb: v })} />
        </div>
        <div className="dyn-toggle-row">
          <button className={`mute-btn ${gate.enabled ? "active" : ""}`} onClick={() => setGate(channel.id, { enabled: !gate.enabled })}>
            GATE {gate.enabled ? "ON" : "OFF"}
          </button>
          <button
            className={`mute-btn ${compressor.enabled ? "active" : ""}`}
            onClick={() => setCompressor(channel.id, { enabled: !compressor.enabled })}
          >
            COMP {compressor.enabled ? "ON" : "OFF"}
          </button>
        </div>
      </div>

      <div className="eq-footer dyn-footer">
        <span className="dyn-footer-label">GATE AVANÇADO:</span>
        <label className="edit-field-inline">
          Attack
          <input type="range" min={0.1} max={500} step={1} value={gate.attackMs} onChange={(e) => setGate(channel.id, { attackMs: Number(e.target.value) })} />
        </label>
        <label className="edit-field-inline">
          Hold
          <input type="range" min={0} max={2000} step={10} value={gate.holdMs} onChange={(e) => setGate(channel.id, { holdMs: Number(e.target.value) })} />
        </label>
        <label className="edit-field-inline">
          Release
          <input type="range" min={1} max={4000} step={10} value={gate.releaseMs} onChange={(e) => setGate(channel.id, { releaseMs: Number(e.target.value) })} />
        </label>
        <label className="edit-field-inline">
          Range
          <input type="range" min={-96} max={0} step={1} value={gate.rangeDb} onChange={(e) => setGate(channel.id, { rangeDb: Number(e.target.value) })} />
        </label>
      </div>
    </div>
  );
}
