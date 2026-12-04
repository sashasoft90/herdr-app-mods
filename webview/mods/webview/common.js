// Shared by the pane (main.js) and the link handler (link.js): the helper's state folder and starting the helper.
import { appHome, exec } from "herdr";
import * as fs from "fs/promises";

export const MOD = "webview";
export const stateDir = () => `${appHome()}/data/webview`;
const win = (p) => p.replace(/\//g, "\\");

export async function writeState(name, value) {
  await fs.mkdir(stateDir(), { recursive: true }).catch(() => {});
  await fs.writeFile(`${stateDir()}/${name}.json`, JSON.stringify(value));
}

export async function readState(name) {
  try {
    return JSON.parse(await fs.readFile(`${stateDir()}/${name}.json`, "utf8"));
  } catch {
    return null;
  }
}

/** `herdr-webview.exe start <dir>`: starts the helper detached (one per user; a second start exits) and returns. */
export function startHelper() {
  return exec(win(`${appHome()}/mods/webview/bin/herdr-webview.exe`), ["start", win(stateDir())], { timeout: 15_000 });
}
