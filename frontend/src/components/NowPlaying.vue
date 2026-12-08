<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import { coverUrl } from '../lib/api'
import { formatTime } from '../lib/format'
import { usePlayer } from '../stores/player'
import { useUi } from '../stores/ui'
import AppIcon from './AppIcon.vue'
import CoverArt from './CoverArt.vue'
import LyricsPanel from './LyricsPanel.vue'
import QueuePanel from './QueuePanel.vue'

const player = usePlayer()
const ui = useUi()

const tab = ref<'lyrics' | 'queue'>('lyrics')
const dragging = ref(false)
const dragValue = ref(0)
let touchStartY = 0

const current = computed(() => player.state.current)
const duration = computed(
  () => player.state.duration || player.state.current?.duration || 0,
)
const displayTime = computed(() =>
  dragging.value ? dragValue.value : player.state.currentTime,
)
const progress = computed(() =>
  duration.value > 0 ? Math.min(100, (displayTime.value / duration.value) * 100) : 0,
)
const volumePercent = computed(() =>
  player.state.muted ? 0 : Math.round(player.state.volume * 100),
)
const backdropStyle = computed(() => {
  const track = current.value
  if (!track?.hasCover) return {}
  return { backgroundImage: `url("${coverUrl(track.id, track.mtime)}")` }
})

watch(
  () => current.value?.id,
  () => {
    dragging.value = false
    tab.value = 'lyrics'
  },
)

function close() {
  ui.closeNowPlaying()
}

function onSeekInput(event: Event) {
  dragging.value = true
  dragValue.value = Number((event.target as HTMLInputElement).value)
}

function onSeekCommit(event: Event) {
  const value = Number((event.target as HTMLInputElement).value)
  dragging.value = false
  player.seek(value)
}

function onVolumeInput(event: Event) {
  player.setVolume(Number((event.target as HTMLInputElement).value))
}

function toggleMute() {
  player.toggleMute()
}

function onTouchStart(event: TouchEvent) {
  touchStartY = event.touches[0]?.clientY ?? 0
}

