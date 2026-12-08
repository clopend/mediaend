<script setup lang="ts">
import { onBeforeUnmount, onMounted, watch } from 'vue'

import { useTheme } from './lib/theme'
import { useLibrary } from './stores/library'
import { usePlayer } from './stores/player'
import { useUi } from './stores/ui'
import AppIcon from './components/AppIcon.vue'
import LibraryView from './components/LibraryView.vue'
import NowPlaying from './components/NowPlaying.vue'
import PlayerBar from './components/PlayerBar.vue'

const library = useLibrary()
const player = usePlayer()
const ui = useUi()
const { theme, toggleTheme } = useTheme()

onMounted(async () => {
  await library.init()
  player.restoreLast(library.state.tracks)
  window.addEventListener('keydown', onKeydown)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  document.body.classList.remove('no-scroll')
})

watch(
  () => ui.state.nowPlaying,
  (open) => {
    document.body.classList.toggle('no-scroll', open)
  },
)

function onKeydown(event: KeyboardEvent) {
  const target = event.target as HTMLElement | null
  if (target?.closest('input, textarea, select, button, a, [contenteditable="true"]')) {
    return
  }
  if (event.code === 'Space' && player.state.current) {
    event.preventDefault()
    player.toggle()
  }
}
</script>

<template>
  <div class="app-shell">
    <header class="app-header">
      <a class="brand" href="/" aria-label="Mediaend 首页">
        <span class="brand-mark">
          <AppIcon name="wave" :size="21" />
        </span>
        <span class="brand-text">
          <strong>Mediaend</strong>
          <small>私人音乐流</small>
        </span>
      </a>

      <div class="header-actions">
        <button
          type="button"
          class="icon-button"
          :disabled="library.state.scanning"
          :title="library.state.scanning ? '正在扫描音乐库' : '重新扫描音乐库'"
          aria-label="重新扫描音乐库"
          @click="library.scan()"
        >
          <AppIcon
            name="refresh"
            :size="19"
            :class="{ spin: library.state.scanning }"
          />
        </button>
        <button
          type="button"
          class="icon-button"
          :title="theme === 'dark' ? '切换到日间模式' : '切换到夜间模式'"
          :aria-label="theme === 'dark' ? '切换到日间模式' : '切换到夜间模式'"
          @click="toggleTheme"
        >
          <AppIcon :name="theme === 'dark' ? 'sun' : 'moon'" :size="19" />
        </button>
      </div>
    </header>

    <Transition name="banner">
      <div v-if="library.state.scanning" class="scan-banner" role="status">
        <span class="pulse-dot"></span>
        正在扫描音乐库，请稍候…
      </div>
    </Transition>

    <main class="page">
      <LibraryView />
    </main>

    <PlayerBar />

    <Transition name="sheet">
      <NowPlaying v-if="ui.state.nowPlaying" />
    </Transition>
  </div>
</template>

<style scoped>
.app-shell {
  min-height: 100dvh;
  display: flex;
  flex-direction: column;
}

.app-header {
  position: sticky;
  top: 0;
  z-index: 50;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: calc(9px + var(--safe-top)) 18px 9px;
  background: var(--surface-soft);
  background: color-mix(in srgb, var(--bg) 78%, transparent);
  backdrop-filter: blur(20px) saturate(1.3);
  -webkit-backdrop-filter: blur(20px) saturate(1.3);
  border-bottom: 1px solid transparent;
  transition: border-color 0.2s ease;
}

.app-header::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 1px;
  background: linear-gradient(to right, transparent, var(--line), transparent);
}

.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.brand-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  border-radius: 11px;
  background: var(--gradient);
  color: #fff;
  box-shadow: var(--shadow-glow);
  flex: none;
}

.brand-text {
  display: flex;
  flex-direction: column;
  line-height: 1.15;
  min-width: 0;
}

.brand-text strong {
  font-size: 15px;
  font-weight: 750;
  letter-spacing: -0.02em;
}

.brand-text small {
  font-size: 10px;
  color: var(--muted);
  letter-spacing: 0.04em;
}

.header-actions {
  display: flex;
  align-items: center;
  gap: 2px;
}

.page {
  flex: 1;
  padding-bottom: calc(var(--player-height) + var(--safe-bottom) + 34px);
}

.scan-banner {
  position: sticky;
  top: calc(54px + var(--safe-top));
  z-index: 40;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 7px 16px;
  font-size: 11.5px;
  color: var(--accent);
  background: var(--accent-soft);
  backdrop-filter: blur(10px);
}

.pulse-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--accent);
  animation: pulse 1.4s ease-in-out infinite;
}

@keyframes pulse {
  0%,
  100% {
    transform: scale(0.8);
    opacity: 0.55;
  }
  50% {
    transform: scale(1.15);
    opacity: 1;
  }
}

.banner-enter-active,
.banner-leave-active {
  transition:
    opacity 0.2s ease,
    transform 0.2s ease;
}

.banner-enter-from,
.banner-leave-to {
  opacity: 0;
  transform: translateY(-100%);
}

@media (min-width: 720px) {
  .app-header {
    padding-left: 34px;
    padding-right: 34px;
  }

  .brand-mark {
    width: 38px;
    height: 38px;
  }

  .brand-text strong {
    font-size: 16px;
  }

  .brand-text small {
    font-size: 10.5px;
  }

  .scan-banner {
    top: calc(57px + var(--safe-top));
  }
}
</style>
