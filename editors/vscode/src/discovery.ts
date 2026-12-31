// The commands that start from an object or a class. The language server finds
// everything they show; nothing here reads the program.

import * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";

import { fromTheRight } from "./direction";

interface Range {
  start: vscode.Position;
  end: vscode.Position;
}

type Answer<T> = { problem: string } | ({ problem?: undefined } & T);

type Members = Answer<{
  range: Range;
  /** `text` is the object with the property before it. */
  properties: { name: string; type: string; text: string }[];
}>;

type Parts = Answer<{
  class: string;
  missing: { kind: "getter" | "setter" | "object"; name: string; selected: boolean }[];
  edits: { range: Range; newText: string }[];
}>;

const CHANGED = "تغيّر الملف أثناء الاختيار، فلم يُكتب شيء. أعد المحاولة.";
const PREVIEW = "aql-preview";

const say = (message: string) => void vscode.window.showInformationMessage(fromTheRight(message));

export function discovery(client: () => LanguageClient | undefined): vscode.Disposable {
  const previews = new Map<string, string>();
  const changed = new vscode.EventEmitter<vscode.Uri>();
  const ask = async <T>(
    method: string,
    document: vscode.TextDocument,
    selection: vscode.Selection,
    more: object = {},
  ): Promise<T | undefined> => {
    const server = client();
    if (server === undefined) {
      say("خادم اللغة لا يعمل الآن.");
      return undefined;
    }
    const { start, end } = selection;
    return server.sendRequest<T>(method, {
      textDocument: { uri: document.uri.toString(), version: document.version },
      range: { start, end },
      ...more,
    });
  };

  /** Writes a property before the selected object. */
  const chooseMember = async () => {
    const editor = aqlEditor();
    if (editor === undefined) {
      return;
    }
    const { document } = editor;
    const { version } = document;
    const hadSelection = !editor.selection.isEmpty;
    const found = await ask<Members>("aql/members", document, editor.selection);
    if (found === undefined) {
      return;
    }
    if (found.problem !== undefined) {
      say(found.problem);
      return;
    }
    const range = toRange(found.range);
    const chosen = await vscode.window.showQuickPick(
      found.properties.map(({ name, type, text }) => ({
        label: name,
        // Without the colon, the two words run into each other from right to left.
        description: `: ${type}`,
        detail: fromTheRight(text),
        text,
      })),
      { title: "اختر خاصية", placeHolder: fromTheRight(`خصائص ${document.getText(range)}`) },
    );
    if (chosen === undefined) {
      return;
    }
    const stale = document.isClosed || document.version !== version;
    if (stale || !(await editor.edit((edit) => edit.replace(range, chosen.text)))) {
      say(CHANGED);
      return;
    }
    // Kept selected, so that a property of the owner can be chosen next.
    const end = document.positionAt(document.offsetAt(range.start) + chosen.text.length);
    editor.selection = new vscode.Selection(hadSelection ? range.start : end, end);
  };

  /** Shows what a class does without saying so, and writes it if wanted. */
  const writeClassParts = async () => {
    const editor = aqlEditor();
    if (editor === undefined) {
      return;
    }
    // The cursor can move while the list is open.
    const { document, selection } = editor;
    const { version } = document;
    const found = await ask<Parts>("aql/classParts", document, selection);
    if (found === undefined) {
      return;
    }
    if (found.problem !== undefined) {
      say(found.problem);
      return;
    }
    if (found.missing.length === 0) {
      say(`كل أجزاء الصنف «${found.class}» مكتوبة.`);
      return;
    }
    const words = { getter: "قراءة", setter: "تعديل", object: "كائن جديد" };
    const chosen = await vscode.window.showQuickPick(
      found.missing.map(({ kind, name, selected }, index) => ({
        label: `${words[kind]}: ${name}`,
        picked: selected,
        index,
        ...(kind === "object" && {
          detail: fromTheRight("بقيم بسيطة. غيّرها إذا كان «تعديل» في الصنف لا يقبلها."),
        }),
      })),
      {
        title: fromTheRight(`أجزاء الصنف ${found.class}`),
        placeHolder: fromTheRight("حدد ما تريد كتابته. ترى معاينة قبل أن يتغير الملف."),
        canPickMany: true,
        ignoreFocusOut: true,
      },
    );
    if (chosen === undefined || chosen.length === 0) {
      return;
    }
    if (document.isClosed || document.version !== version) {
      say(CHANGED);
      return;
    }
    const wanted = chosen.map(({ index }) => index);
    const parts = await ask<Parts>("aql/classParts", document, selection, { wanted });
    if (parts === undefined || parts.problem !== undefined) {
      say(parts?.problem ?? CHANGED);
      return;
    }
    const edits = parts.edits.map(({ range, newText }) => ({
      at: toRange(range).start,
      newText,
    }));
    const preview = document.uri.with({ scheme: PREVIEW, query: "" });
    let text = document.getText();
    for (const { at, newText } of [...edits].sort((a, b) => b.at.compareTo(a.at))) {
      const offset = document.offsetAt(at);
      text = text.slice(0, offset) + newText + text.slice(offset);
    }
    previews.set(preview.toString(), text);
    changed.fire(preview);
    await vscode.commands.executeCommand(
      "vscode.diff",
      document.uri,
      preview,
      `معاينة: ${found.class}`,
    );
    const write = { label: "اكتبها في الملف" };
    const answer = await vscode.window.showQuickPick([write, { label: "ألغِ" }], {
      title: "هذه معاينة، ولم يتغير الملف بعد",
      ignoreFocusOut: true,
    });
    await closePreview(preview);
    previews.delete(preview.toString());
    if (answer !== write) {
      return;
    }
    const edit = new vscode.WorkspaceEdit();
    for (const { at, newText } of edits) {
      edit.insert(document.uri, at, newText);
    }
    const stale = document.isClosed || document.version !== version;
    if (stale || !(await vscode.workspace.applyEdit(edit))) {
      say(CHANGED);
    }
  };

  return vscode.Disposable.from(
    changed,
    vscode.workspace.registerTextDocumentContentProvider(PREVIEW, {
      onDidChange: changed.event,
      provideTextDocumentContent: (uri) => previews.get(uri.toString()) ?? "",
    }),
    vscode.commands.registerCommand("aql.chooseMember", chooseMember),
    vscode.commands.registerCommand("aql.writeClassParts", writeClassParts),
  );
}

function aqlEditor(): vscode.TextEditor | undefined {
  const editor = vscode.window.activeTextEditor;
  if (editor?.document.languageId === "aql" && editor.document.uri.scheme !== PREVIEW) {
    return editor;
  }
  say("افتح ملف aql أولًا.");
  return undefined;
}

function toRange({ start, end }: Range): vscode.Range {
  return new vscode.Range(start.line, start.character, end.line, end.character);
}

async function closePreview(preview: vscode.Uri): Promise<void> {
  const tabs = vscode.window.tabGroups.all.flatMap((group) => group.tabs);
  const shown = tabs.filter(
    ({ input }) =>
      input instanceof vscode.TabInputTextDiff && input.modified.toString() === preview.toString(),
  );
  await vscode.window.tabGroups.close(shown);
}
