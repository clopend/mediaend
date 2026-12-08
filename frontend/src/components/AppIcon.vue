<script setup lang="ts">
import { computed } from 'vue'

export type IconName =
  | 'play'
  | 'pause'
  | 'prev'
  | 'next'
  | 'search'
  | 'sun'
  | 'moon'
  | 'refresh'
  | 'close'
  | 'chevron-left'
  | 'chevron-down'
  | 'chevron-up'
  | 'shuffle'
  | 'repeat'
  | 'volume'
  | 'volume-x'
  | 'list'
  | 'music'
  | 'disc'
  | 'wave'
  | 'quote'

interface IconDefinition {
  paths: string[]
  filled?: boolean
}

const icons: Record<IconName, IconDefinition> = {
  play: {
    filled: true,
    paths: [
      'M8 5.14v13.72c0 .79.86 1.28 1.54.88l11.1-6.86a1.03 1.03 0 0 0 0-1.76L9.54 4.26A1.03 1.03 0 0 0 8 5.14Z',
    ],
  },
  pause: {
    filled: true,
    paths: [
      'M7 5.5A1.5 1.5 0 0 1 8.5 4h1A1.5 1.5 0 0 1 11 5.5v13A1.5 1.5 0 0 1 9.5 20h-1A1.5 1.5 0 0 1 7 18.5v-13Zm6 0A1.5 1.5 0 0 1 14.5 4h1A1.5 1.5 0 0 1 17 5.5v13a1.5 1.5 0 0 1-1.5 1.5h-1a1.5 1.5 0 0 1-1.5-1.5v-13Z',
    ],
  },
  prev: {
    filled: true,
    paths: [
      'M6 5a1 1 0 0 1 1 1v12a1 1 0 1 1-2 0V6a1 1 0 0 1 1-1Zm13.5.1a1 1 0 0 0-1.53-.85l-9.2 6.15a1.2 1.2 0 0 0 0 2l9.2 6.15a1 1 0 0 0 1.53-.85V5.1Z',
    ],
  },
  next: {
    filled: true,
    paths: [
      'M18 5a1 1 0 0 1 1 1v12a1 1 0 1 1-2 0V6a1 1 0 0 1 1-1ZM4 5.1a1 1 0 0 1 1.53-.85l9.2 6.15a1.2 1.2 0 0 1 0 2l-9.2 6.15A1 1 0 0 1 4 17.7V5.1Z',
    ],
  },
  search: {
    filled: true,
    paths: [
      'M11 4a7 7 0 1 0 4.19 12.61l4.1 4.1a1 1 0 0 0 1.42-1.42l-4.1-4.1A7 7 0 0 0 11 4Zm0 2a5 5 0 1 1 0 10 5 5 0 0 1 0-10Z',
    ],
  },
  sun: {
    paths: [
      'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z',
      'M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41',
    ],
  },
  moon: {
    paths: [
      'M21 12.79A9 9 0 1 1 11.21 3a7 7 0 0 0 9.79 9.79Z',
    ],
  },
  refresh: {
    paths: [
      'M20 11a8 8 0 1 0-2.34 5.66',
      'M20 4v7h-7',
    ],
  },
  close: {
    paths: ['M6 6l12 12M18 6L6 18'],
  },
  'chevron-left': {
    paths: ['M15 5l-7 7 7 7'],
  },
  'chevron-down': {
    paths: ['M5 9l7 7 7-7'],
  },
  'chevron-up': {
    paths: ['M5 15l7-7 7 7'],
  },
  shuffle: {
    paths: [
      'M16 3h5v5',
      'M4 20L21 3',
      'M21 16v5h-5',
      'M15 15l6 6',
      'M4 4l5 5',
    ],
  },
  repeat: {
    paths: [
      'M17 2l4 4-4 4',
      'M3 11V9a4 4 0 0 1 4-4h14',
      'M7 22l-4-4 4-4',
      'M21 13v2a4 4 0 0 1-4 4H3',
    ],
  },
  volume: {
    paths: [
      'M11 4.7 6.6 8H3.5A1.5 1.5 0 0 0 2 9.5v5A1.5 1.5 0 0 0 3.5 16h3.1l4.4 3.3A1 1 0 0 0 12.6 18.5v-13a1 1 0 0 0-1.6-.8Z',
      'M15.6 8.6a5 5 0 0 1 0 6.8',
      'M18.6 5.5a9 9 0 0 1 0 13',
    ],
  },
  'volume-x': {
    paths: [
      'M11 4.7 6.6 8H3.5A1.5 1.5 0 0 0 2 9.5v5A1.5 1.5 0 0 0 3.5 16h3.1l4.4 3.3A1 1 0 0 0 12.6 18.5v-13a1 1 0 0 0-1.6-.8Z',
      'M16 9l5 5M21 9l-5 5',
    ],
  },
  list: {
    paths: ['M4 6h16', 'M4 12h16', 'M4 18h10'],
  },
  music: {
    paths: [
      'M9 18V5l11-2v13',
      'M6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z',
      'M17 19a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z',
    ],
  },
  disc: {
    paths: [
      'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z',
      'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z',
      'M12 11.5a.5.5 0 1 0 0 1 .5.5 0 0 0 0-1Z',
    ],
  },
  wave: {
    filled: true,
    paths: [
      'M3 10a1.5 1.5 0 0 1 3 0v4a1.5 1.5 0 0 1-3 0v-4Zm4.5-4a1.5 1.5 0 0 1 3 0v12a1.5 1.5 0 0 1-3 0V6Zm4.5-2a1.5 1.5 0 0 1 3 0v16a1.5 1.5 0 0 1-3 0V4Zm4.5 4a1.5 1.5 0 0 1 3 0v8a1.5 1.5 0 0 1-3 0V8Zm4.5 2a1.5 1.5 0 0 1 3 0v4a1.5 1.5 0 0 1-3 0v-4Z',
    ],
  },
  quote: {
    paths: [
      'M9 7H5.5A2.5 2.5 0 0 0 3 9.5v3A2.5 2.5 0 0 0 5.5 15H8v.5a2.5 2.5 0 0 1-2.5 2.5H5',
      'M20 7h-3.5A2.5 2.5 0 0 0 14 9.5v3a2.5 2.5 0 0 0 2.5 2.5H19v.5a2.5 2.5 0 0 1-2.5 2.5H16',
    ],
  },
}

const props = withDefaults(defineProps<{ name: IconName; size?: number | string }>(), {
  size: 22,
})

const definition = computed(() => icons[props.name] ?? icons.music)
const dimension = computed(() =>
  typeof props.size === 'number' ? `${props.size}px` : props.size,
)
</script>

<template>
  <svg
    class="app-icon"
    :width="dimension"
    :height="dimension"
    viewBox="0 0 24 24"
    :fill="definition.filled ? 'currentColor' : 'none'"
    :stroke="definition.filled ? 'none' : 'currentColor'"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    focusable="false"
  >
    <path v-for="(path, index) in definition.paths" :key="index" :d="path" />
  </svg>
</template>

<style scoped>
.app-icon {
  display: block;
  flex: none;
}
</style>
