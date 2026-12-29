# Releasing the Windows app and in-app updates

Each release is a tag like `v0.2.0`. Pushing the tag runs CI, builds a signed NSIS installer
(`coaching-workspace-0.2.0-x64-setup.exe`), and publishes a GitHub Release with the installer and
`latest.json`. Installed apps read `latest.json` from the newest release and offer the update in
Settings → Updates.

## One-time setup (Jacob, on Windows)

1. Open PowerShell in the repository folder and generate a signing key. Choose a password when asked.

   ```powershell
   npm ci
   npm run tauri signer generate -- -w "$env:USERPROFILE\.tauri\coaching-workspace.key"
   ```

2. Open `$env:USERPROFILE\.tauri\coaching-workspace.key.pub` and copy its single line.
   Paste it in `src-tauri/tauri.conf.json` in place of `REPLACE_WITH_UPDATER_PUBLIC_KEY`,
   then commit and merge that change. The public key is safe to publish.

3. Back up the private key file and its password in a password manager. If the private key is lost,
   installed apps cannot be updated again, and the one-time reinstall in step 6 is needed.
   The private key must never be committed.

4. In GitHub: repository Settings → Secrets and variables → Actions → New repository secret. Add:
   - `TAURI_SIGNING_PRIVATE_KEY`: the full contents of `coaching-workspace.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: the password from step 1

5. Tag and push the first release from a commit that contains this workflow, such as the tip of `claude/project-thread-ekut92` once PR #4 is merged into it: `git tag v0.2.0` then `git push origin v0.2.0`. `main` does not have this workflow yet, so a tag on `main` would not start a release.
   The release job fails with a clear message if a secret is missing.

6. Install the `.exe` from that release once, over the current app. Builds made before the public key
   was set cannot check for updates. After this, updates happen inside the app.

## Each later release

1. Merge the changes, then tag with a higher version, such as `v0.2.1`. The version in the tag
   replaces the one in the code during the build, so every release must use a higher number than the last.
2. Watch the Actions run. When it finishes, the release appears under Releases.
3. Open the app, go to Settings → Updates, and choose Check for updates.

## Installer types

Only the `.exe` (NSIS) installer is released, because the in-app updater installs that type. The `.exe`
installs per user, and running a newer `.exe` upgrades the existing install in place. The `.msi`
installs for all users in Program Files, so it is a separate copy and does not upgrade the `.exe`
install. If you have an `.msi` install now, uninstall it from Windows Settings → Apps before
installing the `.exe`. Both installs open the same data folder, so your strategies and other data carry over.
