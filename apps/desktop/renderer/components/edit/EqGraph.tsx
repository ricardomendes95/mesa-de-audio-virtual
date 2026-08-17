"use client";

import { useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import type { EngineChannelSummary } from "../../global";
import { useMixerStore } from "../../store/mixerStore";

const MIN_F = 20;
const MAX_F = 20000;
const MIN_G = -18;
const MAX_G = 18;
const LOG_MIN = Math.log10(MIN_F);
const LOG_MAX = Math.log10(MAX_F);

function freqToX(f: number) {
  return ((Math.log10(Math.max(MIN_F, Math.min(MAX_F, f))) - LOG_MIN) / (LOG_MAX - LOG_MIN)) * 100;
}
function xToFreq(xPct: number) {
  const t = Math.max(0, Math.min(1, xPct / 100));
  return Math.pow(10, LOG_MIN + t * (LOG_MAX - LOG_MIN));
}
function gainToY(g: number) {
  return ((MAX_G - g) / (MAX_G - MIN_G)) * 100;
}
function yToGain(yPct: number) {
  const t = Math.max(0, Math.min(100, yPct));
  return MAX_G - (t / 100) * (MAX_G - MIN_G);
}

const FREQ_MARKS = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];
const BAND_LABELS = ["1", "2", "3", "4"];
const BAND_COLORS = ["#2ecc71", "#e74c3c", "#9b59b6", "#d4a017"];

type Selected = "hpf" | 0 | 1 | 2 | 3;

/** Curva visual aproximada (soma de "bumps" gaussianos por banda ativa) --
 * so para desenho, o processamento real usa os biquads do motor Rust. */
function buildCurvePath(bands: EngineChannelSummary["dsp"]["eq"], hpfEnabled: boolean, hpfFreq: number) {
  const points: string[] = [];
  const steps = 120;
  for (let i = 0; i <= steps; i++) {
    const xPct = (i / steps) * 100;
    const f = xToFreq(xPct);
    let g = 0;
    for (const band of bands) {
      if (!band.enabled) continue;
      const octaves = Math.log2(f / band.freqHz);
      const width = 1.4 / Math.max(0.15, band.q);
      g += band.gainDb * Math.exp(-(octaves * octaves) / (2 * width * width));
    }
    if (hpfEnabled && f < hpfFreq * 4) {
      const octavesBelow = Math.log2(hpfFreq / f);
      if (octavesBelow > 0) g -= Math.min(40, octavesBelow * 14);
    }
    const yPct = gainToY(Math.max(MIN_G, Math.min(MAX_G, g)));
    points.push(`${xPct.toFixed(2)},${yPct.toFixed(2)}`);
  }
  return `M${points.join(" L")}`;
}

