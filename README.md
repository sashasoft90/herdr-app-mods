# herdr-app-mods

Mods for the [Herdr app](https://herdr.dev) (the desktop app, `herdr-app`), one folder each. Every folder holds the
mod (`mods/<name>/`), the keys it expects (`keys.json`), a `RECIPE.md` (the brief to build it from scratch) and a
`preview.png`.

| Mod | What it does | Platform |
|---|---|---|
| [webview](webview/) | A real browser (WebView2) as a Herdr pane: split, move, zoom it like a terminal; Ctrl-click a link in any terminal (also ssh into WSL) opens it there; logins stay | Windows |
| [edge-side](edge-side/) | Ctrl-click a link in any terminal (also an ssh session into WSL) and it opens in a dedicated Microsoft Edge window beside Herdr; F4 brings it back | Windows |

## Install

### webview

1. Copy `webview/mods/webview/` into `~/.config/herdr-app/mods/`.
2. Download `herdr-webview.exe` from the [latest release](https://github.com/sashasoft90/herdr-app-mods/releases)
   into `~/.config/herdr-app/mods/webview/bin/` (or build it: `task webview:build`, needs Rust).
3. Merge `webview/keys.json` into `~/.config/herdr-app/keys.json` (F4 splits a Browser pane right) and run
   `herdr-app check`.

Needs the WebView2 runtime, which Windows 10/11 ship.

### Other mods

Ask your agent: "add the mod https://github.com/sashasoft90/herdr-app-mods/tree/main/edge-side". It follows the steps
in `~/.config/herdr-app/AGENTS.md`: copy `mods/<name>/` into `~/.config/herdr-app/mods/`, merge `keys.json` into yours,
then `herdr-app check`.

By hand (PowerShell):

```powershell
Copy-Item -Recurse edge-side\mods\edge-side $HOME\.config\herdr-app\mods\
herdr-app check $HOME\.config\herdr-app\mods\edge-side
```

and add `"f4": "mod.open:edge-side"` to the `global` section of `~/.config/herdr-app/keys.json`.

## Develop

Link the mod folder instead of copying it, so Herdr reloads on every save:

```powershell
New-Item -ItemType Junction -Path $HOME\.config\herdr-app\mods\edge-side -Target J:\REPO\GIT_HUB\herdr-app-mods\edge-side\mods\edge-side
```

Herdr writes `jsconfig.json` and `gpui-kit.d.ts` into each mod folder; they are ignored here.

## License

MIT
