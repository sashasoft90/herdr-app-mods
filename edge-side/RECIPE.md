# Edge beside

A real Microsoft Edge window beside the Herdr app on Windows: Ctrl-click a web link in any terminal, including an
ssh session into WSL, and the page opens in one dedicated Edge window laid over the right part of Herdr. Later links
become tabs in that same window; F4 brings it back to front.

![Edge beside](preview.png)

## What you see

- No block in the layout: the mod has no panel of its own (`place: none`).
- A normal Edge window (tabs, address bar, DevTools on F12) with its own profile, separate from the person's everyday
  Edge. On its first start it covers the right 45% of the Herdr window, full height; after that it stays where the
  person puts it.
- On F4 a 1×1 overlay opens and closes at once; nothing else shows in Herdr. If Edge cannot start, an error toast
  "Edge did not open" with the script's output.

## How it behaves

- **Ctrl-click** an `http://` or `https://` link in a terminal: the link handler runs `open.ps1 <url>`.
  - No dedicated Edge window yet: Edge starts with `--user-data-dir=%LOCALAPPDATA%\herdr-edge --new-window <url>`, the
    script waits up to 10 s for its window, then moves it over the right 45% of Herdr's window and focuses it.
  - Window already there: the URL is handed to it (Edge opens it as a new tab) and the window is restored and focused.
  - If the script fails, the handler returns `pass` and Herdr opens the link its own way.
- **F4** (`mod.open:edge-side`), or "Edge beside Herdr" in the command palette: the same script without a URL, which
  only brings the window to front, or starts it on a new tab.
- Agent status (working, blocked, done, idle) does not change anything; the window does not follow agents or spaces.
- localhost links from WSL work as they are when WSL runs with `networkingMode=Mirrored` (or the default localhost
  forwarding of NAT mode).

## Built from

- `mods/edge-side/mod.json`: `place: none`, `link_handlers: [{kind: "url", pattern: "(?i)^https?://"}]`, a `palette`
  entry running `mod.open {name: "edge-side"}`, and an `overlay` size of 1×1.
- `link.js`: `handleLink(click)` takes `click.link.url`, calls `openEdge(url)`, returns `handled` on exit code 0.
- `main.js`: a `View` that closes its own overlay (`closeOverlay(props().overlay)`) in `init`, skips work while
  `checking()`, runs `openEdge(null)` in `cx.spawn` and `notify`s on failure. `render` returns an empty `div()`.
- `common.js`: `exec("powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
  "-WindowStyle", "Hidden", "-File", <appHome>\mods\edge-side\open.ps1, url?], {timeout: 25000})`.
- `open.ps1`: finds `msedge.exe` under Program Files (x86) or Program Files; Win32 through `Add-Type`
  (`SetProcessDpiAwarenessContext(-4)` so rectangles are physical pixels on every display, `GetWindowRect`,
  `SetWindowPos`, `ShowWindow(9)`, `IsIconic`, `SetForegroundWindow`). The dedicated window is the main process
  (`Win32_Process` command line contains the profile folder and no `--type=`) and its `MainWindowHandle`; Herdr's is
  the `herdr-app` process's `MainWindowHandle`.
- `keys.json`: `"f4": "mod.open:edge-side"` in `global`.
- Runs programs: `powershell.exe` and `msedge.exe`. Reads nothing outside its folder; Edge itself reaches the network.

## Watch out

- Windows only, and only Edge (Chromium flags). For Chrome, change the `$edge` path; the rest is the same.
- It is a separate OS window, not a Herdr block: it does not move, hide or resize with Herdr. Herdr's `window()` gives
  no screen position, so a mod cannot glue a window to a block.
- Positioning needs the dedicated profile: with the everyday profile the URL goes to an Edge process the script cannot
  tell apart, and the window can't be found.
- Keep `open.ps1` ASCII: Windows PowerShell 5.1 reads a BOM-less file as the ANSI code page.
- `-ExecutionPolicy Bypass` applies to this one script run only.
- Herdr adds the mod to the personal layout's `link_handlers` the first time; edit that list to reorder or remove it.

## Done when

- `herdr-app check mods/edge-side` passes.
- F4 with no Edge window open starts one on a new tab, over the right part of the Herdr window.
- Ctrl-click on `https://example.com` in a terminal opens it as a tab in that window and focuses it.
- In an ssh session into WSL with a dev server on port 3000, Ctrl-click on `http://localhost:3000` shows the app.
- Closing the Edge window and pressing F4 starts it again at the same place over Herdr.
