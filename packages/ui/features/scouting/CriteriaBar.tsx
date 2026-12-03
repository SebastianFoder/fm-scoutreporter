"use client";

import { useEffect, useRef, useState, type ReactNode } from "react";
import { useTranslations } from "next-intl";
import { Bookmark, ChevronDown, Trash2, X } from "lucide-react";
import { parseBudgetInput } from "@scoutreporter/core/best-xi/money";
import { SLOT_LABEL } from "@scoutreporter/core/best-xi/formations";
import { SLOT_XY } from "@scoutreporter/core/position-slots";
import {
  ALL_SLOTS,
  activeCriteria,
  withoutCriterion,
  type CriterionKey,
  type PlayerCriteria,
} from "@scoutreporter/core/scouting/criteria";
import { deleteView, saveView } from "@scoutreporter/core/scouting/shortlists";
import { Pitch } from "../best-xi/PitchLineup";
import { useScoutingStore } from "./store";
import { ltr } from "@scoutreporter/ui/components/Ltr";

/** A small dropdown: a button that opens a panel below it, closed by Escape or a click outside. */
function Dropdown({
  label,
  active,
  children,
  align = "left",
}: {
  label: ReactNode;
  active?: boolean;
  children: (close: () => void) => ReactNode;
  align?: "left" | "right";
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);
  return (
    <div ref={ref} className="relative">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className={`btn h-9 gap-1.5 border px-2.5 text-sm font-normal ${
          active ? "border-series-1/70 bg-series-1/10 text-ink" : "border-line bg-surface hover:bg-paper"
        }`}
      >
        {label}
        <ChevronDown className="h-3.5 w-3.5 text-muted" aria-hidden />
      </button>
      {open && (
        <div
          className={`absolute top-full z-30 mt-1 min-w-56 rounded-md border border-line bg-surface p-3 shadow-lg ${
            align === "right" ? "end-0" : "start-0"
          }`}
        >
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  );
}

/** A text field that commits on Enter or when it loses focus, so typing does not rewrite the URL per key. */
function CommitInput({
  value,
  onCommit,
  ...rest
}: { value: string; onCommit: (v: string) => void } & Omit<React.InputHTMLAttributes<HTMLInputElement>, "value" | "onChange">) {
  const [draft, setDraft] = useState<{ base: string; text: string } | null>(null);
  const text = draft && draft.base === value ? draft.text : value;
  const commit = () => {
    if (text !== value) onCommit(text);
    setDraft(null);
  };
  return (
    <input
      {...rest}
      value={text}
      onChange={(e) => setDraft({ base: value, text: e.target.value })}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}

const fieldClass = "field h-8 w-full px-2 text-sm text-ink";

export function CriteriaBar({
  criteria,
  onChange,
  money,
  currency,
  unknownFee,
  unknownWage,
  shown,
  total,
  scopeNote,
  currentQuery,
  onApplyView,
  extraChips,
  onClearAll,
}: {
  criteria: PlayerCriteria;
  onChange: (c: PlayerCriteria) => void;
  money: (n: number) => string;
  currency: string;
  /** Players in the data whose fee / wage the source does not give. */
  unknownFee: number;
  unknownWage: number;
  shown: number;
  total: number;
  /** Where the results come from, for the count line. */
  scopeNote: string;
  /** The Players URL query to store with a saved view. */
  currentQuery: string;
  onApplyView: (query: string) => void;
  /** Chips for state outside the criteria (name search, scoring context), already removable. */
  extraChips?: ReactNode;
  onClearAll: () => void;
}) {
  const t = useTranslations("scouting.filters");
  const [store, update] = useScoutingStore();
  const [viewName, setViewName] = useState("");
  const active = activeCriteria(criteria);
  const age = (n: number | null) => (n === null ? "" : String(n));
  const amount = (n: number | null) => (n === null ? "" : money(n).replace(currency, ""));

  const setAge = (which: "minAge" | "maxAge", v: string) => {
    const n = v.trim() === "" ? null : Math.max(0, Math.round(Number(v)));
    onChange({ ...criteria, [which]: n === null || Number.isNaN(n) ? null : n });
  };
  const setMoney = (which: "maxFee" | "maxWage", v: string) => {
    const parsed = parseBudgetInput(v);
    if (!parsed.valid) return;
    onChange({ ...criteria, [which]: parsed.value });
  };

  const chipLabel = (key: CriterionKey): string => {
    if (key === "positions") return t("chips.positions", { positions: criteria.positions.map((s) => ltr(SLOT_LABEL[s])).join(", ") });
    if (key === "age") {
      return t("chips.age", {
        range: criteria.minAge !== null && criteria.maxAge !== null ? "both" : criteria.minAge !== null ? "min" : "max",
        min: criteria.minAge ?? 0,
        max: criteria.maxAge ?? 0,
      });
    }
    if (key === "fee") {
      return t("chips.fee", { amount: ltr(money(criteria.maxFee!)), unknown: criteria.includeUnknownFee ? "yes" : "no" });
    }
    return t("chips.wage", { amount: ltr(money(criteria.maxWage!)), unknown: criteria.includeUnknownWage ? "yes" : "no" });
  };

  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <Dropdown
          active={criteria.positions.length > 0}
          label={criteria.positions.length ? t("position.some", { count: criteria.positions.length }) : t("position.any")}
        >
          {() => (
            <fieldset className="w-56">
              <legend className="mb-2 text-[12px] text-muted">{t("position.legend")}</legend>
              <Pitch>
                {ALL_SLOTS.map((slot) => {
                  const selected = criteria.positions.includes(slot);
                  const [x, y] = SLOT_XY[slot];
                  return (
                    <button
                      key={slot}
                      type="button"
                      aria-pressed={selected}
                      style={{ left: `${(x / 68) * 100}%`, top: `${y}%` }}
                      className={`absolute h-7 w-[22%] -translate-x-1/2 -translate-y-1/2 cursor-pointer whitespace-nowrap rounded-sm border text-xs font-semibold ${
                        selected ? "border-white bg-accent text-on-accent ring-1 ring-white" : "border-line bg-surface text-ink hover:border-accent"
                      }`}
                      onClick={() =>
                        onChange({
                          ...criteria,
                          positions: selected ? criteria.positions.filter((position) => position !== slot) : [...criteria.positions, slot],
                        })
                      }
                    >
                      {SLOT_LABEL[slot]}
                    </button>
                  );
                })}
              </Pitch>
            </fieldset>
          )}
        </Dropdown>

        <Dropdown active={criteria.minAge !== null || criteria.maxAge !== null} label={t("age.label")}>
          {() => (
            <div className="grid w-52 grid-cols-2 gap-2">
              <label className="flex flex-col gap-1 text-[12px] text-muted">
                {t("age.min")}
                <CommitInput type="number" min={14} max={45} className={fieldClass} value={age(criteria.minAge)} onCommit={(v) => setAge("minAge", v)} />
              </label>
              <label className="flex flex-col gap-1 text-[12px] text-muted">
                {t("age.max")}
                <CommitInput type="number" min={14} max={45} className={fieldClass} value={age(criteria.maxAge)} onCommit={(v) => setAge("maxAge", v)} />
              </label>
            </div>
          )}
        </Dropdown>

        <Dropdown active={criteria.maxFee !== null} label={t("fee.label")}>
          {() => (
            <div className="flex w-64 flex-col gap-2">
              <label className="flex flex-col gap-1 text-[12px] text-muted">
                {t("fee.max", { currency })}
                <CommitInput
                  inputMode="decimal"
                  placeholder={t("noLimit")}
                  className={fieldClass}
                  value={amount(criteria.maxFee)}
                  onCommit={(v) => setMoney("maxFee", v)}
                />
              </label>
              <p className="text-[12px] text-muted">{t("fee.hint")}</p>
              <label className="flex items-start gap-2 text-[13px]">
                <input
                  type="checkbox"
                  className="mt-0.5 h-3.5 w-3.5"
                  checked={criteria.includeUnknownFee}
                  disabled={criteria.maxFee === null}
                  onChange={(e) => onChange({ ...criteria, includeUnknownFee: e.target.checked })}
                />
                <span>
                  {t("fee.includeUnknown", { count: unknownFee })}
                  <span className="block text-[12px] text-muted">{t("fee.unknownHint")}</span>
                </span>
              </label>
            </div>
          )}
        </Dropdown>

        <Dropdown active={criteria.maxWage !== null} label={t("wage.label")}>
          {() => (
            <div className="flex w-64 flex-col gap-2">
              <label className="flex flex-col gap-1 text-[12px] text-muted">
                {t("wage.max", { currency })}
                <CommitInput
                  inputMode="decimal"
                  placeholder={t("noLimit")}
                  className={fieldClass}
                  value={amount(criteria.maxWage)}
                  onCommit={(v) => setMoney("maxWage", v)}
                />
              </label>
              <label className="flex items-start gap-2 text-[13px]">
                <input
                  type="checkbox"
                  className="mt-0.5 h-3.5 w-3.5"
                  checked={criteria.includeUnknownWage}
                  disabled={criteria.maxWage === null}
                  onChange={(e) => onChange({ ...criteria, includeUnknownWage: e.target.checked })}
                />
                {t("wage.includeUnknown", { count: unknownWage })}
              </label>
            </div>
          )}
        </Dropdown>

        <span className="mx-1 hidden h-6 border-s border-line sm:block" aria-hidden />

        <Dropdown
          align="right"
          label={
            <>
              <Bookmark className="h-4 w-4" aria-hidden /> {t("views.label", { count: store.views.length })}
            </>
          }
        >
          {(close) => (
            <div className="flex w-72 flex-col gap-2">
              {store.views.length === 0 ? (
                <p className="text-[13px] text-muted">{t("views.empty")}</p>
              ) : (
                <ul className="flex flex-col">
                  {store.views.map((v) => (
                    <li key={v.id} className="flex items-center gap-1">
                      <button
                        type="button"
                        className="min-w-0 flex-1 truncate rounded px-2 py-1.5 text-start text-sm hover:bg-paper"
                        onClick={() => {
                          onApplyView(v.query);
                          close();
                        }}
                      >
                        {v.name}
                      </button>
                      <button
                        type="button"
                        className="rounded p-1.5 text-muted hover:bg-paper hover:text-red"
                        aria-label={t("views.delete", { name: v.name })}
                        onClick={() => update((s) => deleteView(s, v.id))}
                      >
                        <Trash2 className="h-3.5 w-3.5" aria-hidden />
                      </button>
                    </li>
                  ))}
                </ul>
              )}
              <form
                className="flex gap-1.5 border-t border-line pt-2"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (!viewName.trim()) return;
                  update((s) => saveView(s, viewName, currentQuery, new Date().toISOString())[0]);
                  setViewName("");
                }}
              >
                <input
                  className={`${fieldClass} min-w-0`}
                  value={viewName}
                  onChange={(e) => setViewName(e.target.value)}
                  placeholder={t("views.namePlaceholder")}
                  aria-label={t("views.nameLabel")}
                  maxLength={60}
                />
                <button type="submit" className="btn h-8 shrink-0 border border-line bg-surface px-2.5 text-sm hover:bg-paper" disabled={!viewName.trim()}>
                  {t("views.save")}
                </button>
              </form>
              <p className="text-[12px] text-muted">{t("views.hint")}</p>
            </div>
          )}
        </Dropdown>
      </div>

      <div className="flex flex-wrap items-center gap-1.5 text-sm" aria-live="polite">
        <span className="font-semibold">{t("count", { shown, total })}</span>
        <span className="text-[13px] text-muted">{scopeNote}</span>
        {(active.length > 0 || extraChips) && <span className="mx-1 h-4 border-s border-line" aria-hidden />}
        {active.map((key) => (
          <Chip key={key} label={chipLabel(key)} removeLabel={t("remove", { criterion: chipLabel(key) })} onRemove={() => onChange(withoutCriterion(criteria, key))} />
        ))}
        {extraChips}
        {(active.length > 0 || extraChips) && (
          <button type="button" className="link ms-1 text-[13px]" onClick={onClearAll}>
            {t("clearAll")}
          </button>
        )}
      </div>
    </div>
  );
}

export function Chip({ label, removeLabel, onRemove }: { label: string; removeLabel: string; onRemove: () => void }) {
  return (
    <span className="inline-flex items-center gap-1 rounded-full border border-series-1/50 bg-series-1/10 py-0.5 ps-2.5 pe-1 text-[13px]">
      {label}
      <button type="button" onClick={onRemove} aria-label={removeLabel} className="rounded-full p-0.5 text-muted hover:bg-ink/10 hover:text-ink">
        <X className="h-3.5 w-3.5" aria-hidden />
      </button>
    </span>
  );
}
