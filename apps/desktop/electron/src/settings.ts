import { getDatabase } from "./db";

/**
 * Preferencias soltas do app (ex: pasta de gravacoes escolhida pelo
 * usuario), guardadas na mesma tabela `application_state` do CURRENT_SESSION
 * (ver db.ts), so que com chaves proprias -- nao faz sentido uma tabela
 * dedicada para meia duzia de valores simples.
 */
const RECORDINGS_DIR_KEY = "recordings_dir";

function getSetting(key: string): string | null {
  const db = getDatabase();
  const row = db.prepare(`SELECT value FROM application_state WHERE key = ?`).get(key) as
    | { value: string }
    | undefined;
  return row?.value ?? null;
}

function setSetting(key: string, value: string) {
  const db = getDatabase();
  const stmt = db.prepare(
    `INSERT INTO application_state (key, value, updated_at) VALUES (@key, @value, @updatedAt)
     ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at`
  );
  stmt.run({ key, value, updatedAt: new Date().toISOString() });
}

export function getRecordingsDir(): string | null {
  return getSetting(RECORDINGS_DIR_KEY);
}

export function setRecordingsDir(dir: string) {
  setSetting(RECORDINGS_DIR_KEY, dir);
}
