import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { cn } from "@/lib/utils";

/**
 * Boutons réduire / agrandir / fermer, dessinés par l'app dans son propre
 * style (traits fins, pastille arrondie au survol). « Fermer » se teinte en
 * rouge au survol pour ne jamais être confondu avec les deux autres.
 */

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

const ICONS = {
  minimize: <path d="M4.5 8h7" />,
  maximize: <rect x="4.25" y="4.25" width="7.5" height="7.5" rx="2" />,
  restore: (
    <>
      <rect x="3.75" y="5.75" width="6.5" height="6.5" rx="1.75" />
      <path d="M6 3.75h4.25a2 2 0 0 1 2 2V10" />
    </>
  ),
  close: <path d="M5 5l6 6M11 5l-6 6" />,
};

function ControlButton({
  label,
  icon,
  onClick,
  danger = false,
}: {
  label: string;
  icon: keyof typeof ICONS;
  onClick: () => void;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      data-tip={label}
      onClick={onClick}
      className={cn(
        "flex size-8 items-center justify-center rounded-lg text-foreground/60 transition-colors duration-150",
        "hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
        danger
          ? "hover:bg-[#E5484D] hover:text-white active:bg-[#CE3B40]"
          : "hover:bg-foreground/[0.07] active:bg-foreground/[0.12]",
      )}
    >
      <svg
        viewBox="0 0 16 16"
        className="size-4"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
      >
        {ICONS[icon]}
      </svg>
    </button>
  );
}

export function WindowControls() {
  const maximized = useIsMaximized();
  const run = (action: (win: ReturnType<typeof getCurrentWindow>) => Promise<void>) => () => {
    if (isTauri()) void action(getCurrentWindow());
  };

  return (
    <div className="flex items-center gap-0.5">
      <ControlButton label="Réduire" icon="minimize" onClick={run((w) => w.minimize())} />
      <ControlButton
        label={maximized ? "Restaurer" : "Agrandir"}
        icon={maximized ? "restore" : "maximize"}
        onClick={run((w) => w.toggleMaximize())}
      />
      <ControlButton label="Fermer" icon="close" onClick={run((w) => w.close())} danger />
    </div>
  );
}
