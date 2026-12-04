<script lang="ts">
  // The launcher's own options (not a realm's), opened from the title bar:
  // language and theme (web storage), what happens when the game starts and
  // closes, automatic backups (preferences.json), the launcher in the Steam
  // library (ADR 0033). Each change is saved at once.
  import { api, asCommandError, type CommandError, type Preferences, type SteamStatus } from "../api";
  import { i18n, LOCALES, t, type Locale, type MessageKey } from "../i18n/i18n.svelte";
  import { preferences } from "../preferences.svelte";
  import { isTheme, theme, THEMES, type Theme } from "../theme.svelte";
  import Modal from "./Modal.svelte";
  import Notify from "./Notify.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let error = $state<CommandError | null>(null);
  let saved = $state<string | null>(null);

  /** The on/off preferences (each a checkbox; controller play has its own). */
  type Key = Exclude<
    { [K in keyof Preferences]: Preferences[K] extends boolean ? K : never }[keyof Preferences],
    "controller"
  >;
  const THEME_LABELS: Record<Theme, MessageKey> = {
    dark: "options.themeDark",
    light: "options.themeLight",
    system: "options.themeSystem",
  };
  const PLAY: { key: Key; label: MessageKey; hint: MessageKey }[] = [
    { key: "keepServersRunning", label: "options.keepRunning", hint: "options.keepRunningHint" },
    { key: "hideWhilePlaying", label: "options.hideWhilePlaying", hint: "options.hideWhilePlayingHint" },
  ];
  const BACKUPS: { key: Key; label: MessageKey; hint: MessageKey }[] = [
    { key: "dailyBackup", label: "backups.daily", hint: "backups.dailyHint" },
  ];

  const SECTIONS: { title: MessageKey; items: typeof PLAY }[] = [
    { title: "options.play", items: PLAY },
    { title: "options.backups", items: BACKUPS },
  ];

  /** Linux: which Proton starts the game (empty list elsewhere: no section). */
  let protons = $state<string[]>([]);
  $effect(() => {
    api
      .protons()
      .then((list) => (protons = list))
      .catch(() => {});
  });
  async function changeProton(value: string) {
    error = null;
    saved = null;
    try {
      await preferences.set({ proton: value === "" ? null : value });
      saved = t("options.saved");
    } catch (raw) {
      error = asCommandError(raw);
    }
  }

  /** Controller play (ADR 0036): turning it on downloads its files. */
  let controllerAvailable = $state(false);
  let controllerBusy = $state(false);
  $effect(() => {
    api
      .controllerAvailable()
      .then((available) => (controllerAvailable = available))
      .catch(() => {});
  });
  async function changeController(on: boolean) {
    error = null;
    saved = null;
    controllerBusy = true;
    try {
      await preferences.setController(on);
      saved = t("options.saved");
    } catch (raw) {
      error = asCommandError(raw);
    } finally {
      controllerBusy = false;
    }
  }

  /** The launcher itself in the Steam library, for Game Mode: Linux with Steam only. */
  let steam = $state<SteamStatus | null>(null);
  let steamBusy = $state(false);
  $effect(() => {
    api
      .launcherSteamStatus()
      .then((status) => (steam = status))
      .catch(() => {});
  });
  async function changeSteam(add: boolean) {
    error = null;
    saved = null;
    steamBusy = true;
    try {
      steam = await (add ? api.addLauncherToSteam() : api.removeLauncherFromSteam());
      saved = add ? t("steam.added") : t("steam.removed");
    } catch (raw) {
      error = asCommandError(raw);
    } finally {
      steamBusy = false;
    }
  }

  async function change(key: Key, value: boolean) {
    error = null;
    saved = null;
    try {
      await preferences.set({ [key]: value });
      saved = t("options.saved");
    } catch (raw) {
      error = asCommandError(raw);
    }
  }
</script>

