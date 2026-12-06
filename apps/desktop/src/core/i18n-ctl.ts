// Phase 14 — registers the Control Center / Windows-control strings (plain data in i18n-ctl-data.ts) with the main
// window's dictionaries. Imported lazily by the Control Center and the Assistant screen.
import { addDict } from "./i18n";
import { CTL_TR, CTL_EN } from "./i18n-ctl-data";

addDict(CTL_TR, CTL_EN);
