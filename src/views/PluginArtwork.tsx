export function PluginArtwork({ id }: { id: string }) {
  const colors: Record<string, string> = {
    lattice: "#c3fb64",
    marbls: "#ffac67",
    polyhedra: "#a39aff",
    cumulus: "#77e9df",
  };
  return (
    <svg
      aria-hidden="true"
      className="w-full"
      viewBox="0 0 320 120"
      style={{ background: "#101417", color: colors[id] }}
    >
      {Array.from({ length: 23 }, (_, i) => {
        const x = 17 + i * 13;
        if (id === "lattice")
          return (
            <g key={i}>
              {[0, 1, 2, 3, 4, 5, 6].map((j) => (
                <rect
                  key={j}
                  x={x - 5}
                  y={16 + j * 13}
                  width="10"
                  height="10"
                  rx="2"
                  fill="currentColor"
                  opacity={(i * 3 + j * 7) % 11 < 3 ? 0.9 : 0.13}
                />
              ))}
            </g>
          );
        if (id === "marbls")
          return (
            <circle
              key={i}
              cx={x}
              cy={60 + 29 * Math.sin(i * 0.84)}
              r={3 + (i % 6) * 1.8}
              fill="currentColor"
              opacity={0.35 + (i % 5) * 0.15}
            />
          );
        if (id === "polyhedra")
          return (
            <path
              key={i}
              d="M160 8 232 82 114 102 99 40Z"
              fill="none"
              stroke="currentColor"
              opacity=".65"
              transform={`translate(${(i - 11) * 7} 0) rotate(${i * 3} 160 60)`}
            />
          );
        return (
          <path
            key={i}
            d={`M0 ${32 + i * 2.4} Q65 ${-36 + i * 8} 160 ${80 - i * 2} T320 ${42 + i * 2}`}
            fill="none"
            stroke="currentColor"
            opacity=".65"
          />
        );
      })}
    </svg>
  );
}
