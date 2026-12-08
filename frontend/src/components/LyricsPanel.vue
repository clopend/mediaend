<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'

import { api, errorMessage } from '../lib/api'
import type { LyricLine, Lyrics, Track } from '../lib/types'
import { usePlayer } from '../stores/player'
import AppIcon from './AppIcon.vue'

const props = defineProps<{ track: Track | null }>()
const player = usePlayer()

const emptyLyrics = (): Lyrics => ({ synced: false, lines: [], plain: null })

const data = ref<Lyrics>(emptyLyrics())
const loading = ref(false)
const error = ref<string | null>(null)
const scroller = ref<HTMLElement | null>(null)
const userBrowsing = ref(false)

let controller: AbortController | null = null
let loadToken = 0
let lastAutoScroll = 0
let resumeTimer: number | null = null

const activeIndex = computed(() => {
  if (!data.value.synced || !data.value.lines.length) return -1
  const time = player.state.currentTime + 0.08
  const lines = data.value.lines
  let low = 0
  let high = lines.length - 1
  let answer = -1
  while (low <= high) {
    const middle = (low + high) >> 1
    if (lines[middle].time <= time) {
      answer = middle
      low = middle + 1
    } else {
      high = middle - 1
    }
  }
  return answer
})

const plainLines = computed(() =>
  data.value.plain ? data.value.plain.split('\n').filter((line) => line.trim()) : [],
)

watch(
  () => props.track?.id,
  () => {
    void fetchLyrics()
  },
  { immediate: true },
)

watch(activeIndex, () => {
  if (userBrowsing.value) return
  nextTick(() => scrollToActive())
})

function scrollToActive(behavior: ScrollBehavior = 'smooth') {
  const container = scroller.value
  const index = activeIndex.value
  if (!container || index < 0) return
  const line = container.querySelector<HTMLElement>(`[data-index="${index}"]`)
  if (!line) return
  lastAutoScroll = performance.now()
  const top = line.offsetTop - container.clientHeight / 2 + line.offsetHeight / 2
  container.scrollTo({ top: Math.max(0, top), behavior })
}

function onScroll() {
  if (performance.now() - lastAutoScroll < 1000) return
  userBrowsing.value = true
  if (resumeTimer != null) window.clearTimeout(resumeTimer)
  resumeTimer = window.setTimeout(() => {
    userBrowsing.value = false
    scrollToActive()
  }, 4500)
}

function resumeAutoScroll() {
  userBrowsing.value = false
  if (resumeTimer != null) {
    window.clearTimeout(resumeTimer)
    resumeTimer = null
  }
  scrollToActive()
}

function seekTo(line: LyricLine) {
  player.seek(line.time)
}

async function fetchLyrics() {
  const track = props.track
  controller?.abort()
  controller = null
  if (resumeTimer != null) {
    window.clearTimeout(resumeTimer)
    resumeTimer = null
  }
  userBrowsing.value = false

  if (!track) {
    data.value = emptyLyrics()
    loading.value = false
    error.value = null
    return
  }
  if (!track.hasLyrics) {
    data.value = emptyLyrics()
    loading.value = false
    error.value = null
    return
  }

  const token = ++loadToken
  controller = new AbortController()
  loading.value = true
  error.value = null
  data.value = emptyLyrics()
  try {
    const result = await api.lyrics(track.id, controller.signal)
    if (token !== loadToken) return
    data.value = result
    await nextTick()
    scrollToActive('auto')
  } catch (cause) {
    if (token !== loadToken) return
    if (cause instanceof DOMException && cause.name === 'AbortError') return
    error.value = errorMessage(cause)
  } finally {
    if (token === loadToken) loading.value = false
  }
}

onBeforeUnmount(() => {
  controller?.abort()
  if (resumeTimer != null) window.clearTimeout(resumeTimer)
})
</script>

