// Phase 04 adapter boundaries: the ONE real project identity (`ProjectRef.id` = S's project record id) that later
// modules link to. Only shapes and read accessors live here — no scanning, sizing or session mapping:
// - Storage (Phase 06) will size these folders on the user's request; nothing is measured in Phase 04.
// - AI Center (Phase 07) may link sessions to a project only by explicit, verifiable evidence; nothing is guessed.
// - Island (prototype; native Island is Phase 13) shows the project the user last opened from S.
import type { Tech } from "../ipc/bindings";
import { projectsState } from "./live";

export interface ProjectRef { id: string; name: string; techs: Tech[] }

const ref = (p: { id: string; name: string; techs: Tech[] }): ProjectRef => ({ id: p.id, name: p.name, techs: p.techs });

/** Look up a project by S id (the only key other modules may store). */
export function projectRef(id: string): ProjectRef | null {
  const p = projectsState().projects.find((x) => x.id === id);
  return p ? ref(p) : null;
}

/** Storage adapter (Phase 06): registered, available project folders. Read-only list; S does not size them here. */
export function storageProjectFolders(): (ProjectRef & { path: string })[] {
  return projectsState().projects.filter((p) => p.status === "available" && !p.hidden).map((p) => ({ ...ref(p), path: p.path }));
}

/** AI Center adapter (Phase 07): project identities an AI session may later be linked to by explicit evidence. */
export function aiProjectRefs(): ProjectRef[] {
  return projectsState().projects.filter((p) => p.status === "available" && !p.hidden).map(ref);
}

/** Island adapter: the project the user last opened from S in this session (null = none). */
export function islandProjectContext(): ProjectRef | null {
  const c = projectsState().context;
  return c ? projectRef(c.id) ?? { id: c.id, name: c.name, techs: [] } : null;
}
