import { ErrorState } from "../components/ErrorState";
import { formatClock } from "../components";
import { useBreakStatusContext } from "./breakStatusContext";

/** Today's done and skipped breaks, from the shared break status. */
export function BreaksToday() {
  const value = useBreakStatusContext();
  if (value.state === "loading") {
    return <p className="dn-loading">Przerwy dziś: wczytywanie…</p>;
  }
  if (value.state === "error") {
    return (
      <ErrorState
        title="Nie udało się wczytać przerw"
        message={value.message}
        lastSuccess={
          value.lastOkAt === null ? undefined : `ostatnio OK ${formatClock(value.lastOkAt)}`
        }
        onRetry={value.retry}
      />
    );
  }
  const { today } = value.status;
  if (today === null) {
    return (
      <ErrorState
        title="Nie udało się wczytać liczników przerw"
        message="Dane aplikacji są chwilowo niedostępne."
      />
    );
  }
  const { done, skipped } = today;
  if (done === 0 && skipped === 0) {
    return <p className="body">Przerwy dziś: brak</p>;
  }
  return (
    <p className="body">
      Przerwy dziś: {done} zrobione · {skipped} pominięte
    </p>
  );
}
