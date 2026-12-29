# Automatic Windows releases and in-app updates

Merging into `main` publishes a signed Windows release on its own. There are no tags to make by hand.
Each release gets the version `0.1.<CI run number>`, which always goes up, and it is built only after
the Ubuntu checks and the Windows package job both pass.

Installed apps check for a newer release when they open. If one is found, a small notice appears in
the bottom-right corner. Nothing installs until the coach presses **Install and restart**, so an
update never replaces the screen they are working on. Being offline is silent. The same check is also
under Settings → Updates.

## Install once, then get updates

1. Install the `.exe` from the newest release on GitHub (Releases page). It is a per-user install, so
   no administrator prompt is needed. Its data folder is `%APPDATA%\dev.coaching-tool.workspace`.
2. Open the app. Future versions arrive through the notice, so there is no need to download installers again.

Do this once for the install you have now. Builds from before this change cannot check for updates.

## One-time setup on the Windows PC (signing key)

The signing key proves that an update comes from the owner. It must not be in the installer, in the
repository, or in any chat. Run this once:

1. Install Node.js and the GitHub CLI (`gh`), then sign in with `gh auth login`.
2. Open PowerShell in the repository folder and run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\release\setup-updater-key.ps1
   ```

   The script creates the key in `%USERPROFILE%\.tauri\coaching-workspace.key`, writes the public key
   into `src-tauri/tauri.conf.json`, and stores the private key and its password as the GitHub secrets
   `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. It never prints either secret.
3. **Back up the key file and its password** in a password manager, right away. Without them, installed
   copies cannot be updated, and a new key means reinstalling by hand.
4. Commit and push the public-key change to the branch that merges into `main`:

   ```powershell
   git add src-tauri/tauri.conf.json
   git commit -m "Add updater public key"
   git push
   ```

Until the key is in place, merges to `main` still run the checks, and the release job reports
"Release skipped" with the reason. Nothing breaks.

## What the release job does

- Runs only on pushes to `main`, and only after `checks` and `windows-package` pass.
- Reads the signing secrets. If they are missing, or the public key is still the placeholder, it skips.
- Sets the version to `0.1.<run number>`, builds the NSIS `.exe`, and signs it.
- Writes `latest.json` and creates a GitHub Release tagged `v0.1.<run number>`, marked as latest.

## Keeping data safe

Updates replace only the program files. The database, backups and exports are in the data folder above.
Before a new build opens an older database, the app already copies the database aside, so a failed
migration can be undone. Downgrading to an older build after a migration is not supported.

## Installer types

Only the `.exe` (NSIS) installer is released, because the in-app updater installs that type. The `.msi`
installs for all users in Program Files, so it would be a separate copy. If you installed an `.msi`
before, uninstall it from Windows Settings → Apps, then install the `.exe`. Both use the same data folder.

## Limits

- The app does not know about every unsaved edit. Strategy drafts are kept locally, and board edits save
  about 750 ms after the last change. Save before pressing Install and restart.
- The `.exe` is not code-signed for Windows, so SmartScreen may warn on the first install. That warning is
  separate from update signing, and it is the next thing to fix if it gets in the way.
