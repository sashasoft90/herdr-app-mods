// Ctrl-click on a web link in any terminal (local, WSL, an ssh session into WSL) opens it in the Edge window beside Herdr.
// WSL here runs with networkingMode=Mirrored, so localhost URLs from WSL work in Windows as they are.
import { openEdge } from "./common.js";

export async function handleLink(click) {
  const url = click?.link?.url ?? click?.link?.raw ?? "";
  if (!/^https?:\/\//i.test(url)) return "pass";
  const r = await openEdge(url).catch(() => null);
  return r?.code === 0 ? "handled" : "pass";
}
