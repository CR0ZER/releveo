import { useCallback, useState } from "react";

export type SelectMode = "single" | "toggle" | "range";

/**
 * Sélection de lignes à la manière de l'explorateur Windows : clic = une ligne,
 * Ctrl + clic = ajouter / retirer, Maj + clic = plage depuis la dernière ligne
 * cliquée. `order` est l'ordre d'affichage des lignes.
 */
export function useSelection(order: number[]) {
  const [selected, setSelected] = useState<Set<number>>(() => new Set());
  const [anchor, setAnchor] = useState<number | null>(null);
  const [active, setActive] = useState<number | null>(null);

  const select = useCallback(
    (id: number, mode: SelectMode) => {
      setActive(id);
      if (mode === "range" && anchor !== null) {
        const a = order.indexOf(anchor);
        const b = order.indexOf(id);
        if (a !== -1 && b !== -1) {
          const [from, to] = a < b ? [a, b] : [b, a];
          setSelected(new Set(order.slice(from, to + 1)));
          return;
        }
      }
      setAnchor(id);
      if (mode === "toggle") {
        setSelected((current) => {
          const next = new Set(current);
          if (next.has(id)) next.delete(id);
          else next.add(id);
          return next;
        });
      } else {
        setSelected(new Set([id]));
      }
    },
    [anchor, order],
  );

  const selectAll = useCallback(() => setSelected(new Set(order)), [order]);
  const clear = useCallback(() => {
    setSelected(new Set());
    setAnchor(null);
  }, []);
  /** Sélectionne exactement ces lignes (par exemple « toutes les pointées »). */
  const replace = useCallback((ids: number[]) => {
    setSelected(new Set(ids));
    setAnchor(ids[0] ?? null);
  }, []);

  // Les lignes disparues (filtre, suppression) ne restent pas sélectionnées.
  const visible = new Set(order);
  const current = new Set([...selected].filter((id) => visible.has(id)));

  return {
    selected: current,
    active: active !== null && visible.has(active) ? active : null,
    setActive,
    select,
    selectAll,
    clear,
    replace,
  };
}

export type Selection = ReturnType<typeof useSelection>;
