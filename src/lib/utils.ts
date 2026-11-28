import { type ClassValue, clsx } from "clsx";
import { twMerge } from "tailwind-merge";

/** Combine des classes Tailwind en résolvant les conflits (`px-2` + `px-4` → `px-4`). */
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
