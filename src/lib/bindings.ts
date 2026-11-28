// Fichier généré par tauri-specta : ne pas modifier à la main.
// @ts-nocheck
/* eslint-disable */

/** user-defined commands **/

export const commands = {
  async appInfo(): Promise<Result<AppInfo, CommandError>> {
    try {
      return { status: "ok", data: await TAURI_INVOKE("app_info") };
    } catch (e) {
      if (e instanceof Error) throw e;
      else return { status: "error", error: e as any };
    }
  },
};

/** user-defined events **/

/** user-defined constants **/

/** user-defined types **/

/**
 * Informations générales sur l'application et sa base de données.
 */
export type AppInfo = {
  version: string;
  dbPath: string | null;
  schemaVersion: number;
  dbCreatedAt: string;
};
/**
 * Erreur renvoyée à l'interface : un message lisible.
 */
export type CommandError = { message: string };

/** tauri-specta globals **/

import { invoke as TAURI_INVOKE } from "@tauri-apps/api/core";

export type Result<T, E> = { status: "ok"; data: T } | { status: "error"; error: E };
