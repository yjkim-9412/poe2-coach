import { useEffect, useState } from "react";
import { onEvent } from "../shared/api";
import { CARD_SECONDS } from "../shared/format";
import type { Card as CardData } from "../shared/types";
import { Card } from "./Card";

/** Cards stacked at most. */
const MAX_CARDS = 2;

let nextId = 0;

export function App() {
  const [cards, setCards] = useState<{ id: number; card: CardData }[]>([]);

  useEffect(() => {
    const unlisten = onEvent<CardData>("card", (card) => {
      const id = ++nextId;
      setCards((shown) => [{ id, card }, ...shown].slice(0, MAX_CARDS));
      setTimeout(() => setCards((shown) => shown.filter((c) => c.id !== id)), CARD_SECONDS * 1000);
    });
    return () => void unlisten.then((stop) => stop());
  }, []);

  return (
    <div className="column" aria-live="polite">
      {cards.map(({ id, card }) => (
        <Card key={id} card={card} />
      ))}
    </div>
  );
}