function onTouchEnd(event: TouchEvent) {
  const endY = event.changedTouches[0]?.clientY ?? touchStartY
  if (endY - touchStartY > 90) close()
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') close()
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <section class="now-playing" role="dialog" aria-modal="true" aria-label="正在播放">
    <div class="np-backdrop" :class="{ empty: !current?.hasCover }" :style="backdropStyle"></div>
    <div class="np-veil"></div>

    <header class="np-header" @touchstart.passive="onTouchStart" @touchend.passive="onTouchEnd">
      <button type="button" class="icon-button" aria-label="收起" @click="close">
        <AppIcon name="chevron-down" :size="22" />
      </button>
      <div class="np-heading">
        <span class="eyebrow">正在播放</span>
        <span v-if="current" class="np-source">
          {{ current.format }}
          <template v-if="!current.direct"> · 实时转码</template>
        </span>
      </div>
      <button
        type="button"
        class="icon-button"
        aria-label="播放队列"
        @click="tab = 'queue'"
      >
        <AppIcon name="list" :size="21" />
      </button>
    </header>

    <div v-if="current" class="np-body">
      <section class="np-primary">
        <div class="np-art" :class="{ playing: player.state.playing }">
          <CoverArt :track="current" />
        </div>

        <div class="np-info">
          <h1 :title="current.title">{{ current.title }}</h1>
          <p>
            {{ current.artist || '未知艺术家' }}
            <template v-if="current.album">
              <span class="sep">—</span>{{ current.album }}
            </template>
          </p>
        </div>

        <div class="np-progress">
          <input
            class="slider"
            type="range"
            min="0"
            :max="duration || 0"
            step="0.1"
            :value="displayTime"
            :style="{ '--fill': `${progress}%` }"
            aria-label="播放进度"
            @input="onSeekInput"
            @change="onSeekCommit"
          />
          <div class="np-times">
            <span>{{ formatTime(displayTime) }}</span>
            <span>{{ formatTime(duration) }}</span>
          </div>
        </div>

        <div class="np-controls">
          <button
            type="button"
            class="ctrl small"
            :class="{ active: player.state.shuffle }"
            :aria-pressed="player.state.shuffle"
            aria-label="随机播放"
            @click="player.toggleShuffle()"
          >
            <AppIcon name="shuffle" :size="19" />
          </button>
          <button type="button" class="ctrl" aria-label="上一首" @click="player.previous()">
            <AppIcon name="prev" :size="26" />
          </button>
          <button
            type="button"
            class="ctrl play"
            :aria-label="player.state.playing ? '暂停' : '播放'"
            @click="player.toggle()"
          >
            <span v-if="player.state.loading" class="spinner" aria-hidden="true"></span>
            <AppIcon
              v-else
              :name="player.state.playing ? 'pause' : 'play'"
              :size="30"
            />
          </button>
          <button type="button" class="ctrl" aria-label="下一首" @click="player.next()">
            <AppIcon name="next" :size="26" />
          </button>
          <button
            type="button"
            class="ctrl small"
            :class="{ active: player.state.repeat !== 'off' }"
            :aria-label="`循环模式：${player.state.repeat}`"
            @click="player.cycleRepeat()"
          >
            <AppIcon name="repeat" :size="19" />
            <span v-if="player.state.repeat === 'one'" class="repeat-badge">1</span>
          </button>
        </div>

        <div class="np-extras">
          <button
            type="button"
            class="icon-button volume-button"
            :aria-label="player.state.muted ? '取消静音' : '静音'"
            @click="toggleMute"
          >
            <AppIcon :name="player.state.muted ? 'volume-x' : 'volume'" :size="18" />
          </button>
          <input
            class="slider volume-slider"
            type="range"
            min="0"
            max="1"
            step="0.01"
            :value="player.state.volume"
            :style="{ '--fill': `${volumePercent}%` }"
            aria-label="音量"
            @input="onVolumeInput"
          />
          <span class="np-codec">{{ current.codec || current.format }}</span>
        </div>

        <p v-if="player.state.error" class="np-error">{{ player.state.error }}</p>
      </section>

      <section class="np-secondary">
        <div class="np-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            :aria-selected="tab === 'lyrics'"
            :class="{ active: tab === 'lyrics' }"
            @click="tab = 'lyrics'"
          >
            <AppIcon name="quote" :size="16" />
            歌词
          </button>
          <button
            type="button"
            role="tab"
            :aria-selected="tab === 'queue'"
            :class="{ active: tab === 'queue' }"
            @click="tab = 'queue'"
          >
            <AppIcon name="list" :size="16" />
            队列
            <span class="tab-count">{{ player.state.queue.length }}</span>
          </button>
        </div>
        <div class="np-secondary-body">
          <LyricsPanel v-if="tab === 'lyrics'" :track="current" />
          <QueuePanel v-else />
        </div>
      </section>
    </div>

    <div v-else class="np-empty">
      <AppIcon name="music" :size="38" />
      <p>还没有正在播放的歌曲</p>
      <button type="button" class="btn btn-ghost" @click="close">去音乐库看看</button>
    </div>
  </section>
</template>

<style scoped>
.now-playing {
  position: fixed;
  inset: 0;
  z-index: 90;
  display: flex;
  flex-direction: column;
  background: var(--bg);
  overflow: hidden;
  animation: np-in 0.4s cubic-bezier(0.22, 1, 0.36, 1);
}

@keyframes np-in {
  from {
    transform: translateY(3%);
    opacity: 0.6;
  }
  to {
    transform: translateY(0);
    opacity: 1;
  }
}

.np-backdrop {
  position: absolute;
  inset: -15%;
  background-size: cover;
  background-position: center;
  filter: blur(80px) saturate(1.5);
  opacity: 0.4;
  transform: scale(1.15);
  pointer-events: none;
}

.np-backdrop.empty {
  background: var(--gradient);
  opacity: 0.16;
}

.np-veil {
  position: absolute;
  inset: 0;
  pointer-events: none;
  background:
    linear-gradient(to bottom, rgba(8, 8, 11, 0.12), var(--bg) 72%),
    radial-gradient(120% 60% at 50% 0%, transparent 40%, var(--bg) 100%);
}

:root[data-theme='light'] .np-veil {
  background:
    linear-gradient(to bottom, rgba(255, 255, 255, 0.12), var(--bg) 72%),
    radial-gradient(120% 60% at 50% 0%, transparent 40%, var(--bg) 100%);
}

.np-header {
  position: relative;
  z-index: 2;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: calc(10px + var(--safe-top)) 16px 6px;
  touch-action: pan-x;
}

.np-heading {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 1px;
  min-width: 0;
}

.eyebrow {
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.14em;
  text-transform: uppercase;
  color: var(--muted);
}

.np-source {
  font-size: 10.5px;
  font-weight: 600;
  color: var(--accent);
  letter-spacing: 0.04em;
}

.np-body {
  position: relative;
  z-index: 2;
  flex: 1;
  min-height: 0;
  width: 100%;
  max-width: 1180px;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  padding: 0 22px calc(14px + var(--safe-bottom));
}

.np-primary {
  display: flex;
  flex-direction: column;
  align-items: center;
  flex: none;
  min-width: 0;
}

.np-art {
  width: clamp(150px, 43vw, 248px);
  margin: 8px 0 16px;
  border-radius: 24px;
  overflow: hidden;
  box-shadow:
    0 40px 80px -40px rgba(0, 0, 0, 0.8),
    0 0 0 1px var(--line);
  transition: transform 0.4s ease;
}

.np-art.playing {
  transform: scale(1);
}

.np-info {
  width: 100%;
  text-align: center;
  min-width: 0;
}

.np-info h1 {
  font-size: clamp(20px, 5.6vw, 27px);
  font-weight: 750;
  letter-spacing: -0.02em;
  line-height: 1.25;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.np-info p {
  margin-top: 5px;
  font-size: 13.5px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.sep {
  margin: 0 5px;
  opacity: 0.6;
}

.np-progress {
  width: 100%;
  margin-top: 16px;
}

.np-times {
  display: flex;
  justify-content: space-between;
  padding: 0 2px;
  font-size: 10.5px;
  font-variant-numeric: tabular-nums;
  color: var(--muted);
}

.np-controls {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: clamp(6px, 4vw, 22px);
  width: 100%;
  margin-top: 10px;
}

.ctrl {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 46px;
  height: 46px;
  border-radius: 50%;
  color: var(--text);
  transition:
    transform 0.15s ease,
    background-color 0.2s ease,
    color 0.2s ease;
}

.ctrl:active {
  transform: scale(0.9);
}

.ctrl:hover {
  background: var(--surface-soft);
}

.ctrl.small {
  width: 38px;
  height: 38px;
  color: var(--text-soft);
}

.ctrl.small.active {
  color: var(--accent);
}

.ctrl.play {
  width: clamp(60px, 17vw, 70px);
  height: clamp(60px, 17vw, 70px);
  background: var(--gradient);
  color: #fff;
  box-shadow: var(--shadow-glow);
}

.ctrl.play:hover {
  filter: brightness(1.06);
}

.spinner {
  width: 22px;
  height: 22px;
  border: 2.5px solid rgba(255, 255, 255, 0.35);
  border-top-color: #fff;
  border-radius: 50%;
  animation: spin 0.8s linear infinite;
}

.repeat-badge {
  position: absolute;
  top: 3px;
  right: 4px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 13px;
  height: 13px;
  border-radius: 50%;
  background: var(--accent);
  color: var(--accent-contrast);
  font-size: 8px;
  font-weight: 800;
}

.np-extras {
  display: none;
  align-items: center;
  gap: 8px;
  width: min(360px, 100%);
  margin-top: 8px;
}

.volume-button {
  width: 32px;
  height: 32px;
  flex: none;
}

.volume-slider {
  flex: 1;
}

.np-codec {
  flex: none;
  font-size: 10px;
  font-weight: 650;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--muted);
}

.np-error {
  margin-top: 8px;
  padding: 7px 14px;
  border-radius: 999px;
  background: rgba(255, 90, 120, 0.12);
  color: #ff7a90;
  font-size: 12px;
  text-align: center;
}

.np-secondary {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  margin-top: 12px;
}

.np-tabs {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px;
  border-radius: 999px;
  background: var(--surface-soft);
  border: 1px solid var(--line);
  align-self: center;
  flex: none;
}

.np-tabs button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 6px 16px;
  border-radius: 999px;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--muted);
  transition:
    background-color 0.2s ease,
    color 0.2s ease;
}

