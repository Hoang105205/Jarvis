# Build Jarvis on Windows

Use a Windows x64 machine with Rust stable, Cargo, Rustfmt and Clippy. For MSVC, use Developer PowerShell with C++ Build Tools and the Windows SDK including rc.exe. For GNU, put GCC and windres on PATH, for example from MSYS2 UCRT64. Setup packages also require Inno Setup 6.

## Local v3 review

From the repository root on the v3 checkout, run the following in PowerShell.

```powershell
.\tools\review.ps1 -PortableOnly
.\out\Jarvis-v3-review\Jarvis\Jarvis.exe
```

To build the separate review installer as well, run this command with the path to your Inno Setup compiler.

```powershell
.\tools\review.ps1 -Compiler "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

The review script checks formatting, lints, runs tests, builds release binaries and writes the packages and SHA256SUMS.txt under `out\Jarvis-v3-review`. The script never launches Jarvis. Quit any running review copy before rebuilding. Keep the portable marker in place to isolate your profile. Launching the raw target binary can use your installed profile.

Review Setup has a separate installation ID and directory. The two v3 packages share a single running instance. Quit one before trying the other. Windows clipboard, global shortcuts and focus are shared across apps on the desktop. Use a disposable Windows session for interactive testing.

## Verify changes

```powershell
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --release --locked
cargo build --release --locked
cargo test --release --locked --lib benchmark_lookup -- --ignored --nocapture
git diff --check
```

To run preview timings, set `$env:JARVIS_PREVIEW_TIMINGS = '1'` and run `cargo test --release --locked --bin jarvis -- --test-threads=1 --nocapture`. Snapshot tests use fixtures and write bitmaps under target. To check the CLI, pass a directory containing only sample files to `jarvis-cli.exe q --in DIR --json report`.

## Before a public release

1. Test in a clean Windows account. Check conflicting shortcuts, the tray, foreground restoration, Vietnamese input, selection and caret visibility against bright and dark windows. Include multiple monitors and display scales.
2. Test file transfers against Explorer and a local upload form. Verify cancellation, missing files, copy-only behavior and unchanged originals. Check clipboard pause, exclusions, history deletion and target changes during explicit paste.
3. Test clean installation, upgrade from v2, portable profile preservation, uninstall and rollback in the disposable environment.
4. Align Cargo metadata, Windows resources, the manifest, installer and package names. Review THIRD-PARTY.txt. Update README with the new release highlights, tag and exact versioned download links.
5. The separate `tools\release.ps1` script checks those links before building public artifacts in dist. Reserve it for an approved release. Verify hashes and test the actual packages before distributing them.
