<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { cannotPlay, forgetPreview, preview } from './preview.svelte'
  import { app, loopSelected, onPause, player, sourceUrl, togglePlay } from './state.svelte'

  let video: HTMLVideoElement

  // A new source brings its own picture: the old source's preview copy has no more use. Derived,
  // so that the project being read again (an edit to its file) does not count as a new source.
  const sourcePath = $derived(app.opened?.sourcePath)
  $effect(() => {
    void sourcePath
    untrack(forgetPreview)
  })

  onMount(() => {
    player.video = video
    // The playhead follows the picture. A frame-by-frame loop is smoother than `timeupdate`.
    let frame = requestAnimationFrame(function tick() {
      if (!video.seeking) player.time = video.currentTime
      loopSelected()
      frame = requestAnimationFrame(tick)
    })
    return () => {
      cancelAnimationFrame(frame)
      player.video = null
    }
  })
</script>

<div class="stage">
  <!-- Rotation is applied by the webview, so a phone recording stands upright. -->
  <!-- svelte-ignore a11y_media_has_caption -->
  <video
    bind:this={video}
    src={preview.url ?? sourceUrl()}
    onclick={togglePlay}
    onplay={() => (player.playing = true)}
    onpause={onPause}
    onerror={cannotPlay}
    onloadedmetadata={() => video.videoWidth === 0 && cannotPlay()}
    playsinline
  ></video>
  {#if preview.preparingFor}
    <div class="preparing" role="status">Preparing preview…</div>
  {/if}
</div>

<style>
  .stage {
    position: relative;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
    background: #000;
  }
  .preparing {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: #000c;
  }
  video {
    /* Fill the stage whatever the picture's shape; object-fit keeps it whole. A tall vertical
       recording must not grow the stage, so the video does not take part in its sizing. */
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    cursor: pointer;
  }
</style>
