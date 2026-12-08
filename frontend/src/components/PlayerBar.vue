<script setup lang="ts">
import { computed } from 'vue'

import { usePlayer } from '../stores/player'
import { useUi } from '../stores/ui'
import AppIcon from './AppIcon.vue'
import CoverArt from './CoverArt.vue'

const player = usePlayer()
const ui = useUi()

const current = computed(() => player.state.current)
const percent = computed(() => {
  const duration = player.state.duration
  if (!duration) return 0
  return Math.min(100, (player.state.currentTime / duration) * 100)
})
const bufferedPercent = computed(() => {
  const duration = player.state.duration
  if (!duration) return 0
  return Math.min(100, (player.state.buffered / duration) * 100)
})
</script>

<template>
  <Transition name="player">
    <div v-if="current" class="player-bar" :class="{ 'has-error': player.state.error }">
      <div class="progress" aria-hidden="true">
        <span class="buffered" :style="{ width: `${bufferedPercent}%` }"></span>
        <span class="played" :style="{ width: `${percent}%` }"></span>
      </div>

      <div class="player-inner">
        <button
          type="button"
          class="player-open"
          aria-label="打开正在播放"
          @click="ui.openNowPlaying()"
        >
          <span class="player-cover">
            <CoverArt :track="current" />
          </span>
          <span class="player-meta">
            <span class="player-title">{{ current.title }}</span>
            <span class="player-sub">
              <template v-if="player.state.error">
                <span class="error-text">{{ player.state.error }}</span>
              </template>
              <template v-else>
                {{ current.artist || '未知艺术家' }}
                <template v-if="current.album"> · {{ current.album }}</template>
              </template>
            </span>
          </span>
          <AppIcon name="chevron-up" :size="15" class="expand-hint" />
        </button>

        <div class="player-controls">
          <button
            type="button"
            class="ctrl side"
            aria-label="上一首"
            @click="player.previous()"
          >
            <AppIcon name="prev" :size="18" />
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
              :size="20"
            />
          </button>
          <button type="button" class="ctrl side" aria-label="下一首" @click="player.next()">
            <AppIcon name="next" :size="18" />
          </button>
        </div>
      </div>
    </div>
  </Transition>
</template>

<style scoped>
.player-bar {
  position: fixed;
  left: 12px;
  right: 12px;
  bottom: calc(10px + var(--safe-bottom));
  z-index: 60;
  margin: 0 auto;
  max-width: 780px;
  border-radius: 20px;
  border: 1px solid var(--line);
  background: var(--surface-strong);
  backdrop-filter: blur(24px) saturate(1.4);
  -webkit-backdrop-filter: blur(24px) saturate(1.4);
  box-shadow: var(--shadow-lg);
  overflow: hidden;
}

.progress {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  background: var(--line);
}

.progress span {
  position: absolute;
  inset: 0 auto 0 0;
  display: block;
  height: 100%;
}

.progress .buffered {
  background: var(--line-strong);
}

.progress .played {
  background: var(--accent);
  transition: width 0.2s linear;
}

.player-inner {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 9px 12px 9px 10px;
}

.player-open {
  display: flex;
  align-items: center;
  gap: 11px;
  flex: 1;
  min-width: 0;
  text-align: left;
}

.player-cover {
  width: 48px;
  flex: none;
  border-radius: 12px;
  overflow: hidden;
  box-shadow: 0 8px 20px -12px rgba(0, 0, 0, 0.7);
}

.player-meta {
  display: flex;
  flex-direction: column;
  min-width: 0;
  gap: 1px;
}

.player-title {
  font-size: 13.5px;
  font-weight: 650;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.player-sub {
  font-size: 11.5px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.error-text {
  color: #ff7a90;
}

.expand-hint {
  color: var(--muted);
  flex: none;
  opacity: 0.7;
}

.player-controls {
  display: flex;
  align-items: center;
  gap: 2px;
  flex: none;
}

.ctrl {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 38px;
  height: 38px;
  border-radius: 50%;
  color: var(--text-soft);
  transition:
    background-color 0.18s ease,
    color 0.18s ease,
    transform 0.15s ease;
}

.ctrl:hover {
  color: var(--text);
  background: var(--surface-soft);
}

.ctrl:active {
  transform: scale(0.92);
}

.ctrl.play {
  width: 46px;
  height: 46px;
  margin: 0 2px;
  background: var(--gradient);
  color: #fff;
  box-shadow: var(--shadow-glow);
}

.ctrl.play:hover {
  filter: brightness(1.06);
}

.spinner {
  width: 18px;
  height: 18px;
  border: 2px solid rgba(255, 255, 255, 0.35);
  border-top-color: #fff;
  border-radius: 50%;
  animation: spin 0.8s linear infinite;
}

.player-enter-active,
.player-leave-active {
  transition:
    transform 0.35s cubic-bezier(0.22, 1, 0.36, 1),
    opacity 0.25s ease;
}

.player-enter-from,
.player-leave-to {
  transform: translateY(120%);
  opacity: 0;
}

@media (max-width: 420px) {
  .player-inner {
    gap: 8px;
    padding-right: 8px;
  }

  .expand-hint {
    display: none;
  }

  .ctrl.side {
    width: 32px;
    height: 32px;
  }

  .ctrl.play {
    width: 44px;
    height: 44px;
  }
}
</style>
