// Finds `aql` and the C compiler, and explains what is missing.

import { execFile } from "node:child_process";
import { statSync } from "node:fs";
import * as path from "node:path";

export interface Settings {
  /** Full path of `aql`, or empty to search PATH. */
  readonly aql: string;
  /** Full path of the C compiler, or empty to let `aql` search. */
  readonly compiler: string;
}

export interface Problem {
  readonly missing: "aql" | "compiler";
  readonly message: string;
}

export function environment(settings: Settings): Record<string, string> {
  return settings.compiler === "" ? {} : { AQL_CC: settings.compiler };
}

/**
 * The full path of `aql`. Only absolute folders are searched, so a project
 * folder can never supply its own `aql`.
 */
export function findAql(settings: Settings, search = process.env.PATH ?? ""): string | Problem {
  if (settings.aql !== "") {
    if (path.isAbsolute(settings.aql) && isFile(settings.aql)) {
      return settings.aql;
    }
    return {
      missing: "aql",
      message: `الإعداد aql.path يشير إلى برنامج غير موجود: «${settings.aql}». صحح المسار الكامل أو اترك الإعداد فارغًا.`,
    };
  }
  const name = process.platform === "win32" ? "aql.exe" : "aql";
  const found = search
    .split(path.delimiter)
    .filter((folder) => path.isAbsolute(folder))
    .map((folder) => path.join(folder, name))
    .find(isFile);
  return (
    found ?? {
      missing: "aql",
      message:
        "لم يُعثر على برنامج aql، وهو الذي يفحص برامجك ويشغّلها. اختر مكانه، أو أضف مجلده إلى PATH ثم أعد فتح VS Code.",
    }
  );
}

/** Asks `aql` for its C compiler. Its own message explains what to do. */
export function findCompiler(aql: string, settings: Settings): Promise<Problem | undefined> {
  const env = { ...process.env, ...environment(settings) };
  return new Promise((resolve) => {
    execFile(aql, ["tools"], { env, windowsHide: true }, (error, _output, explanation) => {
      if (error === null) {
        resolve(undefined);
      } else if (typeof error.code === "number") {
        const message = explanation.trim();
        resolve({
          missing: "compiler",
          message: `${message} ويمكنك أيضًا اختيار مكانه من هنا، مثل gcc.exe.`,
        });
      } else {
        resolve({ missing: "aql", message: `تعذر تشغيل «${aql}». ${error.message}` });
      }
    });
  });
}

function isFile(file: string): boolean {
  return statSync(file, { throwIfNoEntry: false })?.isFile() ?? false;
}
