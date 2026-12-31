/**
 * Indents the line after an opening word, and moves a closing word to the column
 * of its block.
 *
 * VS Code does this from language-configuration.json, but only for lines that it
 * has finished coloring at that moment, and in a long session it often has not.
 * Here the column comes from the text alone, so a line that VS Code has already
 * moved stays where it is.
 */
import * as vscode from "vscode";

const END = "(?![\\p{L}\\p{N}\\p{M}_])";
const OPENS_BLOCK = new RegExp(`^\\s*(اذا|إذا|طالما|كرر|لكل|دالة|صنف)${END}`, "u");
const ENDS_BLOCK = new RegExp(`^\\s*(انهاء|إنهاء)${END}`, "u");
const BRANCHES = new RegExp(`^\\s*(والا|وإلا|ولا)${END}`, "u");
const CLOSING_WORD = /^\s*(انهاء|إنهاء|والا|وإلا|ولا)$/u;
const CLASS = new RegExp(`^\\s*((?:انهاء|إنهاء)\\s+)?صنف${END}`, "u");
const ACCESSOR = /^\s*(قراءة\s*(#.*)?$|تعديل\s*\()/u;
const PROPERTY = /^\s*(?:[\p{L}\p{N}\p{M}_]+\s+){0,2}[\p{L}\p{N}\p{M}_]+\s*:/u;

/** True when `line` begins a block. Some words do so only in a class. */
function opensBlock(document: vscode.TextDocument, line: number): boolean {
  const { text } = document.lineAt(line);
  if (OPENS_BLOCK.test(text)) {
    return true;
  }
  if (!ACCESSOR.test(text)) {
    // A property is a block when an accessor follows it.
    let next = line + 1;
    while (next < document.lineCount && document.lineAt(next).isEmptyOrWhitespace) {
      next += 1;
    }
    const followed = next < document.lineCount && ACCESSOR.test(document.lineAt(next).text);
    if (!followed || !PROPERTY.test(text)) {
      return false;
    }
  }
  for (let above = line - 1; above >= 0; above -= 1) {
    const found = CLASS.exec(document.lineAt(above).text);
    if (found !== null) {
      return found[1] === undefined;
    }
  }
  return false;
}

function spaceBefore(line: vscode.TextLine): string {
  return line.text.slice(0, line.firstNonWhitespaceCharacterIndex);
}

/** The white space that `line` should start with, when the text decides it. */
function wantedSpace({ document, options }: vscode.TextEditor, line: number): string | undefined {
  const { text } = document.lineAt(line);
  if (ENDS_BLOCK.test(text) || BRANCHES.test(text)) {
    let ended = 0;
    for (let above = line - 1; above >= 0; above -= 1) {
      const candidate = document.lineAt(above);
      if (ENDS_BLOCK.test(candidate.text)) {
        ended += 1;
      } else if (opensBlock(document, above)) {
        if (ended === 0) {
          return spaceBefore(candidate);
        }
        ended -= 1;
      }
    }
    return undefined;
  }
  const above = line > 0 ? document.lineAt(line - 1) : undefined;
  if (above !== undefined && (opensBlock(document, line - 1) || BRANCHES.test(above.text))) {
    const step = options.insertSpaces === false ? "\t" : " ".repeat(Number(options.tabSize));
    return spaceBefore(above) + step;
  }
  return undefined;
}

async function indent(editor: vscode.TextEditor, line: number): Promise<void> {
  // An edit is refused when another letter was typed in the meantime.
  for (let attempt = 0; attempt < 5; attempt += 1) {
    if (line >= editor.document.lineCount) {
      return;
    }
    const wanted = wantedSpace(editor, line);
    const present = spaceBefore(editor.document.lineAt(line));
    if (wanted === undefined || wanted === present) {
      return;
    }
    const done = await editor.edit(
      (edit) => edit.replace(new vscode.Range(line, 0, line, present.length), wanted),
      { undoStopBefore: false, undoStopAfter: false },
    );
    if (done) {
      return;
    }
  }
}

export function indentBlocks(): vscode.Disposable {
  return vscode.workspace.onDidChangeTextDocument(({ document, contentChanges, reason }) => {
    const editor = vscode.window.activeTextEditor;
    if (document.languageId !== "aql" || editor?.document !== document) {
      return;
    }
    // Undo, redo and edits in several places are left alone.
    if (reason !== undefined || contentChanges.length !== 1) {
      return;
    }
    const [{ range, text }] = contentChanges;
    const line = range.start.line;
    if (/^\r?\n[ \t]*$/.test(text)) {
      void indent(editor, line + 1);
    } else if (text !== "" && !text.includes("\n") && CLOSING_WORD.test(document.lineAt(line).text)) {
      void indent(editor, line);
    }
  });
}
