import { ErrorState } from "../components/ErrorState";
import { useBreakStatusContext } from "./breakStatusContext";

/** Today's done and skipped breaks, from the shared break status. */
export function BreaksToday() {
  const value = useBreakStatusContext();
  if (value.state === "loading") {
    return <p className="dn-loading">Przerwy dziś: wczytywanie…</p>;
  }
  if (value.state === "error") {
    return <ErrorState title="Nie udało się wczytać przerw" message={value.message} />;
  }
  const { done, skipped } = value.status.today;
  if (done === 0 && skipped === 0) {
    return <p className="body">Przerwy dziś: brak</p>;
  }
  return (
    <p className="body">
      Przerwy dziś: {done} zrobione · {skipped} pominięte
    </p>
  );
}
