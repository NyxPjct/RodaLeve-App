<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "./api";
  import type { Mine, Progress, Voice } from "./api";
  import { cast, roleOf, type Group, type Role } from "./cast";
  import { explain, speak, words } from "./language.svelte";
  import Maker from "./Maker.svelte";
  import Settings from "./Settings.svelte";
  import Stage from "./Stage.svelte";
  import Update from "./Update.svelte";
  import Wall, { type Poster } from "./Wall.svelte";

  type Tab = Group | "all" | "favorites" | "mine";
  const TABS: Tab[] = ["all", "people", "creatures", "machines", "places", "favorites", "mine"];

  let voice = $state.raw<Voice | null>(null);
  let tab = $state<Tab>("all");
  let page = $state<"wall" | "settings" | "maker">("wall");
  /** De onde parte a voz que a pessoa está criando, e como ela está ficando. */
  let from = $state.raw<Mine | string>("normal");
  let draftRole = $state.raw(roleOf("normal"));
  let draftName = $state("");
  let busy = $state<"change" | "install" | "remove" | null>(null);
  let progress = $state<Progress | null>(null);
  let error = $state.raw<unknown>(null);
  let side = $state<HTMLElement>();

  let mine = $derived(voice?.mine.find((one) => one.id === voice?.voice));
  let role = $derived(roleOf(mine?.look ?? voice?.voice ?? "normal"));
  let text = $derived(words());
  const nameOf = (role: Role) => text.voices[role.id].name;
  let posters = $derived.by((): Poster[] => {
    if (!voice) return [];
    const { favorites, keys } = voice;
    const poster = (id: string, name: string, role: Role): Poster => ({
      id,
      name,
      role,
      favorite: favorites.includes(id),
      key: keys[id],
    });
    const own = voice.mine.map((one) => poster(one.id, one.name, roleOf(one.look)));
    const ready = cast.map((role) => poster(role.id, nameOf(role), role));
    if (tab === "mine") return own;
    if (tab === "all") return [...own, ...ready];
    if (tab === "favorites") return [...own, ...ready].filter((one) => one.favorite);
    return ready.filter((one) => one.role.group === tab);
  });

  function show(now: Voice) {
    speak(now.language);
    voice = now;
  }
  const look = () =>
    api.voice().then(show, (reason) => {
      error = reason;
    });
  /** Faz o pedido e mostra como ficou. */
  async function act(doing: () => Promise<Voice>, as: typeof busy = "change") {
    error = null;
    // Trocar de voz ou de língua no meio de uma instalação não faz a tela esquecer dela.
    const first = busy === null;
    if (first) {
      progress = null;
      busy = as;
    }
    try {
      show(await doing());
    } catch (reason) {
      error = reason;
      await look();
    }
    if (first) busy = null;
  }

  onMount(() => {
    void look();
    const stops = [api.onVoice(look), api.onProgress((now) => (progress = now))];
    // O programa avisa quando algo muda. Os microfones ligados e desligados, não.
    const timer = setInterval(() => document.hidden || busy || void look(), 2_000);
    return () => {
      clearInterval(timer);
      for (const stop of stops) void stop.then((off) => off());
    };
  });

  function go(to: typeof page) {
    page = to;
    error = null;
    if (side) side.scrollTop = 0;
  }
  async function choose(id: string) {
    await act(() => api.chooseVoice(id));
    // Com uma frase gravada, cada voz se apresenta com ela.
    if (voice?.phrase === "ready" && !voice.live && !voice.hearing && !error) await act(api.playPhrase);
  }
  function make(start: Mine | string) {
    from = start;
    go("maker");
  }
</script>

{#if voice}
  <main>
    <Stage
      {voice}
      role={page === "maker" ? draftRole : role}
      name={page === "maker" ? draftName : (mine?.name ?? nameOf(role))}
      about={page === "maker"
        ? text.startingFrom(nameOf(draftRole))
        : mine
          ? text.madeFrom(nameOf(role))
          : text.voices[role.id].about}
      making={page === "maker"}
      mine={mine !== undefined}
      {busy}
      {progress}
      {error}
      onvoice={show}
      onlanguage={() => act(() => api.setLanguage(voice?.language === "pt" ? "en" : "pt"))}
      onturn={() => act(() => api.setVoice(!voice?.on))}
      oninstall={() => act(api.installCable, "install")}
      onhear={() => act(() => api.hearVoice(!voice?.hearing))}
      onfavorite={() => act(() => api.setFavorite(voice!.voice, !voice!.favorites.includes(voice!.voice)))}
      ontone={(tone) => act(() => api.setTone(tone))}
      onrecord={() => act(api.recordPhrase)}
      onplay={() => act(api.playPhrase)}
      onstop={() => act(api.stopPhrase)}
      onedit={() => mine && make(mine)}
      onsettings={() => go("settings")}
      onforget={() => act(() => api.forgetVoice(voice!.voice))}
    />
    <div class="side">
      <nav aria-label={text.sideLabel}>
        {#if page === "wall"}
          <div class="tabs">
            {#each TABS as id (id)}
              <button aria-pressed={tab === id} onclick={() => (tab = id)}>{text.tabs[id]}</button>
            {/each}
          </div>
          <button class="main" onclick={() => make(mine ? mine.look : (voice?.voice ?? "normal"))}>
            {text.createVoice}
          </button>
        {:else}
          <button onclick={() => go("wall")}>{text.backToVoices}</button>
        {/if}
      </nav>
      <div class="page" bind:this={side}>
        {#if page === "maker"}
          <Maker
            {from}
            onrole={(role) => (draftRole = role)}
            onname={(name) => (draftName = name)}
            onkeep={(now) => {
              show(now);
              go("wall");
            }}
            onclose={() => go("wall")}
          />
        {:else if page === "settings"}
          <Settings
            {voice}
            busy={busy === "remove"}
            onvoice={show}
            onremove={() => act(api.removeCable, "remove")}
          />
        {:else if posters.length > 0}
          <Wall {posters} chosen={voice.voice} onchoose={choose} />
        {:else if tab === "mine"}
          <div class="empty">
            <h2>{text.noMine.title}</h2>
            <p>{text.noMine.text}</p>
            <button class="main" onclick={() => make(voice?.voice ?? "normal")}>{text.createVoice}</button>
          </div>
        {:else}
          <div class="empty">
            <h2>{text.noFavorites.title}</h2>
            <p>{text.noFavorites.text}</p>
          </div>
        {/if}
      </div>
      <Update />
    </div>
  </main>
{:else if error}
  <p class="error" role="alert">{explain(error)}</p>
{/if}

<style>
  main {
    display: grid;
    grid-template-columns: minmax(21rem, 41%) 1fr;
    height: 100vh;
  }
  .side {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  nav {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.75rem 1.25rem;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    margin-left: -0.5625rem;
  }
  nav > button {
    flex: none;
  }
  .tabs button {
    min-height: 2.25rem;
    padding: 0.25rem 0.5625rem;
    font-size: 0.9375rem;
    border: 0;
    border-radius: 0.5rem;
    color: var(--fraco);
  }
  .tabs [aria-pressed="true"] {
    background: var(--dente);
    color: var(--garganta);
  }
  .tabs [aria-pressed="true"]:hover {
    background: var(--dente);
  }
  .page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .empty {
    display: grid;
    justify-items: start;
    gap: 0.875rem;
    max-width: 32rem;
    padding: 2.5rem 1.25rem;
  }
  .empty h2 {
    font-size: 1.75rem;
    font-weight: 820;
  }
  .empty p {
    color: var(--fraco);
  }
  .error {
    margin: 2rem;
  }
</style>
