import type { AppOrFileWegItem } from "../types.ts";

/**
 * Подоконник 6.1.4: окна Проводника Windows помечены umid «Microsoft.Windows.Explorer», а закреплённый «Проводник»
 * дока — это путь explorer.exe без umid. Окно не узнавало свой значок, и на доке рядом появлялся второй «Проводник»:
 * один открывал новое окно, другой сворачивал открытое.
 */
export const EXPLORER_UMID = "microsoft.windows.explorer";

export function isExplorerPath(path: string): boolean {
  const lower = path.toLowerCase();
  return lower === "explorer.exe" || lower.endsWith("\\explorer.exe");
}

function itemMatchesUmid(item: AppOrFileWegItem, umid: string): boolean {
  if (item.umid) {
    return item.umid === umid;
  }
  return umid.toLowerCase() === EXPLORER_UMID && isExplorerPath(item.path);
}

interface AppWindow {
  umid?: string | null;
  process: { path?: string | null };
}

// on change of this function update src\background\widgets\weg\cli.rs too.
export function getWindowsForItem<W extends AppWindow>(
  item: AppOrFileWegItem,
  windows: W[],
): W[] {
  const itemCommand = item.relaunch?.command.toLowerCase();
  const itemPath = item.path.toLowerCase();

  return windows.filter((w) => {
    if (w.umid) {
      return itemMatchesUmid(item, w.umid);
    }
    const winPath = w.process.path?.toLowerCase() ?? "";
    return winPath !== "" && (itemCommand === winPath || itemPath === winPath);
  });
}
