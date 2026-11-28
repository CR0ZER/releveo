import type { CommandError } from "@/lib/bindings";

/** Message lisible pour une erreur venant d'une commande Rust ou du JavaScript. */
export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "object" && error !== null && "message" in error) {
    return String((error as CommandError).message);
  }
  return String(error);
}
