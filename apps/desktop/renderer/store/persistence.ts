import { useMixerStore } from "./mixerStore";

const DEBOUNCE_MS = 1500;
let debounceTimer: ReturnType<typeof setTimeout> | null = null;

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
      window.mixerSession?.save(useMixerStore.getState().currentSessionData());
    }, DEBOUNCE_MS);
  });
}