<Modal title={t("options.title")} {onclose} width="560px">
  <h4>{t("options.language")}</h4>
  <!-- A list: any number of languages fits. -->
  <select
    class="languages"
    aria-label={t("nav.language")}
    value={i18n.locale}
    onchange={(e) => (i18n.locale = e.currentTarget.value as Locale)}
  >
    {#each LOCALES as locale (locale.id)}
      <option value={locale.id}>{locale.label}</option>
    {/each}
  </select>
  <h4>{t("options.theme")}</h4>
  <select
    class="theme"
    aria-label={t("options.theme")}
    value={theme.value}
    onchange={(e) => {
      const value = e.currentTarget.value;
      if (isTheme(value)) theme.value = value;
    }}
  >
    {#each THEMES as id (id)}
      <option value={id}>{t(THEME_LABELS[id])}</option>
    {/each}
  </select>
  {#if preferences.value}
    {@const value = preferences.value}
    {#each SECTIONS as section (section.title)}
      <h4>{t(section.title)}</h4>
      {#each section.items as item (item.key)}
        <label class="option">
          <input
            type="checkbox"
            checked={value[item.key]}
            onchange={(e) => void change(item.key, e.currentTarget.checked)}
          />
          <span>
            {t(item.label)}
            <small class="muted">{t(item.hint)}</small>
          </span>
        </label>
      {/each}
    {/each}
    {#if protons.length > 0 || controllerAvailable}
      <h4>{t("options.game")}</h4>
    {/if}
    {#if controllerAvailable}
      <label class="option">
        <input
          type="checkbox"
          class="controller"
          checked={value.controller}
          disabled={controllerBusy}
          onchange={(e) => void changeController(e.currentTarget.checked)}
        />
        <span>
          {controllerBusy ? t("options.controllerDownloading") : t("options.controller")}
          <small class="muted">{t("options.controllerHint")}</small>
        </span>
      </label>
    {/if}
    {#if protons.length > 0}
      {@const chosen = value.proton}
      <label class="field">
        <span>{t("options.proton")}</span>
        <select class="theme" value={chosen ?? ""} onchange={(e) => void changeProton(e.currentTarget.value)}>
          <option value="">{t("options.protonAuto", { name: protons[0] ?? "" })}</option>
          {#each protons as name (name)}
            <option value={name}>{name}</option>
          {/each}
          {#if chosen && !protons.includes(chosen)}
            <option value={chosen}>{t("options.protonMissing", { name: chosen })}</option>
          {/if}
        </select>
        <small class="muted">{t("options.protonHint")}</small>
      </label>
    {/if}
  {:else}
    <p class="muted">{t("modules.loading")}</p>
  {/if}
  {#if steam?.supported}
    <h4>{t("options.steam")}</h4>
    <p class="muted">{steam.added ? t("steam.launcherInLibrary") : t("steam.launcherShort")}</p>
    <div class="row">
      <button class="btn" disabled={steamBusy} title={t("steam.launcherBody")} onclick={() => void changeSteam(true)}>
        {steam.added ? t("steam.update") : t("steam.add")}
      </button>
      {#if steam.added}
        <button class="btn" disabled={steamBusy} onclick={() => void changeSteam(false)}>
          {t("steam.remove")}
        </button>
      {/if}
    </div>
  {/if}
</Modal>
<Notify text={saved} />
<Notify {error} />

<style>
  h4 {
    margin: var(--space-4) 0 var(--space-2);
    color: var(--title);
    font-family: var(--font-display);
    font-weight: normal;
  }

  h4:first-child {
    margin-top: 0;
  }

  .languages,
  .theme {
    min-width: 14rem;
    margin-bottom: var(--space-2);
  }

  .option {
    display: flex;
    gap: var(--space-3);
    align-items: flex-start;
    padding: var(--space-2) 0;
    cursor: pointer;
  }

  .option input {
    margin-top: 0.2em;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    align-items: flex-start;
  }

  .option span {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
</style>
