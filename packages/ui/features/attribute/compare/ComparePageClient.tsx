"use client";

import { useMemo } from "react";
import { useSearchParams } from "next/navigation";
import CompareClient from "./CompareClient";
import { usePlayersData } from "@scoutreporter/ui/components/PlayersDataProvider";
import { useSearchContext } from "@scoutreporter/ui/features/scouting/context";

export default function ComparePageClient() {
  const searchParams = useSearchParams();
  const idsParam = searchParams.get("ids") ?? "";
  const initialSelectedIds = useMemo(
    () => (idsParam ? idsParam.split(",").filter(Boolean) : []),
    [idsParam],
  );

  const { state } = usePlayersData();
  // From Squad → Find targets: the incumbent may only be in the squad import; add them so they can be compared.
  const ctx = useSearchContext(searchParams);
  const players = useMemo(() => {
    const inc = ctx.incumbent;
    if (!inc || state.players.some((p) => p.raw.uniqueId === inc.raw.uniqueId)) return state.players;
    return [inc, ...state.players];
  }, [state.players, ctx.incumbent]);

  return (
    <CompareClient
      // A new set of ids (another link) starts a new selection.
      key={idsParam}
      players={players}
      initialSelectedIds={initialSelectedIds}
      context={ctx}
    />
  );
}
