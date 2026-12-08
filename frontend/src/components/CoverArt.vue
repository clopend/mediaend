<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import { coverUrl } from '../lib/api'
import type { Track } from '../lib/types'
import AppIcon from './AppIcon.vue'

const props = defineProps<{ track?: Track | null }>()

const failed = ref(false)
const loaded = ref(false)

watch(
  () => props.track?.id,
  () => {
    failed.value = false
    loaded.value = false
  },
)

const source = computed(() => {
  if (!props.track?.hasCover) return null
  return coverUrl(props.track.id, props.track.mtime)
})

const hue = computed(() => {
  let hash = 0
  for (const char of props.track?.id ?? 'mediaend') {
    hash = (hash * 31 + char.charCodeAt(0)) % 360
  }
  // Keep placeholders in the app's violet → rose palette.
  return 242 + (hash % 78)
})

const initials = computed(() => {
  const raw = (props.track?.title || '?').trim()
  const cleaned =
    raw.replace(/^\s*\d{1,3}\s*[-._·、]\s*/, '').trim() || raw
  return Array.from(cleaned).slice(0, 2).join('').toUpperCase()
})

const style = computed(() => ({ '--cover-hue': String(hue.value) }))
</script>

<template>
  <div class="cover-art" :style="style">
    <img
      v-if="source && !failed"
      :src="source"
      :alt="track?.title ? `${track.title} 封面` : '专辑封面'"
      loading="lazy"
      decoding="async"
      :class="{ loaded }"
      @load="loaded = true"
      @error="failed = true"
    />
    <div v-else class="fallback" aria-hidden="true">
      <span class="initials">{{ initials }}</span>
      <AppIcon name="wave" class="mark" />
    </div>
  </div>
</template>

<style scoped>
.cover-art {
  position: relative;
  width: 100%;
  aspect-ratio: 1;
  overflow: hidden;
  border-radius: inherit;
  background: hsl(var(--cover-hue) 40% 22%);
  isolation: isolate;
  container-type: inline-size;
}

.cover-art img {
  width: 100%;
  height: 100%;
  display: block;
  object-fit: cover;
  opacity: 0;
  transition: opacity 0.35s ease;
}

.cover-art img.loaded {
  opacity: 1;
}

.fallback {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background:
    radial-gradient(120% 120% at 20% 10%, rgba(255, 255, 255, 0.28), transparent 55%),
    linear-gradient(
      135deg,
      hsl(var(--cover-hue) 62% 58%),
      hsl(calc(var(--cover-hue) + 40) 68% 38%)
    );
  color: rgba(255, 255, 255, 0.95);
}

.initials {
  font-size: 1.6rem;
  font-size: clamp(16px, 24cqw, 64px);
  font-weight: 700;
  letter-spacing: 0.04em;
  text-shadow: 0 1px 10px rgba(0, 0, 0, 0.18);
  user-select: none;
}

.mark {
  position: absolute;
  right: 8%;
  bottom: 8%;
  width: 22%;
  height: auto;
  opacity: 0.3;
}
</style>
