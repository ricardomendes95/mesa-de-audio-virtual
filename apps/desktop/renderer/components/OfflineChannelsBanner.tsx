"use client";

import { useMixerStore } from "../store/mixerStore";

/**
 * Aviso de canais salvos cujo dispositivo nao foi encontrado ao restaurar a
 * sessao (secao 41 do doc de requisitos: "canal continua existindo no
 * estado da mesa, mas fica OFFLINE"). Aqui simplificado para uma lista com
 * botao de nova tentativa — sem o fluxo completo de reatribuir a outro
 * dispositivo, que fica para uma iteracao futura.
 */
export function OfflineChannelsBanner() {
  const offlineChannels = useMixerStore((s) => s.offlineChannels);
  const retryOfflineChannel = useMixerStore((s) => s.retryOfflineChannel);

  if (offlineChannels.length === 0) return null;

  return (
    <div className="offline-banner">
      <span>⚠ Dispositivo(s) da sessão salva não encontrado(s):</span>
      {offlineChannels.map((c) => (
        <span key={c.deviceId} className="offline-item">
          {c.name} ({c.deviceId})
          <button className="topbar-btn" onClick={() => retryOfflineChannel(c.deviceId)}>
            Tentar novamente
          </button>
        </span>
      ))}
    </div>
  );
}
