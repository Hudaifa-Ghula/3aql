// Lays out whole .aql files from right to left.
//
// VS Code has a right-to-left engine for single lines but no setting or API
// that turns it on (microsoft/vscode#11770). A decoration may carry CSS, and
// that is all this uses: the file itself is never changed, and a version of VS
// Code that stops applying the rule shows the lines from left to right again.
// The keybindings in package.json make the arrow keys follow the layout.

import * as vscode from "vscode";

/** The element around an editor is marked with the language of its file. `&` is
 *  a class that only decorated text has, so `:not(&)` is what lets a nested
 *  rule reach the editor. Lines are as wide as the frame of the editor and not
 *  as the text, because an empty line below is as wide as its frame too. The
 *  padding keeps text clear of the scroll bar. */
const RULE = `none;
  [data-mode-id="aql"]:not(&) {
    .editor-scrollable { container-type: inline-size; }
    .lines-content > .view-lines > .view-line {
      direction: rtl;
      width: 100cqw;
      padding-right: 16px;
    }
  }`;

/** VS Code puts the cursor of an empty line after whatever marks it, counted
 *  from the left. A mark as wide as the line brings the cursor to the right.
 *  It is only drawn on the screen, never written to the file. */
const EMPTY_LINE = {
  contentText: "\u200b",
  width: "calc(100cqw - 16px)",
  textDecoration: "none; display: inline-block",
};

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
  const empty = vscode.window.createTextEditorDecorationType({ before: EMPTY_LINE });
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
