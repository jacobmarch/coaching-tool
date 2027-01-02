// Saves a confirmed replay draft through the existing match commands, one round at a time.
import { matchApi, newOpId } from "../../services/matchApi";
import type { ImportDraft } from "./model";

export interface SaveResult {
  sessionId: string;
  mapId: string;
  roundsRecorded: number;
}

export async function saveReplayImport(draft: ImportDraft): Promise<SaveResult> {
  const sessionId = await matchApi.createSession(draft.session);
  const mapId = await matchApi.addMap(sessionId, draft.mapName);
  let roundsRecorded = 0;
  for (const round of draft.rounds) {
    // A retry of this loop reuses nothing: each round gets its own operation ID.
    await matchApi.recordRound(mapId, newOpId(), round.roundNo, round.outcome);
    roundsRecorded += 1;
  }
  return { sessionId, mapId, roundsRecorded };
}
