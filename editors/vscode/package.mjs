// Makes the .vsix file for this kind of computer, with `aql` inside it.

import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import * as path from "node:path";

const folder = import.meta.dirname;
const name = process.platform === "win32" ? "aql.exe" : "aql";
const built = path.join(folder, "../../target/release", name);
if (!existsSync(built)) {
  console.error("aql was not found. Run `cargo build --release` first.");
  process.exit(1);
}
rmSync(path.join(folder, "bin"), { recursive: true, force: true });
mkdirSync(path.join(folder, "bin"));
copyFileSync(built, path.join(folder, "bin", name));
const { version } = JSON.parse(readFileSync(path.join(folder, "package.json"), "utf8"));
const target = `${process.platform}-${process.arch}`;
const { status } = spawnSync(
  process.execPath,
  [
    createRequire(import.meta.url).resolve("@vscode/vsce/vsce"),
    ...["package", "--target", target, "--out", `aql-${version}.vsix`],
    ...["--allow-missing-repository", "--skip-license"],
  ],
  { cwd: folder, stdio: "inherit" },
);
process.exit(status ?? 1);
