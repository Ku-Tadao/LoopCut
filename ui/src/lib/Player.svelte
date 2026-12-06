<script lang="ts">
  import { onMount } from 'svelte'
  import { app, loopSelected, player, sourceUrl, togglePlay } from './state.svelte'

  let video: HTMLVideoElement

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
    position: relative;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
    background: #000;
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