export function EqGraph({ channel }: { channel: EngineChannelSummary }) {
  const setHpf = useMixerStore((s) => s.setHpf);
  const setEqBand = useMixerStore((s) => s.setEqBand);
  const [selected, setSelected] = useState<Selected>(0);
  const [showRta, setShowRta] = useState(false);
  const rtaBands = useMixerStore((s) => s.rtaBands);
  const plotRef = useRef<HTMLDivElement>(null);
  const dragging = useRef<Selected | null>(null);

  const { hpf, eq } = channel.dsp;

  function pointFromEvent(e: { clientX: number; clientY: number }) {
    const rect = plotRef.current?.getBoundingClientRect();
    if (!rect) return null;
    const xPct = ((e.clientX - rect.left) / rect.width) * 100;
    const yPct = ((e.clientY - rect.top) / rect.height) * 100;
    return { freq: xToFreq(xPct), gain: yToGain(yPct) };
  }

  function handlePointerDown(point: Selected) {
    return (e: ReactPointerEvent) => {
      e.stopPropagation();
      setSelected(point);
      dragging.current = point;
      const move = (ev: PointerEvent) => {
        const p = pointFromEvent(ev);
        if (!p || dragging.current === null) return;
        if (dragging.current === "hpf") {
          setHpf(channel.id, { freqHz: Math.round(p.freq) });
        } else {
          setEqBand(channel.id, dragging.current, { freqHz: Math.round(p.freq), gainDb: Math.round(p.gain * 10) / 10 });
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

  const curvePath = buildCurvePath(eq, hpf.enabled, hpf.freqHz);
  const selectedBand = typeof selected === "number" ? eq[selected] : null;

  return (
    <div className="eq-layout">
      <div className="eq-plot" ref={plotRef}>
        {FREQ_MARKS.map((f) => (
          <div key={f} className="eq-vline" style={{ left: `${freqToX(f)}%` }}>
            <span>{f >= 1000 ? `${f / 1000}k` : f}</span>
          </div>
        ))}
        {[MIN_G, MIN_G / 2, 0, MAX_G / 2, MAX_G].map((g) => (
          <div key={g} className={`eq-hline ${g === 0 ? "zero" : ""}`} style={{ top: `${gainToY(g)}%` }}>
            <span>{g > 0 ? `+${g}` : g}</span>
          </div>
        ))}

        {showRta && rtaBands.length > 0 && (
          <svg className="eq-rta-overlay" viewBox="0 0 100 100" preserveAspectRatio="none">
            <polyline
              fill="rgba(111,208,255,0.15)"
              stroke="rgba(111,208,255,0.5)"
              strokeWidth="0.5"
              points={
                "0,100 " +
                rtaBands
                  .map((db, i) => {
                    const f = MIN_F * Math.pow(MAX_F / MIN_F, i / (rtaBands.length - 1));
                    const x = freqToX(f);
                    const y = 100 - ((db + 90) / 90) * 100;
                    return `${x},${y}`;
                  })
                  .join(" ") +
                " 100,100"
              }
            />
          </svg>
        )}

        <svg className="eq-curve-svg" viewBox="0 0 100 100" preserveAspectRatio="none">
          <path d={curvePath} fill="none" stroke="#fff" strokeWidth="0.6" vectorEffect="non-scaling-stroke" />
        </svg>

        <div
          className={`eq-point hpf ${selected === "hpf" ? "active" : ""}`}
          style={{ left: `${freqToX(hpf.freqHz)}%`, top: `${gainToY(0)}%`, opacity: hpf.enabled ? 1 : 0.4 }}
          onPointerDown={handlePointerDown("hpf")}
        >
          HPF
        </div>

        {eq.map((band, i) => (
          <div
            key={i}
            className={`eq-point band ${selected === i ? "active" : ""}`}
            style={{
              left: `${freqToX(band.freqHz)}%`,
              top: `${gainToY(band.gainDb)}%`,
              background: BAND_COLORS[i],
              opacity: band.enabled ? 1 : 0.4,
            }}
            onPointerDown={handlePointerDown(i as Selected)}
          >
            {BAND_LABELS[i]}
          </div>
        ))}
      </div>

      <div className="eq-side">
        {selected === "hpf" ? (
          <>
            <div className="eq-side-title">HPF</div>
            <VertSlider label="FREQ" unit="Hz" value={hpf.freqHz} min={20} max={300} onChange={(v) => setHpf(channel.id, { freqHz: v })} />
            <button className={`mute-btn ${hpf.enabled ? "active" : ""}`} onClick={() => setHpf(channel.id, { enabled: !hpf.enabled })}>
              {hpf.enabled ? "ON" : "OFF"}
            </button>
          </>
        ) : selectedBand ? (
          <>
            <div className="eq-side-title">BANDA {BAND_LABELS[selected as number]}</div>
            <VertSlider
              label="FREQ"
              unit="Hz"
              value={selectedBand.freqHz}
              min={20}
              max={20000}
              onChange={(v) => setEqBand(channel.id, selected as number, { freqHz: v })}
            />
            <VertSlider
              label="Q"
              unit=""
              value={selectedBand.q}
              min={0.1}
              max={10}
              step={0.1}
              onChange={(v) => setEqBand(channel.id, selected as number, { q: v })}
            />
            <VertSlider
              label="GAIN"
              unit="dB"
              value={selectedBand.gainDb}
              min={-18}
              max={18}
              step={0.5}
              onChange={(v) => setEqBand(channel.id, selected as number, { gainDb: v })}
            />
            <button
              className={`mute-btn ${selectedBand.enabled ? "active" : ""}`}
              onClick={() => setEqBand(channel.id, selected as number, { enabled: !selectedBand.enabled })}
            >
              {selectedBand.enabled ? "ON" : "OFF"}
            </button>
          </>
        ) : null}
      </div>

      <div className="eq-footer">
        <button className={`topbar-btn ${showRta ? "active-outline" : ""}`} onClick={() => setShowRta((v) => !v)}>
          RTA
        </button>
        <button
          className="topbar-btn"
          onClick={() => {
            setHpf(channel.id, { enabled: false, freqHz: 80 });
            eq.forEach((_, i) =>
              setEqBand(channel.id, i, { enabled: false, gainDb: 0, q: 1, freqHz: [120, 500, 2500, 10000][i] })
            );
          }}
        >
          RESET
        </button>
      </div>
    </div>
  );
}

export function VertSlider({
  label,
  unit,
  value,
  min,
  max,
  step = 1,
  onChange,
}: {
  label: string;
  unit: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number) => void;
}) {
  return (
    <div className="vert-slider">
      <div className="vert-slider-label">{label}</div>
      <div className="vert-slider-value">
        {value.toFixed(unit === "Hz" ? 0 : 1)}
        {unit}
      </div>
      <input
        type="range"
        className="vert-slider-input"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
      />
    </div>
  );
}
