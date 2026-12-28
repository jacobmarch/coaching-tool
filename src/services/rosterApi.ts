import { invoke } from "@tauri-apps/api/core";

export type Role = "starter" | "substitute" | "benched";

export interface Team {
  id: string;
  name: string;
}

export interface Season {
  id: string;
  teamId: string;
  name: string;
  startsOn: string;
  endsOn: string | null;
}

export interface Player {
  id: string;
  displayName: string;
}

export interface Membership {
  id: string;
  seasonId: string;
  playerId: string;
  role: Role;
  startOn: string;
  endOn: string | null;
}

export interface RosterEntry {
  membership: Membership;
  playerName: string;
}

export const rosterApi = {
  listTeams: () => invoke<Team[]>("roster_list_teams"),
  createTeam: (name: string) => invoke<string>("roster_create_team", { name }),
  listSeasons: (teamId: string) => invoke<Season[]>("roster_list_seasons", { teamId }),
  createSeason: (teamId: string, name: string, startsOn: string) =>
    invoke<Season>("roster_create_season", { teamId, name, startsOn }),
  listPlayers: () => invoke<Player[]>("roster_list_players"),
  createPlayer: (displayName: string) => invoke<Player>("roster_create_player", { displayName }),
  renamePlayer: (playerId: string, displayName: string) =>
    invoke<Player>("roster_rename_player", { playerId, displayName }),
  addMembership: (seasonId: string, playerId: string, role: Role, startOn: string) =>
    invoke<Membership>("roster_add_membership", { input: { seasonId, playerId, role, startOn } }),
  endMembership: (membershipId: string, endOn: string) =>
    invoke<void>("roster_end_membership", { membershipId, endOn }),
  seasonRoster: (seasonId: string) => invoke<RosterEntry[]>("roster_season_roster", { seasonId }),
  playerHistory: (playerId: string) => invoke<RosterEntry[]>("roster_player_history", { playerId }),
};

export const todayIso = (): string => new Date().toISOString().slice(0, 10);
