"use client";

import { useMemo } from "react";
import type { PlayerWithGroups } from "@scoutreporter/core/players";
import { resolveRole, type Role } from "@scoutreporter/core/best-xi/roles";
import { currencyPrefix, formatMoney } from "@scoutreporter/core/best-xi/money";
import { ALL_SLOTS } from "@scoutreporter/core/scouting/criteria";
import type { PositionSlot } from "@scoutreporter/core/position-slots";
import type { WeightEmphasis } from "@scoutreporter/core/types/weights";
import { usePlayersData } from "@scoutreporter/ui/components/PlayersDataProvider";
import { useSquadData } from "@scoutreporter/ui/components/SquadDataProvider";
import { useActiveWeightProfile, useWeightProfiles } from "@scoutreporter/ui/components/WeightConfig";
import { useIntlLocale, useProfileName } from "@scoutreporter/ui/i18n/hooks";

/**
 * The squad slot a search was started from (Squad → Find targets): the position, the role it is
 * scored on and the player now starting there. All three are URL parameters (slot, role, ref), so
 * they survive a reload and are kept by a saved view.
 */
export const CONTEXT_PARAMS = ["slot", "role", "ref"] as const;

export interface SearchContext {
  slot: PositionSlot | null;
  /** The role the slot is scored on, when the search carries one. */
  role: Role | null;
  refId: string | null;
  /** The incumbent, from the squad import (or the player import). Null when not found. */
  incumbent: PlayerWithGroups | null;
}

export function useSearchContext(sp: Pick<URLSearchParams, "get">): SearchContext {
  const profiles = useWeightProfiles();
  const { state: squad } = useSquadData();
  const { state: scouting } = usePlayersData();
  const slotParam = sp.get("slot");
  const roleParam = sp.get("role");
  const refId = sp.get("ref");
  return useMemo(() => {
    const slot = slotParam && (ALL_SLOTS as string[]).includes(slotParam) ? (slotParam as PositionSlot) : null;
    let role: Role | null = null;
    if (roleParam) {
      const saved = profiles.find((p) => p.id === roleParam);
      // A profile id, or the FM27 benchmark role a slot falls back to.
      if (saved || slot) role = resolveRole({ slot: slot ?? "ST", role: roleParam }, profiles);
    }
    const incumbent = refId
      ? (squad.players.find((p) => p.raw.uniqueId === refId) ?? scouting.players.find((p) => p.raw.uniqueId === refId) ?? null)
      : null;
    return { slot, role, refId, incumbent };
  }, [slotParam, roleParam, refId, profiles, squad.players, scouting.players]);
}

/** Weights the list scores with: the search's role when it carries one, else the active profile. */
export function useListScoring(ctx: Pick<SearchContext, "role">) {
  const active = useActiveWeightProfile();
  const profileName = useProfileName();
  return useMemo(
    () =>
      ctx.role
        ? {
            weights: ctx.role.weights,
            // Role emphasis is 1 or 2 (a profile's own, or 1 for the FM27 benchmark roles).
            emphasis: (ctx.role.emphasis === 2 ? 2 : 1) as WeightEmphasis,
            name: profileName({ ...ctx.role, builtIn: "fm27" }),
            fromSearch: true,
          }
        : { weights: active.weights, emphasis: active.emphasis, name: profileName(active), fromSearch: false },
    [ctx.role, active, profileName],
  );
}

/** Currency of an import (the first money string's prefix) and a formatter for amounts in it. */
export function useMoney(players: PlayerWithGroups[]) {
  const locale = useIntlLocale();
  const currency = useMemo(() => {
    for (const p of players) {
      const prefix = currencyPrefix(p.raw.transferValueRange) ?? currencyPrefix(p.raw.wage);
      if (prefix) return prefix;
    }
    return "€";
  }, [players]);
  return useMemo(() => ({ currency, money: (n: number) => formatMoney(n, currency, locale) }), [currency, locale]);
}
