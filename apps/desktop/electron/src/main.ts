import { app, BrowserWindow, ipcMain, dialog } from "electron";
import { ChildProcess, spawn } from "node:child_process";
import path from "node:path";
import fs from "node:fs";
import http from "node:http";
import WebSocket from "ws";
import { openDatabase, closeDatabase } from "./db";
import { loadCurrentSession, saveCurrentSession, PersistedSession } from "./session";
import { getRecordingsDir, setRecordingsDir as persistRecordingsDir } from "./settings";
import * as scenes from "./scenes";
import { installVBCable } from "./vbcable";

const IPC_URL = "ws://127.0.0.1:47812";
const IS_DEV = !app.isPackaged;

let mainWindow: BrowserWindow | null = null;
let engineProcess: ChildProcess | null = null;
let ws: WebSocket | null = null;
let reconnectTimer: NodeJS.Timeout | null = null;
let isQuitting = false;

/** Evita "Object has been destroyed": eventos assincronos do WebSocket (ex.
 * "close" disparado ao derrubarmos a conexao no before-quit) podem chegar
 * depois que a janela ja foi destruida pelo window-all-closed. */
function safeSend(channel: string, payload: unknown) {
  if (mainWindow && !mainWindow.isDestroyed()) {
    mainWindow.webContents.send(channel, payload);
  }
}

/**
 * Localiza o binario do Audio Engine (crate Rust). Em dev, relativo ao repo
 * (3 niveis acima de apps/desktop/electron/dist/main.js). Empacotado, o
 * electron-builder copia o .exe para `resources/engine/` (extraResources).
 */
function resolveEnginePath(): string | null {
  const candidates = IS_DEV
    ? [
        path.join(__dirname, "..", "..", "..", "..", "audio-engine", "target", "debug", "audio-engine.exe"),
        path.join(__dirname, "..", "..", "..", "..", "audio-engine", "target", "release", "audio-engine.exe"),
      ]
    : [
        path.join(process.resourcesPath, "engine", "audio-engine.exe"),
        // pacote portatil (zip da release): engine ao lado do app
        path.join(__dirname, "..", "..", "..", "..", "audio-engine", "target", "release", "audio-engine.exe"),
      ];
  return candidates.find((p) => fs.existsSync(p)) ?? null;
}

function startEngineProcess() {
  const enginePath = resolveEnginePath();
  if (!enginePath) {
    console.warn(
      "[main] Binario do audio-engine nao encontrado. Rode `cargo build` em audio-engine/ " +
        "ou inicie o processo manualmente antes de abrir o app."
    );
    return;
  }
  console.log("[main] Iniciando Audio Engine:", enginePath);
  // audio-engine.exe e um binario de subsistema console do Windows -- se o
  // processo pai (Electron) nao tiver um console proprio para herdar (caso
  // do app empacotado, aberto por duplo-clique), o Windows abre uma janela
  // de terminal nova so para ele. `windowsHide` evita essa janela sempre,
  // em dev e em produção; stdout/stderr sao encanados de volta para o log
  // do Electron em vez de "inherit", para nao perder a saida em dev.
  engineProcess = spawn(enginePath, [], {
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
  });
  engineProcess.stdout?.on("data", (chunk: Buffer) => {
    process.stdout.write(`[audio-engine] ${chunk}`);
  });
  engineProcess.stderr?.on("data", (chunk: Buffer) => {
    process.stderr.write(`[audio-engine] ${chunk}`);
  });
  engineProcess.on("exit", (code) => {
    console.log("[main] Audio Engine encerrou com codigo", code);
    engineProcess = null;
  });
}

/** Pasta de gravacoes atual: a escolhida pelo usuario (persistida em
 * settings.ts), ou o padrao dentro do userData se ele nunca escolheu uma. */
function resolveRecordingsDir(): string {
  return getRecordingsDir() ?? path.join(app.getPath("userData"), "recordings");
}

