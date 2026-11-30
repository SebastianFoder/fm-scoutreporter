# Experiment: from a squad slot to a signing

Local feature-branch prototype. It connects Squad, Players, Compare and Best XI so a manager can go
from a weak position to filtered, affordable candidates, a saved shortlist, a comparison with the
starter and a one-signing trial.

## What is in it

- **Source bar on Players.** Sample, CSV, sample scan, FM search scan, whole scan, or the loaded part
  of a whole-save scan, with row counts ("5,000 of 412,000 loaded"), import or scan time, the
  career that shortlists are kept under, and an unverified-version warning. On the web, the import
  panel collapses behind **Change source** once data is loaded. Two samples: goalkeepers with CA/PA
  (the existing one) and outfield players with fees and wages.
- **Fees are never inferred.** FM's CSV export writes `€0` (or nothing) for any player it has no
  valuation for, including contracted players with a known wage, so a CSV fee is a range,
  Not for Sale, or **Unknown**. Only a desktop scan can confirm a **free agent** (no club). See
  `packages/core/scouting/fee.ts`.
- **Best XI strict budget repaired.** With a budget set, unknown fees are left out by default.
  An explicit option includes them at 0, marks each such pick **Unknown**, and warns that the real
  total may be higher. Without a budget nothing changes.
- **Criteria on Players** (in the URL, applied before paging): natural positions on a pitch, age, max fee
  (middle of the value range) with an explicit unknown-fee option, max weekly wage with an unknown-wage
  option. Removable chips, a result count with its scope, **Clear all**.
- **Saved filters**: named, local, store the whole query (criteria, sort, name search, squad-slot
  scoring) and run again on whatever is loaded.
- **Shortlists**: named, local lists with status (Watching, Ready to compare, Passed) and a note.
  Lists belong to a dataset scope: a CSV career name (editable on the source bar; a new CSV keeps
  it), each sample, or a scan's game + database + manager. Entries with the same FM ID stay separate across different scopes. Use a distinct CSV career
  name per save. Desktop saves with the same game, database and manager share a scope. Entries keep a snapshot and last-seen time, so a player missing from new data still shows.
  Lists of other scopes are listed read-only.
- **Compare** leads with role score on the same basis, ± starter (1–20), natural at the slot, fee,
  wage, contract and age, then the attributes the role weighs most. **Differences only** hides rows
  where everyone is equal; **Show all** restores them. The starter can come from the squad import.
- **Squad**: every position in Upgrades has **Find targets** (Players with the slot, its role and the
  starter carried in the URL). Each upgrade candidate has **Compare** and **Try in squad**.
- **Try in squad**: one hypothetical signing through the existing squad engine (same formation, roles
  and basis): where they start or cover, who drops out, which first/second eleven slots change, the
  averages before and after, fee and wage, with **Undo**. Also reachable from a shortlist row
  (`/squad?trial=<id>`).

Everything stays in the browser or the desktop app (localStorage key `scoutReporterScouting`).

## Try it (web)

```sh
bun install
bun run dev            # http://localhost:3000
```

1. **Squad** → Load test data.
2. **Players** → Outfield sample (fees, wages).
3. **Squad** → in "Upgrades from your scouting import", **Find targets** on D (R).
4. Players opens filtered to natural right-backs, scored on the slot's role, with a ± starter column.
   Open **Fee**, set 1M: unknown fees drop out; tick **Include unknown fees** to bring them back.
5. Bookmark two players (a "D (R) targets" list is created), save the search under **Saved filters**,
   reload: both are still there.
6. In Shortlists, **Compare with starter**; tick **Differences only**.
7. Back on Squad, **Try in squad** on Luke Brooke-Smith (AM (C)): he starts, Daniel Hirschle drops
   to the second eleven. **Undo**.
8. **Best XI** with a max budget: unknown fees are left out unless you include them.

## Desktop

The changes are in the shared UI, so the desktop app gets them with its loaded scan. The source bar
says which part of the scan the screens hold, and criteria search the **loaded players only**
(the current CA / young PA / row limit selection). **Change scan** links to the Scans page.
Scans loaded before this change lack game/manager metadata until they are loaded again.

Use **Scan club** in the top bar to scan the club you manage, its staff, and incoming and outgoing
loans. **Load my club only** selects the same people from a stored scan. Squad lists outgoing loans
and lets you count them in the lineup. **Use** restores the scouting pool when the scan has one.

## Deferred (follow-on scope)

- **Search the whole snapshot** in SQLite before the CA/PA preselection, paged, as its own scope.
- **Changes since the last scan** on shortlisted players (Growth per player, dated observations).
- Shortlist export to FM (CSV of IDs first), shortlist and Compare entry points in the player drawer.
- Asking price, transfer status and contract-based "free agent" for CSVs; scan transfer status
  needs checking against the game first.
- A score range for partly scouted players instead of a midpoint.
- Multi-signing scenarios, budgets in the trial, macOS, and tactical models beyond role weights.
- Highlighted columns remain a global setting.
