// Lays out whole .aql files from right to left.
//
// VS Code has a right-to-left engine for single lines but no setting or API
// that turns it on (microsoft/vscode#11770). A decoration may carry CSS, and
// that is all this uses: the file itself is never changed, and a version of VS
// Code that stops applying the rule shows the lines from left to right again.
// The keybindings in package.json make the arrow keys follow the layout.

import * as vscode from "vscode";

/** The editor marks itself with the language of its file. `&` is a class that
 *  only decorated text has, so `:not(&)` is what lets a nested rule reach the
 *  editor around it. The padding keeps text clear of the scroll bar. */
const RULE = `none;
  .monaco-editor[data-mode-id="aql"]:not(&) .lines-content > .view-lines > .view-line {
    direction: rtl;
    padding-right: 16px;
  }`;

/** An empty line has nothing to align, so its cursor would stay on the left. */
const EMPTY_LINE = "\u200b";

export function rightToLeft(): vscode.Disposable {
  let shown: vscode.Disposable | undefined;
  const update = () => {
    const wanted = vscode.workspace.getConfiguration("aql").get("rightToLeft", true);
    if (wanted && shown === undefined) {
      shown = show();
    } else if (!wanted) {
      shown?.dispose();
      shown = undefined;
    }
  };
  update();
  return vscode.Disposable.from(
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("aql.rightToLeft")) {
        update();
      }
    }),
    { dispose: () => shown?.dispose() },
  );
}

function show(): vscode.Disposable {
  const layout = vscode.window.createTextEditorDecorationType({ textDecoration: RULE });
  const empty = vscode.window.createTextEditorDecorationType({
    before: { contentText: EMPTY_LINE },
  });
  const mark = (editor: vscode.TextEditor) => {
    if (editor.document.languageId === "aql") {
      editor.setDecorations(empty, emptyLines(editor.document));
    }
  };
  vscode.window.visibleTextEditors.forEach(mark);
  return vscode.Disposable.from(
    layout,
    empty,
    vscode.window.onDidChangeVisibleTextEditors((editors) => editors.forEach(mark)),
    vscode.workspace.onDidChangeTextDocument(({ document }) => {
      vscode.window.visibleTextEditors
        .filter((editor) => editor.document === document)
        .forEach(mark);
    }),
  );
}

function emptyLines(document: vscode.TextDocument): vscode.Range[] {
  const found: vscode.Range[] = [];
  for (let line = 0; line < document.lineCount; line += 1) {
    const { range } = document.lineAt(line);
    if (range.isEmpty) {
      found.push(range);
    }
  }
  return found;
}
