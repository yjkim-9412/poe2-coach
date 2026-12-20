import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { onEvent } from "../shared/api";
import { CARD_SECONDS } from "../shared/format";
import { GEAR_TOAST_SECONDS, type GearToast as GearToastData } from "../shared/gear";
import type { Card as CardData } from "../shared/types";
import { Card } from "./Card";
import { GearToast } from "./GearToast";
import { cardZoom, placeCard, type Shown } from "./stack";

/** Event cards stacked at most. */
const MAX_CARDS = 2;

let nextId = 0;

/** Clicks pass through this window, so the player cannot scroll to a clipped card. */
function fitCards(column: HTMLDivElement) {
  column.classList.remove("compact");
  column.style.removeProperty("--card-zoom");
  const cards = Array.from(column.children);
  if (!cards.length) return;
  // scrollHeight can miss the bottom 6px during the slide-in animation.
  const gaps = () => (cards.length - 1) * parseFloat(getComputedStyle(column).rowGap);
  const height = () => cards.reduce((sum, card) => sum + card.getBoundingClientRect().height, 0);
  const available = column.clientHeight;
  if (height() + gaps() <= available) return;

  column.classList.add("compact");
  const spacing = gaps();
  // WebView2 rounds borders and font metrics after zooming. Measure the result
  // again so that a fourth card cannot push the last line outside the window.
  let zoom = 1;
  for (let pass = 0; pass < 3; pass++) {
    const factor = cardZoom(available, height() + spacing, spacing);
    if (factor === 1) break;
    zoom *= factor;
    column.style.setProperty("--card-zoom", String(zoom));
  }
}

export function App() {
  const column = useRef<HTMLDivElement>(null);
  const [cards, setCards] = useState<Shown[]>([]);
  /** The evaluation key's card: shown above the others until the app closes it. */
  const [item, setItem] = useState<CardData | null>(null);
  const timers = useRef(new Map<number, number>());
  /** "내 장비" after a sync or when it is time to sync again: six seconds, nothing to press. */
  const [gear, setGear] = useState<GearToastData | null>(null);
  const gearTimer = useRef<number | undefined>(undefined);

  useLayoutEffect(() => {
    const fit = () => { if (column.current) fitCards(column.current); };
    fit();
    window.addEventListener("resize", fit);
    document.fonts.addEventListener("loadingdone", fit);
    return () => {
      window.removeEventListener("resize", fit);
      document.fonts.removeEventListener("loadingdone", fit);
    };
  }, [cards, item, gear]);

  useEffect(() => {
    const expire = (id: number) => {
      timers.current.set(
        id,
        window.setTimeout(() => {
          timers.current.delete(id);
          setCards((shown) => shown.filter((c) => c.id !== id));
        }, CARD_SECONDS * 1000),
      );
    };
    const stops = [
      onEvent<CardData>("card", (card) => {
        const id = ++nextId;
        setCards((shown) => {
          const { cards, replaced } = placeCard(shown, id, card, MAX_CARDS);
          if (replaced !== null) {
            window.clearTimeout(timers.current.get(replaced));
            timers.current.delete(replaced);
          }
          return cards;
        });
        expire(id);
      }),
      onEvent<CardData>("item-card", setItem),
      onEvent("item-card-close", () => setItem(null)),
      onEvent<GearToastData>("gear-toast", (toast) => {
        setGear(toast);
        window.clearTimeout(gearTimer.current);
        gearTimer.current = window.setTimeout(() => setGear(null), GEAR_TOAST_SECONDS * 1000);
      }),
    ];
    return () => {
      window.clearTimeout(gearTimer.current);
      stops.forEach((stop) => void stop.then((s) => s()));
    };
  }, []);

  return (
    <div ref={column} className="column" aria-live="polite">
      {item && <Card card={item} />}
      {gear && <GearToast toast={gear} />}
      {cards.map(({ id, card }) => (
        <Card key={id} card={card} />
      ))}
    </div>
  );
}
