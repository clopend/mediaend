<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import { formatBytes, formatDurationLong } from '../lib/format'
import type { Album } from '../lib/types'
import { useLibrary } from '../stores/library'
import { usePlayer } from '../stores/player'
import AppIcon from './AppIcon.vue'
import CoverArt from './CoverArt.vue'
import TrackList from './TrackList.vue'

type SortKey = 'title' | 'artist' | 'album' | 'duration'
type ViewMode = 'tracks' | 'albums'

const library = useLibrary()
const player = usePlayer()

const query = ref('')
const sort = ref<SortKey>('title')
const view = ref<ViewMode>('tracks')
const selectedAlbumKey = ref<string | null>(null)

const filteredTracks = computed(() => {
  const needle = query.value.trim().toLowerCase()
  let tracks = library.state.tracks
  if (needle) {
    tracks = tracks.filter((track) =>
      [track.title, track.artist, track.album, track.albumArtist].some((value) =>
        value?.toLowerCase().includes(needle),
      ),
    )
  }
  const collator = new Intl.Collator('zh-CN', { numeric: true, sensitivity: 'base' })
  return [...tracks].sort((a, b) => {
    switch (sort.value) {
      case 'artist':
        return (
          collator.compare(a.artist || '', b.artist || '') ||
          collator.compare(a.album || '', b.album || '') ||
          (a.trackNo ?? 0) - (b.trackNo ?? 0) ||
          collator.compare(a.title, b.title)
        )
      case 'album':
        return (
          collator.compare(a.album || '', b.album || '') ||
          (a.trackNo ?? 0) - (b.trackNo ?? 0) ||
          collator.compare(a.title, b.title)
        )
      case 'duration':
        return a.duration - b.duration || collator.compare(a.title, b.title)
      default:
        return collator.compare(a.title, b.title)
    }
  })
})

const albums = computed<Album[]>(() => {
  const map = new Map<string, Album>()
  const collator = new Intl.Collator('zh-CN', { numeric: true, sensitivity: 'base' })

  for (const track of filteredTracks.value) {
    const title = track.album?.trim() || '未知专辑'
    const artist =
      track.albumArtist?.trim() || track.artist?.trim() || '未知艺术家'
    const key = `${artist}\u0000${title}`
    let album = map.get(key)
    if (!album) {
      album = {
        key,
        title,
        artist,
        year: track.year,
        tracks: [],
        coverTrack: track,
      }
      map.set(key, album)
    }
    album.tracks.push(track)
    if (!album.coverTrack.hasCover && track.hasCover) {
      album.coverTrack = track
    }
    if (!album.year && track.year) album.year = track.year
  }

  const list = [...map.values()]
  for (const album of list) {
    album.tracks.sort(
      (a, b) =>
        (a.trackNo ?? 999) - (b.trackNo ?? 999) ||
        collator.compare(a.title, b.title),
    )
  }
  return list.sort((a, b) => collator.compare(a.title, b.title))
})

const selectedAlbum = computed(
  () => albums.value.find((album) => album.key === selectedAlbumKey.value) ?? null,
)

const hasTracks = computed(() => library.state.tracks.length > 0)
const isEmpty = computed(
  () => !library.state.loading && !hasTracks.value && !library.state.scanning,
)
const noResults = computed(
  () =>
    hasTracks.value &&
    !library.state.loading &&
    filteredTracks.value.length === 0,
)

watch(query, () => {
  selectedAlbumKey.value = null
})

watch(
  () => library.state.tracks,
  () => {
    if (selectedAlbumKey.value && !selectedAlbum.value) {
      selectedAlbumKey.value = null
    }
  },
)

function openAlbum(album: Album) {
  selectedAlbumKey.value = album.key
  window.scrollTo({ top: 0, behavior: 'smooth' })
}

function closeAlbum() {
  selectedAlbumKey.value = null
}

function playAlbum(album: Album) {
  const first = album.tracks[0]
  if (first) player.playTrack(first, album.tracks)
}
</script>

