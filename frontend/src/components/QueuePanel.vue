<script setup lang="ts">
import { usePlayer } from '../stores/player'
import { formatTime } from '../lib/format'
import CoverArt from './CoverArt.vue'

const player = usePlayer()

function isCurrent(index: number) {
  return player.state.index === index
}
</script>

<template>
  <div class="queue-panel">
    <div class="queue-head">
      <span>接下来播放</span>
      <span class="count">{{ player.state.queue.length }} 首</span>
    </div>

    <div class="queue-scroll">
      <button
        v-for="(track, index) in player.state.queue"
        :key="`${track.id}-${index}`"
        type="button"
        class="queue-item"
        :class="{ active: isCurrent(index) }"
        @click="player.playAt(index)"
      >
        <span class="queue-index">{{ isCurrent(index) ? '▶' : String(index + 1) }}</span>
        <span class="queue-thumb"><CoverArt :track="track" /></span>
        <span class="queue-meta">
          <span class="queue-title">{{ track.title }}</span>
          <span class="queue-sub">{{ track.artist || '未知艺术家' }}</span>
        </span>
        <span class="queue-duration">{{ formatTime(track.duration) }}</span>
      </button>

      <p v-if="!player.state.queue.length" class="queue-empty">播放队列是空的</p>
    </div>
  </div>
</template>

<style scoped>
.queue-panel {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.queue-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 14px;
  font-size: 13px;
  font-weight: 600;
  color: var(--text-soft);
}

.count {
  font-size: 12px;
  font-weight: 500;
  color: var(--muted);
}

.queue-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  padding: 0 4px 80px;
}

.queue-item {
  display: grid;
  grid-template-columns: 24px 40px minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 7px 10px;
  border-radius: 12px;
  text-align: left;
  transition: background-color 0.18s ease;
}

.queue-item:hover {
  background: var(--surface-soft);
}

.queue-item.active {
  background: var(--accent-soft);
}

.queue-index {
  font-size: 11px;
  color: var(--muted);
  text-align: center;
}

.queue-item.active .queue-index {
  color: var(--accent);
}

.queue-thumb {
  width: 40px;
  border-radius: 8px;
  overflow: hidden;
}

.queue-meta {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.queue-title {
  font-size: 13.5px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.queue-item.active .queue-title {
  color: var(--accent);
}

.queue-sub {
  font-size: 11.5px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.queue-duration {
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
  color: var(--muted);
}

.queue-empty {
  padding: 40px 20px;
  text-align: center;
  color: var(--muted);
  font-size: 13px;
}
</style>
