import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { cn } from "@/lib/utils";

/**
 * Boutons réduire / agrandir / fermer, dessinés par l'app (la barre de titre
 * Windows est désactivée). Dimensions et glyphes de Windows 11 (police système
 * Segoe Fluent Icons) pour que le geste reste familier.
 */
const GLYPHS = {
  minimize: "",
  maximize: "",
  restore: "",
  close: "",
} as const;

function useIsMaximized() {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    if (!isTauri()) return;
    const win = getCurrentWindow();
    let unlisten: (() => void) | undefined;
    const refresh = () => win.isMaximized().then(setMaximized);
    refresh();
    win.onResized(refresh).then((fn) => (unlisten = fn));
    return () => unlisten?.();
  }, []);
  return maximized;
}

function ControlButton({
  label,
  glyph,
  onClick,
  danger = false,
}: {
  label: string;
  glyph: string;
  onClick: () => void;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className={cn(
        "flex h-full w-[46px] items-center justify-center text-[10px] text-foreground/80 transition-colors duration-100",
        "focus-visible:bg-foreground/10 focus-visible:outline-none",
        danger
          ? "hover:bg-[#C42B1C] hover:text-white active:bg-[#C42B1C]/80"
          : "hover:bg-foreground/[0.07] active:bg-foreground/[0.12]",
      )}
      style={{ fontFamily: '"Segoe Fluent Icons", "Segoe MDL2 Assets", sans-serif' }}
    >
      {glyph}
    </button>
  );
}

export function WindowControls() {
  const maximized = useIsMaximized();
  const run = (action: (win: ReturnType<typeof getCurrentWindow>) => Promise<void>) => () => {
    if (isTauri()) void action(getCurrentWindow());
  };

  return (
    <div className="flex h-full shrink-0">
      <ControlButton label="Réduire" glyph={GLYPHS.minimize} onClick={run((w) => w.minimize())} />
      <ControlButton
        label={maximized ? "Restaurer" : "Agrandir"}
        glyph={maximized ? GLYPHS.restore : GLYPHS.maximize}
        onClick={run((w) => w.toggleMaximize())}
      />
      <ControlButton label="Fermer" glyph={GLYPHS.close} onClick={run((w) => w.close())} danger />
    </div>
  );
}
