import { useCallback, type RefObject } from "react";
import type { SourceStatus } from "../health/types";
import { saveSettingsSection, settingsErrorMessage } from "./api";
import type { FieldError, SaveResult, SaveSettingsError, SectionInput } from "./types";

/** The last save or reload of a section that did not work. */
export type Failure = {
  message: string;
  /** "Wczytaj ponownie" helps: the file changed, or a reload itself failed. */
  reload: boolean;
};

/** What a save changes in the state of a section; the caller holds that state. */
export type SaveState = {
  invalidBlocks: string[];
  /** Being saved or reloaded. */
  pending: boolean;
  fieldErrors: FieldError[];
  failure: Failure | null;
  saved: boolean;
  /** Asking whether the invalid block on disk may be replaced. */
  confirmReplace: boolean;
  /** The sync outcome of the last save; `autostart` only. */
  status: SourceStatus | null;
};

export type SectionSave = {
  section: SectionInput;
  /** Of the file the form was read from. */
  fingerprints: Record<string, string>;
  /** Blocks of the section known to be invalid on disk. */
  invalidBlocks: string[];
  /** The user confirmed replacing an invalid block. */
  replaceInvalid: boolean;
  update: (change: Partial<SaveState>) => void;
  onSaved: (result: SaveResult) => void;
};

function asSaveError(e: unknown): SaveSettingsError | null {
  return typeof e === "object" && e !== null && "kind" in e ? (e as SaveSettingsError) : null;
}

/**
 * The one save flow of a `settings.json` section: asks before replacing an
 * invalid block, and reports a conflict or field errors without touching the
 * draft. `busyRef` is shared with whatever else reads or writes the section.
 */
export function useSectionSave(busyRef: RefObject<boolean>) {
  return useCallback(
    async ({
      section,
      fingerprints,
      invalidBlocks,
      replaceInvalid,
      update,
      onSaved,
    }: SectionSave) => {
      if (busyRef.current) return;
      if (!replaceInvalid && invalidBlocks.length > 0) {
        update({ confirmReplace: true, saved: false });
        return;
      }
      busyRef.current = true;
      update({
        pending: true,
        fieldErrors: [],
        failure: null,
        saved: false,
        confirmReplace: false,
        status: null,
      });
      try {
        onSaved(await saveSettingsSection({ section, fingerprints, replaceInvalid }));
      } catch (e) {
        const error = asSaveError(e);
        if (error?.kind === "InvalidOnDisk") {
          update({ pending: false, invalidBlocks: error.detail.blocks, confirmReplace: true });
        } else {
          update({
            pending: false,
            fieldErrors: error?.kind === "Invalid" ? error.detail.fields : [],
            failure: { message: settingsErrorMessage(e), reload: error?.kind === "Conflict" },
          });
        }
      } finally {
        busyRef.current = false;
      }
    },
    [busyRef],
  );
}
