export function ApplicationArtwork({ id }: { id: string }) {
  if (id === "malevolent-mucs") return <MucsArtwork />;
  return (
    <svg viewBox="0 0 320 150" aria-hidden="true" className="w-full">
      <rect width="320" height="150" fill="#132645" />
      <path d="M0 120L180 0H320V30L140 150H0Z" fill="#214474" />
      <rect x="78" y="40" width="140" height="90" rx="10" fill="#437bc2" />
      <rect x="102" y="20" width="140" height="90" rx="10" fill="#b6ecff" />
      <path
        stroke="#214474"
        strokeWidth="5"
        strokeLinecap="round"
        d="M116 33h1m10 0h1m10 0h1M118 57h57m-57 14h97m-97 14h72"
      />
    </svg>
  );
}

// Stem order and colours follow Malevolent Mucs' mixer.
const stems = [
  ["#b9f03e", [2, 4, 8, 12, 7, 4, 6, 10, 6, 3, 2, 4, 3, 2, 1, 2, 1, 1]],
  ["#ff7d93", [2, 12, 6, 3, 2, 1, 2, 8, 3, 2, 1, 2, 12, 5, 3, 2, 6, 2]],
  ["#ffb04a", [2, 4, 7, 9, 10, 9, 7, 4, 2, 3, 6, 9, 10, 9, 7, 4, 2, 1]],
  ["#b9a2ff", [2, 5, 3, 9, 5, 8, 4, 2, 5, 4, 8, 6, 11, 7, 4, 3, 5, 2]],
] as const;

function MucsArtwork() {
  return (
    <svg viewBox="0 0 320 150" aria-hidden="true" className="w-full">
      <title>Malevolent Mucs stem splitter</title>
      <rect width="320" height="150" fill="#1d1022" />
      <circle cx="140" cy="75" r="90" fill="#2b1932" />
      <circle cx="140" cy="75" r="66" fill="#42254d" />
      <g strokeLinecap="round" fill="none">
        <path stroke="#f6eef5" strokeWidth="2" d="M0 75H98" />
        {[3, 7, 4, 14, 9, 24, 32, 17, 8, 12, 21, 10, 5, 3].map((h, i) => (
          <path
            key={i}
            stroke="#f6eef5"
            strokeWidth="4"
            d={`M${4 + i * 5} ${75 - h}v${2 * h}`}
          />
        ))}
        {stems.map(([color, bars], i) => {
          const y = 30 + i * 30;
          return (
            <g key={color} stroke={color}>
              <path
                strokeWidth="2"
                d={`M184 75C218 75 205 ${y} 239 ${y}H320`}
              />
              {bars.map((h, j) => (
                <path
                  key={j}
                  strokeWidth="2.5"
                  d={`M${244 + j * 4.3} ${y - h}v${2 * h}`}
                />
              ))}
            </g>
          );
        })}
      </g>
      {/* Muck mascot adapted from the app's Source/App/ui/monster.cpp. */}
      <g transform="translate(70 30) scale(.2)">
        <path
          fill="#b9f03e"
          d="M20 330C0 190 60 20 200 26c50 2 70 30 150 28S470 14 530 30c120 32 166 180 150 306-4 30-6 74-30 74s-20-46-44-46-16 62-46 62-22-56-48-56-20 34-46 34-20-32-46-32-18 58-48 58-24-60-48-60-20 38-46 38-18-40-42-40-20 48-46 48-22-50-46-50-16 36-40 36S24 370 20 330z"
        />
        <path
          fill="#1d1022"
          d="M190 66l108 44a56 46 0 0 1-108-44zM510 66l-108 44a56 46 0 0 0 108-44z M80 184q270 44 540 0q26 150-60 166q-210 26-420 0q-86-16-60-166z"
        />
        <path
          fill="#f6eef5"
          d="M106 187L150 193Q140 212 128 225Q116 212 106 187z M160 194L212 199Q200 225 186 244Q172 225 160 194z M252 202L288 204Q280 218 270 228Q260 218 252 202z M332 205L368 205Q360 219 350 228Q340 219 332 205z M412 204L448 202Q440 218 430 228Q420 218 412 204z M488 199L540 194Q528 225 514 244Q500 225 488 199z M550 193L594 187Q584 212 572 225Q560 212 550 193z"
        />
        <path
          fill="#ff7d93"
          d="M218 359q30-72 112-52q68-40 138 54q-120 8-250-2Z"
        />
      </g>
    </svg>
  );
}
