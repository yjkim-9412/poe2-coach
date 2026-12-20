import { useEffect, useRef, useState } from "react";
import { onEvent } from "../shared/api";
import { CARD_SECONDS } from "../shared/format";
import { GEAR_TOAST_SECONDS, type GearToast as GearToastData } from "../shared/gear";
import type { Card as CardData, OverlayNotice } from "../shared/types";
import { Card } from "./Card";
import { GearToast } from "./GearToast";
import { placeCard, type Shown } from "./stack";

/** Event cards stacked at most. */
const MAX_CARDS = 2;
/** The switch notice over the game (spec 6.3). */
const NOTICE_SECONDS = 4;

let nextId = 0;

export function App() {
  const [cards, setCards] = useState<Shown[]>([]);
  /** The evaluation key's card: shown above the others until the app closes it. */
  const [item, setItem] = useState<CardData | null>(null);
  const timers = useRef(new Map<number, number>());
  /** "내 장비" after a sync or when it is time to sync again: six seconds, nothing to press. */
  const [gear, setGear] = useState<GearToastData | null>(null);
  const gearTimer = useRef<number | undefined>(undefined);
  /** "캐릭터: 얼음워리어" after a switch from the log (spec 6.3): four seconds, nothing to press, not a card. */
  const [notice, setNotice] = useState<OverlayNotice | null>(null);
  const noticeTimer = useRef<number | undefined>(undefined);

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
      onEvent<OverlayNotice>("overlay-notice", (n) => {
        setNotice(n);
        window.clearTimeout(noticeTimer.current);
        noticeTimer.current = window.setTimeout(() => setNotice(null), NOTICE_SECONDS * 1000);
      }),
      onEvent<GearToastData>("gear-toast", (toast) => {
        setGear(toast);
        window.clearTimeout(gearTimer.current);
        gearTimer.current = window.setTimeout(() => setGear(null), GEAR_TOAST_SECONDS * 1000);
      }),
    ];
    return () => {
      window.clearTimeout(gearTimer.current);
      window.clearTimeout(noticeTimer.current);
      stops.forEach((stop) => void stop.then((s) => s()));
    };
  }, []);

  return (
    <div className="column" aria-live="polite">
      {notice && (
        <div className="card" role="status">
          <p className="card-title">{notice.titleKo}</p>
          <p className="card-body">{notice.bodyKo}</p>
        </div>
      )}
      {item && <Card card={item} />}
      {gear && <GearToast toast={gear} />}
      {cards.map(({ id, card }) => (
        <Card key={id} card={card} />
      ))}
    </div>
  );
}
