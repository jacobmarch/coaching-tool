import { useEffect, useState, type FormEvent } from "react";
import { isWireError } from "../../services/strategyApi";
import { rosterApi, todayIso, type Player, type PlayerImpact, type Role, type RosterEntry, type Season, type Team } from "../../services/rosterApi";
import { Button } from "../../ui/Button";
import styles from "./RosterScreen.module.css";
import { PageHeader } from "../../ui/blocks";
import { EmptyState, RecordLink } from "../../ui/blocks";
import { Select, DateField } from "../../ui/controls";
import { Dialog } from "../../ui/dialog";
import { ConfirmDelete, type PendingDelete } from "../../ui/ConfirmDelete";
import { formatDate } from "../../ui/format";

const ROLES: Role[] = ["starter", "substitute", "benched"];
/** Says what still uses the player, so the coach knows what to open and remove first. */
function playerBlockedText(name: string, impact: PlayerImpact): string {
  const parts: [number, string][] = [
    [impact.observations, "observation"],
    [impact.assessments, "player assessment"],
    [impact.objectives, "development objective"],
    [impact.compositions, "composition slot"],
    [impact.practice, "practice entry"],
    [impact.scoreboardRows, "scoreboard row"],
  ];
  const used = parts.filter(([n]) => n > 0).map(([n, what]) => `${n} ${what}${n === 1 ? "" : "s"}`);
  return `${name} is used by ${used.join(", ")}. Open those screens and remove or change them, then delete ${name} here. Keeping the player protects that data.`;
}

const message = (e: unknown, fallback: string) => (isWireError(e) ? e.message : fallback);