<template>
  <div class="library">
    <section v-if="!selectedAlbum" class="hero">
      <p class="eyebrow"><span class="live-dot"></span>YOUR LIBRARY</p>
      <h1>音乐，<span class="gradient-text">随时在场。</span></h1>
      <p class="hero-copy">
        多格式无损播放，服务器按需转码。把音乐放在服务器上，随时随地打开浏览器就能听。
      </p>
      <div class="stats">
        <span class="stat">
          <strong>{{ library.state.stats.tracks }}</strong> 首歌曲
        </span>
        <span class="stat">
          <strong>{{ library.state.stats.albums }}</strong> 张专辑
        </span>
        <span class="stat">
          <strong>{{ formatBytes(library.state.stats.totalBytes) }}</strong> 媒体库
        </span>
        <span class="stat subtle">
          {{ formatDurationLong(library.state.stats.totalDuration) }}
        </span>
      </div>
    </section>

    <div v-if="library.state.error" class="error-banner">
      <AppIcon name="refresh" :size="16" />
      <span>{{ library.state.error }}</span>
      <button type="button" @click="library.load()">重试</button>
    </div>

    <div v-if="!selectedAlbum" class="toolbar">
      <label class="search">
        <AppIcon name="search" :size="18" />
        <input
          v-model="query"
          type="search"
          placeholder="搜索歌曲、艺术家或专辑"
          enterkeyhint="search"
          autocomplete="off"
          spellcheck="false"
        />
        <button
          v-if="query"
          type="button"
          class="clear"
          aria-label="清空搜索"
          @click="query = ''"
        >
          <AppIcon name="close" :size="13" />
        </button>
      </label>

      <div class="sort">
        <select v-model="sort" aria-label="排序方式">
          <option value="title">按标题</option>
          <option value="artist">按艺术家</option>
          <option value="album">按专辑</option>
          <option value="duration">按时长</option>
        </select>
        <AppIcon name="chevron-down" :size="13" />
      </div>
    </div>

    <div v-if="!selectedAlbum && hasTracks" class="view-bar">
      <div class="view-switch" role="tablist" aria-label="浏览方式">
        <button
          type="button"
          role="tab"
          :aria-selected="view === 'tracks'"
          :class="{ active: view === 'tracks' }"
          @click="view = 'tracks'"
        >
          歌曲
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="view === 'albums'"
          :class="{ active: view === 'albums' }"
          @click="view = 'albums'"
        >
          专辑
        </button>
      </div>
      <span class="result-count">
        {{ view === 'tracks' ? `${filteredTracks.length} 首` : `${albums.length} 张` }}
      </span>
    </div>

    <div v-if="library.state.loading && !hasTracks" class="skeleton-list">
      <div v-for="index in 8" :key="index" class="skeleton-row">
        <span class="skeleton thumb"></span>
        <span class="skeleton lines">
          <span class="skeleton line" style="width: 42%"></span>
          <span class="skeleton line short" style="width: 26%"></span>
        </span>
      </div>
    </div>

    <div v-else-if="library.state.scanning && !hasTracks" class="empty-state scanning">
      <span class="scan-spinner"></span>
      <h2>正在扫描音乐库</h2>
      <p>首次扫描会读取音频元数据，音乐较多时可能需要一点时间。</p>
    </div>

    <div v-else-if="isEmpty" class="empty-state">
      <span class="empty-icon"><AppIcon name="music" :size="32" /></span>
      <h2>音乐库还是空的</h2>
      <p>
        把音乐文件放进服务器的音乐目录（容器内为 <code>/music</code>），然后重新扫描。
      </p>
      <button type="button" class="btn btn-primary" @click="library.scan()">
        <AppIcon name="refresh" :size="16" />
        扫描音乐库
      </button>
    </div>

    <template v-else-if="selectedAlbum">
      <button type="button" class="back-link" @click="closeAlbum">
        <AppIcon name="chevron-left" :size="16" />
        全部专辑
      </button>

      <section class="album-detail">
        <div class="album-detail-art">
          <CoverArt :track="selectedAlbum.coverTrack" />
        </div>
        <div class="album-detail-info">
          <p class="eyebrow">ALBUM</p>
          <h2>{{ selectedAlbum.title }}</h2>
          <p class="album-meta">
            {{ selectedAlbum.artist }}
            <template v-if="selectedAlbum.year">
              <span class="sep">·</span>{{ selectedAlbum.year }}
            </template>
            <span class="sep">·</span>{{ selectedAlbum.tracks.length }} 首
          </p>
          <div class="album-actions">
            <button type="button" class="btn btn-primary" @click="playAlbum(selectedAlbum)">
              <AppIcon name="play" :size="16" />
              播放全部
            </button>
          </div>
        </div>
      </section>

      <TrackList
        :tracks="selectedAlbum.tracks"
        :queue="selectedAlbum.tracks"
        :show-cover="false"
      />
    </template>

    <div v-else-if="noResults" class="empty-state compact">
      <span class="empty-icon"><AppIcon name="search" :size="26" /></span>
      <h2>没有找到 “{{ query }}”</h2>
      <p>试试别的关键词，或者清空搜索。</p>
      <button type="button" class="btn btn-ghost" @click="query = ''">清空搜索</button>
    </div>

    <template v-else-if="view === 'tracks'">
      <div class="list-heading">
        <h2>全部歌曲</h2>
        <span>{{ filteredTracks.length }} 首</span>
      </div>
      <TrackList :tracks="filteredTracks" :queue="filteredTracks" />
    </template>

    <template v-else>
      <div class="album-grid">
        <article
          v-for="album in albums"
          :key="album.key"
          class="album-card"
          tabindex="0"
          role="button"
          :aria-label="`打开专辑 ${album.title}`"
          @click="openAlbum(album)"
          @keydown.enter="openAlbum(album)"
        >
          <div class="album-cover">
            <CoverArt :track="album.coverTrack" />
            <button
              type="button"
              class="album-play"
              :aria-label="`播放专辑 ${album.title}`"
              @click.stop="playAlbum(album)"
            >
              <AppIcon name="play" :size="18" />
            </button>
          </div>
          <h3>{{ album.title }}</h3>
          <p>{{ album.artist }} · {{ album.tracks.length }} 首</p>
        </article>
      </div>
    </template>
  </div>
