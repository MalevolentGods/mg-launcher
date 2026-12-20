import { useId } from "react";
import type { ProductData } from "../bridge/models";

// Local vector covers for the three isolated pilots. Catalog text never becomes markup.
export function Artwork({ product }: { product: ProductData }) {
  const key = useId().replaceAll(":", "");
  const ids = (n: string) => "url(#" + key + n + ")";
  if (product.id === "fixture-score")
    return (
      <svg
        aria-hidden
        className="art"
        viewBox="0 0 900 360"
        preserveAspectRatio="xMidYMid slice"
      >
        <defs>
          <linearGradient id={key + "sky"} x1="0" y1="0" x2="0.9" y2="0.75">
            <stop stopColor="#101c22" />
            <stop offset=".65" stopColor="#1d4d45" />
            <stop offset="1" stopColor="#73a56e" />
          </linearGradient>
          <linearGradient id={key + "sun"} x2="0" y2="1">
            <stop stopColor="#fffeb6" />
            <stop offset="1" stopColor="#d6ff40" />
          </linearGradient>
          <linearGradient id={key + "shade"}>
            <stop stopColor="#0c1619" />
            <stop offset=".3" stopColor="#0c181b" stopOpacity=".94" />
            <stop offset=".66" stopColor="#102024" stopOpacity="0" />
          </linearGradient>
        </defs>
        <path fill={ids("sky")} d="M0 0h900v360H0z" />
        {Array.from({ length: 85 }, (_, i) => (
          <circle
            key={i}
            cx={(i * 173) % 900}
            cy={(i * i * 93) % 213}
            r={i % 6 === 0 ? 1 : 0.5}
            fill="#d3ffdf"
            opacity=".6"
          />
        ))}
        <circle cx="667" cy="161" r="118" fill={ids("sun")} />
        {[137, 151, 167, 186, 208, 232].map((y, i) => (
          <path
            key={y}
            stroke="#36674a"
            strokeWidth={1 + i * 1.4}
            d={`M542 ${y}h250`}
          />
        ))}
        <path
          fill="#396758"
          d="M0 290L340 105 528 210 573 170 653 221 707 181 748 204 858 107 900 129V360H0Z"
        />
        <path
          fill="#153836"
          d="M0 290L306 92 437 185 511 126 592 213 686 250 829 158 900 111V360H0Z"
        />
        <path
          fill="#0c1a20"
          d="M0 300L358 128 475 225 533 193 624 251 709 260 900 146V360H0Z"
        />
        {Array.from({ length: 24 }, (_, i) => (
          <path
            key={i}
            d={`M347 ${123 + i * 12} L475 ${224 + i * 7} 533 ${193 + i * 10} 624 ${251 + i * 5} 709 ${260 + i * 5} 900 ${146 + i * 13}`}
            fill="none"
            stroke="#94df89"
            opacity=".31"
          />
        ))}
        <path d="M0 360L632 250H679L900 360Z" fill="#13252c" />
        {Array.from({ length: 15 }, (_, i) => (
          <path
            key={i}
            d={`M${632 + i * 3.3} 250 L${i * 65} 360`}
            stroke="#88f69a"
            strokeWidth=".75"
            opacity=".65"
          />
        ))}
        {[253, 258, 266, 279, 300, 334].map((y) => (
          <path
            key={y}
            d={`M${632 - (y - 250) * 5.73} ${y}H${679 + (y - 250) * 2.01}`}
            stroke="#80e8a6"
            opacity=".6"
          />
        ))}
        <g fill="#f6ff87">
          <path d="m806 46 2 10 10 2-10 2-2 10-2-10-10-2 10-2Z" />
          <path d="m523 82 1 6 6 1-6 1-1 6-1-6-6-1 6-1Z" />
        </g>
        <path fill={ids("shade")} d="M0 0h900v360H0z" />
      </svg>
    );
  const audio = product.category === "plugin";
  return (
    <svg
      aria-hidden
      className="art"
      viewBox="0 0 220 180"
      preserveAspectRatio="xMidYMid slice"
    >
      <rect width="220" height="180" fill={audio ? "#481d36" : "#222860"} />
      {Array.from({ length: 35 }, (_, i) =>
        audio ? (
          <path
            key={i}
            d={`M-10 ${42 + i * 3} Q42 ${-78 + i * 8} 96 ${98 + i} T230 ${115 - i * 2}`}
            fill="none"
            stroke={i % 3 === 0 ? "#ffbe84" : "#fa708e"}
            strokeWidth="1.8"
          />
        ) : (
          <rect
            key={i}
            x={14 + i * 2.4}
            y={-6 + i * 2.4}
            width={192 - i * 4.8}
            height={192 - i * 4.8}
            rx="18"
            fill="none"
            stroke={i % 3 === 0 ? "#c5deff" : "#8788ff"}
            strokeWidth="2"
            transform={`rotate(${i * 3} 110 90)`}
          />
        ),
      )}
    </svg>
  );
}
