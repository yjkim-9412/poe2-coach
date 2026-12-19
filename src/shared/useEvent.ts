import { useEffect, useEffectEvent } from "react";
import { onEvent } from "./api";

/** Calls `handler` with each `name` event from the app while the component is shown. */
export function useEvent<T>(name: string, handler: (payload: T) => void): void {
  const onPayload = useEffectEvent(handler);
  useEffect(() => {
    const stop = onEvent<T>(name, (p) => onPayload(p));
    return () => void stop.then((s) => s());
  }, [name]);
}
