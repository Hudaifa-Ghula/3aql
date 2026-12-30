// PowerShell and CMD for the command panel.

import { writeFileSync } from "node:fs";
import * as os from "node:os";
import * as path from "node:path";
import * as vscode from "vscode";

import type { Program } from "./output";
import { environment, type Settings } from "./tools";

/** The end of the output when the shell itself is waiting, not a program. */
const PROMPT = /(^|\n)(PS [^\n]*> ?|>> |[A-Za-z]:\\[^\n]*>)$/;
const UTF8 =
  "[Console]::InputEncoding = [Console]::OutputEncoding = $OutputEncoding = " +
  "New-Object Text.UTF8Encoding $false";

export function shell(settings: Settings, search: string): Program {
  const line = path.join(os.tmpdir(), `aql-line-${process.pid}.cmd`);
  const common = {
    folder: vscode.workspace.workspaceFolders?.[0]?.uri.fsPath ?? os.homedir(),
    // `aql` and the chosen compiler work here without further steps.
    env: { ...environment(settings), PATH: search, AQL_LINE: line, AQL_LIVE_OUTPUT: "1" },
  };
  if (vscode.workspace.getConfiguration("aql").get("shell") !== "cmd") {
    return {
      ...common,
      command: "powershell.exe",
      args: ["-NoLogo", "-NoProfile", "-NoExit", "-Command", UTF8],
      write: (typed, recent) => ({ bytes: typed, shows: PROMPT.test(recent) }),
    };
  }
  return {
    ...common,
    command: "cmd.exe",
    args: ["/D", "/K", "chcp 65001 >nul"],
    write: (typed, recent) => {
      const waiting = PROMPT.test(recent);
      if (!waiting || /^[\x20-\x7e]*$/.test(typed)) {
        return { bytes: typed, shows: waiting };
      }
      // CMD reads a pipe byte by byte and breaks every letter that is longer
      // than one, but it reads files correctly.
      writeFileSync(line, `@${typed}\r\n`);
      return { bytes: '@call "%AQL_LINE%"', shows: false };
    },
  };
}
