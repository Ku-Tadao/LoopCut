<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import CropOverlay from './CropOverlay.svelte'
  import { cannotPlay, forgetPreview, preview } from './preview.svelte'
  import { app, loopSelected, onPause, player, sourceUrl, togglePlay } from './state.svelte'

  let video: HTMLVideoElement
  let stageWidth = $state(0)
  let stageHeight = $state(0)
  let videoWidth = $state(0)
  let videoHeight = $state(0)
  // The picture as it is shown (rotation applied, and the preview copy's own size when that plays);
  // the source's facts stand in until the webview has read the video.
  const picture = $derived(
    videoWidth && videoHeight
      ? { w: videoWidth, h: videoHeight }
      : { w: app.opened?.facts.width ?? 0, h: app.opened?.facts.height ?? 0 },
  )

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
 <div class="frame" bind:clientWidth={stageWidth} bind:clientHeight={stageHeight}>
  <!-- Rotation is applied by the webview, so a phone recording stands upright. -->
  <!-- svelte-ignore a11y_media_has_caption -->
  <video
    bind:this={video}
    bind:videoWidth
    bind:videoHeight
    src={preview.url ?? sourceUrl()}
    onclick={togglePlay}
    onplay={() => (player.playing = true)}
    onpause={onPause}
    onerror={cannotPlay}
    onloadedmetadata={() => video.videoWidth === 0 && cannotPlay()}
    playsinline
  ></video>
  <CropOverlay stage={{ w: stageWidth, h: stageHeight }} {picture} />
  {#if preview.preparingFor}
    <div class="preparing" role="status">Preparing preview…</div>
  {/if}
 </div>
</div>

<style>
  .stage {
    min-height: 0;
    min-width: 0;
    padding: 22px;
    overflow: hidden;
    background: var(--stage);
  }
  .frame {
    position: relative;
    width: 100%;
    height: 100%;
  }
  .preparing {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--mu);
    background: #0b0c0dcc;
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
