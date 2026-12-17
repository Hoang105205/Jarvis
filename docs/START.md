# Start using Jarvis v3

## Run the review build

1. Choose **one** package. Extract the complete Review Portable ZIP to a writable folder and open Jarvis.exe, or run Review Setup and launch **Jarvis v3 Review** from Start. The installer works under your Windows account.
2. Keep `portable.flag` beside Jarvis.exe. Both review packages use a separate `data` folder beside the executable. Keep your usual installation in its original folder.
3. Right-click the tray icon to check the active shortcuts. If another Jarvis owns Alt + Space, try **Ctrl + Alt + Space**. If Alt + C is busy, try **Ctrl + Alt + C**. You can always open either window from the tray.
4. Open Lookup and type part of a filename. Allow time for the first scan. If results are missing, check excluded drives in Settings and restart after changing them.
5. Open Clipboard and press **Ctrl + ,** to review recording options. Windows mode reads text and supported images on demand. Hover over a thumbnail or press Alt + P for a larger preview. Use **Win + V** to check whether that history is enabled. Session and Encrypted modes start with future copies.

Press the active shortcut again to hide a window. Press the other shortcut to switch directly. Open Settings from the gear or tray. Jarvis uses Vietnamese on a Vietnamese Windows installation and English otherwise. You can change the language in Settings.

## Lookup

Pause over a file or a Clipboard entry to preview it beside the list. Move the pointer into the preview to inspect it, or move away to dismiss it. On narrow screens, press **Alt + P** to open Quick Look manually. Toggle **Preview on hover** in Settings → Appearance. Preview transitions follow the Windows animation preference.

| Action | Keys |
| --- | --- |
| Open Lookup | Alt + Space |
| Switch to Apps, Files, Actions or Clipboard | Ctrl + 1, 2, 3 or 4 |
| Move into the results | ↑ or ↓ |
| Preview the current item | Alt + P, or Space in the list |
| Change preview page | Page Up or Page Down |
| Toggle a file | Ctrl + click, or Ctrl + Space in the list |
| Select a range | Shift + click or Shift + ↑ / ↓ |
| Select loaded files | Ctrl + A in the list |
| Copy files | Ctrl + C with no search text selected |
| Copy paths, one per line | Ctrl + Shift + C |
| Show the file in Explorer | Ctrl + Enter |
| Add to the Shelf | Ctrl + S |
| Open or close the Shelf | Ctrl + Shift + S |
| Remove from the Shelf | Delete in the list |

When editing the query, Space inserts a space and Ctrl + A selects the text. Enter opens a single result or copies an active selection. Esc closes the preview, clears the selection, leaves the Shelf and hides the window in that order.

**To send a group**, select files and drag from a selected row into an app that accepts files. Dragging an unselected row takes that file alone. To copy the whole Shelf, open it and press Ctrl + C with no selection. A Shelf entry points to its original file. Moving or deleting a file can make that entry unavailable. Removing an entry leaves the original untouched.

## Clipboard

| Action | Keys |
| --- | --- |
| Open Clipboard | Alt + C |
| Cycle through All, Text, Images, Files and Pinned | Tab or Shift + Tab |
| Preview | Alt + P or pause over a row |
| Copy and close | Enter or click |
| Copy a numbered row | Ctrl + its visible number |
| Request paste into the previous input | Alt + Enter |
| Request plain text paste | Alt + Shift + Enter |
| Pin or unpin in Jarvis history | Ctrl + P |
| Remove a Jarvis history item | Alt + Delete in the list |

You can also drag a local file group from Clipboard to a receiving app. This gesture leaves your Lookup suggestions unchanged.

Start with a harmless multi-line note in Session mode. Search for a word from the final line and press Enter. Return to your document and use Ctrl + V. Try explicit paste only with an input you trust. If Jarvis cannot verify the destination or the clipboard changed, check the destination and clipboard before pasting manually. Avoid automatic paste into terminals.

Use Settings to pause capture, skip a copy, exclude applications or clear history. Read PRIVACY.md for data limits, deletion and encryption.

## Updates and rollback

For a newer review build, quit the review instance from its tray menu. Run the new Review Setup over the review installation, or back up the portable folder and replace its package files while keeping `data`. Use the same Windows account. Choose the normal Setup for public upgrades, which use a separate installation identity.

To return to v2, quit the review instance. Open your existing Jarvis if needed. Remove only the extracted review folder or uninstall **Jarvis v3 Review** in Windows Settings. The review profile can remain after uninstall. Delete its `data` directory only if you want to discard its settings and history.
