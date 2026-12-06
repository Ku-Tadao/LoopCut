<script lang="ts">
  import { onMount } from 'svelte'
  import { app, player, sourceUrl, togglePlay } from './state.svelte'

  let video: HTMLVideoElement

  onMount(() => {
    player.video = video
    // The playhead follows the picture. A frame-by-frame loop is smoother than `timeupdate`.
    let frame = requestAnimationFrame(function tick() {
      if (!video.seeking) player.time = video.currentTime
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
    src={sourceUrl()}
    onclick={togglePlay}
    onplay={() => (player.playing = true)}
    onpause={() => (player.playing = false)}
    onerror={() => (app.problem = 'The window cannot play this video, so there is no picture. Its project can still be read.')}
    playsinline
  ></video>
</div>

<style>
  .stage {
    display: grid;
    place-items: center;
    min-height: 0;
    min-width: 0;
    background: #000;
  }
  video {
    max-width: 100%;
    max-height: 100%;
    /* Fill the height of the window; a vertical recording is narrow, a wide one fills the width. */
    height: 100%;
    width: 100%;
    object-fit: contain;
    cursor: pointer;
  }
</style>
