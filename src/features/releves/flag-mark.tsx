import { Flag } from "lucide-react";
import { flagOf } from "@/features/releves/flags";
import { cn } from "@/lib/utils";

/** Le drapeau d'une opération, s'il y en a un. */
export function FlagMark({ flag, className }: { flag: string | null; className?: string }) {
  const f = flagOf(flag);
  if (!f) return null;
  return (
    <Flag
      className={cn("inline size-3.5 shrink-0 fill-current", f.className, className)}
      aria-label={`Drapeau ${f.label.toLowerCase()}`}
    />
  );
}
