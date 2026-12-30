// Panels that show Arabic correctly and accept input: one for the output of
// programs and one for PowerShell or CMD. The terminal of VS Code puts Arabic
// words in the wrong order (xtermjs/xterm.js#701), and an extension cannot
// change how it draws. These are pipes and not a terminal, so programs that
// draw on the whole screen need the terminal.

import { spawn, type ChildProcess } from "node:child_process";
import { randomBytes } from "node:crypto";
import * as vscode from "vscode";

export interface Program {
  /** Writes one typed line in the way that this program reads it. Returns
   *  whether the program will show the line itself. */
  readonly write?: (line: string, shown: string) => { bytes: string; shows: boolean };
  readonly command: string;
  readonly args: readonly string[];
  readonly folder: string;
  readonly env: Record<string, string>;
}

export interface Ended {
  /** Missing when the program was stopped. */
  readonly status: number | undefined;
  /** What the panel shows, without its own notes. */
  readonly text: string;
}

type Kind = "output" | "error" | "input" | "note";
type Piece = readonly [kind: Kind, text: string];

/** How much of the newest output decides whether a shell is waiting. */
const RECENT = 400;
/** Older output is dropped, so an endless loop cannot fill the memory. */
const LONGEST = 500_000;
/** Reading pauses here until the panel has caught up. */
const WAITING = 1_000_000;
/** Milliseconds between updates of the panel. */
const PACE = 40;

export interface Panel {
  readonly view: string;
  /** Programs of 3aql read from right to left. In a shell each line follows
   *  its first letter, so paths and commands stay readable. */
  readonly direction: "rtl" | "auto";
  readonly stop: string;
}

export class OutputView implements vscode.WebviewViewProvider, vscode.Disposable {
  private readonly ended = new vscode.EventEmitter<Ended>();
  readonly onDidEnd = this.ended.event;
  private view: vscode.WebviewView | undefined;
  private pieces: Piece[] = [];
  private waiting: Piece[] = [];
  private waitingSize = 0;
  private recent = "";
  private program: Program | undefined;
  private timer: NodeJS.Timeout | undefined;
  private child: ChildProcess | undefined;
  private finished: Promise<void> = Promise.resolve();
  private stopping = false;

  /** `prepare` runs when the panel opens or its program has ended. */
  constructor(
    private readonly panel: Panel,
    private readonly prepare?: () => void,
  ) {}

  resolveWebviewView(view: vscode.WebviewView): void {
    this.view = view;
    view.webview.options = { enableScripts: true, localResourceRoots: [] };
    view.webview.onDidReceiveMessage((message: { type: string; text?: string }) => {
      if (message.type === "ready") {
        this.send({ type: "all", pieces: this.pieces, running: this.child !== undefined });
        if (this.child === undefined) {
          this.prepare?.();
        }
      } else if (message.type === "input" && typeof message.text === "string") {
        this.input(message.text);
      } else if (message.type === "stop") {
        void this.stop();
      }
    });
    view.onDidDispose(() => {
      this.view = undefined;
    });
    view.webview.html = page(this.panel);
  }

