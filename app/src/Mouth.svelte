<script lang="ts">
  import type { Extra, Look, Lips } from "./cast";
  import { shape } from "./mouth";

  /** `open`: de 0, fechada, a 1. */
  let { look, open = 0.2 }: { look: Look; open?: number } = $props();
  const id = $props.id();

  let lips = $derived(look.kind === "lips" ? look : null);
  const CLOSED: Lips = { kind: "lips", color: "" };
  let form = $derived(shape(lips ?? CLOSED, open));
  let { wide, corner, teeth, floor, chin } = $derived(form);
  const has = (lips: Lips, extra: Extra) => lips.extras?.includes(extra) ?? false;
  /** Um número qualquer de 0 a 1, sempre o mesmo para `i`. */
  const chance = (i: number) => Math.abs(Math.sin(i * 127.1 + 311.7) * 43758.5453) % 1;
  const STUBBLE = Array.from({ length: 90 }, (_, i) => ({
    turn: -0.35 + chance(i) * (Math.PI + 0.7),
    far: 1.04 + 0.38 * chance(i + 500),
  }));
  const SPARKLES = [
    { x: 34, y: 30, r: 11 },
    { x: 166, y: 88, r: 9 },
    { x: 158, y: 24, r: 6 },
  ];
  const range = (length: number) => Array.from({ length }, (_, i) => i);

  /** As fileiras de quadrados da boca de videogame, fechada, entreaberta e aberta. */
  const PIXELS: [string[], string[], string[]] = [
    ["..XX...XX..", ".XXXXXXXXX.", "XooooooooXX", ".XXXXXXXXX.", "...XXXXX..."],
    ["..XX...XX..", ".XXXXXXXXX.", "XwwwwwwwwwX", "XoooooooooX", ".XXXXXXXXX.", "...XXXXX..."],
    ["..XX...XX..", ".XXXXXXXXX.", "XwwwwwwwwwX", "XoooooooooX", "XooorrroooX", ".XorrrrroX.", "..XXXXXXX.."],
  ];
  const INKS: Record<string, string> = { X: "#fff4e4", o: "#2b0716", w: "#ffc53d", r: "#e5123f" };
  /** A boca que aparece no telão. */
  const FAR: Lips = { kind: "lips", color: "", wide: 50, top: 13, low: 16, bow: 5, smile: 4 };
  let far = $derived(shape(FAR, open * 0.55));
  let pixels = $derived(PIXELS[open < 0.25 ? 0 : open < 0.6 ? 1 : 2]);
  /** Cada barra do robô sobe de um jeito. */
  const BARS = [0.45, 0.8, 0.6, 1, 0.7, 0.9, 0.5];
  const wave = (open: number) =>
    "M58 62" + range(21).map((i) => `L${62 + i * 4} ${(62 + Math.sin(i * 1.9) * (2 + 26 * open) * Math.sin((i / 20) * Math.PI)).toFixed(1)}`).join("");
</script>