</template>

<style scoped>
.library {
  width: 100%;
  max-width: 1080px;
  margin: 0 auto;
  padding: 8px 18px 20px;
}

.hero {
  position: relative;
  padding: 26px 4px 22px;
  overflow: hidden;
}

.hero::after {
  content: '';
  position: absolute;
  top: -60px;
  right: -80px;
  width: 300px;
  height: 300px;
  border-radius: 50%;
  background: radial-gradient(circle, var(--accent-soft), transparent 68%);
  pointer-events: none;
}

.eyebrow {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.18em;
  color: var(--muted);
}

.live-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 0 4px var(--accent-soft);
}

.hero h1 {
  margin-top: 12px;
  font-size: clamp(32px, 8.5vw, 54px);
  font-weight: 800;
  letter-spacing: -0.045em;
  line-height: 1.08;
}

.gradient-text {
  background: var(--gradient);
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
}

.hero-copy {
  max-width: 460px;
  margin-top: 12px;
  font-size: 13.5px;
  line-height: 1.65;
  color: var(--muted);
}

.stats {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 18px;
  margin-top: 18px;
  font-size: 12px;
  color: var(--muted);
}

.stat strong {
  color: var(--text);
  font-size: 13px;
  font-weight: 700;
  margin-right: 2px;
}

.stat.subtle {
  opacity: 0.75;
}

.toolbar {
  display: flex;
  gap: 10px;
  margin-top: 6px;
}

.search {
  display: flex;
  align-items: center;
  gap: 9px;
  flex: 1;
  min-width: 0;
  height: 46px;
  padding: 0 12px 0 15px;
  border-radius: 15px;
  border: 1px solid var(--line);
  background: var(--surface-soft);
  color: var(--muted);
  transition:
    border-color 0.2s ease,
    background-color 0.2s ease,
    box-shadow 0.2s ease;
}

.search:focus-within {
  border-color: var(--accent);
  background: var(--surface);
  box-shadow: 0 0 0 4px var(--accent-soft);
}

.search input {
  flex: 1;
  min-width: 0;
  height: 100%;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text);
  font-size: 14px;
}

.search input::placeholder {
  color: var(--muted);
}

.search input::-webkit-search-cancel-button {
  display: none;
}

.clear {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border-radius: 50%;
  background: var(--line);
  color: var(--text-soft);
}

.sort {
  position: relative;
  display: flex;
  align-items: center;
  flex: none;
}

.sort select {
  appearance: none;
  height: 46px;
  padding: 0 34px 0 15px;
  border-radius: 15px;
  border: 1px solid var(--line);
  background: var(--surface-soft);
  color: var(--text-soft);
  font-size: 12.5px;
  font-weight: 600;
  outline: none;
  cursor: pointer;
}

.sort svg {
  position: absolute;
  right: 13px;
  pointer-events: none;
  color: var(--muted);
}

.view-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin: 20px 2px 14px;
}

.view-switch {
  display: inline-flex;
  gap: 2px;
  padding: 3px;
  border-radius: 999px;
  border: 1px solid var(--line);
  background: var(--surface-soft);
}

.view-switch button {
  padding: 6px 16px;
  border-radius: 999px;
  font-size: 12.5px;
  font-weight: 650;
  color: var(--muted);
  transition:
    background-color 0.2s ease,
    color 0.2s ease,
    box-shadow 0.2s ease;
}

.view-switch button.active {
  background: var(--surface);
  color: var(--text);
  box-shadow: var(--shadow-md);
}

.result-count {
  font-size: 12px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}

.list-heading {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  padding: 8px 12px 12px;
}

.list-heading h2 {
  font-size: 15px;
  font-weight: 700;
  letter-spacing: -0.01em;
}

.list-heading span {
  font-size: 12px;
  color: var(--muted);
}

.album-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 18px 14px;
  padding: 4px 2px;
}

.album-card {
  min-width: 0;
  cursor: pointer;
  border-radius: var(--radius-lg);
  transition: transform 0.2s ease;
}

