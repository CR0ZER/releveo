import { cn } from "@/lib/utils";

/**
 * Trame de neuf points qui grossissent en diagonale (docs/CHARTE.md).
 * Coordonnées dans un carré de 480 × 480.
 */
const DOTS = [
  { cx: 150, cy: 150, r: 30, strong: false },
  { cx: 150, cy: 240, r: 22, strong: false },
  { cx: 150, cy: 330, r: 14, strong: false },
  { cx: 240, cy: 150, r: 38, strong: true },
  { cx: 240, cy: 240, r: 30, strong: false },
  { cx: 240, cy: 330, r: 22, strong: false },
  { cx: 330, cy: 150, r: 46, strong: true },
  { cx: 330, cy: 240, r: 38, strong: true },
  { cx: 330, cy: 330, r: 30, strong: false },
];

/** Icône de l'app : fond bleu nuit, points bleu ciel et blancs. */
export function AppIcon({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 480 480" className={className} aria-hidden="true">
      <rect width="480" height="480" rx="108" fill="#1E3A8A" />
      {DOTS.map(({ cx, cy, r, strong }) => (
        <circle key={`${cx}-${cy}`} cx={cx} cy={cy} r={r} fill={strong ? "#FFFFFF" : "#93C5FD"} />
      ))}
    </svg>
  );
}

/** Logo horizontal : icône + « Rele » « veo » en Lexend SemiBold. */
export function Logo({ className }: { className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-2.5", className)}>
      <AppIcon className="size-7 shrink-0" />
      <span className="font-display text-xl leading-none font-semibold tracking-[-0.03em]">
        <span className="text-brand-wordmark-1">Rele</span>
        <span className="text-brand-wordmark-2">veo</span>
      </span>
    </span>
  );
}
