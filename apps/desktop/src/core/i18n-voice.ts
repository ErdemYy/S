// Phase 16 — registers the S Voice strings (tr + en) in the main window's dictionaries.
import { addDict } from "./i18n";
import { VOICE_TR, VOICE_EN } from "./i18n-voice-data";

addDict(VOICE_TR, VOICE_EN);