<svg viewBox={lips ? "22 4 156 120" : "14 -14 172 148"} aria-hidden="true" focusable="false">
  {#if lips}
    <defs><clipPath id="{id}-in"><path d={form.inner} /></clipPath></defs>
    {#if has(lips, "beard")}
      <path fill="#2b0716" d="M{100 - wide - 20} {corner - 22}Q{100 - wide - 4} {corner - 26} 100 {corner - 24}Q{100 + wide + 4} {corner - 26} {100 + wide + 20} {corner - 22}Q{100 + wide + 14} {chin + 24} 100 {chin + 28}Q{100 - wide - 14} {chin + 24} {100 - wide - 20} {corner - 22}Z" />
    {/if}
    {#if has(lips, "stubble")}
      <g fill="#2b0716" opacity="0.75">
        {#each STUBBLE as { turn, far } (turn)}
          <circle cx={100 + Math.cos(turn) * (wide + 2) * far} cy={corner + 2 + Math.sin(turn) * (chin - corner + 6 + (far - 1.04) * 22)} r="1.15" />
        {/each}
      </g>
    {/if}
    {#if has(lips, "wrinkles")}
      <g fill="none" stroke="#2b0716" stroke-width="1.6" stroke-linecap="round" opacity="0.55">
        {#each [-1, 1] as side (side)}
          <path d="M{100 + side * (wide + 8)} {corner - 18}q{side * 9} 16 {side * 2} 36" />
          <path d="M{100 + side * (wide + 18)} {corner - 10}q{side * 7} 12 {side * 2} 26" />
          <path d="M{100 + side * 16} {corner - 26}l{side * 2} 8M{100 + side * 28} {corner - 23}l{side * 4} 7M{100 + side * 14} {chin + 5}l{side * 2} 7M{100 + side * 27} {chin + 2}l{side * 4} 6" />
        {/each}
      </g>
    {/if}
    {#if has(lips, "whiskers")}
      <g fill="none" stroke="#5a2a14" stroke-width="2" stroke-linecap="round">
        {#each [-1, 1] as side (side)}
          <path d="M{100 + side * (wide + 8)} {corner - 6}q{side * 20} -12 {side * 42} -12M{100 + side * (wide + 9)} {corner + 1}h{side * 44}M{100 + side * (wide + 8)} {corner + 8}q{side * 20} 10 {side * 40} 14" />
        {/each}
        <path d="M100 {corner - 22}v12" />
      </g>
      <ellipse cx="100" cy={corner - 27} rx="12" ry="8" fill="#5a2a14" />
    {/if}
    {#if has(lips, "milk")}
      <path fill="#fff4e4" d="M{100 - wide + 2} {corner - 5}q4 -19 {wide * 0.52} -18q{wide * 0.44} 9 {wide * 0.9} 0q{wide * 0.44} -1 {wide * 0.52} 18Z" />
    {/if}

    <path fill={lips.color} d={form.outer} />
    <path fill="#2b0716" d={form.inner} />
    <g clip-path="url(#{id}-in)">
      <ellipse cx="100" cy={floor + 8} rx={wide * 0.5} ry={6 + (floor - teeth) * 0.34} fill={lips.color === "#7ee2c1" ? "#3db5f2" : "#ff5d73"} />
      <g fill="#fff4e4">
        {#if lips.teeth === "row" || lips.teeth === "gap" || lips.teeth === "gold"}
          {#each range(8) as i (i)}
            {#if !(lips.teeth === "gap" && i === 4)}
              <rect x={100 + (i - 4) * wide * 0.215 + 0.6} y={teeth - 8} width={wide * 0.215 - 1.2} height={17 + wide * 0.04 - Math.abs(i - 3.5) * 0.9} rx="2.6" fill={lips.teeth === "gold" ? "#ffc53d" : "#fff4e4"} />
            {/if}
          {/each}
        {:else if lips.teeth === "fangs"}
          {#each range(7) as i (i)}
            <path d="M{100 + (i - 3.5) * wide * 0.235} {teeth - 8}h{wide * 0.235}l{-wide * 0.1175} {i === 1 || i === 5 ? 36 : 17}Z" />
          {/each}
        {:else if lips.teeth === "sharp"}
          {#each range(10) as i (i)}
            <path d="M{100 + (i - 5) * wide * 0.18} {corner - 9 + (i - 4.5) ** 2 * -0.15}h{wide * 0.18}l{-wide * 0.09} {19 + (i % 2) * 5}Z" />
            <path d="M{100 + (i - 5) * wide * 0.17} {floor + 9}h{wide * 0.17}l{-wide * 0.085} {-15 - ((i + 1) % 2) * 5}Z" />
          {/each}
        {:else if lips.teeth === "buck"}
          <rect x="88" y={teeth - 6} width="11.4" height="27" rx="3" />
          <rect x="100.6" y={teeth - 6} width="11.4" height="27" rx="3" />
        {:else if lips.teeth === "few"}
          <rect x={100 - wide * 0.46} y={teeth - 6} width="11" height="17" rx="2.5" transform="rotate(5 {100 - wide * 0.4} {teeth})" />
          <rect x={100 + wide * 0.14} y={teeth - 6} width="12" height="20" rx="2.5" transform="rotate(-6 {100 + wide * 0.2} {teeth})" />
          <rect x={100 - wide * 0.1} y={floor - 7} width="10" height="16" rx="2.5" transform="rotate(4 100 {floor})" />
        {:else if lips.teeth === "one"}
          <rect x="95" y={floor - 6} width="10" height="14" rx="3" />
        {/if}
      </g>
    </g>
    {#if has(lips, "gloss")}
      <path d={form.gloss} fill="none" stroke="#fff4e4" stroke-width="4.5" stroke-linecap="round" opacity="0.85" />
      <path d="M{100 - wide * 0.3} {teeth - (lips.top ?? 14) + 6}q5 -3 9 -2" fill="none" stroke="#fff4e4" stroke-width="3" stroke-linecap="round" opacity="0.7" />
    {/if}
    {#if has(lips, "mole")}<circle cx={100 + wide * 0.78} cy={corner - 24} r="3.4" fill="#2b0716" />{/if}
    {#if has(lips, "wart")}
      <circle cx={100 + wide * 0.86} cy={corner - 20} r="7" fill="#3f7d2b" />
    {/if}
    {#if has(lips, "moustache")}
      <path fill="#fff4e4" d="M100 {corner - 20}C88 {corner - 32} 66 {corner - 26} 56 {corner - 12}C50 {corner - 3} 40 {corner - 3} 34 {corner - 10}C38 {corner + 10} 62 {corner + 12} 78 {corner + 1}Q94 {corner - 5} 100 {corner - 7}Q106 {corner - 5} 122 {corner + 1}C138 {corner + 12} 162 {corner + 10} 166 {corner - 10}C160 {corner - 3} 150 {corner - 3} 144 {corner - 12}C134 {corner - 26} 112 {corner - 32} 100 {corner - 20}Z" />
      <path fill="#fff4e4" d="M84 {chin + 4}Q100 {chin + 9} 116 {chin + 4}Q112 {chin + 30} 100 {chin + 34}Q88 {chin + 30} 84 {chin + 4}Z" />
    {/if}
    {#if has(lips, "drool")}
      <path fill="#fff4e4" opacity="0.9" d="M{100 + wide * 0.5} {floor + 9}c-5 9 -5 20 0 22c5 -2 5 -13 0 -22Z" />
    {/if}
    {#if has(lips, "fork")}
      <path fill="none" stroke="#ff5d73" stroke-width="7" stroke-linecap="round" stroke-linejoin="round" d="M100 {floor + 4}v{chin - floor - 4}l-8 9M100 {chin}l8 9" />
    {/if}
    {#if has(lips, "tusks")}
      <g fill="#fff4e4">
        {#each [-1, 1] as side (side)}
          <path d="M{100 + side * wide * 0.66} {corner + 22 + (floor - corner) * 0.5}q{side * 13} -16 {side * 5} -46q{-side * 17} 15 {-side * 19} 42Z" />
        {/each}
      </g>
    {/if}
    {#if has(lips, "stitches")}
      <g stroke="#2b0716" stroke-width="3" stroke-linecap="round">
        {#each [-0.62, -0.38, 0.4, 0.64] as at (at)}
          <path d="M{100 + at * wide - 2} {corner - 13}L{100 + at * wide + 2} {corner + 15 + (floor - corner) * 0.72}" />
        {/each}
        <path fill="none" d="M{100 + wide + 2} {corner - 2}l26 -12M{100 + wide + 8} {corner - 12}l5 11M{100 + wide + 18} {corner - 16}l5 11" />
      </g>
    {/if}
    {#if has(lips, "metal")}
      <defs><clipPath id="{id}-half"><rect x="104" y="0" width="96" height="130" /></clipPath></defs>
      <g clip-path="url(#{id}-half)">
        <path fill="#aebcc4" stroke="#2b0716" stroke-width="3" d={form.outer} />
        <path fill="#2b0716" d={form.inner} />
        <g clip-path="url(#{id}-in)">
          {#each range(5) as i (i)}<rect x={108 + i * 11} y={teeth - 12} width="6.5" height={floor - teeth + 30} fill="#ff5d73" />{/each}
        </g>
      </g>
      <path d="M104 {teeth - 24}V{chin + 6}" stroke="#2b0716" stroke-width="3.5" />
      <g fill="#2b0716"><circle cx="116" cy={teeth - 8} r="2.2" /><circle cx="140" cy={teeth - 1} r="2.2" /><circle cx="116" cy={floor + 23} r="2.2" /></g>
    {/if}
    {#if has(lips, "mic")}
      <g transform="rotate(-40 158 92)">
        <rect x="151" y="106" width="14" height="52" fill="#2b0716" />
        <rect x="140" y="76" width="36" height="34" rx="15" fill="#fff4e4" stroke="#2b0716" stroke-width="4" />
        <path d="M143 88h30M143 98h30" stroke="#2b0716" stroke-width="3" />
      </g>
    {/if}
    {#if has(lips, "smoke")}
      <path fill="none" stroke="#fff4e4" stroke-width="6" stroke-linecap="round" opacity="0.85" d="M{100 + wide * 0.5} {corner - 24}c14 -8 -6 -16 8 -25M{100 + wide * 0.82} {corner - 16}c16 -8 -4 -19 11 -28" />
    {/if}
    {#if has(lips, "sparkle")}
      <g fill="#fff4e4">
        {#each SPARKLES as { x, y, r } (x)}
          <path d="M{x} {y - r}Q{x} {y} {x + r} {y}Q{x} {y} {x} {y + r}Q{x} {y} {x - r} {y}Q{x} {y} {x} {y - r}Z" />
        {/each}
      </g>
    {/if}
    {#if has(lips, "bubbles")}
      <g fill="none" stroke="#fff4e4" stroke-width="3">
        <circle cx="146" cy={44 - open * 8} r="9" /><circle cx="162" cy={20 - open * 6} r="5" /><circle cx="141" cy="16" r="4" /><circle cx="52" cy="30" r="6" />
      </g>
    {/if}
    {#if has(lips, "finger")}
      <g transform="rotate(-8 100 60)" stroke-linecap="round">
        <path fill="#ffd0b8" stroke="#4d1029" stroke-width="3" d="M88 108V34a12 12 0 0 1 24 0V88h20a14 14 0 0 1 14 14v8a16 16 0 0 1 -16 16h-26a16 16 0 0 1 -16 -16Z" />
        <path d="M112 88v20M128 89v17" fill="none" stroke="#4d1029" stroke-width="3" />
        <path fill={lips.color} d="M92 36a8 8 0 0 1 16 0v10a8 5 0 0 1 -16 0Z" />
        <path d="M93 70q7 3 14 0" fill="none" stroke="#4d1029" stroke-width="2" stroke-linecap="round" />
      </g>
    {/if}
  {:else if look.kind === "robot"}
    <rect x="34" y="26" width="132" height="78" rx="12" fill="#fff4e4" stroke="#2b0716" stroke-width="5" />
    <rect x="48" y="40" width="104" height="50" rx="5" fill="#2b0716" />
    {#each BARS as tall, i (i)}
      <rect x={54 + i * 13.6} y={62 - tall * open * 19} width="9.5" height={6 + tall * open * 38} fill="#ffc53d" />
    {/each}
    {#each [[42, 34], [158, 34], [42, 96], [158, 96]] as [x, y] (`${x} ${y}`)}<circle cx={x} cy={y} r="2.6" fill="#2b0716" />{/each}
  {:else if look.kind === "helmet"}
    <path fill="#8d9aa6" stroke="#150208" stroke-width="5" stroke-linejoin="round" d="M46 22Q100 -4 154 22L150 96L100 128L50 96Z" />
    <path fill="#6c7985" d="M100 8Q130 9 154 22L150 96L100 128Z" />
    <path fill="#ffc53d" stroke="#150208" stroke-width="3" d="M94 8h12V120l-6 4l-6 -4Z" />
    <path fill="#ffc53d" stroke="#150208" stroke-width="3" d="M48 34h104l-0.8 17H49Z" />
    <path fill="#150208" d="M58 39h32v6H58ZM110 39h32v6H110Z" />
    <g fill="#150208">
      {#each range(3) as y (y)}{#each range(3) as x (x)}
        <circle cx={61 + x * 12 + y * 1.5} cy={66 + y * 13} r={2.4 + open * 2.8} /><circle cx={139 - x * 12 - y * 1.5} cy={66 + y * 13} r={2.4 + open * 2.8} />
      {/each}{/each}
    </g>
  {:else if look.kind === "screen"}
    <path fill="#2b0716" d="M78 104h44l6 18H72Z" />
    <rect x="36" y="14" width="128" height="94" rx="12" fill="#fff4e4" stroke="#2b0716" stroke-width="5" />
    <rect x="50" y="27" width="100" height="68" rx="9" fill="#123b2f" />
    <path d={wave(open)} fill="none" stroke="#7ee2c1" stroke-width="4" stroke-linejoin="round" stroke-linecap="round" />
  {:else if look.kind === "pixels"}
    {#each pixels as line, y (y)}
      {#each line as mark, x (x)}
        {#if INKS[mark]}<rect x={45 + x * 10} y={60 - pixels.length * 5 + y * 10} width="10.3" height="10.3" fill={INKS[mark]} />{/if}
      {/each}
    {/each}
  {:else if look.kind === "choir"}
    {#each [[52, 72, "#e5123f", 0.9], [148, 72, "#3db5f2", 0.75], [100, 52, "#2b0716", 1]] as [x, y, color, loud] (x)}
      <g fill={String(color)}><ellipse cx={Number(x)} cy={Number(y)} rx="31" ry={17 + 20 * open * Number(loud)} /></g>
      <ellipse cx={Number(x)} cy={Number(y)} rx="20" ry={5 + 20 * open * Number(loud)} fill={color === "#2b0716" ? "#ff5d73" : "#2b0716"} />
      <rect x={Number(x) - 13} y={Number(y) - 5 - 19 * open * Number(loud)} width="26" height="7" rx="2" fill="#fff4e4" />
    {/each}
  {:else if look.kind === "walkie"}
    <rect x="128" y="-14" width="13" height="40" fill="#2b0716" />
    <rect x="52" y="12" width="96" height="106" rx="12" fill="#2b0716" />
    <rect x="64" y="23" width="72" height="20" rx="4" fill="#7ee2c1" />
    <path d="M70 33h{12 + open * 44}" stroke="#2b0716" stroke-width="5" />
    {#each range(5) as i (i)}
      <rect x={66 + (i % 4 === 0 ? 8 : 0)} y={53 + i * 11.5} width={i % 4 === 0 ? 52 : 68} height={4.5 + open * 4} rx="3" fill="#fff4e4" />
    {/each}
  {:else if look.kind === "phone"}
    <path fill="none" stroke="#2b0716" stroke-width="7" d="M168 96c14 8 -6 14 8 22s-4 14 8 20" />
    <rect x="-40" y="44" width="110" height="36" rx="10" fill="#fff4e4" transform="rotate(-14 20 60)" />
    <circle cx="106" cy="66" r="54" fill="#fff4e4" stroke="#2b0716" stroke-width="4" />
    <circle cx="106" cy="66" r="41" fill="none" stroke="#2b0716" stroke-width="2" opacity="0.35" />
    <g fill="#2b0716">
      <circle cx="106" cy="66" r={4 + open * 4} />
      {#each range(6) as i (i)}<circle cx={106 + 15 * Math.cos((i * Math.PI) / 3)} cy={66 + 15 * Math.sin((i * Math.PI) / 3)} r={3.5 + open * 3} />{/each}
      {#each range(12) as i (i)}<circle cx={106 + 30 * Math.cos((i * Math.PI) / 6)} cy={66 + 30 * Math.sin((i * Math.PI) / 6)} r={3 + open * 2.5} />{/each}
    </g>
  {:else if look.kind === "megaphone"}
    <circle cx="100" cy="65" r="62" fill="#e5123f" />
    <circle cx="100" cy="65" r="52" fill="#fff4e4" />
    <circle cx="100" cy="65" r="42" fill="#e5123f" />
    <circle cx="100" cy="65" r="31" fill="#2b0716" />
    <circle cx="100" cy="65" r={9 + open * 16} fill="#ffc53d" />
    <g stroke="#2b0716" stroke-width="6" stroke-linecap="round">
      {#each [-1, 1] as side (side)}<path d="M{100 + side * 72} 32l{side * (8 + 14 * open)} -8M{100 + side * 76} 65h{side * (9 + 14 * open)}M{100 + side * 72} 98l{side * (8 + 14 * open)} 8" />{/each}
    </g>
  {:else if look.kind === "board"}
    <path d="M58 92v40M142 92v40" stroke="#fff4e4" stroke-width="8" />
    <rect x="22" y="14" width="156" height="86" rx="5" fill="#2b0716" stroke="#fff4e4" stroke-width="5" />
    <path fill="#e5123f" d={far.outer} /><path fill="#2b0716" d={far.inner} />
    <defs><clipPath id="{id}-far"><path d={far.inner} /></clipPath></defs>
    <rect clip-path="url(#{id}-far)" x="58" y={far.teeth - 8} width="84" height="18" fill="#fff4e4" />
    <g stroke="#2b0716" stroke-width="2.5">{#each range(12) as i (i)}<path d="M28 {21 + i * 6.5}h144" />{/each}</g>
  {:else if look.kind === "cave"}
    <path fill="#2b0716" d="M18 130Q14 62 46 34Q74 8 108 14Q158 20 176 66Q188 96 184 130Z" />
    <g fill="#8a4b32">
      <path d="M40 38l10 {22 + open * 2}l8 -34ZM66 18l9 {38 - open * 8}l11 -42ZM96 12l7 {28 - open * 6}l10 -29ZM122 14l10 {42 - open * 9}l10 -36ZM150 30l6 {30 - open * 4}l12 -14Z" />
      <path d="M34 131l10 {-26 + open * 6}l12 26ZM70 131l12 {-38 + open * 12}l13 38ZM118 131l11 {-30 + open * 10}l12 30ZM150 131l9 {-22 + open * 4}l12 22Z" />
    </g>
    <path d="M102 {58 - open * 4}c-4 7 -4 12 0 13c4 -1 4 -6 0 -13Z" fill="#3db5f2" />
  {:else if look.kind === "arch"}
    <path fill="#8a2a1c" d="M44 131V66Q46 20 100 -4Q154 20 156 66V131Z" />
    <path fill="#2b0716" d="M56 131V68Q58 30 100 8Q142 30 144 68V131Z" />
    <g stroke="#8a2a1c" stroke-width="5"><path d="M100 8V131M56 76H144" /></g>
    {#each [[63, 48, "#3db5f2"], [105, 48, "#e5123f"], [63, 82, "#ffc53d"], [105, 82, "#7ee2c1"]] as [x, y, color] (`${x} ${y}`)}
      <rect x={Number(x)} y={Number(y)} width="32" height={22 + (y === 82 ? 26 : 0)} fill={String(color)} opacity={0.5 + 0.5 * open} />
    {/each}
  {:else if look.kind === "fan"}
    <circle cx="100" cy="64" r="58" fill="#fff4e4" stroke="#2b0716" stroke-width="5" />
    <g fill="#e5123f">
      {#each range(4) as i (i)}<path transform="rotate({i * 90} 100 64)" d="M100 64C92 40 104 16 128 18C140 34 124 56 100 64Z" />{/each}
    </g>
    <g fill="none" stroke="#2b0716" stroke-width="2"><circle cx="100" cy="64" r="42" /><circle cx="100" cy="64" r="26" />
      {#each range(12) as i (i)}<path transform="rotate({i * 30} 100 64)" d="M100 50V8" />{/each}</g>
    <circle cx="100" cy="64" r="11" fill="#2b0716" />
  {:else if look.kind === "sheet"}
    <path fill="#fff4e4" d="M40 131V62Q42 2 100 0Q158 2 160 62V131L145 118L130 131L115 118L100 131L85 118L70 131L55 118Z" />
    <ellipse cx="80" cy="40" rx="8" ry="11" fill="#1f3a6e" /><ellipse cx="120" cy="40" rx="8" ry="11" fill="#1f3a6e" />
    <ellipse cx="100" cy={76 + open * 4} rx={11 + open * 6} ry={9 + open * 22} fill="#1f3a6e" />
  {/if}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  path,
  ellipse,
  rect,
  circle {
    transition:
      d 0.09s linear,
      ry 0.09s linear,
      height 0.09s linear,
      y 0.09s linear,
      r 0.09s linear;
  }
  @media (prefers-reduced-motion: reduce) {
    path,
    ellipse,
    rect,
    circle {
      transition: none;
    }
  }
</style>
