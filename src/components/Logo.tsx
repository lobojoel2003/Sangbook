export function LogoMark({ size = 34, className }: { size?: number; className?: string }) {
  return <img src="/sangbook.svg" width={size} height={size} alt="" className={className} draggable={false} />;
}

/** A single ginseng leaflet prong, used as a soft background ornament. */
export function LeafArt({ className }: { className?: string }) {
  const leaf = (a: number, l: number, w: number) => (
    <path
      key={a}
      transform={`rotate(${a})`}
      d={`M0,0 C${0.3 * w},${-0.18 * l} ${1.08 * w},${-0.42 * l} ${0.92 * w},${-0.76 * l} C${0.8 * w},${-0.95 * l} ${0.28 * w},${-l} 0,${-1.04 * l} C${-0.28 * w},${-l} ${-0.8 * w},${-0.95 * l} ${-0.92 * w},${-0.76 * l} C${-1.08 * w},${-0.42 * l} ${-0.3 * w},${-0.18 * l} 0,0Z`}
    />
  );
  return (
    <svg viewBox="-260 -260 520 420" className={className} aria-hidden="true">
      <g fill="currentColor">{[leaf(-118, 96, 40), leaf(118, 96, 40), leaf(-56, 158, 60), leaf(56, 158, 60), leaf(0, 182, 66)]}</g>
    </svg>
  );
}
