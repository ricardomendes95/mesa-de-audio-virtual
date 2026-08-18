import { app } from "electron";
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import extract from "extract-zip";

const IS_DEV = !app.isPackaged;
const SETUP_EXE_NAME = "VBCABLE_Setup_x64.exe";

/**
 * Localiza o zip do driver VB-CABLE empacotado com o app (uso pessoal, ver
 * docs/context/DECISIONS.md). Em dev fica em apps/desktop/electron/resources;
 * empacotado, vai para `process.resourcesPath` via `extraResources` do
 * electron-builder (mesmo instalador do app, como pedido).
 */
function resolveZipPath(): string | null {
  const candidates = IS_DEV
    ? [path.join(__dirname, "..", "resources", "vbcable", "VBCABLE_Driver_Pack45.zip")]
    : [path.join(process.resourcesPath, "vbcable", "VBCABLE_Driver_Pack45.zip")];
  return candidates.find((p) => fs.existsSync(p)) ?? null;
}

/**
 * Extrai o driver (se ainda nao extraido) e roda o instalador oficial em
 * modo administrador (obrigatorio para instalar um driver de audio --
 * dispara o UAC do proprio Windows, nao burlamos elevacao). O instalador
 * do VB-CABLE nao documenta uma flag silenciosa, entao o usuario ve o
 * assistente dele e precisa reiniciar o computador ao final (avisamos na
 * UI). So aguardamos o instalador fechar; a deteccao real de sucesso e
 * feita depois relendo a lista de dispositivos de saida.
 */
export async function installVBCable(): Promise<{ ok: boolean; error?: string }> {
  const zipPath = resolveZipPath();
  if (!zipPath) {
    return { ok: false, error: "Pacote do driver VB-CABLE nao encontrado dentro do app." };
  }

  const extractDir = path.join(app.getPath("temp"), "mesa-audio-virtual-vbcable");
  const setupExe = path.join(extractDir, SETUP_EXE_NAME);

  try {
    if (!fs.existsSync(setupExe)) {
      fs.mkdirSync(extractDir, { recursive: true });
      await extract(zipPath, { dir: extractDir });
    }
  } catch (e) {
    return { ok: false, error: `Falha ao extrair o driver: ${e}` };
  }

  return new Promise((resolve) => {
    const psScript = `Start-Process -FilePath "${setupExe}" -Verb RunAs -Wait`;
    const ps = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", psScript], {
      windowsHide: true,
    });
    let stderr = "";
    ps.stderr?.on("data", (d) => (stderr += d.toString()));
    ps.on("exit", (code) => {
      if (code === 0) {
        resolve({ ok: true });
      } else {
        resolve({
          ok: false,
          error: stderr.trim() || `Instalador nao foi concluido (codigo ${code}) -- elevacao (UAC) pode ter sido cancelada.`,
        });
      }
    });
    ps.on("error", (e) => resolve({ ok: false, error: String(e) }));
  });
}
