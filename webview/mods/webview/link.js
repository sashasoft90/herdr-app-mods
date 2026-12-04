// Ctrl-click on a web link in any terminal (local, WSL, an ssh session into WSL): open it in the Browser pane of the
// clicked terminal's tab, or split a Browser pane to its right with the page.
// localhost from WSL works with networkingMode=Mirrored.
import { run, panes, focused, window as win } from "herdr";
import { MOD, writeState, startHelper } from "./common.js";

export async function handleLink(click) {
  if (win()?.platform !== "windows") return "pass";
  const url = click?.link?.url ?? click?.link?.raw ?? "";
  if (!/^https?:\/\//i.test(url)) return "pass";
  try {
    const tab = click.source?.tab ?? focused()?.tab;
    const browser = panes().find((p) => p.mod === MOD && p.tab === tab);
    if (browser) {
      await writeState("open", { seq: `${Date.now()}`, url, pane: browser.pane });
      await startHelper();
    } else {
      run("pane.split", { direction: "right", pane: click.source?.pane ?? undefined, mod: MOD, props: { url } });
    }
    return "handled";
  } catch {
    return "pass";
  }
}
