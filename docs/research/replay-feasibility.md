# Dated replay feasibility (T24)

Status: **blocked, no decision.** Recorded 2026-12-29 from this container.

## What was tried

Reachability of the public pages a replay feasibility decision depends on, checked from the build container:

| Host | Result |
|---|---|
| developer.riotgames.com | refused by the network proxy (HTTP 403, host not allowed) |
| www.riotgames.com | refused by the network proxy (HTTP 403) |
| www.valorant.com | refused by the network proxy (HTTP 403) |
| valorant.fandom.com | refused by the network proxy (HTTP 403) |
| www.youtube.com | refused by the network proxy (HTTP 403) |

No page was read, so no claim is made about replay availability, permissions, input data, coverage or terms.

## What the decision needs (unanswered)

1. Whether Riot publishes a supported way to read match replay or round-level data for personal coaching use, and under what terms.
2. Whether the data exposes player inputs, positions and timing at a resolution useful for coaching.
3. Coverage: which regions, ranks and modes return data, and how far back.
4. Whether access needs a developer key, and whether the key may be stored locally.
5. Whether any approach would send player data to a third party, which would need the trust review in brief section 2.

## Decision

Blocked. No release depends on T24. No adapter ticket is proposed until the questions above are answered from primary sources.

Next step: Jacob either allows these hosts for this container, or pastes the relevant Riot pages into the thread. Either way the record above gets dated and completed.

## Update 2027-01-02: sources read, decision still open

Read from public pages (not from Riot's developer API, which this container still cannot reach):

- Riot support, replays FAQ (support.riotgames.com, retrieved 2027-01-01): replays are stored locally on the PC and stay there until deleted manually from the `/demo/` folder. They cannot be shared to other clients or platforms. The page gives no full Windows path, so the exact folder needs confirming on Jacob's PC.
- Riot support, third-party applications (retrieved 2027-01-01): the stated concern is software that compromises game integrity, gives measurable in-match advantage, or uses Riot assets. Stat tracking and apps built on the official Riot API are described as acceptable. The page does not mention replay files. It is not a legal answer for reading `.vrf` files.
- Open-source `.vrf` parsers exist. `vrfkit` (Rust, Apache-2.0, https://github.com/LRAFam/vrfkit) is the candidate that fits this Rust/Tauri stack. Its README says it is not affiliated with Riot and builds on reverse-engineered formats. It lists builds 11.06 to 13.11 as tested. `vrfparse` (C++23, https://github.com/Ka1serM/vrfparse) and `ValorantReplayParser` (C#, MIT, https://github.com/michel-giehl/ValorantReplayParser) are alternatives.
- Coverage from `vrfkit`'s gameplay API: native round starts, character deaths as declarations, spike plants, defuses and explosions, and observed round-phase fields. It says these are not kill credit, account identity, round-winner results or damage attribution. Those need its Python tools or our own logic, and they are not verified here.

Still unanswered (blocks any adapter):

1. Whether Riot permits reading local replay files for personal coaching, and under what terms. Needs Jacob's review of Riot's current developer and game policies, or a written answer from Riot.
2. Whether a real `.vrf` from a recent patch decodes with the chosen parser. No sample file has been tested. The build numbers in the files must match a tested range.
3. Whether per-player positions, which map playback (ValoPlant-style) depends on, are present and resolvable with a known identity.
4. Whether bundling Apache-2.0 code needs a NOTICE entry in this repo (it would).

Status stays **blocked on 1 and 2**. Nothing here is built. Next step: Jacob confirms the approach and supplies one `.vrf` file from his PC, with its Valorant patch version if he knows it.

## Prototype result 2027-01-02: one sample replay, vrfkit v0.7.0

Run outside the repo on one 12 MB file supplied by Jacob (not committed, not copied into the repo). Build from vrfkit tag v0.7.0, `cargo build --release -p vrfkit --locked`.

- Header: replay version 5.3.2, branch `++Ares-Core+release-11.11`, which is inside vrfkit's tested 11.06 to 11.11 range. Map from the manifest: Ascent. Duration 383 s.
- `validate`: PASS, no skipped ReplayData bits and no diagnostic events. Type overlay decoded 160,111 of 185,827 rows offered (86.2% typed).
- Export tables: 10 players (subject UUID and character NetGUID). Movement: 442,255 rows across 20 character GUIDs, and all 10 manifest characters have rows. The other 10 are not yet explained.
- Events: 5 round starts, 33 character deaths (killer and victim character GUIDs), 3 spike plants, 4 ultimate uses, 1 team switch. No round-end or winner event appeared in the export, so round results would need another source.
- The `gameplay_events` example failed with `Consumer(PhaseIdentity)` on this file. The CLI export worked, so the phase helper is not usable as-is here.

Still open: the match date, round winners, whether the 10 unmatched character GUIDs are something we can ignore, and Riot's terms question. Nothing is shipped.
