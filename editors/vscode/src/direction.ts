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
 *  padding keeps text clear of the scroll bar.
 *
 *  VS Code believes that lines start at the left, and takes a click further from
 *  there than the line is long for a click after its end. The span that it
 *  measures is therefore as wide as the line, or the mouse could select nothing.
 *
 *  It also sets every Arabic word apart from the rest of the line. A Latin name
 *  and a number later on the line then count as neighbours, and everything from
 *  one to the other turns around: `teacher = معلم("سلمى"، 900)`. */
const RULE = `none;
  [data-mode-id="aql"]:not(&) {
    .editor-scrollable { container-type: inline-size; }
    .lines-content > .view-lines > .view-line {
      direction: rtl;
      width: 100cqw;
      padding-right: 16px;
      > span { display: inline-block; width: 100%; }
      > span > span { unicode-bidi: normal !important; }
    }
  }`;

/** VS Code draws the cursor of an empty line at the left, and the cursor after a
 *  line of spaces at its width. It measures the real place when a mark follows
 *  the spaces, or stands on both sides of an empty line. Marks are only drawn on
 *  the screen, never written to the file. */
const MARK = { contentText: "\u200b" };

/** The terminal draws every letter in a box of its own from left to right. As
 *  ordinary text, each row follows its first letter: Arabic starts at the right,
 *  prompts and paths at the left. Selecting still counts columns from the left. */
const TERMINAL_RULE = `none;
  .xterm-rows:not(&) {
    > div { unicode-bidi: plaintext; text-align: start; }
    span { display: inline !important; letter-spacing: 0 !important; }
  }`;

/** VS Code lays its messages and lists out from left to right, which turns a
 *  sentence around at every Latin name and moves its last sign to the front.
 *  The marks make it read from the right. `aql lsp` does the same with errors. */
export function fromTheRight(text: string): string {
  return `\u2067${text}\u2069`;
}

export function rightToLeft(): vscode.Disposable {
  return whileEnabled("rightToLeft", show);
}

export function terminalRightToLeft(): vscode.Disposable {
  return whileEnabled("terminalRightToLeft", () =>
    vscode.window.createTextEditorDecorationType({ textDecoration: TERMINAL_RULE }),
  );
}

function whileEnabled(setting: string, start: () => vscode.Disposable): vscode.Disposable {
  let shown: vscode.Disposable | undefined;
  const update = () => {
    const wanted = vscode.workspace.getConfiguration("aql").get(setting, true);
    if (wanted && shown === undefined) {
      shown = start();
    } else if (!wanted) {
      shown?.dispose();
      shown = undefined;
    }
  };
  update();
  return vscode.Disposable.from(
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration(`aql.${setting}`)) {
        update();
      }
    }),
    { dispose: () => shown?.dispose() },
  );
}

function show(): vscode.Disposable {
  const layout = vscode.window.createTextEditorDecorationType({ textDecoration: RULE });
  const empty = vscode.window.createTextEditorDecorationType({ before: MARK, after: MARK });
  const blank = vscode.window.createTextEditorDecorationType({ after: MARK });
  const mark = (editor: vscode.TextEditor) => {
    if (editor.document.languageId === "aql") {
      const lines = linesWithoutText(editor.document);
      // VS Code remembers how wide a line was drawn. A file can be on the screen
      // before this extension starts, and decorating its text draws it again.
      const end = editor.document.lineAt(editor.document.lineCount - 1).range.end;
      editor.setDecorations(layout, [new vscode.Range(new vscode.Position(0, 0), end)]);
      editor.setDecorations(empty, lines.filter((range) => range.isEmpty));
      editor.setDecorations(blank, lines.filter((range) => !range.isEmpty));
    }
  };
  vscode.window.visibleTextEditors.forEach(mark);
  return vscode.Disposable.from(
    layout,
    empty,
    blank,
    vscode.window.onDidChangeVisibleTextEditors((editors) => editors.forEach(mark)),
    vscode.workspace.onDidChangeTextDocument(({ document }) => {
      vscode.window.visibleTextEditors
        .filter((editor) => editor.document === document)
        .forEach(mark);
    }),
  );
}

function linesWithoutText(document: vscode.TextDocument): vscode.Range[] {
  const found: vscode.Range[] = [];
  for (let line = 0; line < document.lineCount; line += 1) {
    const { range, isEmptyOrWhitespace } = document.lineAt(line);
    if (isEmptyOrWhitespace) {
      found.push(range);
    }
  }
  return found;
}
