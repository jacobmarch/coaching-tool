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