function connectToEngine() {
  ws = new WebSocket(IPC_URL);

  ws.on("open", () => {
    console.log("[main] Conectado ao Audio Engine via IPC.");
    safeSend("engine:connection", { connected: true });
    ws?.send(JSON.stringify({ type: "setRecordingsDir", path: resolveRecordingsDir() }));
  });

  ws.on("message", (data) => {
    try {
      const parsed = JSON.parse(data.toString());
      safeSend("engine:event", parsed);
    } catch (e) {
      console.error("[main] Mensagem IPC invalida:", e);
    }
  });

  ws.on("close", () => {
    safeSend("engine:connection", { connected: false });
    if (!isQuitting) scheduleReconnect();
  });

  ws.on("error", () => {
    // 'close' tambem dispara apos 'error'; a reconexao e agendada la.
  });
}

function scheduleReconnect() {
  if (reconnectTimer) return;
  reconnectTimer = setTimeout(() => {
    reconnectTimer = null;
    connectToEngine();
  }, 1000);
}

ipcMain.handle("engine:isConnected", () => ({ connected: ws?.readyState === WebSocket.OPEN }));

ipcMain.handle("engine:send", (_event, message: unknown) => {
  if (ws && ws.readyState === WebSocket.OPEN) {
    ws.send(JSON.stringify(message));
    return { ok: true };
  }
  return { ok: false, error: "IPC desconectado do Audio Engine" };
});

ipcMain.handle("session:save", (_event, session: Omit<PersistedSession, "version">) => {
  try {
    saveCurrentSession(session);
    return { ok: true };
  } catch (e) {
    console.error("[main] Falha ao salvar sessao:", e);
    return { ok: false, error: String(e) };
  }
});

ipcMain.handle("session:load", () => {
  try {
    return { ok: true, session: loadCurrentSession() };
  } catch (e) {
    console.error("[main] Falha ao carregar sessao:", e);
    return { ok: false, error: String(e) };
  }
});

function wrapHandler<T extends unknown[]>(fn: (...args: T) => unknown) {
  return (_event: unknown, ...args: T) => {
    try {
      return { ok: true, result: fn(...args) };
    } catch (e) {
      console.error("[main] Erro em scenes/snapshots:", e);
      return { ok: false, error: String(e) };
    }
  };
}

ipcMain.handle("recordings:getDir", () => ({ ok: true, dir: resolveRecordingsDir() }));

ipcMain.handle("recordings:chooseDir", async () => {
  if (!mainWindow) return { ok: false, error: "janela indisponivel" };
  const result = await dialog.showOpenDialog(mainWindow, {
    properties: ["openDirectory", "createDirectory"],
    defaultPath: resolveRecordingsDir(),
    title: "Escolher pasta para salvar as gravações",
  });
  if (result.canceled || result.filePaths.length === 0) {
    return { ok: false, error: "cancelado" };
  }
  const dir = result.filePaths[0];
  persistRecordingsDir(dir);
  if (ws && ws.readyState === WebSocket.OPEN) {
    ws.send(JSON.stringify({ type: "setRecordingsDir", path: dir }));
  }
  return { ok: true, dir };
});

ipcMain.handle("vbcable:install", async () => {
  try {
    return await installVBCable();
  } catch (e) {
    return { ok: false, error: String(e) };
  }
});

ipcMain.handle("scenes:list", wrapHandler(scenes.listScenes));
ipcMain.handle("scenes:save", wrapHandler((name: string, data: unknown) => scenes.saveScene(name, data)));
ipcMain.handle("scenes:update", wrapHandler((id: string, data: unknown) => scenes.updateScene(id, data)));
ipcMain.handle("scenes:rename", wrapHandler((id: string, name: string) => scenes.renameScene(id, name)));
ipcMain.handle("scenes:delete", wrapHandler((id: string) => scenes.deleteScene(id)));

