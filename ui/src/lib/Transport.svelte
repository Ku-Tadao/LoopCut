<script lang="ts">
  import { NUDGES } from './edit'
  import Icon from './Icon.svelte'
  import { app, nudgeSelected, player, press, selectedClip, step, togglePlay } from './state.svelte'
  import { formatTime } from './timeline'

  const clip = $derived(selectedClip())
  const sign = (seconds: number) => (seconds > 0 ? '+' : '−') + Math.abs(seconds)
</script>

<div class="transport">
  <button class="ib" title="Back one frame (,)" aria-label="Back one frame" onclick={press(() => step(-1))}><Icon name="prev" /></button>
  <button class="play" title="Play or pause (Space)" aria-label={player.playing ? 'Pause' : 'Play'} onclick={press(togglePlay)}>
    <Icon name={player.playing ? 'pause' : 'play'} />
  </button>
  <button class="ib" title="Forward one frame (.)" aria-label="Forward one frame" onclick={press(() => step(1))}><Icon name="next" /></button>
  <div class="time">{formatTime(player.time)} <span>/ {formatTime(app.opened!.facts.length)}</span></div>
  <span class="gap"></span>
  {#if clip}
    {#each ['in', 'out'] as const as edge (edge)}
      <div class="nudge" role="group" aria-label="Move the {edge} point">
        {#each NUDGES.filter((s) => s < 0) as seconds (seconds)}
          <button onclick={press(() => nudgeSelected(edge, seconds))}>{sign(seconds)}</button>
        {/each}
        <b title="{edge === 'in' ? 'I' : 'O'} sets it at the playhead"><em>{edge}</em>{formatTime(clip[edge])}</b>
        {#each NUDGES.filter((s) => s > 0) as seconds (seconds)}
          <button onclick={press(() => nudgeSelected(edge, seconds))}>{sign(seconds)}</button>
        {/each}
      </div>
    {/each}
  {:else}
    <span class="hint">Drag on the timeline to cut a clip · click to seek · scroll to zoom</span>
  {/if}
</div>

<style>
  .transport {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 50px;
    padding: 0 14px;
  }
  .play {
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    border-radius: var(--rad);
    background: var(--ac);
    color: var(--ink);
    transition: transform 0.08s;
  }
  .play:active {
    transform: scale(0.93);
  }
  .time {
    margin-left: 10px;
    font: 500 20px var(--num);
    letter-spacing: -0.01em;
    white-space: nowrap;
  }
  .time span {
    color: var(--mu);
    font-weight: 400;
    font-size: 13px;
  }
  .gap {
    flex: 1;
  }
  .hint {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--mu);
  }
  .nudge {
    display: flex;
    align-items: center;
    gap: 1px;
    padding: 3px;
    border: 1px solid var(--ln);
    border-radius: var(--rad);
    background: var(--bg);
    font: 600 11px var(--num);
  }
  .nudge button {
    padding: 5px 8px;
    border: 0;
    border-radius: var(--rad-s);
    background: none;
    color: var(--mu);
  }
  .nudge button:hover {
    background: var(--r);
    color: var(--tx);
  }
  .nudge b {
    padding: 5px 10px;
    font-weight: 600;
  }
  .nudge em {
    margin-right: 7px;
    font-style: normal;
    font-size: 10px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ac);
  }
</style>
