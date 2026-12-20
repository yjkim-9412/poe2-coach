import { invoke } from "@tauri-apps/api/core";
import type { GearReview, GearSettings, GearSlot, GearState } from "./gear";

/**
 * 내 장비 commands (src-tauri/src/gear.rs). Failures reject with a Korean message; a failed sync resolves with
 * the failure in `last`, so the sync bar can say it.
 */
export const gearApi = {
  getGear: () => invoke<GearState>("get_gear"),
  /** Reads the clipboard once (① code) or the chosen file (② xml) for character `id`; refused once another is current. */
  syncNow: (id: string) => invoke<GearState>("gear_sync_now", { id }),
  /**
   * "이 장비 AI 리뷰 받기" on character `id`'s gear: a saved review of the same question is returned without asking.
   * Refused once another character is current.
   */
  review: (id: string, slot: GearSlot, again = false) => invoke<GearReview>("gear_review", { id, slot, again }),
  /** Saves character `id`'s settings; refused once another character's gear is in place. */
  saveSettings: (id: string, settings: GearSettings) => invoke<GearState>("gear_save_settings", { id, settings }),
  /** The system file dialog; null when the player closes it. */
  pickFile: () => invoke<string | null>("gear_pick_file"),
  /** ③ The item evaluation saved at `at` goes into its slot; the slot's name comes back. */
  saveEvaluated: (at: string) => invoke<string>("gear_save_evaluated", { at }),
};

/** Sent when the gear changes outside the tab (a watched file, a saved item): `gear-changed` with a GearState. */
export const GEAR_CHANGED = "gear-changed";
