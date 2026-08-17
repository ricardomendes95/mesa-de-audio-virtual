import { useMixerStore } from "./mixerStore";
import type { PersistedSession } from "../global";

const DEBOUNCE_MS = 1500;
let debounceTimer: ReturnType<typeof setTimeout> | null = null;

function buildPayload(): Omit<PersistedSession, "version"> {
  const state = useMixerStore.getState();
  return {
    channels: state.channelOrder
      .map((id) => state.channels[id])
      .filter((ch): ch is NonNullable<typeof ch> => Boolean(ch))
      .map((ch) => ({
        deviceId: ch.deviceName,
        name: ch.name,
        gainDb: ch.gainDb,
        muted: ch.muted,
        dsp: ch.dsp,
      })),
    outputDeviceId: state.outputDeviceName || null,
    fx: state.fx,
  };
}

/**
 * Auto-save com debounce (secao 39 do doc de requisitos): qualquer mudanca
 * relevante do estado da mesa agenda uma gravacao no SQLite apos
 * `DEBOUNCE_MS` de inatividade, evitando gravar a cada movimento de fader.
 * Chamar uma vez (ex: no mount da pagina principal).
 */
export function setupAutoSave(): () => void {
  return useMixerStore.subscribe((state, prevState) => {
    if (
      state.channels === prevState.channels &&
      state.channelOrder === prevState.channelOrder &&
      state.outputDeviceName === prevState.outputDeviceName &&
      state.fx === prevState.fx
    ) {
      return;
    }
    if (debounceTimer) clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => {
      window.mixerSession?.save(buildPayload());
    }, DEBOUNCE_MS);
  });
}
