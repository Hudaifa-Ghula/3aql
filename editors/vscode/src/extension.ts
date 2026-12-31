import * as path from "node:path";
import * as vscode from "vscode";
import { LanguageClient } from "vscode-languageclient/node";

import { fromTheRight, rightToLeft, terminalRightToLeft } from "./direction";
import { discovery } from "./discovery";
import { indentBlocks } from "./indentation";
import { environment, findAql, findCompiler, type Problem, type Settings } from "./tools";

let client: LanguageClient | undefined;
/** Starts and stops wait for each other. */
let queue: Promise<void> = Promise.resolve();
/** Runs wait for each other too, so quick presses never leave two programs. */
let runs: Promise<void> = Promise.resolve();
let running: vscode.TaskExecution | undefined;
/** The copy of `aql` in the package comes before the folders of PATH. */
let search = "";

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  search = [context.asAbsolutePath("bin"), process.env.PATH ?? ""].join(path.delimiter);
  context.subscriptions.push(
    rightToLeft(),
    terminalRightToLeft(),
    indentBlocks(),
    discovery(() => client),
    vscode.commands.registerCommand("aql.run", run),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("aql.path")) {
        void restart();
      }
      if (event.affectsConfiguration("aql")) {
        prepareTerminals(context.environmentVariableCollection);
      }
    }),
    vscode.tasks.onDidEndTask((event) => {
      if (event.execution === running) {
        running = undefined;
      }
    }),
  );
  prepareTerminals(context.environmentVariableCollection);
  await restart();
}

/** Lets `aql` be typed in every new terminal, without further steps. */
function prepareTerminals(variables: vscode.EnvironmentVariableCollection): void {
  const chosen = settings();
  const aql = findAql(chosen, search);
  variables.persistent = false;
  variables.clear();
  if (typeof aql === "string") {
    variables.prepend("PATH", path.dirname(aql) + path.delimiter);
  }
  for (const [name, value] of Object.entries(environment(chosen))) {
    variables.replace(name, value);
  }
}

export async function deactivate(): Promise<void> {
  queue = queue.then(stop);
  await queue;
}

function settings(): Settings {
  const values = vscode.workspace.getConfiguration("aql");
  return {
    aql: values.get("path", "").trim(),
    compiler: values.get("compiler", "").trim(),
  };
}

function restart(): Promise<void> {
  queue = queue.then(stop).then(start);
  return queue;
}

async function stop(): Promise<void> {
  const old = client;
  client = undefined;
  // It may have ended by itself already.
  await old?.dispose().catch(() => undefined);
}

async function start(): Promise<void> {
  const aql = findAql(settings(), search);
  if (typeof aql !== "string") {
    void explain(aql);
    return;
  }
  client = new LanguageClient(
    "aql",
    "عقل (3aql)",
    { command: aql, args: ["lsp"] },
    { documentSelector: [{ language: "aql" }] },
  );
  try {
    await client.start();
  } catch {
    client = undefined;
    void explain({
      missing: "aql",
      message: `لم يعمل خادم اللغة في «${aql}». قد يكون هذا إصدارًا قديمًا من aql.`,
    });
  }
}

/** Saves the file and runs it. */
async function run(): Promise<void> {
  if (!vscode.workspace.isTrusted) {
    void vscode.window.showErrorMessage(fromTheRight("لا تعمل البرامج قبل الوثوق بهذا المجلد."));
    return;
  }
  const document = vscode.window.activeTextEditor?.document;
  if (document?.languageId !== "aql") {
    void vscode.window.showErrorMessage(fromTheRight("افتح ملف aql أولًا."));
    return;
  }
  const file =
    document.isDirty || document.isUntitled
      ? await vscode.workspace.save(document.uri)
      : document.uri;
  if (file === undefined) {
    void vscode.window.showErrorMessage(fromTheRight("لم يُحفظ الملف، فلم يعمل البرنامج."));
    return;
  }
  if (file.scheme !== "file") {
    void vscode.window.showErrorMessage(fromTheRight("احفظ الملف على هذا الجهاز لتشغيله."));
    return;
  }
  const chosen = settings();
  const aql = findAql(chosen, search);
  const problem = typeof aql === "string" ? await findCompiler(aql, chosen) : aql;
  if (typeof aql !== "string" || problem !== undefined) {
    if (problem !== undefined) {
      void explain(problem);
    }
    return;
  }
  const started = runs.then(() => runInTerminal(aql, file, chosen));
  runs = started.catch(() => undefined);
  await started;
}

async function runInTerminal(aql: string, file: vscode.Uri, chosen: Settings): Promise<void> {
  // A short program may have ended before its start was reported.
  if (running !== undefined && vscode.tasks.taskExecutions.includes(running)) {
    const old = running;
    const ended = new Promise<void>((resolve) => {
      const listener = vscode.tasks.onDidEndTask(({ execution }) => {
        if (execution === old) {
          listener.dispose();
          resolve();
        }
      });
    });
    old.terminate();
    await ended;
  }
  const task = new vscode.Task(
    { type: "aql" },
    vscode.workspace.getWorkspaceFolder(file) ?? vscode.TaskScope.Workspace,
    vscode.workspace.asRelativePath(file),
    "عقل",
    // Started directly, so no shell reads the file name.
    new vscode.ProcessExecution(aql, ["run", file.fsPath], {
      cwd: path.dirname(file.fsPath),
      env: environment(chosen),
    }),
  );
  task.presentationOptions = {
    reveal: vscode.TaskRevealKind.Always,
    panel: vscode.TaskPanelKind.Dedicated,
    focus: true,
    clear: true,
    echo: false,
  };
  running = await vscode.tasks.executeTask(task);
}

/** Says what is missing and offers to choose it, so no path has to be typed. */
async function explain(problem: Problem): Promise<void> {
  const choose = "اختر البرنامج";
  const open = "افتح الإعداد";
  const setting = problem.missing === "aql" ? "path" : "compiler";
  const answer = await vscode.window.showErrorMessage(fromTheRight(problem.message), choose, open);
  if (answer === open) {
    await vscode.commands.executeCommand("workbench.action.openSettings", `aql.${setting}`);
  } else if (answer === choose) {
    const [file] =
      (await vscode.window.showOpenDialog({
        title: problem.missing === "aql" ? "اختر برنامج aql" : "اختر مترجم C: gcc أو clang",
        openLabel: choose,
        ...(process.platform === "win32" && { filters: { البرامج: ["exe"] } }),
      })) ?? [];
    if (file !== undefined) {
      await vscode.workspace
        .getConfiguration("aql")
        .update(setting, file.fsPath, vscode.ConfigurationTarget.Global);
    }
  }
}
