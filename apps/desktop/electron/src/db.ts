import Database from "better-sqlite3";
import { app } from "electron";
import path from "node:path";
import fs from "node:fs";

let db: Database.Database | null = null;

/**
 * Abre (criando se necessario) o banco SQLite local. Nunca e tocado pelo
 * caminho critico de audio -- so o processo Electron le/escreve aqui, com
 * debounce (ver session.ts). Ver docs/context/ARCHITECTURE.md secao 51.
 */
export function openDatabase(): Database.Database {
  if (db) return db;

  const dataDir = path.join(app.getPath("userData"), "data");
  fs.mkdirSync(dataDir, { recursive: true });
  const dbPath = path.join(dataDir, "virtual-mixer.db");

  db = new Database(dbPath);
  db.pragma("journal_mode = WAL");

  db.exec(`
    CREATE TABLE IF NOT EXISTS projects (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS scenes (
      id TEXT PRIMARY KEY,
      project_id TEXT NOT NULL,
      name TEXT NOT NULL,
      data TEXT NOT NULL,
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS snapshots (
      id TEXT PRIMARY KEY,
      project_id TEXT NOT NULL,
      name TEXT NOT NULL,
      data TEXT NOT NULL,
      created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS application_state (
      key TEXT PRIMARY KEY,
      value TEXT NOT NULL,
      updated_at TEXT NOT NULL
    );
  `);

  console.log("[db] SQLite aberto em", dbPath);
  return db;
}

export function getDatabase(): Database.Database {
  if (!db) throw new Error("Banco de dados nao inicializado — chame openDatabase() primeiro.");
  return db;
}

export function closeDatabase() {
  db?.close();
  db = null;
}
