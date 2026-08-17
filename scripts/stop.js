// Mata os processos do projeto (Electron, Audio Engine, e os processos
// `node` do Next.js/pnpm) que o Ctrl+C do `concurrently` costuma deixar
// pendurados no Windows (o kill-tree nao alcanca todos os processos
// filhos do Electron/pnpm de forma confiavel). So mata processos `node`
// cuja linha de comando referencia este projeto, para nao afetar outros
// apps Node do usuario rodando na maquina.
const { execSync } = require("node:child_process");

const projectPath = __dirname.replace(/\\scripts$/, "").replace(/\\/g, "\\\\");

const psScript = `
Get-Process -Name electron,audio-engine -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Get-CimInstance Win32_Process -Filter "Name='node.exe'" -ErrorAction SilentlyContinue |
  Where-Object { $_.CommandLine -match '${projectPath}' } |
  ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
`;

try {
  execSync(`powershell -NoProfile -Command "${psScript.replace(/"/g, '\\"')}"`, { stdio: "inherit" });
  console.log("[stop] Processos do projeto encerrados.");
} catch (e) {
  console.error("[stop] Falha ao encerrar processos:", e.message);
  process.exit(1);
}
