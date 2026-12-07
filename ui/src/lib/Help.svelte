<script lang="ts">
  /** How to make a first clip and, with `keys`, every shortcut. */
  let { keys = false }: { keys?: boolean } = $props()

  const MOD = navigator.userAgent.includes('Mac') ? '⌘' : 'Ctrl'
  const SHORTCUTS = [
    ['Space', 'Play or pause'],
    [', .', 'One frame back, forward'],
    ['N', 'New clip at the playhead'],
    ['I O', "Set the selected clip's start, end at the playhead"],
    ['B', 'Bookmark at the playhead'],
    ['C', 'Draw a crop on the picture'],
    ['Delete', 'Remove the selected clip or bookmark'],
    ['Esc', 'Cancel the crop, or deselect'],
    [`${MOD} Z`, 'Undo'],
    [`${MOD} Shift Z`, 'Redo'],
    [`${MOD} E`, 'Export'],
    ['Wheel', 'Zoom the timeline (with Shift: slide it sideways)'],
    ['?', 'Show this help'],
  ]
</script>

<ol>
  <li><b>Open a video</b>, or drop one on the window.</li>
  <li><b>Drag along the timeline</b> to mark the part you want. That is a clip. Drag its ends to adjust it.</li>
  <li><b>Pick a format</b> in the panel on the right: GIF, WebP, WebM or MP4.</li>
  <li><b>Click Export.</b> The file appears in the same folder as your video.</li>
</ol>
{#if keys}
  <p>Everything saves as you go, and every change can be undone. Right-click a clip or bookmark to remove it.</p>
  <table>
    <tbody>
      {#each SHORTCUTS as [key, does] (key)}
        <tr>
          <th>{#each key.split(' ') as k (k)}<kbd>{k}</kbd>{/each}</th>
          <td>{does}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}

<style>
  ol {
    display: grid;
    gap: 8px;
    margin: 0;
    padding-left: 20px;
    max-width: 380px;
    color: var(--mu);
    text-align: left;
    line-height: 1.45;
  }
  ol b {
    color: var(--tx);
    font-weight: 600;
  }
  ::marker {
    color: var(--ac);
    font: 600 12px var(--num);
  }
  p {
    max-width: 380px;
    margin: 14px 0;
    color: var(--mu);
  }
  table {
    border-collapse: collapse;
  }
  th {
    padding: 4px 16px 4px 0;
    text-align: left;
    white-space: nowrap;
  }
  td {
    color: var(--mu);
  }
  kbd {
    display: inline-block;
    min-width: 22px;
    margin-right: 4px;
    padding: 2px 6px;
    border: 1px solid var(--ln2);
    border-radius: var(--rad-s);
    background: var(--r);
    color: var(--tx);
    font: 600 11px var(--num);
    text-align: center;
  }
</style>
