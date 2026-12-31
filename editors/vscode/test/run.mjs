// Runs test/suite.cjs inside the VS Code that is installed on this computer,
// with an empty profile of its own. Set AQL_VSCODE to choose another one.
// With `--package` it installs the .vsix file there and tests that instead.

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import * as path from "node:path";
import { fileURLToPath } from "node:url";

const extension = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const root = path.resolve(extension, "../..");
const windows = process.platform === "win32";
const packaged = process.argv.includes("--package");
const work = path.join(extension, packaged ? ".test-package" : ".test");

function onPath(name) {
  const folders = (process.env.PATH ?? "").split(path.delimiter).filter(path.isAbsolute);
  return folders.map((folder) => path.join(folder, name)).find((file) => existsSync(file));
}

function freePort() {
  return new Promise((resolve) => {
    const server = createServer().listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

function need(file, message) {
  if (file === undefined || !existsSync(file)) {
    console.error(message);
    process.exit(1);
  }
  return file;
}

const launcher = onPath(windows ? "code.cmd" : "code");
const code = need(
  process.env.AQL_VSCODE ??
    (windows && launcher ? path.join(path.dirname(launcher), "../Code.exe") : launcher),
  "VS Code was not found. Set AQL_VSCODE to its executable.",
);
const aql = need(
  process.env.AQL_PATH ?? path.join(root, "target/debug", windows ? "aql.exe" : "aql"),
  "aql was not found. Run `cargo build` first, or set AQL_PATH.",
);
const compiler = need(
  process.env.AQL_CC ?? onPath(windows ? "gcc.exe" : "cc"),
  "No C compiler was found. Set AQL_CC to its full path.",
);

rmSync(work, { recursive: true, force: true });
const folder = path.join(work, "مجلد عربي فيه مسافات");
mkdirSync(folder, { recursive: true });
mkdirSync(path.join(work, "profile/User"), { recursive: true });
writeFileSync(
  path.join(work, "profile/User/settings.json"),
  JSON.stringify({
    // The package brings its own.
    ...(!packaged && { "aql.path": aql }),
    "aql.compiler": compiler,
    "telemetry.telemetryLevel": "off",
    "update.mode": "none",
    // A new VS Code opens a box about itself, on top of the text to measure.
    "update.showPostInstallInfo": false,
    "update.titleBar": false,
    "extensions.autoCheckUpdates": false,
    "workbench.startupEditor": "none",
    "chat.disableAIFeatures": true,
    "files.eol": "\n",
  }),
);

const env = { ...process.env, AQL_TEST_FOLDER: folder, AQL_TEST_AQL: aql };
// Set when this runs in a terminal of VS Code; it would start plain Node.
delete env.ELECTRON_RUN_AS_NODE;
const profile = [
  `--user-data-dir=${path.join(work, "profile")}`,
  `--extensions-dir=${path.join(work, "extensions")}`,
];
let developed = extension;
if (packaged) {
  const { version } = JSON.parse(readFileSync(path.join(extension, "package.json"), "utf8"));
  const file = need(path.join(extension, `aql-${version}.vsix`), "Run `npm run package` first.");
  // The command line of VS Code is a script that Electron runs as plain Node.
  const cli = need(process.env.AQL_VSCODE_CLI ?? launcher, "Set AQL_VSCODE_CLI to `code`.");
  const quoted = [cli, ...profile, "--install-extension", file].map((part) => `"${part}"`);
  const installed = spawnSync(quoted.join(" "), { env, stdio: "inherit", shell: true });
  if (installed.status !== 0) {
    process.exit(1);
  }
  // Tests need an extension under development. This one does nothing.
  developed = path.join(work, "empty");
  mkdirSync(developed);
  writeFileSync(
    path.join(developed, "package.json"),
    JSON.stringify({ name: "empty", publisher: "aql", version: "0.0.1", engines: { vscode: "*" } }),
  );
}
const port = await freePort();
env.AQL_TEST_PORT = String(port);
const { status } = spawnSync(
  code,
  [
    folder,
    `--extensionDevelopmentPath=${developed}`,
    `--extensionTestsPath=${path.join(extension, "test/suite.cjs")}`,
    ...profile,
    "--disable-workspace-trust",
    "--skip-welcome",
    "--skip-release-notes",
    "--disable-gpu",
    // Otherwise nothing is drawn, and nothing can be measured, while another
    // window covers this one.
    "--disable-features=CalculateNativeWinOcclusion",
    "--disable-backgrounding-occluded-windows",
    "--disable-renderer-backgrounding",
    // Lets the suite measure what is on screen. Only this computer can connect.
    `--remote-debugging-port=${port}`,
  ],
  { env, stdio: "inherit", timeout: 150_000 },
);
process.exit(status ?? 1);
