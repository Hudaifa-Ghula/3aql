// Runs inside VS Code. See run.mjs.

const assert = require("node:assert/strict");
const { execFileSync, spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");

const folder = process.env.AQL_TEST_FOLDER;
const aql = process.env.AQL_TEST_AQL;
const extension = path.dirname(__dirname);
const root = path.resolve(extension, "../..");

/** The example of the Windows display protocol, with its deliberate mistake. */
const EXAMPLE =
  'متغير student = 12\nاطبع("الدرجة (١٢)، score = {student}")\nاطبع("🧪 النتيجة"، studnet)\n';

const tests = {
  async "reports the same error as the command line, and clears it"() {
    for (const [name, text] of [
      ["lf.aql", EXAMPLE],
      ["crlf.aql", EXAMPLE.replaceAll("\n", "\r\n")],
    ]) {
      const editor = await open(name, text);
      const { document } = editor;
      assert.equal(document.languageId, "aql");
      const [error] = await diagnostics(document, 1);
      assert.equal(document.getText(error.range), "studnet");
      const checked = spawnSync(aql, ["check", "--json", document.fileName]);
      const [expected] = JSON.parse(checked.stdout.toString("utf8"));
      assert.equal(error.code, expected.code);
      assert.equal(error.message, `${expected.message}\n${expected.hint}`);
      assert.equal(error.range.start.line + 1, expected.range.start.line);
      // The emoji is two units in the editor and one character for people.
      assert.equal(error.range.start.character, expected.range.start.column);
      await editor.edit((edit) => edit.replace(error.range, "student"));
      await diagnostics(document, 0);
      assert.ok(document.isDirty, "the fix was checked before it was saved");
      assert.equal(await runFile(document), 0);
      assert.ok(!document.isDirty, "running saves the file first");
    }
  },

  async "runs the grades example"() {
    const text = fs.readFileSync(path.join(root, "examples/grades.aql"), "utf8");
    const { document } = await open("الدرجات.aql", text);
    await diagnostics(document, 0);
    assert.equal(await runFile(document), 0);
  },

  async "passes on the exit status of a failing program"() {
    const { document } = await open("فشل.aql", "متغير س = 0\nاطبع(1 / س)\n");
    assert.equal(await runFile(document), 1);
  },

  async "completes names and keywords"() {
    const { document } = await open("إكمال.aql", "متغير درجة_الطالب = 5\nاطبع(در)\n");
    const list = await vscode.commands.executeCommand(
      "vscode.executeCompletionItemProvider",
      document.uri,
      new vscode.Position(1, 7),
    );
    const labels = list.items.map((item) => item.label);
    assert.ok(labels.includes("درجة_الطالب"), labels.join(" "));
    assert.ok(labels.includes("انهاء"));
    const item = list.items.find((item) => item.label === "درجة_الطالب");
    assert.equal(document.getText(item.range), "در");
  },

  async "inserts a complete block in one step"() {
    const editor = await open("كتلة.aql", "متغير س = 1\n\n");
    editor.selection = new vscode.Selection(1, 0, 1, 0);
    await vscode.commands.executeCommand("editor.action.insertSnippet", {
      langId: "aql",
      name: "تكرار بعدد",
    });
    const inserted = "متغير س = 1\nكرر 3 مرات\n    \nانهاء كرر\n";
    assert.equal(editor.document.getText(), inserted);
    await diagnostics(editor.document, 0);
    await vscode.commands.executeCommand("undo");
    assert.equal(editor.document.getText(), "متغير س = 1\n\n");
  },

  async "indents blocks while typing"() {
    const editor = await open("مسافات.aql", "");
    for (const text of ["اذا صحيح", "\n", "اطبع(1)", "\n", "انهاء اذا"]) {
      for (const character of text) {
        await vscode.commands.executeCommand("type", { text: character });
        // Accepting a suggestion is not part of this test.
        await vscode.commands.executeCommand("hideSuggestWidget");
      }
    }
    assert.equal(editor.document.getText(), "اذا صحيح\n    اطبع(1)\nانهاء اذا");
  },

  async "offers safe edits"() {
    const { document } = await open("إصلاح.aql", "أذا صحيح\nانهاء اذا\n");
    const errors = await diagnostics(document);
    const actions = await vscode.commands.executeCommand(
      "vscode.executeCodeActionProvider",
      document.uri,
      errors[0].range,
    );
    const action = actions.find((action) => action.edit !== undefined);
    assert.ok(await vscode.workspace.applyEdit(action.edit));
    assert.equal(document.lineAt(0).text, "اذا صحيح");
    await diagnostics(document, 0);
  },

  async "colors keywords, texts and values inside them"() {
    const text = 'اذا اذاعة == "س {طول(\'ب\')} {{" # اذا\nانهاء اذا\n';
    const { document } = await open("ألوان.aql", text);
    const tokens = await vscode.commands.executeCommand(
      "_workbench.captureSyntaxTokens",
      document.uri,
    );
    const scope = (part) => tokens.find((token) => token.c.trim() === part)?.t ?? "";
    assert.match(scope("اذا"), /keyword\.control/);
    assert.match(scope("اذاعة"), /variable\.other/);
    assert.match(scope("طول"), /string.*meta\.embedded.*support\.function/);
    assert.match(scope("'ب'"), /string\.quoted\.single/);
    assert.match(scope("{{"), /constant\.character\.escape/);
    assert.match(tokens.find((token) => token.c.startsWith("# ")).t, /comment\.line/);
  },

  /** The server knows every keyword; the coloring rules must keep up. */
  async "colors every keyword"() {
    const { document } = await open("كلمات.aql", "\n");
    const list = await vscode.commands.executeCommand(
      "vscode.executeCompletionItemProvider",
      document.uri,
      new vscode.Position(0, 0),
    );
    const keywords = list.items.filter((item) => item.kind === vscode.CompletionItemKind.Keyword);
    const names = [...new Set(keywords.map((item) => item.label))];
    assert.ok(names.length > 20);
    const colored = await open("كلمات٢.aql", `${names.join("\n")}\n`);
    const tokens = await vscode.commands.executeCommand(
      "_workbench.captureSyntaxTokens",
      colored.document.uri,
    );
    for (const name of names) {
      const token = tokens.find((token) => token.c === name);
      assert.match(token?.t ?? "", /keyword|storage|constant/, name);
    }
  },

  async "says whether aql or the C compiler is missing"() {
    const { findAql, findCompiler } = require("../out/tools.js");
    const none = { aql: "", compiler: "" };
    assert.equal(findAql(none, path.dirname(aql)), aql);
    // A relative folder in PATH could be the project itself.
    const inside = spawnSync(
      process.execPath,
      [
        "-p",
        `const { findAql } = require(${JSON.stringify(path.join(extension, "out/tools.js"))});
         ["", ".", "./"].map((search) =>
           findAql({ aql: "", compiler: "" }, search).missing).join()`,
      ],
      { cwd: path.dirname(aql), env: { ...process.env, ELECTRON_RUN_AS_NODE: "1" } },
    );
    assert.equal(inside.stdout.toString().trim(), "aql,aql,aql", inside.stderr.toString());
    assert.equal(findAql({ ...none, aql: "aql" }).missing, "aql");
    assert.equal(findAql({ ...none, aql }), aql);
    const compiler = path.join(folder, "لا يوجد", "gcc");
    const problem = await findCompiler(aql, { aql, compiler });
    assert.equal(problem.missing, "compiler");
    assert.match(problem.message, /T1001/);
    assert.equal((await findCompiler(compiler, none)).missing, "aql");
    const chosen = vscode.workspace.getConfiguration("aql").get("compiler");
    assert.equal(await findCompiler(aql, { aql, compiler: chosen }), undefined);
  },

  async "runs programs that ask for input"() {
    const { document } = await open("إدخال.aql", 'متغير الاسم = ادخل("ما اسمك؟ ")\nاطبع("أهلا {الاسم}!")\n');
    const { output } = extensionExports();
    // Typed before the question, it would also be shown before it.
    const asked = until(() => shown(output).endsWith("ما اسمك؟ ")).then(() => output.input("سلمى"));
    assert.equal(await runFile(document), 0);
    await asked;
    assert.equal(lastText, "ما اسمك؟ سلمى\nأهلا سلمى!\n");
  },

  async "shows an error after the output before it"() {
    const { document } = await open(
      "ترتيب.aql",
      "متغير صفر = 0\nكرر س من 1 الى 200\n    اطبع(س)\nانهاء كرر\nاطبع(1 / صفر)\n",
    );
    assert.equal(await runFile(document), 1);
    const lines = lastText.trim().split("\n");
    assert.deepEqual(lines.slice(0, 200), Array.from({ length: 200 }, (_, index) => `${index + 1}`));
    assert.match(lines.slice(200).join("\n"), /R\d{4}/);
  },

  async "stops an endless program and its output"() {
    const { document } = await open("بلا نهاية.aql", "طالما صحيح\n    اطبع(1)\nانهاء طالما\n");
    const { output } = extensionExports();
    const stop = setTimeout(() => void output.stop(), 2500);
    assert.equal(await runFile(document), undefined);
    clearTimeout(stop);
    assert.ok(lastText.length > 1000 && lastText.length < 3_000_000, `${lastText.length}`);
    // It is a program of its own, started by `aql`.
    if (process.platform === "win32") {
      const list = execFileSync("tasklist", ["/fo", "csv", "/nh"]).toString("latin1");
      assert.doesNotMatch(list, /"program\.exe"/);
    }
  },

  async "runs PowerShell and CMD in a panel"() {
    if (process.platform !== "win32") {
      return;
    }
    const { document } = await open("سؤال.aql", 'متغير الاسم = ادخل("ما اسمك؟ ")\nاطبع("أهلا {الاسم}!")\n');
    const { commands } = extensionExports();
    const values = vscode.workspace.getConfiguration("aql");
    for (const [name, prompt] of [["powershell", "> "], ["cmd", ">"]]) {
      await values.update("shell", name, vscode.ConfigurationTarget.Global);
      await vscode.commands.executeCommand("aql.commands.focus");
      const ready = () => until(() => shown(commands).endsWith(prompt));
      await until(() => shown(commands).includes("PS ") === (name === "powershell"));
      await ready();
      commands.input("echo مرحبا 🧪");
      await until(() => /مرحبا 🧪[^]*\n"?مرحبا/.test(shown(commands)));
      await ready();
      commands.input("cd ..");
      await until(() => !shown(commands).endsWith(`${path.basename(folder)}${prompt}`));
      await ready();
      commands.input(`aql run "${document.fileName}"`);
      await until(() => shown(commands).endsWith("ما اسمك؟ "));
      commands.input("سلمى");
      await until(() => shown(commands).includes("ما اسمك؟ سلمى\nأهلا سلمى!"));
      await ready();
    }
    await values.update("shell", undefined, vscode.ConfigurationTarget.Global);
  },

  async "runs in the terminal when asked"() {
    const { document } = await open("نافذة.aql", "اطبع(1)\n");
    await vscode.window.showTextDocument(document);
    const ended = new Promise((resolve) => {
      const listener = vscode.tasks.onDidEndTaskProcess((event) => {
        listener.dispose();
        resolve(event.exitCode);
      });
    });
    await vscode.commands.executeCommand("aql.runInTerminal");
    assert.equal(await ended, 0);
  },

  async "restarts the server when its path changes"() {
    const { document } = await open("إعداد.aql", "اطبع(غائب)\n");
    await diagnostics(document, 1);
    const values = vscode.workspace.getConfiguration("aql");
    const original = values.inspect("path").globalValue;
    await values.update("path", path.join(folder, "aql"), vscode.ConfigurationTarget.Global);
    await diagnostics(document, 0);
    await values.update("path", original, vscode.ConfigurationTarget.Global);
    await diagnostics(document, 1);
  },
};

async function open(name, text) {
  const file = path.join(folder, name);
  fs.writeFileSync(file, text);
  const document = await vscode.workspace.openTextDocument(file);
  return vscode.window.showTextDocument(document);
}

/** Waits until the file has this many errors, or any when not given. */
async function diagnostics(document, count) {
  const enough = (found) => (count === undefined ? found.length > 0 : found.length === count);
  // A new file has no errors before it is checked either.
  let settled = 0;
  for (let waited = 0; waited < 10_000; waited += 50) {
    const found = vscode.languages.getDiagnostics(document.uri);
    settled = enough(found) ? settled + 1 : 0;
    if (settled > (count === 0 ? 8 : 0)) {
      return found;
    }
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  const found = vscode.languages.getDiagnostics(document.uri);
  assert.fail(`expected ${count} errors: ${found.map((error) => error.message).join("; ")}`);
}

const extensionExports = () => vscode.extensions.getExtension("aql.aql").exports;
let lastText = "";

/** What a panel shows, without line ends of Windows. */
const shown = (panel) =>
  [...panel.pieces, ...panel.waiting].map(([, text]) => text).join("").replaceAll("\r\n", "\n");

async function until(condition) {
  for (let waited = 0; waited < 20_000; waited += 50) {
    if (condition()) {
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  const { output, commands } = extensionExports();
  assert.fail(`not reached: ${condition}\n${shown(output)}\n---\n${shown(commands)}`);
}

/** Runs the open file as the button does and returns the exit status. */
async function runFile(document) {
  await vscode.window.showTextDocument(document);
  const ended = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("the program did not end")), 30_000);
    const listener = extensionExports().output.onDidEnd(({ status, text }) => {
      clearTimeout(timer);
      listener.dispose();
      lastText = text;
      resolve(status);
    });
  });
  await vscode.commands.executeCommand("aql.run");
  return ended;
}

exports.run = async () => {
  const only = process.env.AQL_TEST_ONLY;
  console.log(`VS Code ${vscode.version}, ${execFileSync(aql, ["--version"]).toString().trim()}`);
  const installed = vscode.extensions.getExtension("aql.aql");
  console.log(`Extension from ${installed.extensionPath}`);
  await installed.activate();
  let failed = 0;
  const chosen = Object.entries(tests).filter(([name]) => !only || name.includes(only));
  for (const [name, test] of chosen) {
    try {
      await test();
      console.log(`ok      ${name}`);
    } catch (error) {
      failed += 1;
      console.log(`FAILED  ${name}\n${error.stack}`);
    }
  }
  console.log(`${chosen.length - failed} passed, ${failed} failed`);
  if (failed > 0) {
    throw new Error(`${failed} tests failed`);
  }
};
