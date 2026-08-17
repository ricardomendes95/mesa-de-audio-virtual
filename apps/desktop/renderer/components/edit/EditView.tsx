"use client";

import { useMixerStore } from "../../store/mixerStore";
import { channelColor } from "../ChannelStrip";
import { EqGraph } from "./EqGraph";
import { DynGraph } from "./DynGraph";
import { FxSendsTab } from "./FxSendsTab";

function peakToPercent(peak: number): number {
  if (peak <= 0.0001) return 0;
  const db = 20 * Math.log10(peak);
  const clamped = Math.max(-60, Math.min(0, db));
  return ((clamped + 60) / 60) * 100;
}

export function EditView() {
  const selectedChannelId = useMixerStore((s) => s.selectedChannelId);
  const channels = useMixerStore((s) => s.channels);
  const channelOrder = useMixerStore((s) => s.channelOrder);
  const peaks = useMixerStore((s) => s.peaks);
  const editTab = useMixerStore((s) => s.editTab);
  const setEditTab = useMixerStore((s) => s.setEditTab);
  const setSelectedChannel = useMixerStore((s) => s.setSelectedChannel);
  const setGain = useMixerStore((s) => s.setGain);
  const setMute = useMixerStore((s) => s.setMute);

  const channel = selectedChannelId ? channels[selectedChannelId] : undefined;

  if (!channel) {
    return (
      <div className="edit-empty">
        <p>Selecione um canal na mesa (MIX/GAIN) para editar EQ, DYN e FX Sends.</p>
      </div>
    );
  }

  const peak = peaks[channel.id] ?? 0;
  const index = channelOrder.indexOf(channel.id);

  return (
    <div className="edit-view">
      <div className="edit-view-main">
        <div className="channel-strip edit-mini-strip">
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
          <button className={`mute-btn ${channel.muted ? "active" : ""}`} onClick={() => setMute(channel.id, !channel.muted)}>
            MUTE
          </button>
        </div>

        <div className="edit-content">
          <div className="edit-tabs">
            <button className={`edit-tab-btn ${editTab === "eq" ? "active" : ""}`} onClick={() => setEditTab("eq")}>
              EQ
            </button>
            <button className={`edit-tab-btn ${editTab === "dyn" ? "active" : ""}`} onClick={() => setEditTab("dyn")}>
              DYN
            </button>
            <button className={`edit-tab-btn ${editTab === "fx" ? "active" : ""}`} onClick={() => setEditTab("fx")}>
              FX SENDS
            </button>
          </div>

          <div className="edit-tab-content">
            {editTab === "eq" && <EqGraph channel={channel} />}
            {editTab === "dyn" && <DynGraph channel={channel} />}
            {editTab === "fx" && <FxSendsTab channel={channel} />}
          </div>
        </div>
      </div>

      <div className="edit-channel-tabs">
        {channelOrder.map((id, i) => {
          const ch = channels[id];
          if (!ch) return null;
          return (
            <button
              key={id}
              className={`edit-channel-tab ${id === selectedChannelId ? "active" : ""}`}
              style={{ borderTopColor: channelColor(i) }}
              onClick={() => setSelectedChannel(id)}
            >
              {ch.name}
            </button>
          );
        })}
        {index === -1 && <span className="edit-channel-tab active">{channel.name} (removido)</span>}
      </div>
    </div>
  );
}
