import { getDatabase } from "./db";

/**
 * Estado persistido da mesa (CURRENT_SESSION, secao 40 do doc de
 * requisitos). Formato deliberadamente solto (`unknown` no dsp/fx) porque
 * o processo Electron nao compartilha os tipos do renderer -- quem monta e
 * interpreta o payload e o renderer; aqui so serializa/grava.
 */
export interface PersistedSession {
  version: number;
  channels: Array<{
    deviceId: string;
    name: string;
    gainDb: number;
    muted: boolean;
    dsp: unknown;
  }>;
  outputDeviceId: string | null;
  fx: unknown;
}

const CURRENT_SESSION_KEY = "current_session";
const SESSION_VERSION = 1;

export function saveCurrentSession(session: Omit<PersistedSession, "version">) {
  const db = getDatabase();
  const stmt = db.prepare(
    `INSERT INTO application_state (key, value, updated_at) VALUES (@key, @value, @updatedAt)
     ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at`
  );
  const payload: PersistedSession = { version: SESSION_VERSION, ...session };
  stmt.run({ key: CURRENT_SESSION_KEY, value: JSON.stringify(payload), updatedAt: new Date().toISOString() });
}

export function loadCurrentSession(): PersistedSession | null {
  const db = getDatabase();
  const row = db
    .prepare(`SELECT value FROM application_state WHERE key = ?`)
    .get(CURRENT_SESSION_KEY) as { value: string } | undefined;
  if (!row) return null;
  try {
    // Migracao de versao (secao 47 do doc): so existe v1 por enquanto: se
    // uma v2 aparecer no futuro, tratar aqui antes de devolver ao renderer.
    return JSON.parse(row.value) as PersistedSession;
  } catch (e) {
    console.error("[session] Falha ao ler CURRENT_SESSION, ignorando:", e);
    return null;
  }
}