.np-tabs button.active {
  background: var(--surface);
  color: var(--text);
  box-shadow: var(--shadow-md);
}

.tab-count {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 18px;
  height: 17px;
  padding: 0 5px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 9.5px;
  font-weight: 700;
}

.np-secondary-body {
  flex: 1;
  min-height: 0;
  margin-top: 4px;
}

.np-empty {
  position: relative;
  z-index: 2;
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  color: var(--muted);
}

.np-empty p {
  font-size: 14px;
}

@media (max-height: 740px) and (max-width: 899px) {
  .np-art {
    width: clamp(120px, 32vw, 178px);
    margin: 2px 0 10px;
    border-radius: 20px;
  }

  .np-progress {
    margin-top: 10px;
  }

  .np-controls {
    margin-top: 6px;
  }

  .np-info h1 {
    font-size: 20px;
  }
}

@media (min-width: 900px) {
  .np-header {
    padding: 22px 40px 8px;
  }

  .np-body {
    display: grid;
    grid-template-columns: minmax(300px, 430px) minmax(0, 1fr);
    gap: 48px;
    align-items: center;
    padding: 12px 48px calc(32px + var(--safe-bottom));
  }

  .np-primary {
    justify-content: center;
  }

  .np-art {
    width: min(100%, 360px);
    border-radius: 28px;
  }

  .np-info {
    text-align: left;
  }

  .np-info h1 {
    font-size: 32px;
  }

  .np-info p {
    font-size: 15px;
  }

  .np-controls {
    justify-content: flex-start;
    gap: 8px;
    margin-top: 14px;
  }

  .np-controls .ctrl.play {
    width: 66px;
    height: 66px;
    margin: 0 8px;
  }

  .np-progress {
    margin-top: 22px;
  }

  .np-extras {
    display: flex;
    margin-top: 12px;
  }

  .np-secondary {
    margin-top: 0;
    height: min(62vh, 620px);
    align-self: center;
    border-left: 1px solid var(--line);
    padding-left: 40px;
  }

  .np-tabs {
    align-self: flex-start;
  }

  .np-secondary-body {
    margin-top: 8px;
  }
}

@media (min-width: 1280px) {
  .np-body {
    gap: 64px;
  }
}
</style>
