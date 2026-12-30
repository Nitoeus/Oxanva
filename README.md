<div align="center">

<img src="assets/logo.svg" width="96" alt="Oxanva logo">

<h1>Oxanva</h1>

**Design interfaces for games, websites and mobile apps on Windows**

[Download](https://github.com/Nitoeus/Oxanva/releases/latest) · [Changelog](CHANGELOG.md) · [GPL-3.0](LICENSE)

**English** · [Türkçe](README.tr.md)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/design-en-light.png">
  <img src="docs/images/design-en-dark.png" alt="A mobile app being designed in Oxanva">
</picture>

</div>

Oxanva is a desktop design app written in Rust. Draw screens, turn repeating parts into components, link the screens to a prototype and export them. It works offline and without an account.

## Draw

- Rectangles, ellipses, polygons, stars, lines with arrows, and free paths with the pen
- Join, subtract, intersect and exclude shapes; masks and groups
- Several fills and strokes per item: colors, linear, radial and conic gradients, pictures
- Drop and inner shadows, layer and background blur, noise, blend modes
- Text with mixed styles, your installed fonts, and find and replace
- Smart guides, rulers, layout grids and safe areas for screens

## Build systems

- Components with hover, pressed, disabled and your own variants
- Stacks and grids that arrange their content, and rules for resizing
- Shared colors, text styles and effect styles that update everywhere

## Prototype

<img src="docs/images/prototype-en-dark.png" alt="Screens of a game menu linked to each other">

- Link items to screens by click, hover, key, gamepad button or after a delay
- Overlays, scrolling areas, fixed items and transitions
- Try it in a preview window, also with a game controller

## Work with AI

Optional, and with the AI you like. It adds artboards, shapes, texts, components and links to the open project, looks at the result, and every step can be undone.

- **AI programs, through MCP:** press **Connect a program** at the top of the window and choose Claude Code, Claude Desktop, ChatGPT and Codex, Google Antigravity, Gemini CLI, Cursor or VS Code. No API key is needed. For other programs, copy the MCP entry; it runs `oxanva mcp`.
- **Assistant inside the app:** Claude, Gemini, ChatGPT, OpenRouter, DeepSeek, Mistral, local models through Ollama, or any OpenAI-compatible service. **Add key** opens the file for your API key; environment variables work too, see [.env.example](.env.example). The service bills its use.

## Export

<img src="docs/images/export-en-dark.png" alt="Choosing artboards and formats for the export">

| Format | For |
| --- | --- |
| PNG | Pictures in several sizes |
| SVG, PDF | Vector graphics |
| HTML | Pages with their CSS, linked to each other; anchored layers follow the window |
| CSS | Websites |
| JSON | Loading layouts into a game engine |

SVG files can also be opened as editable shapes, which is the way to bring in designs from Figma, Illustrator or Inkscape. `.fig` and `.xd` files cannot be read directly.

## Download

Get the [latest release](https://github.com/Nitoeus/Oxanva/releases/latest) for Windows 10 or 11 (64-bit).

| File | |
| --- | --- |
| `Oxanva-*-Setup.exe` | Installer, needs no administrator rights and opens `.rxd` projects with a double click |
| `Oxanva-*-Portable.zip` | Portable, nothing to install |

The files are not signed, so Windows SmartScreen may warn you. To check a download, compare its sum with `SHA256SUMS.txt`:

```powershell
Get-FileHash .\Oxanva-*-Setup.exe
```

## Getting started

1. Choose a screen size or a ready-made UI kit.
2. Draw with the tools on the left and change the selected item on the right.
3. Switch to **Prototype** and drag the round handle of an item to another screen.
4. Press <kbd>F5</kbd> to try it and **Export** to save pictures or code.

<kbd>F1</kbd> lists all shortcuts. The language (English, Turkish) and the dark or light theme are in the top bar. Work is backed up while you design and offered again after a crash.

## Updates

Oxanva looks for a newer version on GitHub at start and once a day, and only tells you about it. Nothing is downloaded until you press **Update**; the installer is then checked against its SHA-256 sum before it runs. The portable version opens the download page instead.

## Security and privacy

- No account, no telemetry. Without AI, the only connection is the update check described above.
- The assistant sends your messages, the design and previews to the service you choose, and only when you write to it. With a local model they stay on this computer.
- Connected AI programs reach the open project only from this computer, with a secret that changes at every start. They pass what they read on to their own service. You can turn this off under **Help › AI and MCP**.
- Connecting a program adds one entry to its settings, after a copy of the file was made.
- API keys are read from the environment or from `%LOCALAPPDATA%\Oxanva\.env`, which is not encrypted, and are only sent to their own service.
- Settings, backups and the log stay in `%LOCALAPPDATA%\Oxanva`.

## Building

Needs [Rust](https://rustup.rs) with the Visual Studio C++ Build Tools and a Windows SDK.

```powershell
cargo run --release
cargo test
powershell -ExecutionPolicy Bypass -File scripts/package.ps1
```

The last command puts the packages into `releases/`. The installer needs [Inno Setup 6](https://jrsoftware.org/isinfo.php) and is skipped without it.

Pushing a tag such as `v1.0.0` builds, tests and publishes a release with GitHub Actions.

| Folder | |
| --- | --- |
| `src/model` | The document: artboards, items, components, links |
| `src/ops`, `src/editor` | Changes to it, selection and undo |
| `src/render`, `src/text` | Drawing on the CPU, fonts and text layout |
| `src/canvas`, `src/ui`, `src/preview` | The interface |
| `src/io`, `src/update` | Projects, import, export and updates |
| `src/ai` | Tools for AIs, the MCP server, connected programs and the assistant |

## License

[GNU GPL v3.0](LICENSE) — © 2026 Nitoeus.
