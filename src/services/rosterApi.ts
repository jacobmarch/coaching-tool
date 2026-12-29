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

export interface PlayerImpact {
  places: number;
  aliases: number;
  linkedRecords: number;
  observations: number;
  assessments: number;
  objectives: number;
  compositions: number;
  practice: number;
  scoreboardRows: number;
}

export interface SeasonImpact {
  places: number;
}

export interface TeamImpact {
  seasons: number;
  places: number;
  sessions: number;
  practicePlans: number;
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
  playerImpact: (playerId: string) => invoke<PlayerImpact>("roster_player_impact", { playerId }),
  deletePlayer: (playerId: string) => invoke<void>("roster_delete_player", { playerId }),
  updateMembership: (membershipId: string, role: Role, startOn: string, endOn: string | null) =>
    invoke<void>("roster_update_membership", { input: { membershipId, role, startOn, endOn } }),
  deleteMembership: (membershipId: string) => invoke<void>("roster_delete_membership", { membershipId }),
  updateSeason: (seasonId: string, name: string, startsOn: string) =>
    invoke<void>("roster_update_season", { seasonId, name, startsOn }),
  seasonImpact: (seasonId: string) => invoke<SeasonImpact>("roster_season_impact", { seasonId }),
  deleteSeason: (seasonId: string) => invoke<void>("roster_delete_season", { seasonId }),
  renameTeam: (teamId: string, name: string) => invoke<void>("roster_rename_team", { teamId, name }),
  teamImpact: (teamId: string) => invoke<TeamImpact>("roster_team_impact", { teamId }),
  deleteTeam: (teamId: string) => invoke<void>("roster_delete_team", { teamId }),
};

export const todayIso = (): string => new Date().toISOString().slice(0, 10);
