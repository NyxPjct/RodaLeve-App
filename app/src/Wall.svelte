<script lang="ts">
  import { show } from "./keys";
  import type { Role } from "./cast";
  import { words } from "./language.svelte";
  import Mouth from "./Mouth.svelte";

  export type Poster = { id: string; name: string; role: Role; favorite: boolean; key: string | undefined };
  let { posters, chosen, onchoose }: { posters: Poster[]; chosen: string; onchoose: (id: string) => void } = $props();
</script>

<ul>
  {#each posters as { id, name, role, favorite, key } (id)}
    <li>
      <button
        aria-pressed={id === chosen}
        style:background-color={role.ground}
        style:color={role.ink}
        onclick={() => onchoose(id)}
      >
        <span class="mouth"><Mouth look={role.look} open={id === chosen ? 0.7 : 0.18} /></span>
        <span
          class="name"
          style:font-stretch="{Math.max(role.width, 66)}%"
          style:font-weight={Math.max(role.weight, 420)}
          style:font-size="{1.25 * (100 / Math.max(role.width, 66)) ** 0.6}rem">{name}</span
        >
        {#if favorite || key}
          <span class="marks">
            {#if favorite}<span><span class="star" aria-hidden="true">★</span><span class="only-read">{words().favorite}</span
                ></span
              >{/if}
            {#if key}<span>{show(key)}</span>{/if}
          </span>
        {/if}
      </button>
    </li>
  {/each}
</ul>

<style>
  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr));
  }
  button {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 0.5rem;
    width: 100%;
    height: 11rem;
    padding: 0.75rem;
    border: 0;
    border-radius: 0;
    overflow: hidden;
    text-align: left;
  }
  button:hover:enabled {
    filter: brightness(1.07);
  }
  .mouth {
    flex: 1;
    min-height: 0;
  }
  button :global(svg) {
    transition: transform 0.16s;
  }
  button:hover :global(svg),
  [aria-pressed="true"] :global(svg) {
    transform: scale(1.06);
  }
  .name {
    position: relative;
    font-family: "Anybody Variable", sans-serif;
    line-height: 1;
  }
  /* A escolhida está com a moldura da cor do dente. */
  [aria-pressed="true"]::after {
    content: "";
    position: absolute;
    inset: 0;
    border: 5px solid var(--dente);
    box-shadow: inset 0 0 0 3px var(--garganta);
  }
  button:focus-visible {
    outline-offset: -6px;
    outline-color: var(--garganta);
    box-shadow: inset 0 0 0 3px var(--ouro);
  }
  .marks {
    position: absolute;
    top: 0.625rem;
    left: 0.75rem;
    right: 0.75rem;
    display: flex;
    justify-content: space-between;
    font-size: 0.8125rem;
    line-height: 1.2;
  }
  .star {
    font-size: 1rem;
  }
  .only-read {
    position: absolute;
    clip-path: inset(50%);
    width: 1px;
    height: 1px;
    overflow: hidden;
  }
  @media (prefers-reduced-motion: reduce) {
    button :global(svg) {
      transition: none;
    }
  }
</style>
