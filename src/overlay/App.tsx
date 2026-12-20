import { tx, useWindowLanguage } from "../shared/i18n";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { onEvent } from "../shared/api";
import { CARD_SECONDS, LEVEL_UP_SECONDS } from "../shared/format";
import { GEAR_TOAST_SECONDS, type GearToast as GearToastData } from "../shared/gear";
import type { Card as CardData, Guide, OverlayNotice } from "../shared/types";
import { Alert, isAlert } from "./Alert";
import { Card } from "./Card";
import type { Lifetime } from "./Countdown";
import { Countdown } from "./Countdown";
import { GearToast } from "./GearToast";
import { GuideCard } from "./GuideCard";
import { cardZoom, placeCard, type Shown } from "./stack";

/** Event cards stacked at most. */
const MAX_CARDS = 2;
const REFERENCE_SECONDS = 5;
/** The switch notice over the game (spec 6.3). */
const NOTICE_SECONDS = 4;

/** A short notice: a comparison reference kept, or the default keys moved. */
interface ReferenceNotice { ok: boolean; title: string; message: string; seconds?: number }
/** The toggle key's acknowledgement; while hidden it stays as a chip naming the key. */
interface Feedback { hidden: boolean; key: string }
/** The evaluation key's card, with how long the coach keeps it (none while the AI is asked). */
type ItemShown = CardData & { seconds?: number | null };

let nextId = 0;

const lifetimeOf = (card: CardData) => (card.kind === "levelUp" ? LEVEL_UP_SECONDS : CARD_SECONDS);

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
  useWindowLanguage("overlay");
  const column = useRef<HTMLDivElement>(null);
  const [cards, setCards] = useState<Shown[]>([]);
  /** The evaluation key's card: shown above the others until the app closes it. */
  const [item, setItem] = useState<ItemShown | null>(null);
  const [itemSince, setItemSince] = useState(0);
  const [reference, setReference] = useState<ReferenceNotice | null>(null);
  const [referenceSince, setReferenceSince] = useState(0);
  const referenceTimer = useRef<number | undefined>(undefined);
  const [guide, setGuide] = useState<Guide | null>(null);
  const [feedback, setFeedback] = useState<Feedback | null>(null);
  const feedbackTimer = useRef<number | undefined>(undefined);
  const hidden = useRef(false);
  /** Event cards that came while hidden: their time starts when the player shows the overlay again. */
  const waiting = useRef(new Map<number, CardData>());
  const [missed, setMissed] = useState(0);
  const timers = useRef(new Map<number, number>());
  const started = useRef(new Map<number, number>());
  /** "내 장비" after a sync or when it is time to sync again: six seconds, nothing to press. */
  const [gear, setGear] = useState<GearToastData | null>(null);
  const [gearSince, setGearSince] = useState(0);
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
  }, [cards, item, gear, feedback, guide, reference, missed]);

  useEffect(() => {
    const forget = (id: number) => {
      window.clearTimeout(timers.current.get(id));
      timers.current.delete(id);
      started.current.delete(id);
      waiting.current.delete(id);
    };
    const expire = (id: number, card: CardData) => {
      started.current.set(id, performance.now());
      timers.current.set(
        id,
        window.setTimeout(() => {
          forget(id);
          setCards((shown) => shown.filter((c) => c.id !== id));
        }, lifetimeOf(card) * 1000),
      );
    };
    const reveal = () => {
      for (const [id, card] of waiting.current) expire(id, card);
      waiting.current.clear();
      setMissed(0);
    };
    const stops = [
      onEvent("language-changed", () => {
        for (const id of timers.current.keys()) forget(id);
        waiting.current.clear();
        window.clearTimeout(noticeTimer.current);
        setNotice(null);
        setMissed(0);
        setCards([]);
        setGuide(null);
        setReference(null);
        setItem(null);
        setGear(null);
      }),
      onEvent<CardData>("card", (card) => {
        const id = ++nextId;
        setCards((shown) => {
          const { cards, replaced } = placeCard(shown, id, card, MAX_CARDS);
          if (replaced !== null) forget(replaced);
          return cards;
        });
        if (hidden.current) {
          waiting.current.set(id, card);
          setMissed((n) => n + 1);
        } else {
          expire(id, card);
        }
      }),
      // null: shown again by another key, with no acknowledgement of its own.
      onEvent<Feedback | null>("overlay-feedback", (next) => {
        window.clearTimeout(feedbackTimer.current);
        const nowHidden = next?.hidden === true;
        if (hidden.current && !nowHidden) reveal();
        hidden.current = nowHidden;
        setFeedback(next);
        if (next && !next.hidden) feedbackTimer.current = window.setTimeout(() => setFeedback(null), 1800);
      }),
      ...["comparison-reference", "overlay-notice"].map((name) => onEvent<ReferenceNotice>(name, (notice) => {
        setReference(notice);
        setReferenceSince(performance.now());
        window.clearTimeout(referenceTimer.current);
        referenceTimer.current = window.setTimeout(() => setReference(null), (notice.seconds ?? REFERENCE_SECONDS) * 1000);
      })),
      onEvent<ItemShown>("item-card", (card) => {
        setReference(null);
        setItem(card);
        setItemSince(performance.now());
      }),
      onEvent<Guide | null>("guide", setGuide),
      onEvent("item-card-close", () => { setItem(null); setReference(null); }),
      onEvent<OverlayNotice>("character-switch-notice", (n) => {
        setNotice(n);
        window.clearTimeout(noticeTimer.current);
        noticeTimer.current = window.setTimeout(() => setNotice(null), NOTICE_SECONDS * 1000);
      }),
      onEvent<GearToastData>("gear-toast", (toast) => {
        setGear(toast);
        setGearSince(performance.now());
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

  const eventLife = (id: number, card: CardData): Lifetime | undefined => {
    const since = started.current.get(id);
    return since === undefined ? undefined : { seconds: lifetimeOf(card), since };
  };

  const [hide, show] = tx("overlay.hiddenChip", { key: "{key}" }).split("{key}");
  return (
    <div ref={column} className={feedback?.hidden ? "column hiding" : "column"} aria-live="polite">
      {feedback?.hidden ? (
        <div className="card overlay-feedback hidden-chip" role="status">
          <span>{hide}<kbd>{feedback.key}</kbd>{show}</span>
          {missed > 0 && <strong>{tx("overlay.missedAlerts", { count: missed })}</strong>}
        </div>
      ) : feedback && (
        <div className="card overlay-feedback" role="status">
          <span className="card-title">{tx("overlay.shownChip")}</span>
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
          <Countdown seconds={reference.seconds ?? REFERENCE_SECONDS} since={referenceSince} />
        </div>
      )}
      {item && <Card card={item} life={item.seconds ? { seconds: item.seconds, since: itemSince } : undefined} />}
      {guide && <GuideCard guide={guide} folded={!!item} />}
      {gear && <div className="ambient"><GearToast toast={gear} life={{ seconds: GEAR_TOAST_SECONDS, since: gearSince }} /></div>}
      {cards.map(({ id, card }) => (
        <div key={id} className="ambient">
          {isAlert(card) ? <Alert card={card} life={eventLife(id, card)} /> : <Card card={card} life={eventLife(id, card)} />}
        </div>
      ))}
    </div>
  );
}