<template>
  <div class="lyrics-panel">
    <div v-if="loading" class="lyrics-skeleton" aria-label="加载歌词">
      <span
        v-for="index in 7"
        :key="index"
        class="skeleton line"
        :style="{ width: `${[62, 48, 74, 42, 68, 55, 36][index - 1]}%` }"
      ></span>
    </div>

    <div v-else-if="error" class="lyrics-state">
      <p class="state-title">歌词加载失败</p>
      <p class="state-hint">{{ error }}</p>
      <button class="btn btn-ghost retry" type="button" @click="fetchLyrics">重试</button>
    </div>

    <div v-else-if="data.synced && data.lines.length" class="scroll" ref="scroller" @scroll="onScroll">
      <button
        v-for="(line, index) in data.lines"
        :key="`${line.time}-${index}`"
        type="button"
        class="lyric-line"
        :class="{ active: index === activeIndex, passed: index < activeIndex }"
        :data-index="index"
        @click="seekTo(line)"
      >
        <span class="text">{{ line.text }}</span>
      </button>
    </div>

    <div v-else-if="plainLines.length" class="scroll plain" ref="scroller" @scroll="onScroll">
      <p v-for="(line, index) in plainLines" :key="index">{{ line }}</p>
    </div>

    <div v-else class="lyrics-state">
      <span class="state-icon"><AppIcon name="quote" :size="30" /></span>
      <p class="state-title">暂无歌词</p>
      <p class="state-hint">
        {{ track?.hasLyrics ? '这首歌的歌词是空的' : '在音乐文件旁放一个同名 .lrc 文件，即可显示滚动歌词' }}
      </p>
    </div>

    <Transition name="fade">
      <button
        v-if="userBrowsing && data.synced"
        type="button"
        class="resume-button"
        @click="resumeAutoScroll"
      >
        回到当前歌词
      </button>
    </Transition>
  </div>
</template>

<style scoped>
.lyrics-panel {
  position: relative;
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
}

.scroll {
  position: relative;
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  scroll-behavior: smooth;
  padding: 18px 8px 90px;
  mask-image: linear-gradient(to bottom, transparent, #000 7%, #000 88%, transparent);
}

.lyric-line {
  display: block;
  width: 100%;
  padding: 10px 14px;
  border-radius: 12px;
  text-align: left;
  font-size: 15px;
  line-height: 1.55;
  color: var(--muted);
  white-space: pre-line;
  transition:
    color 0.3s ease,
    background-color 0.3s ease,
    transform 0.3s ease,
    opacity 0.3s ease;
}

.lyric-line:hover {
  color: var(--text-soft);
  background: var(--surface-soft);
}

.lyric-line.passed {
  opacity: 0.45;
}

.lyric-line.active {
  color: var(--accent);
  font-weight: 700;
  font-size: 17px;
  background: var(--accent-soft);
  transform: translateX(2px);
}

.text {
  display: block;
}

.scroll.plain p {
  padding: 6px 14px;
  color: var(--text-soft);
  font-size: 14.5px;
  line-height: 1.8;
}

.lyrics-skeleton {
  display: flex;
  flex-direction: column;
  gap: 18px;
  padding: 36px 16px;
}

.lyrics-skeleton .line {
  height: 13px;
}

.lyrics-state {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 40px 24px;
  text-align: center;
}

.state-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 64px;
  height: 64px;
  margin-bottom: 4px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent);
}

.state-title {
  font-size: 16px;
  font-weight: 650;
}

.state-hint {
  max-width: 300px;
  font-size: 13px;
  line-height: 1.6;
  color: var(--muted);
}

.retry {
  margin-top: 8px;
}

.resume-button {
  position: absolute;
  left: 50%;
  bottom: 16px;
  transform: translateX(-50%);
  padding: 9px 18px;
  border-radius: 999px;
  border: 1px solid var(--line);
  background: var(--surface-strong);
  backdrop-filter: blur(12px);
  color: var(--text);
  font-size: 12.5px;
  font-weight: 600;
  box-shadow: var(--shadow-md);
}

.fade-enter-active,
.fade-leave-active {
  transition:
    opacity 0.2s ease,
    transform 0.2s ease;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
  transform: translate(-50%, 6px);
}
</style>
