import { randomUUID } from "node:crypto";
import { getDatabase } from "./db";

/**
 * Scenes ("SHOWS" na demo Ui16) e Snapshots (secoes 43-44 do doc de
 * requisitos). MVP de projeto unico: sem UI de gerenciamento de projetos
 * ainda, entao tudo cai num projeto default criado sob demanda -- a tabela
 * `projects` ja existe (criada em db.ts) para quando isso for necessario.
 */

const DEFAULT_PROJECT_ID = "default";

function ensureDefaultProject() {
  const db = getDatabase();
  const now = new Date().toISOString();
  db.prepare(
    `INSERT INTO projects (id, name, created_at, updated_at) VALUES (@id, @name, @now, @now)
     ON CONFLICT(id) DO NOTHING`
  ).run({ id: DEFAULT_PROJECT_ID, name: "Mesa Principal", now });
}

export interface SceneRecord {
  id: string;
  name: string;
  data: unknown;
  createdAt: string;
  updatedAt: string;
}

export interface SnapshotRecord {
  id: string;
  name: string;
  data: unknown;
  createdAt: string;
}

interface SceneRow {
  id: string;
  name: string;
  data: string;
  createdAt: string;
  updatedAt: string;
}

export function listScenes(): SceneRecord[] {
  ensureDefaultProject();
  const rows = getDatabase()
    .prepare(
      `SELECT id, name, data, created_at as createdAt, updated_at as updatedAt
       FROM scenes WHERE project_id = ? ORDER BY updated_at DESC`
    )
    .all(DEFAULT_PROJECT_ID) as SceneRow[];
  return rows.map((r) => ({ ...r, data: JSON.parse(r.data) }));
}

export function saveScene(name: string, data: unknown): SceneRecord {
  ensureDefaultProject();
  const id = randomUUID();
  const now = new Date().toISOString();
  getDatabase()
    .prepare(
      `INSERT INTO scenes (id, project_id, name, data, created_at, updated_at) VALUES (?,?,?,?,?,?)`
    )
    .run(id, DEFAULT_PROJECT_ID, name, JSON.stringify(data), now, now);
  return { id, name, data, createdAt: now, updatedAt: now };
}

export function updateScene(id: string, data: unknown) {
  const now = new Date().toISOString();
  getDatabase().prepare(`UPDATE scenes SET data = ?, updated_at = ? WHERE id = ?`).run(JSON.stringify(data), now, id);
}

export function renameScene(id: string, name: string) {
  getDatabase()
    .prepare(`UPDATE scenes SET name = ?, updated_at = ? WHERE id = ?`)
    .run(name, new Date().toISOString(), id);
}

export function deleteScene(id: string) {
  getDatabase().prepare(`DELETE FROM scenes WHERE id = ?`).run(id);
}

interface SnapshotRow {
  id: string;
  name: string;
  data: string;
  createdAt: string;
}

export function listSnapshots(): SnapshotRecord[] {
  ensureDefaultProject();
  const rows = getDatabase()
    .prepare(
      `SELECT id, name, data, created_at as createdAt FROM snapshots WHERE project_id = ? ORDER BY created_at DESC`
    )
    .all(DEFAULT_PROJECT_ID) as SnapshotRow[];
  return rows.map((r) => ({ ...r, data: JSON.parse(r.data) }));
}

export function saveSnapshot(name: string, data: unknown): SnapshotRecord {
  ensureDefaultProject();
  const id = randomUUID();
  const now = new Date().toISOString();
  getDatabase()
    .prepare(`INSERT INTO snapshots (id, project_id, name, data, created_at) VALUES (?,?,?,?,?)`)
    .run(id, DEFAULT_PROJECT_ID, name, JSON.stringify(data), now);
  return { id, name, data, createdAt: now };
}

export function renameSnapshot(id: string, name: string) {
  getDatabase().prepare(`UPDATE snapshots SET name = ? WHERE id = ?`).run(name, id);
}

export function deleteSnapshot(id: string) {
  getDatabase().prepare(`DELETE FROM snapshots WHERE id = ?`).run(id);
}
