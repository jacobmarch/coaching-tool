# T04 YouTube spike: findings so far

Status: **partially done, playback not verified.** This spike covers the address parser and the packaging questions that can be answered from docs and code. Playback in the packaged Windows app still needs an authorized embeddable sample on a Windows machine. Development browser playback does not count as acceptance.

## Done here (tested)
- `src/features/film/youtubeUrl.ts` accepts only `https` addresses on exact hosts (`youtube.com`, `www.youtube.com`, `m.youtube.com`, `youtu.be`) and paths (`/watch?v=`, `/live/`, `/embed/`, short links). It rejects spoofed and look-alike hosts, userinfo, custom ports, unknown paths and malformed IDs.
- Offsets parse from `t=` or `start=` as seconds, `XmYs` or `XhYmZs`.
- The canonical watch address is rebuilt from the validated ID, so nothing from the pasted text reaches the player.
- 28 frontend tests cover the parser and the validation.

## Not done
- No YouTube IFrame Player API integration yet. The planned approach is one player, created only while the Film Room is visible, released on exit.
- No CSP change yet. `tauri.conf.json` has `frame-src` unset, so an embedded player would be blocked. The change needs `frame-src https://www.youtube.com https://www.youtube-nocookie.com` (or the exact host chosen after the check below). The lead applies it after the packaged check, as the brief says.
- Seek, timestamp capture, teardown and the offline or blocked-embed fallbacks have not been built or tested.

## Checks that need a Windows machine
1. Load an authorized embeddable sample in the installed build (not `tauri dev`). Log success or the exact blocker. Do not record the sample URL in the repository.
2. Confirm play, seek to a stored millisecond offset, and teardown on leaving the Film Room.
3. Confirm the fallback when the embed is blocked or offline: notes are kept and manual timestamps are offered.

## Open question for Jacob
Which sample video is authorized for this check? The app must not depend on a video the coach does not have rights to embed.

## Update: sample video and embed check
- The sample ID is `M7lc1UVf-VE`, taken from the example in Google's IFrame Player API reference. Google's docs say the owner can block embedding (errors 101 and 150).
- This container cannot reach youtube.com (proxy returns 403), so embeddability and playback were **not verified here**. The Film Room player (`src/features/film/FilmRoom.tsx`) and the CSP `frame-src` for youtube hosts are in place but unverified.
- Playback in the installed Windows app is still the acceptance check.