ipcMain.handle("snapshots:list", wrapHandler(scenes.listSnapshots));
ipcMain.handle("snapshots:save", wrapHandler((name: string, data: unknown) => scenes.saveSnapshot(name, data)));
ipcMain.handle("snapshots:rename", wrapHandler((id: string, name: string) => scenes.renameSnapshot(id, name)));
ipcMain.handle("snapshots:delete", wrapHandler((id: string) => scenes.deleteSnapshot(id)));

const MIME_TYPES: Record<string, string> = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".ico": "image/x-icon",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
};

/**
 * Serve o export estatico do Next.js (renderer/out) via HTTP local em vez de
 * `file://`. Necessario porque o Next gera os assets com caminhos absolutos
 * (`/_next/...`), que sob `file://` resolvem para a raiz do sistema de
 * arquivos (`C:\_next\...`) e quebram CSS/JS inteiros -- sintoma visto no
 * app empacotado: layout sem estilo e "Audio Engine desconectado" porque o
 * bundle JS (que faz a ponte IPC) nunca carregava.
 */
function startStaticServer(rootDir: string): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const reqPath = decodeURIComponent((req.url ?? "/").split("?")[0]);
      let filePath = path.join(rootDir, reqPath === "/" ? "index.html" : reqPath);
      if (!filePath.startsWith(rootDir)) {
        res.writeHead(403);
        res.end();
        return;
      }
      if (fs.existsSync(filePath) && fs.statSync(filePath).isDirectory()) {
        filePath = path.join(filePath, "index.html");
      }
      fs.readFile(filePath, (err, data) => {
        if (err) {
          res.writeHead(404);
          res.end();
          return;
        }
        const ext = path.extname(filePath);
        res.writeHead(200, { "Content-Type": MIME_TYPES[ext] ?? "application/octet-stream" });
        res.end(data);
      });
    });
    server.listen(0, "127.0.0.1", () => {
      const address = server.address();
      if (address && typeof address === "object") {
        resolve(address.port);
      } else {
        reject(new Error("Falha ao iniciar servidor estatico local."));
      }
    });
    server.on("error", reject);
  });
}

function createWindow(prodServerPort: number | null) {
  mainWindow = new BrowserWindow({
    width: 1600,
    height: 720,
    backgroundColor: "#111318",
    icon: path.join(__dirname, "..", "build", "icon.ico"),
    webPreferences: {
      preload: path.join(__dirname, "preload.js"),
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  // O evento "engine:connection" enviado no ws.on("open") pode chegar
  // antes da pagina terminar de carregar e registrar o listener (o
  // handshake do IPC costuma ser mais rapido que o Next.js compilar/
  // hidratar em dev) -- nesse caso a mensagem se perde e o badge fica
  // preso em "desconectado" para sempre, mesmo com tudo funcionando.
  // Reenviar o estado atual a cada carregamento da pagina resolve isso
  // de forma definitiva, sem depender de vencer a corrida.
  mainWindow.webContents.on("did-finish-load", () => {
    safeSend("engine:connection", { connected: ws?.readyState === WebSocket.OPEN });
  });

  if (IS_DEV) {
    mainWindow.loadURL("http://localhost:3000");
  } else {
    mainWindow.loadURL(`http://127.0.0.1:${prodServerPort}`);
  }
}

app.whenReady().then(async () => {
  openDatabase();
  startEngineProcess();
  connectToEngine();

  let prodServerPort: number | null = null;
  if (!IS_DEV) {
    const rendererDir = path.join(__dirname, "..", "..", "renderer", "out");
    prodServerPort = await startStaticServer(rendererDir);
  }
  createWindow(prodServerPort);

  app.on("activate", () => {
    if (BrowserWindow.getAllWindows().length === 0) createWindow(prodServerPort);
  });
});

app.on("window-all-closed", () => {
  if (process.platform !== "darwin") app.quit();
});

app.on("before-quit", () => {
  isQuitting = true;
  if (reconnectTimer) clearTimeout(reconnectTimer);
  ws?.close();
  if (engineProcess && !engineProcess.killed) {
    engineProcess.kill();
  }
  closeDatabase();
});
