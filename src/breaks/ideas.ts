import type { BreakKindName } from "./types";

/** Short ideas for a micro break: eyes, posture, breathing. */
export const MICRO_IDEAS: readonly string[] = [
  "Spójrz w dal przez 20 sekund.",
  "Zamrugaj kilka razy, powoli i do końca.",
  "Zrób kilka powolnych kółek oczami.",
  "Wyprostuj plecy i rozluźnij barki.",
  "Opuść ramiona i rozluźnij szczękę.",
  "Weź trzy głębokie oddechy: wdech nosem, długi wydech ustami.",
];

/** Ideas for a long break: stand up, walk, drink, stretch. */
export const LONG_IDEAS: readonly string[] = [
  "Wstań i przejdź się po mieszkaniu.",
  "Napij się wody.",
  "Porozciągaj plecy: wyciągnij ręce w górę i lekko się wygnij.",
  "Rozciągnij kark: powoli przechyl głowę na boki.",
  "Rozruszaj nadgarstki: zrób kółka i potrząśnij dłońmi.",
  "Podejdź do okna i popatrz w dal.",
];

/** One idea, picked deterministically from the break's start so it stays stable across renders. */
export function pickIdea(kind: BreakKindName, startedAtMs: number): string {
  const list = kind === "long" ? LONG_IDEAS : MICRO_IDEAS;
  return list[Math.abs(Math.floor(startedAtMs / 1000)) % list.length];
}
