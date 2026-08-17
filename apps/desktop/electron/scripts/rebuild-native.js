// Recompila modulos nativos (better-sqlite3) contra os headers do Electron.
//
// Por que isso existe: `pnpm install` baixa/compila better-sqlite3 contra
// o Node.js do sistema (NODE_MODULE_VERSION do Node instalado). O Electron
// embute sua propria versao do V8/Node com um NODE_MODULE_VERSION diferente
// -- o binario nativo do Node puro nao carrega dentro do Electron
// ("was compiled against a different Node.js version"). @electron/rebuild
// resolveria isso automaticamente, mas sua dependencia @electron/node-gyp e
// resolvida via git e o pnpm bloqueia subdependencias assim por politica
// (blockExoticSubdeps) -- por isso este script chama node-gyp diretamente
// com os headers do Electron. Ver docs/context/DECISIONS.md.
//
// Rodar sempre que: `pnpm install` reinstalar better-sqlite3 do zero, ou a
// versao do Electron mudar.

const { execSync } = require("node:child_process");
const path = require("node:path");

const electronVersion = require("electron/package.json").version;
const moduleDir = path.join(__dirname, "..", "node_modules", "better-sqlite3");

console.log(`[rebuild-native] Recompilando better-sqlite3 para Electron ${electronVersion}...`);

execSync(
  `npx --yes node-gyp rebuild --target=${electronVersion} --arch=x64 --dist-url=https://electronjs.org/headers`,
  { cwd: moduleDir, stdio: "inherit" }
);

console.log("[rebuild-native] OK.");