  /** Starts a program, after stopping the one that is still running. */
  async run(program: Program): Promise<void> {
    await vscode.commands.executeCommand(`${this.panel.view}.focus`);
    await this.stop();
    this.pieces = [];
    this.waiting = [];
    this.waitingSize = 0;
    this.recent = "";
    this.program = program;
    this.stopping = false;
    const child = spawn(program.command, program.args, {
      cwd: program.folder,
      env: { ...process.env, ...program.env },
      windowsHide: true,
      // Its own group, so that stopping reaches the program that `aql` starts.
      detached: process.platform !== "win32",
    });
    this.child = child;
    this.send({ type: "all", pieces: [], running: true });
    child.stdout.setEncoding("utf8").on("data", (text: string) => {
      this.recent = (this.recent + text).slice(-RECENT);
      this.add("output", text);
    });
    // Errors come through a pipe of their own. The short wait keeps them after
    // the output that the program wrote first. A shell writes its next prompt
    // after them, so there they must not wait.
    const wait = program.write === undefined ? PACE / 2 : 0;
    child.stderr.setEncoding("utf8").on("data", (text: string) => {
      if (wait === 0) {
        this.add("error", text);
      } else {
        setTimeout(() => this.add("error", text), wait);
      }
    });
    // The program may end without reading what was typed.
    child.stdin.on("error", () => undefined);
    this.finished = new Promise((resolve) => {
      let failed = false;
      child.once("error", (error) => {
        failed = true;
        this.add("error", `تعذر تشغيل «${program.command}». ${error.message}\n`);
      });
      child.once("close", (status) => {
        setTimeout(() => {
          this.end(failed ? 1 : (status ?? 1));
          resolve();
        }, PACE);
      });
    });
  }

  /** Sends one line to the program, and shows it as a terminal would. */
  input(text: string): void {
    if (this.child?.stdin?.writable) {
      const { bytes, shows } = this.program?.write?.(text, this.recent) ?? {
        bytes: text,
        shows: false,
      };
      this.recent = "";
      if (!shows) {
        this.add("input", `${text}\n`);
      }
      this.child.stdin.write(`${bytes}\n`);
    }
  }

  async stop(): Promise<void> {
    const { child } = this;
    if (child?.pid !== undefined && child.exitCode === null) {
      this.stopping = true;
      if (process.platform === "win32") {
        spawn("taskkill", ["/pid", String(child.pid), "/t", "/f"], { windowsHide: true }).on(
          "error",
          () => child.kill(),
        );
      } else {
        process.kill(-child.pid, "SIGKILL");
      }
    }
    await this.finished;
  }

  dispose(): void {
    void this.stop();
    this.ended.dispose();
  }

  private end(status: number): void {
    const text = [...this.pieces, ...this.waiting].map(([, part]) => part).join("");
    const note = this.stopping
      ? "أُوقف البرنامج."
      : status === 0
        ? "انتهى البرنامج."
        : `انتهى البرنامج بخطأ (الرمز ${status}).`;
    this.child = undefined;
    this.add("note", text === "" || text.endsWith("\n") ? note : `\n${note}`);
    this.flush();
    this.send({ type: "ended" });
    this.ended.fire({ status: this.stopping ? undefined : status, text });
    if (this.stopping) {
      this.prepare?.();
    }
  }

  private add(kind: Kind, text: string): void {
    this.waiting.push([kind, text]);
    this.waitingSize += text.length;
    if (this.waitingSize > WAITING) {
      this.child?.stdout?.pause();
    }
    this.timer ??= setTimeout(() => this.flush(), PACE);
  }

  private flush(): void {
    clearTimeout(this.timer);
    this.timer = undefined;
    const added = shorten(this.waiting);
    this.waiting = [];
    this.waitingSize = 0;
    this.pieces = shorten([...this.pieces, ...added]);
    this.send({ type: "more", pieces: added });
    this.child?.stdout?.resume();
  }

  private send(message: object): void {
    void this.view?.webview.postMessage(message);
  }
}

/** Joins neighbours of one kind and keeps the newest text. */
function shorten(pieces: readonly Piece[]): Piece[] {
  const kept: Piece[] = [];
  let room = LONGEST;
  for (const [kind, text] of [...pieces].reverse()) {
    if (room <= 0) {
      break;
    }
    const part = text.slice(-room);
    room -= part.length;
    const next = kept.at(-1);
    if (next?.[0] === kind) {
      kept[kept.length - 1] = [kind, part + next[1]];
    } else {
      kept.push([kind, part]);
    }
  }
  return kept.reverse();
}