export function RosterScreen({ onOpenProfile }: { onOpenProfile?: ((playerId: string) => void) | undefined } = {}) {
  const [teams, setTeams] = useState<Team[]>([]);
  const [teamId, setTeamId] = useState<string | null>(null);
  const [seasons, setSeasons] = useState<Season[]>([]);
  const [seasonId, setSeasonId] = useState<string | null>(null);
  const [roster, setRoster] = useState<RosterEntry[]>([]);
  const [players, setPlayers] = useState<Player[]>([]);
  const [historyPlayer, setHistoryPlayer] = useState<string | null>(null);
  const [history, setHistory] = useState<RosterEntry[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [newTeam, setNewTeam] = useState("");
  const [newSeason, setNewSeason] = useState({ name: "", startsOn: todayIso() });
  const [newPlayer, setNewPlayer] = useState("");
  const [addPlayerId, setAddPlayerId] = useState("");
  const [addRole, setAddRole] = useState<Role>("starter");
  const [addStart, setAddStart] = useState(todayIso());

  const guard = async (fn: () => Promise<void>, fallback: string) => {
    setError(null);
    try {
      await fn();
    } catch (e: unknown) {
      setError(message(e, fallback));
    }
  };

  const loadTeams = () => guard(async () => {
    const t = await rosterApi.listTeams();
    setTeams(t);
    setTeamId((cur) => cur ?? t[0]?.id ?? null);
  }, "Could not load teams.");

  const loadPlayers = () => guard(async () => setPlayers(await rosterApi.listPlayers()), "Could not load players.");

  useEffect(() => {
    void loadTeams();
    void loadPlayers();
  }, []);

  useEffect(() => {
    setSeasonId(null);
    setSeasons([]);
    if (!teamId) return;
    void guard(async () => {
      const list = await rosterApi.listSeasons(teamId);
      setSeasons(list);
      setSeasonId(list[0]?.id ?? null);
    }, "Could not load seasons.");
  }, [teamId]);

  const refreshRoster = () => {
    if (!seasonId) {
      setRoster([]);
      return;
    }
    void guard(async () => setRoster(await rosterApi.seasonRoster(seasonId)), "Could not load the roster.");
  };
  useEffect(refreshRoster, [seasonId]);

  useEffect(() => {
    if (!historyPlayer) {
      setHistory([]);
      return;
    }
    void guard(async () => setHistory(await rosterApi.playerHistory(historyPlayer)), "Could not load history.");
  }, [historyPlayer]);

  const onAddTeam = (e: FormEvent) => {
    e.preventDefault();
    void guard(async () => {
      const id = await rosterApi.createTeam(newTeam);
      setNewTeam("");
      const t = await rosterApi.listTeams();
      setTeams(t);
      setTeamId(id);
    }, "Could not create the team.");
  };

  const onAddSeason = (e: FormEvent) => {
    e.preventDefault();
    if (!teamId) return;
    void guard(async () => {
      const s = await rosterApi.createSeason(teamId, newSeason.name, newSeason.startsOn);
      setNewSeason({ name: "", startsOn: todayIso() });
      setSeasons(await rosterApi.listSeasons(teamId));
      setSeasonId(s.id);
    }, "Could not create the season.");
  };

  const onAddPlayer = (e: FormEvent) => {
    e.preventDefault();
    if (!seasonId) return;
    void guard(async () => {
      let playerId = addPlayerId;
      if (!playerId) {
        const p = await rosterApi.createPlayer(newPlayer);
        playerId = p.id;
        setNewPlayer("");
        await loadPlayers();
      }
      await rosterApi.addMembership(seasonId, playerId, addRole, addStart);
      setAddPlayerId("");
      refreshRoster();
    }, "Could not add the player to the season.");
  };

  const onRemove = (entry: RosterEntry) =>
    guard(async () => {
      await rosterApi.endMembership(entry.membership.id, todayIso());
      refreshRoster();
    }, "Could not end this place. Check the start date.");

  const [dialog, setDialog] = useState<null | "team" | "season" | "player">(null);
  const [pending, setPending] = useState<PendingDelete | null>(null);
  const [editPlace, setEditPlace] = useState<RosterEntry | null>(null);
  const [placeDraft, setPlaceDraft] = useState({ role: "starter" as Role, startOn: todayIso(), endOn: "" });
  const [editSeason, setEditSeason] = useState(false);
  const [seasonDraft, setSeasonDraft] = useState({ name: "", startsOn: todayIso() });
  const [editTeam, setEditTeam] = useState(false);
  const [teamDraft, setTeamDraft] = useState("");

  const openEditPlace = (entry: RosterEntry) => {
    setEditPlace(entry);
    setPlaceDraft({ role: entry.membership.role, startOn: entry.membership.startOn, endOn: entry.membership.endOn ?? "" });
  };

  const onSavePlace = (e: FormEvent) => {
    e.preventDefault();
    if (!editPlace) return;
    const target = editPlace;
    setEditPlace(null);
    void guard(async () => {
      await rosterApi.updateMembership(target.membership.id, placeDraft.role, placeDraft.startOn, placeDraft.endOn || null);
      refreshRoster();
    }, "Could not save this place. Check the dates.");
  };

  const askDeletePlace = (entry: RosterEntry) =>
    setPending({
      title: "Delete this roster place?",
      lines: [
        `${entry.playerName} is removed from this season's roster, from ${formatDate(entry.membership.startOn)}.`,
        "The player stays in your library. To keep the place in history, use End place today instead.",
        "This cannot be undone.",
      ],
      blocked: null,
      confirmLabel: "Delete place",
      run: async () => {
        await rosterApi.deleteMembership(entry.membership.id);
        refreshRoster();
      },
    });

  const askDeletePlayer = (player: Player) =>
    guard(async () => {
      const impact = await rosterApi.playerImpact(player.id);
      setPending({
        title: `Delete ${player.displayName}?`,
        lines: [
          `${impact.places} roster ${impact.places === 1 ? "place" : "places"} will be removed from their history.`,
          `${impact.aliases} saved scoreboard ${impact.aliases === 1 ? "name" : "names"} will be removed.`,
          "This cannot be undone.",
        ],
        blocked: impact.linkedRecords > 0 ? playerBlockedText(player.displayName, impact) : null,
        confirmLabel: "Delete player",
        run: async () => {
          await rosterApi.deletePlayer(player.id);
          setHistoryPlayer((cur) => (cur === player.id ? null : cur));
          await loadPlayers();
          refreshRoster();
        },
      });
    }, "Could not check this player.");

  const onSaveSeason = (e: FormEvent) => {
    e.preventDefault();
    if (!seasonId || !teamId) return;
    const team = teamId;
    setEditSeason(false);
    void guard(async () => {
      await rosterApi.updateSeason(seasonId, seasonDraft.name, seasonDraft.startsOn);
      setSeasons(await rosterApi.listSeasons(team));
    }, "Could not save the season.");
  };

  const askDeleteSeason = (season: Season) =>
    guard(async () => {
      const impact = await rosterApi.seasonImpact(season.id);
      setPending({
        title: `Delete ${season.name}?`,
        lines: [
          `${impact.places} roster ${impact.places === 1 ? "place" : "places"} in this season will be removed.`,
          "Players stay in your library and in any other season.",
          "This cannot be undone.",
        ],
        blocked: null,
        confirmLabel: "Delete season",
        run: async () => {
          await rosterApi.deleteSeason(season.id);
          if (teamId) {
            const left = await rosterApi.listSeasons(teamId);
            setSeasons(left);
            setSeasonId(left[0]?.id ?? null);
          }
        },
      });
    }, "Could not check this season.");

  const onSaveTeam = (e: FormEvent) => {
    e.preventDefault();
    if (!teamId) return;
    const id = teamId;
    setEditTeam(false);
    void guard(async () => {
      await rosterApi.renameTeam(id, teamDraft);
      setTeams(await rosterApi.listTeams());
    }, "Could not rename the team.");
  };

  const askDeleteTeam = (team: Team) =>
    guard(async () => {
      const impact = await rosterApi.teamImpact(team.id);
      setPending({
        title: `Delete ${team.name}?`,
        lines: [
          `${impact.seasons} ${impact.seasons === 1 ? "season" : "seasons"} and ${impact.places} roster ${impact.places === 1 ? "place" : "places"} will be removed.`,
          "Players stay in your library.",
          "This cannot be undone.",
        ],
        blocked: impact.sessions + impact.practicePlans > 0
          ? `${team.name} has ${impact.sessions} match ${impact.sessions === 1 ? "session" : "sessions"} and ${impact.practicePlans} practice ${impact.practicePlans === 1 ? "plan" : "plans"}. Keeping the team protects them.`
          : null,
        confirmLabel: "Delete team",
        run: async () => {
          await rosterApi.deleteTeam(team.id);
          const left = await rosterApi.listTeams();
          setTeams(left);
          setTeamId(left[0]?.id ?? null);
        },
      });
    }, "Could not check this team.");

  const selectedSeason = seasons.find((s) => s.id === seasonId) ?? null;
  const selectedTeam = teams.find((t) => t.id === teamId) ?? null;

  const [renaming, setRenaming] = useState<Player | null>(null);
  const [renameDraft, setRenameDraft] = useState("");

  const onRename = (player: Player, name: string) =>
    guard(async () => {
      await rosterApi.renamePlayer(player.id, name);
      await loadPlayers();
      refreshRoster();
    }, "Could not rename the player.");

  const onPlayerNameKey = (player: Player, name: string) => {
    if (name.trim() && name.trim() !== player.displayName) void onRename(player, name);
  };

  const onOpenHistory = (playerId: string) => setHistoryPlayer(playerId);

  const rosterIds = new Set(roster.map((r) => r.membership.playerId));
  const available = players.filter((p) => !rosterIds.has(p.id));

  return (
    <section aria-label="Roster and seasons" className={styles.screen}>
      <PageHeader title="Roster and seasons" subtitle="Teams, their seasons, and who is on each roster." />
      {error && <p role="alert" className={styles.error}>{error}</p>}

      {teams.length === 0 && (
        <EmptyState
          title="Start with a team"
          text="A team has seasons, and each season has its own roster of players. Add your team first."
          action={<Button variant="primary" onClick={() => setDialog("team")}>New team</Button>}
        />
      )}

      <div className={styles.row}>
        <div className={styles.panel}>
          <h2>Team</h2>
          <label className={styles.field}>
            <span>Current team</span>
            <Select value={teamId ?? ""} onChange={(e) => setTeamId(e.target.value || null)}>
              {teams.length === 0 && <option value="">No teams yet</option>}
              {teams.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}
            </Select>
          </label>
          <Button onClick={() => setDialog("team")}>New team</Button>
          <Button disabled={!selectedTeam} onClick={() => { setTeamDraft(selectedTeam?.name ?? ""); setEditTeam(true); }}>Rename team</Button>
          <Button variant="danger" disabled={!selectedTeam} onClick={() => { if (selectedTeam) void askDeleteTeam(selectedTeam); }}>Delete team</Button>
          <Dialog open={dialog === "team"} title="New team" onClose={() => setDialog(null)}>
            <form onSubmit={(e) => { setDialog(null); onAddTeam(e); }} className={styles.dialogForm}>
              <label className={styles.field}>
                <span>Team name</span>
                <input value={newTeam} onChange={(e) => setNewTeam(e.target.value)} />
              </label>
              <Button type="submit" variant="primary" disabled={!newTeam.trim()}>Add team</Button>
            </form>
          </Dialog>
        </div>

        <div className={styles.panel}>
          <h2>Season</h2>
          <label className={styles.field}>
            <span>Current season</span>
            <Select value={seasonId ?? ""} onChange={(e) => setSeasonId(e.target.value || null)} disabled={!teamId}>
              {seasons.length === 0 && <option value="">No seasons yet</option>}
              {seasons.map((s) => <option key={s.id} value={s.id}>{s.name} (from {formatDate(s.startsOn)})</option>)}
            </Select>
          </label>
          <Button onClick={() => setDialog("season")} disabled={!teamId}>New season</Button>
          <Button disabled={!selectedSeason} onClick={() => { setSeasonDraft({ name: selectedSeason?.name ?? "", startsOn: selectedSeason?.startsOn ?? todayIso() }); setEditSeason(true); }}>Edit season</Button>
          <Button variant="danger" disabled={!selectedSeason} onClick={() => { if (selectedSeason) void askDeleteSeason(selectedSeason); }}>Delete season</Button>
          <Dialog open={dialog === "season"} title="New season" onClose={() => setDialog(null)}>
            <form onSubmit={(e) => { setDialog(null); onAddSeason(e); }} className={styles.dialogForm}>
              <label className={styles.field}>
                <span>Season name</span>
                <input value={newSeason.name} onChange={(e) => setNewSeason({ ...newSeason, name: e.target.value })} />
              </label>
              <label className={styles.field}>
                <span>Start date</span>
                <DateField aria-label="Season start date" value={newSeason.startsOn} onChange={(e) => setNewSeason({ ...newSeason, startsOn: e.target.value })} />
              </label>
              <Button type="submit" variant="primary" disabled={!teamId || !newSeason.name.trim()}>Add season</Button>
            </form>
          </Dialog>
        </div>
      </div>

      <div className={styles.panel}>
        <h2>Roster for this season</h2>
        {!seasonId && <p className={styles.muted}>Create a season to add players.</p>}
        {seasonId && roster.length === 0 && <p className={styles.muted}>No players on this roster yet.</p>}
        {roster.length > 0 && (
          <table className={styles.table}>
            <thead><tr><th scope="col">Player</th><th scope="col">Role</th><th scope="col">From</th><th scope="col"><span className={styles.sr}>Actions</span></th></tr></thead>
            <tbody>
              {roster.map((r) => (
                <tr key={r.membership.id}>
                  <td>
                    <button type="button" className={styles.link} onClick={() => onOpenHistory(r.membership.playerId)}>{r.playerName}</button>
                  </td>
                  <td>{r.membership.role}</td>
                  <td>{formatDate(r.membership.startOn)}</td>
                  <td>
                    <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
                      <RecordLink label="Profile" onOpen={onOpenProfile ? () => onOpenProfile(r.membership.playerId) : undefined} />
                      <Button onClick={() => void onRemove(r)}>End place today</Button>
                      <Button onClick={() => openEditPlace(r)}>Edit</Button>
                      <Button variant="danger" onClick={() => askDeletePlace(r)}>Delete place</Button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {seasonId && <Button onClick={() => setDialog("player")}>Add player to this season</Button>}
        <Dialog open={dialog === "player" && !!seasonId} title="Add a player to this season" onClose={() => setDialog(null)}>
          <form onSubmit={(e) => { setDialog(null); onAddPlayer(e); }} className={styles.dialogForm}>
            <label className={styles.field}>
              <span>Existing player</span>
              <Select value={addPlayerId} onChange={(e) => setAddPlayerId(e.target.value)}>
                <option value="">New player…</option>
                {available.map((p) => <option key={p.id} value={p.id}>{p.displayName}</option>)}
              </Select>
            </label>
            {!addPlayerId && (
              <label className={styles.field}>
                <span>New player name</span>
                <input value={newPlayer} onChange={(e) => setNewPlayer(e.target.value)} />
              </label>
            )}
            <label className={styles.field}>
              <span>Role</span>
              <Select value={addRole} onChange={(e) => setAddRole(e.target.value as Role)}>
                {ROLES.map((r) => <option key={r} value={r}>{r}</option>)}
              </Select>
            </label>
            <label className={styles.field}>
              <span>Start date</span>
              <DateField value={addStart} onChange={(e) => setAddStart(e.target.value)} />
            </label>
            <Button type="submit" variant="primary" disabled={!addPlayerId && !newPlayer.trim()}>Add to roster</Button>
          </form>
        </Dialog>
      </div>

      <div className={styles.panel}>
        <h2>Players and history</h2>
        {players.length === 0 && <p className={styles.muted}>No players yet. Add one to a roster to start.</p>}
        <ul className={styles.plain}>
          {players.map((p) => (
            <li key={p.id} className={styles.inline}>
              <span className={styles.playerName}>{p.displayName}</span>
              <Button onClick={() => { setRenaming(p); setRenameDraft(p.displayName); }}>Rename</Button>
              <Button onClick={() => onOpenHistory(p.id)}>History</Button>
              <Button variant="danger" onClick={() => void askDeletePlayer(p)}>Delete</Button>
            </li>
          ))}
        </ul>
        <Dialog open={renaming !== null} title="Rename player" onClose={() => setRenaming(null)}>
          <form
            className={styles.dialogForm}
            onSubmit={(e) => {
              e.preventDefault();
              if (renaming) onPlayerNameKey(renaming, renameDraft);
              setRenaming(null);
            }}
          >
            <label className={styles.field}>
              <span>Player name</span>
              <input value={renameDraft} onChange={(e) => setRenameDraft(e.target.value)} />
            </label>
            <Button type="submit" variant="primary" disabled={!renameDraft.trim()}>Save name</Button>
          </form>
        </Dialog>
        {historyPlayer && (
          <ul className={styles.plain} aria-label="Player history">
            {history.map((h) => (
              <li key={h.membership.id}>
                {h.playerName}: {h.membership.role}, {formatDate(h.membership.startOn)} to {h.membership.endOn ? formatDate(h.membership.endOn) : "now"}
              </li>
            ))}
          </ul>
        )}
      </div>
      <ConfirmDelete pending={pending} onClose={() => setPending(null)} onError={setError} />

      <Dialog open={editPlace !== null} title="Edit roster place" onClose={() => setEditPlace(null)}>
        <form className={styles.dialogForm} onSubmit={onSavePlace}>
          <label className={styles.field}>
            <span>Role</span>
            <Select value={placeDraft.role} onChange={(e) => setPlaceDraft({ ...placeDraft, role: e.target.value as Role })}>
              {ROLES.map((r) => <option key={r} value={r}>{r}</option>)}
            </Select>
          </label>
          <label className={styles.field}>
            <span>Start date</span>
            <DateField aria-label="Place start date" value={placeDraft.startOn} onChange={(e) => setPlaceDraft({ ...placeDraft, startOn: e.target.value })} />
          </label>
          <label className={styles.field}>
            <span>End date (leave empty to keep the place open)</span>
            <DateField aria-label="Place end date" value={placeDraft.endOn} onChange={(e) => setPlaceDraft({ ...placeDraft, endOn: e.target.value })} />
          </label>
          <Button type="submit" variant="primary" disabled={!placeDraft.startOn}>Save place</Button>
        </form>
      </Dialog>

      <Dialog open={editSeason} title="Edit season" onClose={() => setEditSeason(false)}>
        <form className={styles.dialogForm} onSubmit={onSaveSeason}>
          <label className={styles.field}>
            <span>Season name</span>
            <input value={seasonDraft.name} onChange={(e) => setSeasonDraft({ ...seasonDraft, name: e.target.value })} />
          </label>
          <label className={styles.field}>
            <span>Start date</span>
            <DateField aria-label="Season start date" value={seasonDraft.startsOn} onChange={(e) => setSeasonDraft({ ...seasonDraft, startsOn: e.target.value })} />
          </label>
          <Button type="submit" variant="primary" disabled={!seasonDraft.name.trim() || !seasonDraft.startsOn}>Save season</Button>
        </form>
      </Dialog>

      <Dialog open={editTeam} title="Rename team" onClose={() => setEditTeam(false)}>
        <form className={styles.dialogForm} onSubmit={onSaveTeam}>
          <label className={styles.field}>
            <span>Team name</span>
            <input value={teamDraft} onChange={(e) => setTeamDraft(e.target.value)} />
          </label>
          <Button type="submit" variant="primary" disabled={!teamDraft.trim()}>Save team</Button>
        </form>
      </Dialog>
    </section>
  );
}
