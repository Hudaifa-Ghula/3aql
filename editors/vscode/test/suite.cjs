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
      assert.equal(error.message, `\u2067${expected.message}\u2069\n\u2067${expected.hint}\u2069`);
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
    const wanted = [
      "كرر 2 مرات",
      "    اذا صحيح",
      "        اطبع(1)",
      "    والا",
      "        اطبع(2)",
      "    انهاء اذا",
      "انهاء كرر",
    ].join("\n");
    const { document } = await open("مسافات.aql", "");
    for (const character of wanted.replace(/\n +/g, "\n")) {
      await vscode.commands.executeCommand("type", { text: character });
      // Accepting a suggestion is not part of this test.
      await vscode.commands.executeCommand("hideSuggestWidget");
    }
    await until(() => document.getText() === wanted).catch(() => {});
    assert.equal(document.getText(), wanted);
  },

  async "indents classes"() {
    const start = "صنف أ\n    س: عدد\n        تعديل(ج)\n            القيمة = ج";
    const editor = await open("صنف.aql", start);
    const { document } = editor;
    // Each line arrives in one go, then its closing word, as when typing.
    for (const [word, space] of [["تعديل", 8], ["خاصية", 4], ["صنف", 0]]) {
      const line = document.lineCount;
      await editor.edit((edit) => edit.insert(document.lineAt(line - 1).range.end, "\n"));
      await editor.edit((edit) => edit.insert(document.lineAt(line).range.end, "انهاء"));
      const wanted = `${" ".repeat(space)}انهاء`;
      await until(() => document.lineAt(line).text === wanted, word);
      await editor.edit((edit) => edit.insert(document.lineAt(line).range.end, ` ${word}`));
    }
    await diagnostics(document, 0);
  },

  async "moves a closing word to its block"() {
    // Typed in one go, so the rules of VS Code do not take part.
    const editor = await open("محاذاة.aql", "اذا صحيح\n    اطبع(1)\n    ");
    const { document } = editor;
    await editor.edit((edit) => edit.insert(new vscode.Position(2, 4), "انهاء"));
    await until(() => document.lineAt(2).text === "انهاء");
  },

  async "wraps selected text in quotes and brackets"() {
    const editor = await open("تغليف.aql", "اطبع(مرحبا)\n");
    for (const [open, close] of ['""', "''", "()", "[]", "{}"]) {
      editor.selection = new vscode.Selection(0, 5, 0, 10);
      await vscode.commands.executeCommand("type", { text: open });
      assert.equal(editor.document.lineAt(0).text, `اطبع(${open}مرحبا${close})`);
      await vscode.commands.executeCommand("undo");
    }
  },

  async "starts a new line after a finished word"() {
    const { document } = await open("سطر.aql", "انهاء اذا\n");
    const editor = vscode.workspace.getConfiguration("editor", document);
    assert.equal(editor.get("acceptSuggestionOnEnter"), "smart");
    assert.equal(editor.get("unicodeHighlight.ambiguousCharacters"), false);
    assert.notEqual(editor.get("unicodeHighlight.invisibleCharacters"), false);
  },

  async "offers the owners of a property after the dot"() {
    for (const [line, expected] of [
      ["اطبع(اسم.)", ["teacher", "الطالب", "المادة"]],
      ["اطبع(راتب.)", ["teacher"]],
      ["اطبع(اسم.مقرر.)", ["الطالب"]],
    ]) {
      const editor = await open(`أصحاب ${expected.length}-${line.length}.aql`, `${SCHOOL}${line}\n`);
      const at = editor.document.positionAt(SCHOOL.length + line.length - 1);
      const list = await vscode.commands.executeCommand(
        "vscode.executeCompletionItemProvider",
        editor.document.uri,
        at,
        ".",
      );
      assert.deepEqual(list.items.map((item) => item.label), expected);
    }
  },

  async "writes the same text from both sides"() {
    const wanted = `${SCHOOL}اطبع("🧪"، اسم.مقرر.الطالب، 1)\n`;
    const line = 'اطبع("🧪"، اسم.مقرر.، 1)';
    // From the property: typing the dot shows the list.
    const first = await open("من الخاصية.aql", `${SCHOOL}${line.replace("مقرر.", "مقرر")}\n`);
    const end = first.document.positionAt(SCHOOL.length + line.indexOf("مقرر.") + 4);
    first.selection = new vscode.Selection(end, end);
    await vscode.commands.executeCommand("type", { text: "." });
    await until(async () => (await inWorkbench(suggestions)).join() === "الطالب");
    await vscode.commands.executeCommand("acceptSelectedSuggestion");
    await until(() => first.document.getText() === wanted);

    // From the object, one property at a time.
    const second = await open("من الكائن.aql", `${SCHOOL}اطبع("🧪"، الطالب، 1)\n`);
    const { document } = second;
    second.selection = select(document, "الطالب، 1", "الطالب");
    await choose("aql.chooseMember", ["اسم", "مقرر"], 1);
    await until(() => document.getText(second.selection) === "مقرر.الطالب");
    const before = document.getText();
    await choose("aql.chooseMember", ["اسم"], 0);
    await until(() => document.getText() === wanted);
    await vscode.commands.executeCommand("undo");
    assert.equal(document.getText(), before);
    await vscode.commands.executeCommand("redo");
    assert.equal(document.getText(), first.document.getText());
    for (const saved of [first.document, document]) {
      await diagnostics(saved, 0);
      assert.equal(await runFile(saved), 0);
      await onScreen("🧪 برمجة 1");
      assert.equal(fs.readFileSync(saved.fileName, "utf8"), wanted);
    }
  },

  async "leaves the file alone when nothing is chosen or it changed"() {
    const text = `${SCHOOL}اطبع(teacher)\n`;
    const editor = await open("إلغاء.aql", text);
    const { document } = editor;
    editor.selection = select(document, "teacher)", "teacher");
    const { ended: cancelled } = await ask("aql.chooseMember", ["اسم", "راتب"]);
    await vscode.commands.executeCommand("workbench.action.closeQuickOpen");
    await cancelled;
    assert.equal(document.getText(), text);
    assert.ok(!document.isDirty);

    editor.selection = select(document, "teacher)", "teacher");
    const { ended: stale } = await ask("aql.chooseMember", ["اسم", "راتب"]);
    await editor.edit((edit) => edit.insert(new vscode.Position(0, 0), "# سطر\n"));
    await vscode.commands.executeCommand("workbench.action.acceptSelectedQuickOpenItem");
    await stale;
    assert.equal(document.getText(), `# سطر\n${text}`);
  },

  async "shows class parts before it writes them"() {
    const text = "صنف أ\n    س: عدد\n    ثابت ص: نص\nانهاء صنف\nاطبع(س.أ(5، \"\"))\n";
    const editor = await open("أجزاء.aql", text);
    const { document } = editor;
    const labels = ["قراءة: س", "تعديل: س", "قراءة: ص", "كائن جديد: أ_جديد"];
    // The selected lines are marked already.
    editor.selection = new vscode.Selection(1, 0, 2, 4);
    const written = text
      .replace("س: عدد\n", `س: عدد\n${GETTER}\n${SETTER}    انهاء خاصية\n`)
      .replace("ص: نص\n", `ص: نص\n${GETTER}    انهاء خاصية\n`);
    for (const answer of [1, 0]) {
      const { ended } = await ask("aql.writeClassParts", labels);
      await vscode.commands.executeCommand("workbench.action.acceptSelectedQuickOpenItem");
      await until(async () => (await inWorkbench(quickPick)).join() === "اكتبها في الملف,ألغِ");
      const shown = vscode.workspace.textDocuments.find(({ uri }) => uri.scheme === "aql-preview");
      assert.equal(shown.getText(), written);
      assert.equal(document.getText(), text, "the preview changed the file");
      for (let step = 0; step < answer; step += 1) {
        await vscode.commands.executeCommand("workbench.action.quickOpenSelectNext");
      }
      await vscode.commands.executeCommand("workbench.action.acceptSelectedQuickOpenItem");
      await ended;
      assert.equal(document.getText(), answer === 0 ? written : text);
      const again = await vscode.window.showTextDocument(document);
      again.selection = new vscode.Selection(1, 0, 2, 4);
    }
    await diagnostics(document, 0);
    // The list stays about its class when the cursor moves to another one.
    const two = await open("صنفان.aql", "صنف أ\n    س: عدد\nانهاء صنف\nصنف ب\n    ص: نص\nانهاء صنف\n");
    two.selection = new vscode.Selection(1, 4, 1, 4);
    const moved = await ask("aql.writeClassParts", ["قراءة: س", "تعديل: س", "كائن جديد: أ_جديد"]);
    two.selection = new vscode.Selection(4, 4, 4, 4);
    await vscode.commands.executeCommand("workbench.action.acceptSelectedQuickOpenItem");
    await until(async () => (await inWorkbench(quickPick)).join() === "اكتبها في الملف,ألغِ");
    await vscode.commands.executeCommand("workbench.action.acceptSelectedQuickOpenItem");
    await moved.ended;
    assert.equal(
      two.document.getText(),
      `صنف أ\n    س: عدد\n${GETTER}\n${SETTER}    انهاء خاصية\nانهاء صنف\nصنف ب\n    ص: نص\nانهاء صنف\n`,
    );
    const first = await vscode.window.showTextDocument(document);
    first.selection = new vscode.Selection(1, 0, 2, 4);
    // Only the new object is left to write.
    const { ended } = await ask("aql.writeClassParts", labels.slice(3));
    await vscode.commands.executeCommand("workbench.action.closeQuickOpen");
    await ended;
    await vscode.commands.executeCommand("undo");
    assert.equal(document.getText(), text);
  },

  async "explains names under the mouse"() {
    const text = `${SCHOOL}متغير student = الطالب\nاطبع(اسم.student)\n`;
    const editor = await open("شرح.aql", text);
    const { document } = editor;
    const explained = async (from, part) => {
      const { start } = select(document, from, part);
      const [hover] = await vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        start,
      );
      assert.equal(document.getText(hover.range), part);
      return hover.contents[0].value.replaceAll("&nbsp;", " ");
    };
    assert.match(await explained("student)", "student"), /^\u2067متغير student: طالب\u2069$/);
    assert.match(await explained("اسم.student", "اسم"), /\u2067خاصية في الصنف «طالب»\u2069$/);
    // Saved, opened again and broken: the same places are found.
    await document.save();
    await vscode.commands.executeCommand("workbench.action.closeActiveEditor");
    const again = await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(document.uri));
    assert.equal(again.document.getText(), text);
    const wrong = select(again.document, "student)", "student");
    await again.edit((edit) => edit.replace(wrong, "studnet"));
    const [error] = await diagnostics(again.document, 1);
    assert.equal(again.document.getText(error.range), "studnet");
    await again.edit((edit) => edit.replace(error.range, "student"));
    await diagnostics(again.document, 0);
    assert.equal(await runFile(again.document), 0);
    await onScreen("علي");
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

  async "colors classes"() {
    const text = [
      "صنف أ",
      "خاص رصيد: عدد",
      "قراءة",
      "ناتج القيمة",
      "انهاء قراءة",
      "انهاء خاصية",
      "انهاء صنف",
      "اطبع(سعر.س، القيمة)",
    ];
    const { document } = await open("ألوان٢.aql", text.join("\n"));
    const tokens = await vscode.commands.executeCommand(
      "_workbench.captureSyntaxTokens",
      document.uri,
    );
    const scopes = (part) =>
      tokens.filter((token) => token.c.trim() === part).map((token) => token.t);
    assert.match(scopes("صنف")[0], /storage\.type\.class/);
    assert.match(scopes("أ")[0], /entity\.name\.type/);
    assert.match(scopes("خاص")[0], /storage\.modifier/);
    assert.match(scopes("رصيد")[0], /variable\.other\.property/);
    assert.match(scopes("قراءة")[0], /storage\.type\.accessor/);
    assert.match(scopes("سعر")[0], /variable\.other\.property/);
    // An ordinary name outside a class.
    assert.match(scopes("القيمة")[0], /variable\.language/);
    assert.doesNotMatch(scopes("القيمة")[1], /variable\.language/);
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

  async "keeps the order of a line with Latin names and numbers"() {
    await open("ترتيب.aql", 'ثابت teacher = معلم("سلمى"، 900)\n');
    const parts = ["ثابت", "teacher", "=", "معلم", "سلمى", "900"];
    await until(async () => {
      const places = await inWorkbench(placesOf, parts);
      return places?.every((place, index) => index === 0 || place < places[index - 1]);
    });
  },

  async "lays out whole files from right to left"() {
    const text = "متغير س = 1\n    x = 2\n\nabc\n";
    await open("اتجاه.aql", text);
    const other = await open("other.txt", text);
    await vscode.window.showTextDocument(other.document, vscode.ViewColumn.Two);
    const editor = await vscode.window.showTextDocument(
      vscode.Uri.file(path.join(folder, "اتجاه.aql")),
      vscode.ViewColumn.One,
    );
    const values = vscode.workspace.getConfiguration("aql");
    const right = { arabic: 0, indented: 4, empty: 0, latin: 0 };
    try {
      await layout("aql", "right", right);
      await layout("plaintext", "left", right);
      await values.update("rightToLeft", false, vscode.ConfigurationTarget.Global);
      await layout("aql", "left", right);
      await values.update("rightToLeft", undefined, vscode.ConfigurationTarget.Global);
      await layout("aql", "right", right);
      // Letters the mouse cannot reach, and lines that were on the screen before
      // the rule came back, whose old width VS Code may still remember.
      let seen;
      const reached = async () => {
        seen = await measure("aql");
        return seen !== undefined && seen.missed.length === 0 && seen.drawnAgain;
      };
      await until(reached).catch(() => assert.fail(`not reached by the mouse: ${JSON.stringify(seen)}`));
      // The cursor is drawn where the text is, also on an empty line.
      for (const [line, column, from] of CURSORS) {
        editor.selection = new vscode.Selection(line, column, line, column);
        await cursorAt(from);
      }
      // A new line inside a block holds only spaces.
      await editor.edit((edit) => edit.insert(new vscode.Position(2, 0), "    "));
      editor.selection = new vscode.Selection(2, 4, 2, 4);
      await cursorAt(4);
      await editor.edit((edit) => edit.delete(new vscode.Range(2, 0, 2, 4)));
      // Cursors also have to follow the right edge when it moves.
      for (const [line, column, from] of [[2, 0, 0], [3, 3, 0], [1, 9, 4]]) {
        editor.selection = new vscode.Selection(line, column, line, column);
        await cursorAt(from);
        for (let change = 0; change < 4; change += 1) {
          await vscode.commands.executeCommand("workbench.action.toggleSidebarVisibility");
          await new Promise((resolve) => setTimeout(resolve, 400));
          await cursorAt(from);
        }
      }
    } finally {
      await values.update("rightToLeft", undefined, vscode.ConfigurationTarget.Global);
      await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    }
  },

  async "runs programs that ask for input"() {
    const { document } = await open("إدخال.aql", 'متغير الاسم = ادخل("ما اسمك؟ ")\nاطبع("أهلا {الاسم}!")\n');
    const ended = runFile(document);
    await onScreen("ما اسمك؟");
    programTerminal().sendText("سلمى");
    assert.equal(await ended, 0);
    await onScreen("أهلا سلمى!");
  },

  async "shows an error after the output before it"() {
    const { document } = await open("ترتيب.aql", 'متغير صفر = 0\nاطبع("قبل الخطأ")\nاطبع(1 / صفر)\n');
    assert.equal(await runFile(document), 1);
    await until(async () => {
      const rows = Object.keys(await inWorkbench(terminalRows));
      const before = rows.findIndex((row) => row.includes("قبل الخطأ"));
      return before >= 0 && rows.findIndex((row) => row.includes("R1002")) > before;
    });
  },

  async "keeps one program when run is pressed quickly"() {
    const { document } = await open("سريع.aql", 'اطبع("بدأ")\nطالما صحيح\nانهاء طالما\n');
    const press = () => vscode.commands.executeCommand("aql.run");
    await vscode.window.showTextDocument(document);
    await Promise.all([press(), press(), press()]);
    await onScreen("بدأ");
    // One `aql` and one program.
    await until(() => runsOf("سريع.aql").length === 2);
    const ids = runsOf("سريع.aql");
    interrupt();
    await until(() => !ids.some(isAlive));
    assert.deepEqual(runsOf("سريع.aql"), []);
  },

  async "stops an endless program with Ctrl+C"() {
    for (const [name, text] of [
      ["صامت.aql", 'اطبع("بدأ")\nطالما صحيح\nانهاء طالما\n'],
      ["بلا نهاية.aql", 'طالما صحيح\n    اطبع("بدأ")\nانهاء طالما\n'],
    ]) {
      const { document } = await open(name, text);
      const ended = runFile(document);
      await until(() => runsOf(name).length === 2);
      await onScreen("بدأ");
      const ids = runsOf(name);
      interrupt();
      assert.notEqual(await ended, 0);
      await until(() => !ids.some(isAlive));
    }
  },

  async "shows its own icon beside a file, in dark and light"() {
    await open("أيقونة.aql", "اطبع(1)\n");
    const window = vscode.workspace.getConfiguration("workbench");
    try {
      for (const kind of ["Dark", "Light"]) {
        await window.update("colorTheme", `Default ${kind} Modern`, vscode.ConfigurationTarget.Global);
        const image = `aql-file-${kind.toLowerCase()}.svg`;
        await until(async () => (await inWorkbench(tabIcon))?.includes(image));
      }
    } finally {
      await window.update("colorTheme", undefined, vscode.ConfigurationTarget.Global);
    }
  },

  async "finds aql in an ordinary terminal"() {
    const terminal = vscode.window.createTerminal({ name: "عادية" });
    terminal.show();
    try {
      terminal.sendText("aql --version");
      await until(async () => Object.keys(await inWorkbench(terminalRows)).some((row) => /^aql \d/.test(row)));
    } finally {
      terminal.dispose();
    }
  },

  async "shows Arabic from right to left in the terminal"() {
    const { document } = await open("نافذة.aql", 'اطبع("ما اسمك يا سلمى")\nاطبع("path C:/x")\n');
    assert.equal(await runFile(document), 0);
    const values = vscode.workspace.getConfiguration("aql");
    const rows = (arabic) =>
      until(async () => {
        const seen = await inWorkbench(terminalRows);
        return seen["ما اسمك يا سلمى"] === arabic && seen["path C:/x"] === "left";
      });
    await rows("right");
    // Without the rule, or if VS Code ignores it one day, it is as before.
    await values.update("terminalRightToLeft", false, vscode.ConfigurationTarget.Global);
    await rows("broken");
    await values.update("terminalRightToLeft", undefined, vscode.ConfigurationTarget.Global);
    await rows("right");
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

/** Only the teacher has a salary and only the student has a course. */
const SCHOOL = `صنف مقرر
    اسم: نص
انهاء صنف
صنف طالب
    اسم: نص
    مقرر: مقرر
انهاء صنف
صنف معلم
    اسم: نص
    راتب: عدد
انهاء صنف
ثابت المادة = مقرر("برمجة")
متغير الطالب = طالب("علي"، المادة)
متغير teacher = معلم("سلمى"، 900)
`;

const GETTER = "        قراءة\n            ناتج القيمة\n        انهاء قراءة\n";
const SETTER =
  "        تعديل(قيمة_جديدة)\n            القيمة = قيمة_جديدة\n        انهاء تعديل\n";

/** Selects `part` at the last place where the file contains `from`. */
function select(document, from, part) {
  const start = document.getText().lastIndexOf(from);
  assert.ok(start >= 0, from);
  return new vscode.Selection(
    document.positionAt(start),
    document.positionAt(start + part.length),
  );
}

/** Starts a command and waits until it asks for one of these. */
async function ask(command, labels) {
  const ended = vscode.commands.executeCommand(command);
  await until(async () => (await inWorkbench(quickPick)).join() === labels.join());
  // In an object, because `await` would wait for the command itself.
  return { ended };
}

/** Runs a command and chooses the item with this number. */
async function choose(command, labels, index) {
  const { ended } = await ask(command, labels);
  for (let step = 0; step < index; step += 1) {
    await vscode.commands.executeCommand("workbench.action.quickOpenSelectNext");
  }
  await vscode.commands.executeCommand("workbench.action.acceptSelectedQuickOpenItem");
  await ended;
}

/** The items of the list at the top of the window. Runs in the page. */
function quickPick() {
  const list = document.querySelector(".quick-input-widget");
  if (list === null || list.offsetWidth === 0) {
    return [];
  }
  const rows = [...list.querySelectorAll(".quick-input-list .monaco-list-row")];
  rows.sort((a, b) => a.dataset.index - b.dataset.index);
  return rows.map((row) => row.querySelector(".label-name").textContent.replace(/\u00a0/g, " "));
}

/** The suggestions beside the cursor. Runs in the page. */
function suggestions() {
  const rows = document.querySelectorAll(".suggest-widget.visible .monaco-list-row .label-name");
  return [...rows].map((row) => row.textContent);
}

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

/** The terminal of the program, which the run button brings to the front. */
const programTerminal = () => vscode.window.activeTerminal;

/** What Ctrl+C sends. */
function interrupt() {
  programTerminal().sendText("\u0003", false);
}

/** Waits until a row of the terminal contains this text. */
const onScreen = (text) =>
  until(async () => Object.keys(await inWorkbench(terminalRows)).some((row) => row.includes(text)));

/** Line, column, and characters between the cursor and the right edge. Latin
 *  letters inside a line still go from left to right. */
const CURSORS = [
  [0, 0, 0],
  [0, 3, 3.2],
  [0, 11, 10.5],
  [1, 4, 9],
  [1, 9, 4],
  [2, 0, 0],
  [3, 0, 3],
  [3, 3, 0],
  [4, 0, 0],
];

async function cursorAt(from) {
  let last;
  for (let waited = 0; waited < 3000; waited += 100) {
    last = await measure("aql");
    if (last !== undefined && Math.abs(last.cursor / last.character - from) < 0.8) {
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  assert.fail(`the cursor is not ${from} from the right: ${JSON.stringify(last)}`);
}

/** Waits until lines start this many characters away from one side. */
async function layout(language, side, wanted) {
  let last;
  for (let waited = 0; waited < 5000; waited += 100) {
    last = await measure(language);
    const starts = Object.values(wanted);
    // An empty line has no text to measure when nothing marks it.
    const right = starts.every(
      (start, line) => last === undefined ? false : line === 2 || Math.abs(last[side][line] / last.character - start) < 0.8,
    );
    if (right) {
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  assert.fail(`${language} does not start at the ${side}: ${JSON.stringify(last)}`);
}

/** Distances in pixels, read from the page that VS Code draws, or nothing
 *  when the editor is not drawn yet. */
function measure(language) {
  return inWorkbench(inPage, language);
}

/** Runs a function in the page that VS Code draws. It only reads. */
async function inWorkbench(read, ...values) {
  const pages = await (await fetch(`http://127.0.0.1:${process.env.AQL_TEST_PORT}/json`)).json();
  const page = pages.find((page) => page.type === "page" && page.url.includes("workbench"));
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = reject;
  });
  const answer = new Promise((resolve) => {
    socket.onmessage = ({ data }) => resolve(JSON.parse(data));
  });
  const expression = `(${read})(...${JSON.stringify(values)})`;
  const params = { expression, returnByValue: true };
  socket.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params }));
  const { result } = await answer;
  socket.close();
  assert.equal(result.exceptionDetails, undefined, JSON.stringify(result));
  return result.result.value ?? undefined;
}

/** The picture in the tab of the open file. Runs in the page. */
function tabIcon() {
  const label = document.querySelector(".tab.active .monaco-icon-label");
  return label && getComputedStyle(label, "::before").backgroundImage;
}

/** The left side of each of these parts of the first line. Runs in the page. */
function placesOf(parts) {
  const line = document.querySelector('.editor-group-container.active [data-mode-id="aql"] .view-line');
  const spans = [...(line?.querySelectorAll(":scope > span > span") ?? [])];
  const found = parts.map((part) => spans.find((span) => span.textContent.trim() === part));
  return found.includes(undefined) ? undefined : found.map((span) => span.getBoundingClientRect().left);
}

/** Where the text of each row of the terminal is. Runs in the page. */
function terminalRows() {
  const found = {};
  for (const row of document.querySelectorAll(".xterm-rows > div")) {
    const letters = [];
    const texts = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
    const range = document.createRange();
    for (let node = texts.nextNode(); node; node = texts.nextNode()) {
      for (let index = 0; index < node.length; index += 1) {
        if (!/\s/.test(node.data[index])) {
          range.setStart(node, index);
          range.setEnd(node, index + 1);
          letters.push(range.getBoundingClientRect());
        }
      }
    }
    if (letters.length > 0) {
      const { left, right } = row.getBoundingClientRect();
      const inOrder = (sign) =>
        letters.every((box, index) => index === 0 || sign * (box.left - letters[index - 1].left) > -1);
      const place =
        inOrder(-1) && right - letters[0].right < 20
          ? "right"
          : inOrder(1) && letters[0].left - left < 20
            ? "left"
            : "broken";
      found[row.textContent.replace(/\u00a0/g, " ").trim()] = place;
    }
  }
  return found;
}

/** Process numbers of each `aql` that runs this file now, and of the program
 *  that it started. Programs of other windows are not counted. */
function runsOf(name) {
  if (process.platform !== "win32") {
    const list = (...rest) =>
      spawnSync("pgrep", rest, { env: { ...process.env, LC_ALL: "C.UTF-8" } }).stdout.toString().trim().split("\n").filter(Boolean);
    const runs = list("-f", `aql run .*${name}`);
    return [...runs, ...runs.flatMap((id) => list("-P", id))].map(Number);
  }
  const query =
    "$all = Get-CimInstance Win32_Process; " +
    `$runs = @($all | Where-Object { $_.Name -eq 'aql.exe' -and $_.CommandLine -like '* run *${name}*' }); ` +
    "@($runs; $all | Where-Object { $_.Name -eq 'program.exe' -and $runs.ProcessId -contains $_.ParentProcessId })" +
    ".ProcessId -join ' '";
  const found = execFileSync("powershell.exe", ["-NoProfile", "-Command", query]).toString();
  return found.trim().split(" ").filter(Boolean).map(Number);
}

function isAlive(id) {
  try {
    process.kill(id, 0);
    return true;
  } catch {
    return false;
  }
}

/** Runs in the page of VS Code, so it can use nothing from this file. */
function inPage(language) {
  const lineSelector = ".lines-content > .view-lines > .view-line";
  const editor = [...document.querySelectorAll(`[data-mode-id="${language}"]`)].find(
    (editor) => editor.offsetWidth > 0 && editor.querySelectorAll(lineSelector).length === 5,
  );
  if (editor === undefined) {
    return null;
  }
  // The frame does not move with the text, which may be wider.
  const area = editor.querySelector(".editor-scrollable").getBoundingClientRect();
  const lines = [...editor.querySelectorAll(lineSelector)].sort(
    (a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top,
  );
  const visible = (line) => {
    const range = document.createRange();
    const texts = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
    const boxes = [];
    for (let node = texts.nextNode(); node; node = texts.nextNode()) {
      for (let index = 0; index < node.length; index += 1) {
        if (!/[\s\u200b]/.test(node.data[index])) {
          range.setStart(node, index);
          range.setEnd(node, index + 1);
          boxes.push(range.getBoundingClientRect());
        }
      }
    }
    return boxes;
  };
  const boxes = lines.map(visible);
  const latin = boxes[3];
  if (latin.length === 0) {
    return null;
  }
  // VS Code takes a point past the width of a line for the end of the line, and
  // otherwise asks the page which letter is there.
  const missed = lines.flatMap((line, index) =>
    boxes[index].flatMap((box) => {
      const [x, y] = [(box.left + box.right) / 2, (box.top + box.bottom) / 2];
      const start = line.getBoundingClientRect().left;
      const found = document.caretRangeFromPoint(x, y)?.startContainer;
      const reached = x - start < line.firstChild.offsetWidth;
      if (reached && found?.nodeType === Node.TEXT_NODE && line.contains(found)) {
        return [];
      }
      return { index, x, y, reached, above: document.elementFromPoint(x, y)?.className };
    }),
  );
  const padding = parseFloat(getComputedStyle(lines[0]).paddingRight);
  const cursor = editor.querySelector(".cursors-layer .cursor").getBoundingClientRect();
  return {
    character: (latin.at(-1).right - latin[0].left) / latin.length,
    left: boxes.map((line) => Math.min(...line.map((box) => box.left)) - area.left),
    right: boxes.map((line) => area.right - padding - Math.max(...line.map((box) => box.right))),
    cursor: area.right - padding - cursor.left,
    missed,
    drawnAgain: lines.every(
      (line, index) => boxes[index].length === 0 || line.querySelector("[class*=ced-]") !== null,
    ),
  };
}

async function until(condition) {
  for (let waited = 0; waited < 20_000; waited += 50) {
    if (await condition()) {
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  const rows = Object.keys(await inWorkbench(terminalRows));
  const terminals = vscode.window.terminals.map(({ name }) => name).join(", ");
  assert.fail(`not reached: ${condition}\nterminals: ${terminals}\n${rows.join("\n")}`);
}

/** Runs the open file as the button does and returns the exit status. */
async function runFile(document) {
  await vscode.window.showTextDocument(document);
  const ended = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("the program did not end")), 30_000);
    // An earlier program can end late.
    const name = vscode.workspace.asRelativePath(document.uri);
    const listener = vscode.tasks.onDidEndTaskProcess(({ execution, exitCode }) => {
      if (execution.task.name !== name) {
        return;
      }
      clearTimeout(timer);
      listener.dispose();
      resolve(exitCode);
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
  const chosen = Object.entries(tests).filter(([name]) => !only || only.split("|").some((part) => name.includes(part)));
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