.album-card:hover {
  transform: translateY(-3px);
}

.album-cover {
  position: relative;
  border-radius: 18px;
  overflow: hidden;
  box-shadow: var(--shadow-md);
}

.album-cover :deep(.cover-art) {
  transition: transform 0.4s ease;
}

.album-card:hover .album-cover :deep(.cover-art) {
  transform: scale(1.035);
}

.album-play {
  position: absolute;
  right: 10px;
  bottom: 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: rgba(12, 10, 20, 0.62);
  backdrop-filter: blur(10px);
  color: #fff;
  opacity: 0;
  transform: translateY(6px);
  transition:
    opacity 0.2s ease,
    transform 0.2s ease,
    background-color 0.2s ease;
}

.album-card:hover .album-play,
.album-card:focus-visible .album-play {
  opacity: 1;
  transform: translateY(0);
}

.album-play:hover {
  background: var(--accent);
}

.album-card h3 {
  margin-top: 9px;
  font-size: 13.5px;
  font-weight: 650;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.album-card p {
  margin-top: 2px;
  font-size: 11.5px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.back-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  margin: 14px 0 18px;
  padding: 8px 12px 8px 8px;
  border-radius: 999px;
  color: var(--muted);
  font-size: 12.5px;
  font-weight: 600;
  transition:
    background-color 0.2s ease,
    color 0.2s ease;
}

.back-link:hover {
  background: var(--surface-soft);
  color: var(--text);
}

.album-detail {
  display: flex;
  align-items: flex-end;
  gap: 22px;
  margin-bottom: 22px;
}

.album-detail-art {
  width: clamp(110px, 30vw, 190px);
  flex: none;
  border-radius: 20px;
  overflow: hidden;
  box-shadow: var(--shadow-lg);
}

.album-detail-info {
  min-width: 0;
  padding-bottom: 4px;
}

.album-detail-info h2 {
  margin-top: 6px;
  font-size: clamp(24px, 6vw, 42px);
  font-weight: 800;
  letter-spacing: -0.04em;
  line-height: 1.1;
}

.album-meta {
  margin-top: 6px;
  font-size: 12.5px;
  color: var(--muted);
}

.album-meta .sep {
  margin: 0 6px;
  opacity: 0.6;
}

.album-actions {
  margin-top: 14px;
}

.error-banner {
  display: flex;
  align-items: center;
  gap: 9px;
  margin-top: 8px;
  padding: 10px 14px;
  border-radius: 13px;
  border: 1px solid rgba(255, 100, 130, 0.25);
  background: rgba(255, 90, 120, 0.08);
  color: #ff8ba0;
  font-size: 12.5px;
}

.error-banner span {
  flex: 1;
  min-width: 0;
}

.error-banner button {
  color: var(--text);
  font-weight: 650;
  text-decoration: underline;
  text-underline-offset: 3px;
}

.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-height: 320px;
  padding: 40px 24px;
  text-align: center;
  border-radius: var(--radius-xl);
  border: 1px dashed var(--line-strong);
  background: var(--surface-soft);
}

.empty-state h2 {
  margin-top: 14px;
  font-size: 18px;
  font-weight: 700;
}

.empty-state p {
  max-width: 360px;
  margin-top: 8px;
  font-size: 13px;
  line-height: 1.65;
  color: var(--muted);
}

.empty-state code {
  padding: 1px 6px;
  border-radius: 5px;
  background: var(--line);
  color: var(--text-soft);
  font-size: 12px;
}

.empty-state .btn {
  margin-top: 18px;
}

.empty-state.compact {
  min-height: 260px;
}

.empty-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 64px;
  height: 64px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent);
}

.scan-spinner {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  border: 3px solid var(--line-strong);
  border-top-color: var(--accent);
  animation: spin 0.9s linear infinite;
}

.skeleton-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 6px 4px;
}

.skeleton-row {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 9px 10px;
}

.skeleton.thumb {
  width: 46px;
  height: 46px;
  border-radius: 11px;
  flex: none;
}

.skeleton.lines {
  display: flex;
  flex-direction: column;
  gap: 8px;
  flex: 1;
}

.skeleton.line {
  height: 10px;
}

.skeleton.line.short {
  height: 8px;
}

@media (min-width: 720px) {
  .library {
    padding: 20px 34px 24px;
  }

  .hero {
    padding: 36px 4px 26px;
  }

  .hero-copy {
    font-size: 14px;
  }

  .album-grid {
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 24px 20px;
  }

  .album-play {
    opacity: 0.92;
    transform: none;
  }

  .album-detail {
    gap: 30px;
    margin-bottom: 28px;
  }
}

@media (min-width: 1024px) {
  .library {
    padding-top: 30px;
  }

  .hero {
    padding-top: 44px;
  }
}
</style>