function page(panel: Panel): string {
  const nonce = randomBytes(16).toString("hex");
  return `<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy"
  content="default-src 'none'; style-src 'nonce-${nonce}'; script-src 'nonce-${nonce}'">
<title>ناتج البرنامج</title>
<style nonce="${nonce}">
  body {
    margin: 0;
    padding: 6px 16px;
    font-family: var(--vscode-editor-font-family);
    font-size: var(--vscode-editor-font-size);
    line-height: 1.6;
  }
  #output { white-space: pre-wrap; overflow-wrap: anywhere; tab-size: 4; }
  .line { min-height: 1.6em; ${panel.direction === "auto" ? "unicode-bidi: plaintext; text-align: start;" : ""} }
  .error { color: var(--vscode-errorForeground); }
  .input { color: var(--vscode-terminal-ansiGreen); }
  .note { color: var(--vscode-descriptionForeground); }
  form { display: flex; gap: 8px; margin-top: 6px; }
  form[hidden] { display: none; }
  input {
    flex: 1;
    padding: 4px 8px;
    font: inherit;
    color: var(--vscode-input-foreground);
    background: var(--vscode-input-background);
    border: 1px solid var(--vscode-input-border, var(--vscode-panel-border));
  }
  input:focus { outline: 1px solid var(--vscode-focusBorder); }
  button {
    padding: 4px 12px;
    font: inherit;
    color: var(--vscode-button-secondaryForeground);
    background: var(--vscode-button-secondaryBackground);
    border: 0;
    cursor: pointer;
  }
</style>
</head>
<body>
<div id="output" role="log"></div>
<form hidden>
  <input type="text" aria-label="إدخال البرنامج" placeholder="اكتب هنا ثم اضغط Enter"
    autocomplete="off" spellcheck="false">
  <button type="button">${panel.stop}</button>
</form>
<script nonce="${nonce}">
  const vscode = acquireVsCodeApi();
  const output = document.querySelector("#output");
  const form = document.querySelector("form");
  const field = document.querySelector("input");
  const MOST_LINES = 5000;
  let line;
  const typed = [];
  let recalled = 0;

  function add([kind, text]) {
    // Colors for a terminal would show as stray signs here.
    const plain = text.replaceAll("\\r\\n", "\\n").replace(/\\x1b\\[[0-?]*[ -/]*[@-~]/g, "");
    let parts = plain.split("\\n");
    if (parts.length > MOST_LINES) {
      parts = parts.slice(-MOST_LINES);
      line = undefined;
    }
    parts.forEach((part, index) => {
      if (index > 0 || line === undefined) {
        line = document.createElement("div");
        line.className = "line";
        output.append(line);
      }
      if (part !== "") {
        const span = document.createElement("span");
        span.className = kind;
        span.textContent = part;
        line.append(span);
      }
    });
    while (output.childElementCount > MOST_LINES) {
      output.firstElementChild.remove();
    }
  }

  addEventListener("message", ({ data }) => {
    if (data.type === "all") {
      output.replaceChildren();
      line = undefined;
      form.hidden = !data.running;
    } else if (data.type === "ended") {
      form.hidden = true;
    }
    data.pieces?.forEach(add);
    if (!form.hidden && document.hasFocus()) {
      field.focus();
    }
    scrollTo(0, document.body.scrollHeight);
  });
  addEventListener("focus", () => field.focus());
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    vscode.postMessage({ type: "input", text: field.value });
    if (field.value !== "" && field.value !== typed.at(-1)) {
      typed.push(field.value);
    }
    recalled = typed.length;
    field.value = "";
  });
  field.addEventListener("keydown", (event) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (step !== undefined) {
      event.preventDefault();
      recalled = Math.max(0, Math.min(typed.length, recalled + step));
      field.value = typed[recalled] ?? "";
    }
  });
  document.querySelector("button").addEventListener("click", () => {
    vscode.postMessage({ type: "stop" });
  });
  vscode.postMessage({ type: "ready" });
</script>
</body>
</html>`;
}
