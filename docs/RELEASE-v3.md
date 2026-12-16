# Jarvis 3.0.0 · Local review

Jarvis now has two entry points. **Alt + Space** opens Lookup. **Alt + C** brings up a compact clipboard search near your input. The shortcuts can change if another app has already claimed them.

## What to try

- Check the first page of a PDF with Quick Look. Use Page Down to inspect the next page. Image, text and code previews are available too. Video previews show a thumbnail when Windows can provide one.
- Select files across several searches with the File Shelf. Drag the selection, copy the files, or copy their paths as text.
- Reopen a frequently used file from suggestions. Hide suggestions independently of recording new choices.
- Find a line of copied text, pin a note or recover an image in Session or Encrypted mode. Enter copies the item. Explicit paste has its own shortcut.
- Switch language, shortcuts, theme and history preferences from the shared Settings window.

## Upgrade notes

The review packages use separate storage. Public upgrade logic supports existing preferences and learned choices. Clipboard recording requires opt-in. Windows history remains the default. Encrypted history belongs to the current Windows account and computer.

GDI remains the default renderer. Direct2D is experimental for Clipboard. Interactive compatibility testing is pending. See [Start](START.md), [Privacy](PRIVACY.md) and [Build](BUILD.md).
