// A Browser pane: Herdr draws its toolbar (back, forward, reload, address, DevTools); the herdr-webview helper keeps a
// system webview (WebView2) exactly over the area below it. Split, move, swap and zoom it like a terminal.
// The area's place comes from window mouse moves (they carry the element's bounds), its size from on_size_change;
// it shows when its tab is shown and no other pane of the tab is zoomed.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, InputState, Input } from "gpui-base";
import { theme, props, panes, focused, checking, notify, window as win } from "herdr";
import { writeState, readState, startHelper } from "./common.js";

const claimed = (globalThis.webviewClaimed ??= new Set());

export default class Browser extends View {
  init(p, cx) {
    const given = p ?? props() ?? {};
    this.id = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 7)}`;
    this.url = given.url ?? "";
    this.pane = given.pane ?? null;
    this.bounds = null;
    this.size = null;
    this.last = "";
    this.seq = 0;
    this.info = { url: this.url, title: "" };
    this.input = InputState.new({ value: this.url, placeholder: "Address, localhost:5173 or search" });
    this.inputFocused = false;
    this.input.on("submit", () => this.command("go", this.input.value()));
    this.input.on("focus", (_e, cx) => { this.inputFocused = true; cx.notify(); });
    this.input.on("blur", (_e, cx) => { this.inputFocused = false; this.input.set_value(this.info.url ?? ""); cx.notify(); });
    if (checking()) return;
    this.claim();
    cx.spawn(async () => {
      const r = await startHelper().catch((e) => ({ code: 1, stderr: String(e) }));
      if (r.code !== 0) notify({ title: "Browser helper did not start", body: (r.stderr || r.stdout || "put herdr-webview.exe from github.com/sashasoft90/herdr-app-mods/releases into mods/webview/bin").slice(0, 300), level: "error", timeout: 8000 });
    });
    cx.timer.every(250, () => { this.claim(); this.publish(); });
    cx.timer.every(700, (cx) => this.readInfo(cx));
  }

  /** Which pane this copy is: props().pane when Herdr gives it, else the focused or newest Browser pane no copy holds. */
  claim() {
    if (this.pane && panes().some((p) => p.pane === this.pane)) return;
    if (this.pane) claimed.delete(this.pane);
    const free = panes().filter((p) => p.mod === "webview" && !claimed.has(p.pane));
    const mine = free.find((p) => p.focused) ?? free[free.length - 1];
    if (mine) { this.pane = mine.pane; claimed.add(mine.pane); }
  }

  shown() {
    const all = panes(), me = all.find((p) => p.pane === this.pane);
    if (!me || me.tab !== focused()?.tab || win()?.visible === false) return false;
    return me.zoomed || !all.some((p) => p.tab === me.tab && p.zoomed);
  }

  publish(force = false) {
    if (checking()) return;
    const b = this.bounds, s = this.size;
    // A size change moves the area too: until the next mouse move says where, keep the webview hidden.
    const fresh = Boolean(b && s && Math.abs(b.width - s.width) < 1 && Math.abs(b.height - s.height) < 1);
    const state = {
      id: this.id, pane: this.pane, visible: this.shown() && fresh,
      x: Math.round(b?.x ?? 0), y: Math.round(b?.y ?? 0), width: Math.round(s?.width ?? 0), height: Math.round(s?.height ?? 0),
      url: this.url || "about:blank",
    };
    const text = JSON.stringify(state);
    if (!force && text === this.last) return;
    this.last = text;
    writeState(`view-${this.id}`, state).catch(() => {});
  }

  command(action, url) {
    this.seq++;
    writeState(`cmd-${this.id}`, { seq: `${Date.now()}-${this.seq}`, action, url: url ?? null }).catch(() => {});
  }

  readInfo(cx) {
    cx.spawn(async (cx) => {
      const info = await readState(`info-${this.id}`);
      if (!info || (info.url === this.info.url && info.title === this.info.title)) return;
      this.info = info;
      if (!this.inputFocused) this.input.set_value(info.url ?? "");
      cx.notify();
    });
  }

  async close() {
    claimed.delete(this.pane);
    await writeState(`view-${this.id}`, { id: this.id, closed: true }).catch(() => {});
  }

  render() {
    const t = theme();
    const icon = (id, glyph, title, action) => h_flex().id(id).w(26).h(26).flex_none().items_center().justify_center().rounded(6)
      .text_size(14).text_color(t.muted).hover((s) => s.bg(t.hover).text_color(t.foreground))
      .on_click(() => action()).child(glyph);
    const bar = h_flex().h(36).flex_none().px(6).gap(2).items_center().bg(t.chrome).border_b(1).border_color(t.border)
      .child(icon("back", "←", "Back", () => this.command("back")))
      .child(icon("forward", "→", "Forward", () => this.command("forward")))
      .child(icon("reload", "↻", "Reload", () => this.command("reload")))
      .child(Input.new(this.input).flex_1().h(26).px(10).mx(4).rounded(13).border(1)
        .border_color(this.inputFocused ? t.accent : t.border).bg(t.background).text_size(12.5).text_color(t.foreground))
      .child(icon("devtools", "</>", "DevTools", () => this.command("devtools")));
    const area = v_flex().id("area").flex_1().min_h(0).bg(t.background).items_center().justify_center().gap(6)
      .on_size_change((size, cx) => { this.size = size; this.publish(); cx.notify(); })
      .on_window_mouse_move((e) => {
        const b = e.bounds;
        if (!b) return;
        const o = this.bounds;
        if (o && b.x === o.x && b.y === o.y && b.width === o.width && b.height === o.height) return;
        this.bounds = { x: b.x, y: b.y, width: b.width, height: b.height };
        this.publish();
      })
      .child(div().text_size(13).text_color(t.muted).child(this.info.title || "Browser"))
      .child(div().text_size(11.5).text_color(t.dim).child("The page shows here. Move the mouse over Herdr if it does not."));
    return v_flex().id("root").size_full().bg(t.background).child(bar).child(area);
  }
}
