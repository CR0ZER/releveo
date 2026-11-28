import { Check } from "lucide-react";
import { cn } from "@/lib/utils";

export type Step = { label: string; detail?: string; done: boolean };

/**
 * Le parcours du relevé : une vraie séquence (importer → catégoriser →
 * pointer → rapprocher), d'où la numérotation. L'étape en cours est mise en avant.
 */
export function StatementSteps({ steps }: { steps: Step[] }) {
  const current = steps.findIndex((s) => !s.done);
  return (
    <ol aria-label="Parcours du relevé" className="flex flex-wrap items-center gap-x-2 gap-y-2">
      {steps.map((step, i) => {
        const isCurrent = i === current;
        return (
          <li key={step.label} className="flex items-center gap-2">
            {i > 0 && <span aria-hidden="true" className="h-px w-6 bg-border" />}
            <span
              aria-current={isCurrent ? "step" : undefined}
              className={cn(
                "flex h-8 items-center gap-2 rounded-full pr-3 pl-1 text-[13px]",
                isCurrent && "bg-primary/[0.08] text-foreground dark:bg-dot-soft/10",
                !isCurrent && "text-muted-foreground",
              )}
            >
              <span
                className={cn(
                  "flex size-6 items-center justify-center rounded-full text-[11.5px] font-semibold tabular",
                  step.done && "bg-income/15 text-income",
                  isCurrent && "bg-primary text-primary-foreground",
                  !step.done && !isCurrent && "border border-border",
                )}
              >
                {step.done ? <Check className="size-3.5" strokeWidth={2.5} /> : i + 1}
              </span>
              <span className={cn(isCurrent && "font-medium")}>{step.label}</span>
              {step.detail && <span className="text-muted-foreground tabular">{step.detail}</span>}
            </span>
          </li>
        );
      })}
    </ol>
  );
}
