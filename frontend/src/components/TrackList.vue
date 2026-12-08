<script setup lang="ts">
import { usePlayer } from '../stores/player'
import type { Track } from '../lib/types'
import { formatTime } from '../lib/format'
import AppIcon from './AppIcon.vue'
import CoverArt from './CoverArt.vue'

const props = withDefaults(
  defineProps<{
    tracks: Track[]
    queue?: Track[]
    showCover?: boolean
    numbered?: boolean
  }>(),
  { queue: undefined, showCover: true, numbered: true },
)

const player = usePlayer()

function isCurrent(track: Track) {
  return player.state.current?.id === track.id
}

function select(track: Track) {
  player.playTrack(track, props.queue ?? props.tracks)
}
</script>

<template>
  <div class="track-list" :class="{ 'no-cover': !showCover }">
    <button
      v-for="(track, index) in tracks"
      :key="track.id"
      class="track-row"
      :class="{ active: isCurrent(track) }"
      type="button"
      @click="select(track)"
    >
      <span v-if="numbered" class="index" aria-hidden="true">
        <span v-if="isCurrent(track) && player.state.playing" class="eq">
          <i></i><i></i><i></i>
        </span>
        <span v-else>{{ String(index + 1).padStart(2, '0') }}</span>
      </span>

      <span v-if="showCover" class="thumb">
        <CoverArt :track="track" />
      </span>

      <span class="meta">
        <span class="title">{{ track.title }}</span>
        <span class="sub">
          <span class="artist">{{ track.artist || '未知艺术家' }}</span>
          <template v-if="track.album">
            <span class="dot">·</span>
            <span class="album">{{ track.album }}</span>
          </template>
        </span>
      </span>

      <span class="badges" aria-hidden="true">
        <span v-if="track.hasLyrics" class="badge lyrics" title="包含歌词">词</span>
        <span v-if="!track.direct" class="badge transcode" title="播放时自动转码">
          {{ track.format }}
        </span>
      </span>

      <span class="duration">{{ formatTime(track.duration) }}</span>

      <span class="row-action" aria-hidden="true">
        <AppIcon
          :name="isCurrent(track) && player.state.playing ? 'pause' : 'play'"
          :size="15"
        />
      </span>
    </button>

    <p v-if="!tracks.length" class="empty-list">没有匹配的歌曲</p>
  </div>
</template>

<style scoped>
.track-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.track-row {
  display: grid;
  grid-template-columns: 30px 46px minmax(0, 1fr) auto 52px 30px;
  align-items: center;
  gap: 12px;
  width: 100%;
  padding: 8px 10px;
  border-radius: 14px;
  border: 1px solid transparent;
  text-align: left;
  transition:
    background-color 0.18s ease,
    border-color 0.18s ease;
}

.track-list.no-cover .track-row {
  grid-template-columns: 30px minmax(0, 1fr) auto 52px 30px;
}

.track-row:hover {
  background: var(--surface-soft);
  border-color: var(--line);
}

.track-row.active {
  background: var(--gradient-soft);
  border-color: var(--line);
}

.index {
  display: inline-flex;
  justify-content: center;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color: var(--muted);
}

.track-row.active .index {
  color: var(--accent);
}

.thumb {
  width: 46px;
  border-radius: 10px;
  overflow: hidden;
  box-shadow: 0 6px 16px -10px rgba(0, 0, 0, 0.6);
}

.meta {
  display: flex;
  flex-direction: column;
  min-width: 0;
  gap: 1px;
}

.title {
  font-size: 14.5px;
  font-weight: 600;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.track-row.active .title {
  color: var(--accent);
}

.sub {
  display: flex;
  align-items: center;
  min-width: 0;
  font-size: 12.5px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.artist,
.album {
  overflow: hidden;
  text-overflow: ellipsis;
}

.dot {
  margin: 0 6px;
  opacity: 0.6;
}

.badges {
  display: flex;
  align-items: center;
  gap: 5px;
}

.badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 22px;
  height: 20px;
  padding: 0 6px;
  border-radius: 6px;
  border: 1px solid var(--line);
  background: var(--surface-soft);
  color: var(--muted);
  font-size: 10px;
  font-weight: 650;
  letter-spacing: 0.03em;
}

.badge.lyrics {
  color: var(--accent);
  border-color: var(--accent-soft);
  background: var(--accent-soft);
}

.duration {
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
  color: var(--muted);
  text-align: right;
}

.row-action {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  border-radius: 50%;
  color: var(--text-soft);
  opacity: 0;
  transition:
    opacity 0.18s ease,
    background-color 0.18s ease;
}

.track-row:hover .row-action,
.track-row.active .row-action {
  opacity: 1;
}

.track-row:hover .row-action {
  background: var(--surface);
  box-shadow: var(--shadow-md);
}

.eq {
  display: inline-flex;
  align-items: flex-end;
  gap: 2px;
  width: 16px;
  height: 14px;
}

.eq i {
  display: block;
  width: 3px;
  height: 100%;
  border-radius: 2px;
  background: var(--accent);
  transform-origin: bottom;
  animation: eq-bounce 0.9s ease-in-out infinite;
}

.eq i:nth-child(1) {
  height: 50%;
}

.eq i:nth-child(2) {
  height: 90%;
  animation-delay: -0.35s;
}

.eq i:nth-child(3) {
  height: 65%;
  animation-delay: -0.6s;
}

@keyframes eq-bounce {
  0%,
  100% {
    transform: scaleY(0.35);
  }
  50% {
    transform: scaleY(1);
  }
}

.empty-list {
  padding: 28px;
  text-align: center;
  color: var(--muted);
  font-size: 14px;
}

@media (max-width: 620px) {
  .track-row,
  .track-list.no-cover .track-row {
    grid-template-columns: 34px minmax(0, 1fr) 44px 26px;
    gap: 10px;
    padding: 9px 6px;
  }

  .track-row .thumb {
    display: none;
  }

  .badges {
    display: none;
  }

  .duration {
    font-size: 12px;
  }

  .row-action {
    opacity: 1;
    width: 26px;
    height: 26px;
    color: var(--muted);
  }
}
</style>
