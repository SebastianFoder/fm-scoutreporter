import type { ReactNode } from "react";
import type { FlagCode } from "../i18n/locales";

/*
 * Small flags for the language picker, drawn as SVG: Windows has no emoji flags (it shows the
 * letters instead), and the desktop app is Windows only. All are drawn in a 3:2 box and simplified
 * where the real flag has detail too small to see at 20px (Spain's arms, Korea's trigrams, Mexico's
 * eagle, Saudi Arabia's script).
 */
const W = 30;
const H = 20;

/** A Nordic cross: the upright sits left of centre. */
function nordic(field: string, cross: string, inner?: string): ReactNode {
  return (
    <>
      <rect width={W} height={H} fill={field} />
      <rect x={8} width={6} height={H} fill={cross} />
      <rect y={7} width={W} height={6} fill={cross} />
      {inner && (
        <>
          <rect x={9.5} width={3} height={H} fill={inner} />
          <rect y={8.5} width={W} height={3} fill={inner} />
        </>
      )}
    </>
  );
}

const vertical = (a: string, b: string, c: string) => (
  <>
    <rect width={10} height={H} fill={a} />
    <rect x={10} width={10} height={H} fill={b} />
    <rect x={20} width={10} height={H} fill={c} />
  </>
);

const horizontal = (a: string, b: string, c: string) => (
  <>
    <rect width={W} height={7} fill={a} />
    <rect y={6.67} width={W} height={6.67} fill={b} />
    <rect y={13.33} width={W} height={6.67} fill={c} />
  </>
);

/** One trigram of the Korean flag: three bars, `broken` ones split in the middle. */
function trigram(cx: number, cy: number, angle: number, broken: [boolean, boolean, boolean]) {
  return (
    <g transform={`rotate(${angle} ${cx} ${cy})`} fill="#000">
      {broken.map((split, i) => {
        const y = cy - 2 + i * 1.6;
        return split ? (
          <g key={i}>
            <rect x={cx - 2.5} y={y} width={2.1} height={1} />
            <rect x={cx + 0.4} y={y} width={2.1} height={1} />
          </g>
        ) : (
          <rect key={i} x={cx - 2.5} y={y} width={5} height={1} />
        );
      })}
    </g>
  );
}

