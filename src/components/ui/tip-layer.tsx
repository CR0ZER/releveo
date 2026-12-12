import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Kbd } from "@/components/ui/kbd";
import { cn } from "@/lib/utils";

/*
 * Infobulles de l'application, à la place des `title` natifs de Windows.
 * Un élément en déclare une par des attributs, sans composant autour :
 *   data-tip="Pointer"     le texte (obligatoire)
 *   data-tip-key="P"       un raccourci clavier, dessiné en touche
 *   data-tip-overflow      seulement quand le texte de l'élément est coupé (truncate)
 *   data-tip-side="bottom" sous l'élément plutôt qu'au-dessus
 * Une seule couche, montée à la racine, écoute tout le document : rien à
 * payer par ligne dans les grands tableaux.
 */

const OPEN_DELAY = 400;
/** Passer d'une infobulle à sa voisine sans attendre. */
const SKIP_DELAY = 300;
const GAP = 6;
const MARGIN = 8;
const ID = "releveo-infobulle";

type Tip = { n: number; el: HTMLElement; text: string; keys: string | null };

function tipTarget(target: EventTarget | null): HTMLElement | null {
  return target instanceof Element ? target.closest<HTMLElement>("[data-tip]") : null;
}

let counter = 0;

function read(el: HTMLElement): Tip | null {
  const text = el.dataset.tip?.trim();
  if (!text) return null;
  if (el.hasAttribute("data-tip-overflow") && el.scrollWidth <= el.clientWidth) return null;
  return { n: ++counter, el, text, keys: el.dataset.tipKey ?? null };
}

export function TipLayer() {
  const [tip, setTip] = useState<Tip | null>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let timer = 0;
    let current: HTMLElement | null = null;
    // Après un clic, l'infobulle ne revient pas tant que le pointeur reste dessus.
    let suppressed: HTMLElement | null = null;
    let shown = false;
    let lastHidden = 0;
    let described = false;

    // Suit l'élément survolé : retiré de la page, ou texte changé. Ne réagit
    // qu'à lui : l'infobulle elle-même s'ajoute à la page et ne doit pas
    // relancer son propre affichage.
    const observer = new MutationObserver((records) => {
      if (!current) return;
      if (!current.isConnected) return hide();
      if (!shown || !records.some((r) => r.type === "attributes" && r.target === current)) return;
      const next = read(current);
      if (!next) return hide();
      setTip((t) => (t ? { ...t, text: next.text, keys: next.keys } : t));
    });

    const hide = () => {
      window.clearTimeout(timer);
      observer.disconnect();
      if (current && described) current.removeAttribute("aria-describedby");
      described = false;
      if (shown) lastHidden = Date.now();
      shown = false;
      current = null;
      setTip(null);
    };

    const show = (el: HTMLElement) => {
      const next = read(el);
      if (!next) return;
      if (!el.hasAttribute("aria-describedby")) {
        el.setAttribute("aria-describedby", ID);
        described = true;
      }
      shown = true;
      setTip(next);
    };

    const schedule = (el: HTMLElement, instant: boolean) => {
      if (el === current) return;
      hide();
      current = el;
      observer.observe(document.body, {
        childList: true,
        subtree: true,
        attributes: true,
        attributeFilter: ["data-tip", "data-tip-key"],
      });
      const wait = instant || Date.now() - lastHidden < SKIP_DELAY ? 0 : OPEN_DELAY;
      timer = window.setTimeout(() => show(el), wait);
    };

    const onOver = (e: PointerEvent) => {
      if (e.pointerType === "touch") return;
      const el = tipTarget(e.target);
      if (el && el === suppressed) return;
      suppressed = null;
      if (el) schedule(el, false);
      else if (current) hide();
    };
    const onOut = (e: PointerEvent) => {
      if (!e.relatedTarget) {
        suppressed = null;
        hide();
      }
    };
    const onDown = (e: PointerEvent) => {
      suppressed = tipTarget(e.target);
      hide();
    };
    const onFocusIn = (e: FocusEvent) => {
      const el = tipTarget(e.target);
      if (el && e.target instanceof Element && e.target.matches(":focus-visible")) {
        schedule(el, true);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") hide();
    };

    document.addEventListener("pointerover", onOver);
    document.addEventListener("pointerout", onOut);
    document.addEventListener("pointerdown", onDown, true);
    document.addEventListener("focusin", onFocusIn);
    document.addEventListener("focusout", hide);
    document.addEventListener("keydown", onKey, true);
    document.addEventListener("scroll", hide, { capture: true, passive: true });
    window.addEventListener("blur", hide);
    window.addEventListener("resize", hide);
    return () => {
      hide();
      document.removeEventListener("pointerover", onOver);
      document.removeEventListener("pointerout", onOut);
      document.removeEventListener("pointerdown", onDown, true);
      document.removeEventListener("focusin", onFocusIn);
      document.removeEventListener("focusout", hide);
      document.removeEventListener("keydown", onKey, true);
      document.removeEventListener("scroll", hide, { capture: true });
      window.removeEventListener("blur", hide);
      window.removeEventListener("resize", hide);
    };
  }, []);

  // Placement avant l'affichage : au-dessus, ou dessous s'il n'y a pas la place.
  useLayoutEffect(() => {
    if (!tip || !box.current) return setPos(null);
    const r = tip.el.getBoundingClientRect();
    const { width: w, height: h } = box.current.getBoundingClientRect();
    let below = tip.el.dataset.tipSide === "bottom";
    if (!below && r.top - h - GAP < MARGIN) below = true;
    else if (below && r.bottom + h + GAP > window.innerHeight - MARGIN) below = false;
    const top = below ? r.bottom + GAP : r.top - h - GAP;
    // Un texte coupé se complète là où il commence ; le reste se centre.
    const start = tip.el.hasAttribute("data-tip-overflow")
      ? r.left - 11
      : r.left + r.width / 2 - w / 2;
    const left = Math.min(Math.max(start, MARGIN), window.innerWidth - w - MARGIN);
    setPos({ left, top });
  }, [tip]);

  if (!tip) return null;
  return createPortal(
    <div
      key={tip.n}
      ref={box}
      id={ID}
      role="tooltip"
      style={{ left: pos?.left ?? 0, top: pos?.top ?? 0, visibility: pos ? "visible" : "hidden" }}
      className={cn(
        "pointer-events-none fixed z-[100] flex w-max items-center gap-2 rounded-md border border-border bg-popover px-2.5 py-1.5 text-[12.5px] leading-snug text-popover-foreground shadow-sm",
        // Pas de `duration-*` : il réglerait aussi les transitions, et
        // l'infobulle glisserait depuis le coin de la fenêtre jusqu'à sa place.
        "animate-in fade-in-0 zoom-in-95 motion-reduce:animate-none",
        tip.el.hasAttribute("data-tip-overflow") ? "max-w-md" : "max-w-xs",
      )}
    >
      <span className="break-words">{tip.text}</span>
      {tip.keys && <Kbd className="border border-border/70">{tip.keys}</Kbd>}
    </div>,
    document.body,
  );
}
