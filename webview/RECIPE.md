# Browser pane (webview)

A real browser as a Herdr pane on Windows: Microsoft Edge WebView2 (the system Chromium engine) shown exactly over a
pane of the Herdr app. Split it right or down, drag it to another place, swap or zoom it — like a terminal pane.
Ctrl-click a web link in any terminal (also an ssh session into WSL) and it opens there.

![Browser pane](preview.png)

## What you see

- A pane with a toolbar Herdr draws, 36 px high: back, forward, reload, a round address field ("Address,
  localhost:5173 or search") and a `</>` DevTools button. Below it, the web page fills the rest of the pane.
- The address field follows the page: it shows the current URL unless the person is typing in it.
- Typing in the address field and pressing Enter: `localhost…` or `127.0.0.1…` gets `http://`, anything with a dot
  gets `https://`, anything else becomes a Bing search.
- Links that want a new window (`target=_blank`, `window.open`) open in the same pane.
- The page hides when its tab is not shown, when another pane of the tab is zoomed, or when Herdr is minimized.

## How it behaves

- **F4**, the "Browser (WebView2): split right" palette entry, or a Browser button in the tab bar: `pane.split` right
  with `mod: "webview"`.
- **Ctrl-click** an `http(s)://` link in a terminal: if the clicked terminal's tab already has a Browser pane, the
  page opens in it; otherwise a Browser pane splits to the right of that terminal with the page. On other platforms
  the handler returns `pass`.
- localhost links from WSL work when WSL runs with `networkingMode=Mirrored` (or NAT mode's localhost forwarding).
- Logins stay: one persistent profile in `%LOCALAPPDATA%\herdr-webview`, shared by all Browser panes and separate from
  the everyday Edge profile. Single sign-on with the Windows account is on (`AllowSingleSignOnUsingOSPrimaryAccount`),
  so Microsoft and Entra ID sites sign in by themselves. Deleting the folder signs out of everything.

## How it is built

A mod cannot embed a web view, so the page lives in a window of a small native helper, `herdr-webview.exe` (Rust: wry
0.58 + tao 0.38), placed over the pane:

- **The pane** (`main.js`) reports where its page area is: the size from `on_size_change`, the place from
  `on_window_mouse_move` (its event carries the element's bounds in window px). Every 250 ms it writes
  `view-<id>.json` = `{id, pane, visible, x, y, width, height, url}` into `~/.config/herdr-app/data/webview/`. After a
  resize it says `visible: false` until a mouse move confirms the new place. On close it writes `{id, closed: true}`.
- **Toolbar buttons** write `cmd-<id>.json` = `{seq, action: go|back|forward|reload|devtools, url?}`.
- **The link handler** (`link.js`) writes `open.json` = `{seq, url, pane}` or splits a new pane with `props.url`.
- **The helper**, started with `herdr-webview.exe start <state dir>` (detached, one per user through a named mutex),
  checks the folder every 30 ms. It makes one undecorated window per view, owned by Herdr's main window (so it stays
  above Herdr and minimizes with it), and moves it with `SetWindowPos` to Herdr's client origin + bounds × DPI / 96. It
  writes `info-<id>.json` = `{url, title}` back for the address field and exits 5 s after Herdr's window is gone.
  `config.json` = `{"mode": "child"}` tries a child window instead of an owned one (experimental).

## Files

- `mods/webview/mod.json` — `place: none`, the URL link handler, the palette entry.
- `mods/webview/main.js` — the pane; `link.js` — Ctrl-click; `common.js` — state folder, starting the helper.
- `mods/webview/bin/herdr-webview.exe` — the helper, from the release or `task webview:build`.
- `helper/` — the helper's Rust source.
