// `mod.open:edge-side` (F4): bring the Edge window to front, or start it. The overlay closes itself at once.
import { View, div } from "gpui-kit";
import { props, closeOverlay, checking, notify } from "herdr";
import { openEdge } from "./common.js";

export default class EdgeSide extends View {
  init(_p, cx) {
    const overlay = props()?.overlay;
    if (overlay) closeOverlay(overlay);
    if (checking()) return;
    cx.spawn(async () => {
      const r = await openEdge(null).catch((e) => ({ code: 1, stderr: String(e) }));
      if (r.code !== 0) notify({ title: "Edge did not open", body: (r.stderr || r.stdout || "").slice(0, 300), level: "error", timeout: 6000 });
    });
  }

  render() {
    return div();
  }
}
