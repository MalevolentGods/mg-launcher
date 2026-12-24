export function GameArtwork({ id }: { id: string }) {
  const sea = id === "aegean-cities",
    tank = id === "heavy-ordnance",
    grove = id === "dans-grove";
  const [light, dark] = sea
    ? ["#85e5dd", "#114461"]
    : tank
      ? ["#ffac62", "#7c2830"]
      : grove
        ? ["#b9e993", "#125153"]
        : ["#ac88f3", "#262052"];
  return (
    <svg aria-hidden="true" viewBox="0 0 320 150" className="w-full">
      <defs>
        <linearGradient id={id} x2="0" y2="1">
          <stop stopColor={dark} />
          <stop offset="1" stopColor={light} />
        </linearGradient>
      </defs>
      <rect width="320" height="150" fill={`url(#${id})`} />
      <circle
        cx={grove ? 234 : sea ? 225 : 88}
        cy="70"
        r={sea || grove ? 37 : 49}
        fill={tank ? "#ffda8e" : sea || grove ? "#f9f0bd" : "#cfb1fc"}
      />
      {sea ? (
        <g fill="#103748">
          <path
            opacity=".5"
            d="M0 112L65 73 113 101 187 86 225 104 283 79 320 89V121H0Z"
          />
          <path d="M0 127L80 109 111 92 153 97 205 122 320 130V150H0Z" />
          <path
            fill="#ffefd4"
            d="M57 59l61-25 61 25zM62 62h112v6H62zM61 100h114v6H61zM56 108h124v6H56z"
          />
          {[68, 87, 106, 125, 144, 161].map((x) => (
            <rect key={x} x={x} y="69" width="8" height="31" fill="#ffe0b5" />
          ))}
          <path
            stroke="#73cacf"
            strokeWidth="3"
            d="M184 124h72m-45 10h78m-102 9h48M0 134h69"
          />
        </g>
      ) : grove ? (
        <g>
          <path
            fill="#458873"
            d="M0 88Q51 58 122 85T258 81Q298 64 320 68V150H0Z"
          />
          <path fill="#226158" d="M0 84Q53 78 144 107T320 82V150H0Z" />
          <path fill="#103e3e" d="M0 111Q70 94 168 118T320 105V150H0Z" />
          <path
            fill="#102e33"
            d="M48 118Q85 107 81 81L46 54L86 72L99 34L99 78L146 52L104 91Q100 108 134 119L96 113L85 126L82 113Z"
          />
          <path
            fill="#154b42"
            d="M16 57Q14 32 48 30Q58 4 95 10Q127 4 139 28Q176 26 177 53Q168 72 133 61Q116 74 88 59Q68 69 50 61Q22 72 16 57Z"
          />
          <path
            fill="#227058"
            d="M16 57Q14 32 48 30Q58 4 95 10Q127 4 139 28Q176 26 177 53Q156 37 131 45Q110 33 90 46Q63 36 49 50Q33 46 16 57Z"
          />
          <path
            fill="#8bc969"
            d="M48 30Q58 4 95 10Q127 4 139 28Q116 16 101 25Q72 16 48 30Z"
          />
          {[
            [43, 55],
            [72, 38],
            [116, 51],
            [150, 43],
          ].map(([x, y]) => (
            <circle key={x} cx={x} cy={y} r="4" fill="#ffad62" />
          ))}
          {[
            [154, 91],
            [197, 106],
            [242, 89],
          ].map(([x, y], i) => (
            <g
              key={x}
              transform={`translate(${x} ${y})`}
              fill={["#ffdc81", "#afffea", "#e0ff90"][i]}
            >
              <path d="M0-8Q-10-9-10-16Q-2-16 0-10Q2-19 10-19Q10-9 0-8M-10 1A10 10 0 1 1 10 1Q10 11-5 14L-2 10Q-10 9-10 1Z" />
              <path
                stroke="#103e3e"
                strokeWidth="2.5"
                strokeLinecap="round"
                d="M-3 0v2m6-2v2"
              />
            </g>
          ))}
          <path
            fill="#fffbb1"
            d="M191 48l2 6 5 2-5 2-2 6-2-6-5-2 5-2ZM277 78l2 5 4 2-4 1-2 5-1-5-5-1 5-2ZM127 88l1 4 4 1-4 1-1 4-1-4-4-1 4-1Z"
          />
        </g>
      ) : tank ? (
        <g fill="#321f29">
          <path
            opacity=".5"
            d="M0 90L60 59 117 94 184 79 217 91 320 64V150H0Z"
          />
          <path d="M0 93Q54 126 160 114T320 104V150H0Z" />
          <path d="M121 98h115l-16 18h-80zM134 87h86l16 9H122zM155 85l8-16h36l13 16zM165 72l-71-29-2 6 70 29z" />
          {[146, 168, 190, 212].map((x) => (
            <circle key={x} cx={x} cy="106" r="6" fill="#995443" />
          ))}
        </g>
      ) : (
        <g>
          {Array.from({ length: 42 }, (_, i) => (
            <circle
              key={i}
              cx={(i * 107) % 320}
              cy={(i * i * 31) % 147}
              r={i % 3 === 0 ? 1.4 : 0.7}
              fill="white"
            />
          ))}
          <ellipse
            cx="88"
            cy="70"
            rx="88"
            ry="11"
            fill="none"
            stroke="#f1cdfc"
            strokeWidth="5"
            transform="rotate(-21 88 70)"
          />
          <path d="M123 113l162-79-61 61-41-4-34 21 9-20z" fill="#f8ecfa" />
          <path d="M158 93L285 34 184 94l-36 19z" fill="#4d386e" />
          <path d="M134 108l-85 42h54l46-39z" fill="#9ef7ff" />
        </g>
      )}
    </svg>
  );
}
