import type { LucideIcon } from "lucide-react";

/** Page pas encore construite : dit ce qu'elle contiendra et à quelle étape. */
export function ComingSoon({
  icon: Icon,
  title,
  description,
  step,
}: {
  icon: LucideIcon;
  title: string;
  description: string;
  step: string;
}) {
  return (
    <div className="mx-auto flex h-full max-w-xl flex-col items-center justify-center gap-4 p-10 text-center">
      <div className="flex size-14 items-center justify-center rounded-2xl bg-secondary text-secondary-foreground">
        <Icon className="size-7" aria-hidden="true" />
      </div>
      <h1 className="text-2xl font-semibold">{title}</h1>
      <p className="text-muted-foreground">{description}</p>
      <span className="rounded-full border border-border px-3 py-1 text-xs font-medium text-muted-foreground">
        Arrive à l'{step.toLowerCase()} du plan
      </span>
    </div>
  );
}