const FLAGS: Record<FlagCode, ReactNode> = {
  gb: (
    <>
      <rect width={W} height={H} fill="#012169" />
      <path d="M0 0L30 20M30 0L0 20" stroke="#fff" strokeWidth={4} />
      <path d="M0 0L30 20M30 0L0 20" stroke="#C8102E" strokeWidth={1.6} />
      <path d="M15 0V20M0 10H30" stroke="#fff" strokeWidth={6} />
      <path d="M15 0V20M0 10H30" stroke="#C8102E" strokeWidth={3.4} />
    </>
  ),
  fr: vertical("#0055A4", "#fff", "#EF4135"),
  it: vertical("#009246", "#fff", "#CE2B37"),
  de: horizontal("#000", "#DD0000", "#FFCE00"),
  es: (
    <>
      <rect width={W} height={H} fill="#AA151B" />
      <rect y={5} width={W} height={10} fill="#F1BF00" />
    </>
  ),
  dk: nordic("#C8102E", "#fff"),
  se: nordic("#006AA7", "#FECC02"),
  no: nordic("#BA0C2F", "#fff", "#00205B"),
  kr: (
    <>
      <rect width={W} height={H} fill="#fff" />
      <circle cx={15} cy={10} r={5} fill="#003478" />
      <path d="M10 10A5 5 0 0 1 20 10A2.5 2.5 0 0 1 15 10A2.5 2.5 0 0 0 10 10Z" fill="#C60C30" transform="rotate(33.7 15 10)" />
      {trigram(6, 4.5, -56.3, [false, false, false])}
      {trigram(24, 15.5, -56.3, [true, true, true])}
      {trigram(24, 4.5, 56.3, [false, true, false])}
      {trigram(6, 15.5, 56.3, [true, false, true])}
    </>
  ),
  cn: (
    <>
      <rect width={W} height={H} fill="#EE1C25" />
      {star(5, 5, 3)}
      {star(10, 2, 1, 23)}
      {star(12, 4, 1, 45.9)}
      {star(12, 7, 1, 69.9)}
      {star(10, 9, 1, 20.7)}
    </>
  ),
  mx: (
    <>
      {vertical("#006847", "#fff", "#CE1126")}
      {/* The eagle on its cactus, reduced to a brown dot over a green arc. */}
      <path d="M12.6 11.2A2.6 2.6 0 0 0 17.4 11.2" fill="none" stroke="#006847" strokeWidth={0.9} />
      <circle cx={15} cy={9.6} r={1.9} fill="#8C5A2B" />
    </>
  ),
  pt: (
    <>
      <rect width={W} height={H} fill="#DA291C" />
      <rect width={12} height={H} fill="#046A38" />
      {/* The armillary sphere and shield, simplified. */}
      <circle cx={12} cy={10} r={3.6} fill="#FFE900" />
      <rect x={10.7} y={8.4} width={2.6} height={3.2} rx={0.6} fill="#DA291C" />
      <rect x={11.5} y={9.2} width={1} height={1.6} fill="#fff" />
    </>
  ),
  nl: horizontal("#AE1C28", "#fff", "#21468B"),
  pl: (
    <>
      <rect width={W} height={H} fill="#fff" />
      <rect y={10} width={W} height={10} fill="#DC143C" />
    </>
  ),
  tr: (
    <>
      <rect width={W} height={H} fill="#E30A17" />
      <circle cx={11} cy={10} r={5} fill="#fff" />
      <circle cx={12.25} cy={10} r={4} fill="#E30A17" />
      {star(16.6, 10, 2.2, -90, "#fff")}
    </>
  ),
  gr: (
    <>
      {Array.from({ length: 9 }, (_, i) => (
        <rect key={i} y={(i * H) / 9} width={W} height={H / 9 + 0.05} fill={i % 2 === 0 ? "#0D5EAF" : "#fff"} />
      ))}
      <rect width={(H * 5) / 9} height={(H * 5) / 9} fill="#0D5EAF" />
      <rect y={(H * 2) / 9} width={(H * 5) / 9} height={H / 9} fill="#fff" />
      <rect x={(H * 2) / 9} width={H / 9} height={(H * 5) / 9} fill="#fff" />
    </>
  ),
  ru: horizontal("#fff", "#0039A6", "#D52B1E"),
  sa: (
    <>
      <rect width={W} height={H} fill="#006C35" />
      {/* The shahada as a wavy line, and the sword below it. */}
      <path d="M8 8.5Q10 6.5 12 8.5T16 8.5T20 8.5T22.5 7.5" fill="none" stroke="#fff" strokeWidth={1.3} strokeLinecap="round" />
      <rect x={8} y={13} width={13.5} height={0.9} fill="#fff" />
      <rect x={20.5} y={12.2} width={0.9} height={2.5} fill="#fff" />
    </>
  ),
  id: (
    <>
      <rect width={W} height={H} fill="#fff" />
      <rect width={W} height={10} fill="#CE1126" />
    </>
  ),
  jp: (
    <>
      <rect width={W} height={H} fill="#fff" />
      <circle cx={15} cy={10} r={6} fill="#BC002D" />
    </>
  ),
};

/** A five-pointed star of radius `r`, turned `angle` degrees (China's small stars face the big one). */
function star(cx: number, cy: number, r: number, angle = 0, fill = "#FFDE00") {
  const points = Array.from({ length: 10 }, (_, i) => {
    const a = ((i * 36 - 90) * Math.PI) / 180;
    const d = i % 2 === 0 ? r : r * 0.382;
    return `${(cx + d * Math.cos(a)).toFixed(2)},${(cy + d * Math.sin(a)).toFixed(2)}`;
  }).join(" ");
  return <polygon points={points} fill={fill} transform={angle ? `rotate(${angle} ${cx} ${cy})` : undefined} />;
}

export function Flag({ code, className = "h-3.5 w-5" }: { code: FlagCode; className?: string }) {
  return (
    <svg
      viewBox={`0 0 ${W} ${H}`}
      preserveAspectRatio="xMidYMid slice"
      className={`shrink-0 overflow-hidden rounded-[2px] ring-1 ring-black/15 ${className}`}
      aria-hidden
    >
      {FLAGS[code]}
    </svg>
  );
}
