import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { onEvent } from "../shared/api";
import { CARD_SECONDS, LEVEL_UP_SECONDS } from "../shared/format";
import { GEAR_TOAST_SECONDS, type GearToast as GearToastData } from "../shared/gear";
import type { Card as CardData, Guide, OverlayNotice } from "../shared/types";
import { Card } from "./Card";
import { GearToast } from "./GearToast";
import { GuideCard } from "./GuideCard";
import { cardZoom, placeCard, type Shown } from "./stack";

/** Event cards stacked at most. */
const MAX_CARDS = 2;
/** The switch notice over the game (spec 6.3). */
const NOTICE_SECONDS = 4;

interface ReferenceNotice { ok: boolean; title: string; message: string }

let nextId = 0;

/** Clicks pass through this window, so the player cannot scroll to a clipped card. */
function fitCards(column: HTMLDivElement) {
  column.classList.remove("compact", "fold-guide");
  column.style.removeProperty("--card-zoom");
  const cards = Array.from(column.children) as HTMLElement[];
  for (const card of cards) card.style.removeProperty("display");
  if (!cards.length) return;
  // scrollHeight can miss the bottom 6px during the slide-in animation.
  const gaps = () => Math.max(0, cards.filter((card) => card.offsetHeight > 0).length - 1) * parseFloat(getComputedStyle(column).rowGap);
  const height = () => cards.reduce((sum, card) => sum + card.getBoundingClientRect().height, 0);
  const available = column.clientHeight;
  if (height() + gaps() <= available) return;

  column.classList.add("compact");
  // A live gem selection must stay visible whenever its shortcuts can change marks.
  if (!column.querySelector(".gem-guide") && height() + gaps() > available) column.classList.add("fold-guide");
  // Drop the oldest events before shrinking a player-requested result.
  for (const card of cards.slice().reverse()) {
    if (height() + gaps() <= available || !card.matches(".ambient") || card === cards[0]) break;
    card.style.display = "none";
  }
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
  const [reference, setReference] = useState<ReferenceNotice | null>(null);
  const referenceTimer = useRef<number | undefined>(undefined);
  const [guide, setGuide] = useState<Guide | null>(null);
  const [feedback, setFeedback] = useState<boolean | null>(null);
  const feedbackTimer = useRef<number | undefined>(undefined);
  const timers = useRef(new Map<number, number>());
  /** "내 장비" after a sync or when it is time to sync again: six seconds, nothing to press. */
  const [gear, setGear] = useState<GearToastData | null>(null);
  const gearTimer = useRef<number | undefined>(undefined);
  /** "캐릭터: 얼음워리어" after a switch from the log (spec 6.3): four seconds, nothing to press, not a card. */
  const [notice, setNotice] = useState<OverlayNotice | null>(null);
  const noticeTimer = useRef<number | undefined>(undefined);

  useLayoutEffect(() => {
    const fit = () => { if (column.current) fitCards(column.current); };
    fit();
    window.addEventListener("resize", fit);
    document.fonts.addEventListener("loadingdone", fit);
    return () => {
      window.removeEventListener("resize", fit);
      document.fonts.removeEventListener("loadingdone", fit);
    };
  }, [cards, item, gear, feedback, guide, reference]);

  useEffect(() => {
    const expire = (id: number, card: CardData) => {
      timers.current.set(
        id,
        window.setTimeout(() => {
          timers.current.delete(id);
          setCards((shown) => shown.filter((c) => c.id !== id));
        }, (card.kind === "levelUp" ? LEVEL_UP_SECONDS : CARD_SECONDS) * 1000),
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
        expire(id, card);
      }),
      onEvent<boolean | null>("overlay-feedback", (hidden) => {
        window.clearTimeout(feedbackTimer.current);
        setFeedback(hidden);
        // The native window hides shortly after the acknowledgement. Keep its
        // cards mounted so toggling back preserves their original expiry times.
        if (hidden === false) feedbackTimer.current = window.setTimeout(() => setFeedback(null), 1800);
      }),
      onEvent<ReferenceNotice>("comparison-reference", (notice) => {
        setReference(notice);
        window.clearTimeout(referenceTimer.current);
        referenceTimer.current = window.setTimeout(() => setReference(null), 5000);
      }),
      onEvent<CardData>("item-card", (card) => {
        setReference(null);
        setItem(card);
      }),
      onEvent<Guide | null>("guide", setGuide),
      onEvent("item-card-close", () => { setItem(null); setReference(null); }),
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
      window.clearTimeout(referenceTimer.current);
      window.clearTimeout(feedbackTimer.current);
      stops.forEach((stop) => void stop.then((s) => s()));
    };
  }, []);

  return (
    <div ref={column} className={feedback === true ? "column hiding" : "column"} aria-live="polite">
      {feedback !== null && (
        <div className="card overlay-feedback" role="status">
          <span className="card-title">{feedback ? "오버레이 숨김" : "오버레이 켜짐"}</span>
        </div>
      )}
      {notice && (
        <div className="card" role="status">
          <p className="card-title">{notice.titleKo}</p>
          <p className="card-body">{notice.bodyKo}</p>
        </div>
      )}
      {reference && (
        <div className="card reference-notice" role="status">
          <strong className={reference.ok ? "card-title fit-fit" : "card-title fit-maybe"}>{reference.title}</strong>
          <span className="card-body">{reference.message}</span>
        </div>
      )}
      {item && <Card card={item} />}
      {guide && <GuideCard guide={guide} folded={!!item} />}
      {gear && <div className="ambient"><GearToast toast={gear} /></div>}
      {cards.map(({ id, card }) => (
        <div key={id} className="ambient"><Card card={card} /></div>
      ))}
    </div>
  );
}
