// Mata os processos do projeto (Electron, Audio Engine, e os processos
// `node` do Next.js/pnpm) que o Ctrl+C do `concurrently` costuma deixar
// pendurados no Windows (o kill-tree nao alcanca todos os processos
// filhos do Electron/pnpm de forma confiavel). So mata processos `node`
// cuja linha de comando referencia este projeto, para nao afetar outros
// apps Node do usuario rodando na maquina.
//
// O script do PowerShell e escrito num arquivo .ps1 temporario (em vez de
// ser passado inline via `-Command "..."`) porque, no Windows, o
// `execSync` roda o comando atraves do `cmd.exe`, que faz sua propria
// interpretacao de aspas antes do PowerShell ver o texto -- aspas
// aninhadas (regex com `'...'` dentro de `"..."`) ficam corrompidas nessa
// camada extra e o comando falha silenciosamente (sem lancar erro no
// Node), deixando os processos vivos.
const { execSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const projectPath = path.resolve(__dirname, "..").replace(/\\/g, "\\\\");

const psScript = `
$ErrorActionPreference = 'SilentlyContinue'
$killed = @()

Get-Process -Name electron,audio-engine -ErrorAction SilentlyContinue | ForEach-Object {
    Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue
    $killed += "$($_.ProcessName) (PID $($_.Id))"
}

Get-CimInstance Win32_Process -Filter "Name='node.exe'" -ErrorAction SilentlyContinue |
  Where-Object { $_.CommandLine -match '${projectPath}' } |
  ForEach-Object {
    Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue
    $killed += "node.exe (PID $($_.ProcessId))"
  }

if ($killed.Count -gt 0) {
    Write-Host "[stop] Encerrados: $($killed -join ', ')"
} else {
    Write-Host "[stop] Nenhum processo do projeto estava rodando."
}
`;

const tmpFile = path.join(os.tmpdir(), `mesa-audio-virtual-stop-${Date.now()}.ps1`);
fs.writeFileSync(tmpFile, psScript, "utf8");

try {
  execSync(`powershell -NoProfile -ExecutionPolicy Bypass -File "${tmpFile}"`, { stdio: "inherit" });
} catch (e) {
  console.error("[stop] Falha ao encerrar processos:", e.message);
  process.exitCode = 1;
} finally {
  fs.rmSync(tmpFile, { force: true });
}
