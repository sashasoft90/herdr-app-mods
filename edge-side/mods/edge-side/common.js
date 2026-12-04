// Runs open.ps1: a dedicated Edge window beside Herdr (see the script).
import { appHome, exec } from "herdr";

export function openEdge(url) {
  const script = `${appHome()}/mods/edge-side/open.ps1`.replace(/\//g, "\\");
  const args = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", script];
  if (url) args.push(url);
  return exec("powershell.exe", args, { timeout: 25_000 });
}
