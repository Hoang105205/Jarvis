# Privacy in Jarvis

Jarvis works under your Windows account. It has no sign-in, analytics service or automatic update download. The launcher can open websites, file shortcuts and other apps on your behalf. Those destinations have their own data policies. A web search sends your query to the selected provider when you open the result.

## Lookup

Jarvis indexes file and folder names on the fixed drives you include. The index lives in memory. A content search reads supported local documents when requested. Bookmark search is optional and reads the browser profiles that Jarvis supports. Previews and the File Shelf are temporary. The Shelf holds references to your files and clears when you quit.

Settings and local ranking data are stored in **plain text** in `settings.json`. Ranking records can include the normalized query, selected file or application path, title, score and time. Turning off suggestions hides the suggestions, while clearing learned choices removes the saved ranking records. Hide suggestions before sharing your screen if you prefer to keep filenames private.

## Clipboard

Choose how Jarvis handles future copies in Settings. Upgrading does not opt you into recording clipboard changes.

| Mode | What Jarvis reads | What it retains |
| --- | --- | --- |
| Windows (default) | Text and supported bitmap images from Windows clipboard history when you open Clipboard | No separate history on disk. Manage the system history with Win + V. |
| Session | New clipboard changes while Jarvis is running and recording is enabled | Up to 200 entries and a 64 MiB payload budget in memory. Pins last for the session. |
| Encrypted | New clipboard changes after you enable the mode | Local encrypted history. Defaults are 500 items, 30 days for unpinned items and a 200 MiB payload budget. |

Windows mode keeps decoded images in memory while browsing. It limits individual decoded bitmaps to 24 MiB and their combined payload to 96 MiB. Unsupported or oversized images may be skipped.

Session and Encrypted modes can store text, links, formatting accompanying text, supported bitmap images and lists of file paths. File contents are not copied into history. Records may include the copying application's executable name and time. Image data, formatted text and file paths can all contain private information. Jarvis does not import a Ditto database or automatically transfer Windows history into its own history.

Jarvis checks size and format before recording a copy. Large, unsupported, inaccessible or rapidly replaced clipboard items may be skipped. Text is limited to 1 MiB of Windows Unicode clipboard data, images to 24 MiB of uncompressed 24- or 32-bit RGB DIB data, and file lists to 512 paths within 1 MiB. The preview can show a shorter excerpt than the content copied. Budget limits refer to estimated record payloads, not total program memory or exact on-disk size. When limits apply, the oldest unpinned items are removed first. Pins do not expire. If pins fill the budget, Jarvis skips new items.

### Protecting sensitive information

- Pause capture before copying sensitive data or use the option to ignore the next clipboard change. A single app operation may cause multiple clipboard changes.
- Exclude applications by executable name. Jarvis checks the Windows clipboard owner, which can be a helper process. When exclusions are configured and the owner cannot be determined, recording skips the change.
- Jarvis honors recognized exclusion markers, including `CanIncludeInClipboardHistory` set to zero and `ExcludeClipboardContentFromMonitorProcessing`. Apps may omit these markers. **Jarvis cannot reliably identify every password, one-time code or secret.**
- Choosing an item puts it on the Windows clipboard. Enter only copies. Explicit paste requests check the previous window, process, focused control and clipboard identity. If those checks fail, use Ctrl + V yourself after checking the destination. Multiple editors inside a browser or application can share one Windows control. Windows-level checks cannot distinguish every field.
- Windows, Ditto and other clipboard tools may keep their own copies. Clearing Jarvis history does not clear the current Windows clipboard, Windows history, synced copies or other apps' databases.

## Storage and deletion

| Installation | Profile directory |
| --- | --- |
| Installed | `%LOCALAPPDATA%\HuyHoangLuu\Jarvis` |
| Portable | `data` next to Jarvis.exe when `portable.flag` is present |

Encrypted mode writes protected item records and a protected index under `clips-v1` in the profile. Windows Data Protection API (DPAPI) protects these files using the current Windows account. Plan to use the same account and computer. Copying a portable installation to another machine does not make encrypted history readable there. Encryption at rest does not protect against another program acting as you, an unlocked session, or someone viewing your screen. Jarvis decrypts records in memory for search.

Pausing or switching modes does not erase earlier encrypted history. Remove items in Encrypted mode before switching if you want them deleted. To remove the entire encrypted store, quit Jarvis and delete the profile's `clips-v1` directory. To remove settings and ranking too, remove the whole profile after quitting. Deleting files does not guarantee secure erasure of disk blocks or backups. If the encrypted index cannot be read, Jarvis preserves it rather than replacing it with an empty history.

## Reporting a problem

Use the [issue tracker](https://github.com/Hoang105205/Jarvis/issues). Reproduce the problem with sample data whenever possible. Redact filenames, clipboard content and personal details from screenshots. Never attach your profile directory.
