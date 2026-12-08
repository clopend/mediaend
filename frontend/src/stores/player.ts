import { reactive } from 'vue'

import { coverUrl, streamUrl } from '../lib/api'
import type { Track } from '../lib/types'

export type RepeatMode = 'off' | 'all' | 'one'

interface PlayerState {
  queue: Track[]
  index: number
  current: Track | null
  playing: boolean
  loading: boolean
  currentTime: number
  duration: number
  buffered: number
  volume: number
  muted: boolean
  shuffle: boolean
  repeat: RepeatMode
  error: string | null
}

const VOLUME_KEY = 'mediaend-volume'
const SHUFFLE_KEY = 'mediaend-shuffle'
const REPEAT_KEY = 'mediaend-repeat'
const LAST_TRACK_KEY = 'mediaend-last-track'

function storedVolume(): number {
  const raw = Number(localStorage.getItem(VOLUME_KEY))
  return Number.isFinite(raw) && raw >= 0 && raw <= 1 ? raw : 0.9
}

function storedRepeat(): RepeatMode {
  const raw = localStorage.getItem(REPEAT_KEY)
  return raw === 'all' || raw === 'one' ? raw : 'off'
}

const state = reactive<PlayerState>({
  queue: [],
  index: -1,
  current: null,
  playing: false,
  loading: false,
  currentTime: 0,
  duration: 0,
  buffered: 0,
  volume: storedVolume(),
  muted: false,
  shuffle: localStorage.getItem(SHUFFLE_KEY) === '1',
  repeat: storedRepeat(),
  error: null,
})

let audio: HTMLAudioElement | null = null
let attemptedFallback = false
let pendingSeek: number | null = null

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value))
}

function ensureAudio(): HTMLAudioElement {
  if (audio) return audio
  const element = new Audio()
  element.preload = 'metadata'
  element.volume = state.volume
  element.muted = state.muted

  element.addEventListener('timeupdate', syncPosition)
  element.addEventListener('durationchange', syncPosition)
  element.addEventListener('progress', syncBuffered)
  element.addEventListener('loadedmetadata', onLoadedMetadata)
  element.addEventListener('canplay', () => {
    state.loading = false
  })
  element.addEventListener('playing', () => {
    state.loading = false
    state.playing = true
  })
  element.addEventListener('waiting', () => {
    state.loading = true
  })
  element.addEventListener('play', () => {
    state.playing = true
    state.error = null
    setMediaPlaybackState('playing')
  })
  element.addEventListener('pause', () => {
    state.playing = false
    setMediaPlaybackState('paused')
  })
  element.addEventListener('ended', onEnded)
  element.addEventListener('error', onAudioError)

  audio = element
  setupMediaSession()
  return element
}

function syncPosition() {
  if (!audio) return
  state.currentTime = audio.currentTime
  if (Number.isFinite(audio.duration) && audio.duration > 0) {
    state.duration = audio.duration
  } else if (state.current?.duration) {
    state.duration = state.current.duration
  }
  syncBuffered()
  updatePositionState()
}

function syncBuffered() {
  if (!audio) return
  let buffered = 0
  for (let index = 0; index < audio.buffered.length; index += 1) {
    buffered = Math.max(buffered, audio.buffered.end(index))
  }
  state.buffered = buffered
}

function onLoadedMetadata() {
  if (!audio) return
  state.loading = false
  if (Number.isFinite(audio.duration) && audio.duration > 0) {
    state.duration = audio.duration
  }
  if (pendingSeek != null) {
    const target = clamp(pendingSeek, 0, Math.max(0, (audio.duration || state.duration) - 0.05))
    try {
      audio.currentTime = target
      state.currentTime = target
    } catch {
      /* seek can fail before the resource is ready */
    }
    pendingSeek = null
  }
  updatePositionState()
}

function playCurrent() {
  const element = ensureAudio()
  if (!state.current) return
  if (!element.src) {
    loadTrack(state.current, true)
    return
  }
  element.play().catch(onPlayRejected)
}

function onPlayRejected(error: unknown) {
  state.playing = false
  if (error instanceof DOMException && error.name === 'NotAllowedError') {
    // Autoplay was blocked; the next explicit tap on play will work.
    return
  }
  if (error instanceof DOMException && error.name === 'AbortError') return
  state.loading = false
  if (!state.error) state.error = '播放启动失败，请重试'
}

function loadTrack(track: Track, autoplay = true, position = 0) {
  const element = ensureAudio()
  state.current = track
  state.error = null
  state.loading = true
  state.playing = false
  state.currentTime = position
  state.duration = track.duration || 0
  state.buffered = 0
  attemptedFallback = false
  pendingSeek = position > 0 ? position : null

  element.src = streamUrl(track.id)
  element.load()
  updateMediaSession(track)
  if (autoplay) {
    element.play().catch(onPlayRejected)
  }
  try {
    localStorage.setItem(LAST_TRACK_KEY, track.id)
  } catch {
    /* private mode */
  }
}

function playTrack(track: Track, queue?: Track[]) {
  const list = queue && queue.length ? [...queue] : [track]
  if (state.current?.id === track.id) {
    state.queue = list
    state.index = Math.max(0, list.findIndex((item) => item.id === track.id))
    toggle()
    return
  }
  state.queue = list
  state.index = Math.max(0, list.findIndex((item) => item.id === track.id))
  loadTrack(track, true)
}

function playAt(index: number) {
  const track = state.queue[index]
  if (!track) return
  state.index = index
  loadTrack(track, true)
}

/** Restore the last played track (paused) after the library loads. */
function restoreLast(tracks: Track[]) {
  if (state.current || state.queue.length || !navigator.onLine) return
  let id: string | null = null
  try {
    id = localStorage.getItem(LAST_TRACK_KEY)
  } catch {
    return
  }
  if (!id) return
  const index = tracks.findIndex((track) => track.id === id)
  if (index < 0) return
  state.queue = [...tracks]
  state.index = index
  loadTrack(tracks[index], false)
}

function toggle() {
  if (!state.current) return
  const element = ensureAudio()
  if (state.playing) {
    element.pause()
    return
  }
  if (!element.src) {
    loadTrack(state.current, true)
    return
  }
  if (element.ended) {
    element.currentTime = 0
  }
  playCurrent()
}

function next(auto = false) {
  if (!state.queue.length) return
  if (auto && state.repeat === 'one') {
    seek(0)
    playCurrent()
    return
  }
  if (
    auto &&
    state.repeat === 'off' &&
    !state.shuffle &&
    state.index >= state.queue.length - 1
  ) {
    state.playing = false
    return
  }

  let nextIndex: number
  if (state.shuffle && state.queue.length > 1) {
    do {
      nextIndex = Math.floor(Math.random() * state.queue.length)
    } while (nextIndex === state.index)
  } else {
    nextIndex = state.index + 1
  }
  if (nextIndex >= state.queue.length) nextIndex = 0
  state.index = nextIndex
  loadTrack(state.queue[nextIndex], true)
}

function previous() {
  if (!state.queue.length) return
  if (audio && audio.currentTime > 3) {
    seek(0)
    return
  }
  let previousIndex: number
  if (state.shuffle && state.queue.length > 1) {
    do {
      previousIndex = Math.floor(Math.random() * state.queue.length)
    } while (previousIndex === state.index)
  } else {
    previousIndex = state.index - 1
  }
  if (previousIndex < 0) previousIndex = state.queue.length - 1
  state.index = previousIndex
  loadTrack(state.queue[previousIndex], true)
}

function onEnded() {
  if (state.repeat === 'one') {
    seek(0)
    playCurrent()
    return
  }
  next(true)
}

function seek(seconds: number) {
  if (!state.current) return
  const duration = state.duration || state.current.duration || 0
  const target = clamp(seconds, 0, Math.max(0, duration > 0 ? duration - 0.02 : seconds))
  state.currentTime = target
  if (audio && Number.isFinite(audio.duration) && audio.duration > 0) {
    try {
      audio.currentTime = target
    } catch {
      pendingSeek = target
    }
  } else {
    pendingSeek = target
  }
  updatePositionState()
}

function setVolume(value: number) {
  state.volume = clamp(value, 0, 1)
  state.muted = false
  if (audio) {
    audio.volume = state.volume
    audio.muted = false
  }
  try {
    localStorage.setItem(VOLUME_KEY, String(state.volume))
  } catch {
    /* private mode */
  }
}

function toggleMute() {
  state.muted = !state.muted
  if (audio) audio.muted = state.muted
}

function toggleShuffle() {
  state.shuffle = !state.shuffle
  try {
    localStorage.setItem(SHUFFLE_KEY, state.shuffle ? '1' : '0')
  } catch {
    /* private mode */
  }
}

function cycleRepeat() {
  state.repeat =
    state.repeat === 'off' ? 'all' : state.repeat === 'all' ? 'one' : 'off'
  try {
    localStorage.setItem(REPEAT_KEY, state.repeat)
  } catch {
    /* private mode */
  }
}

function onAudioError() {
  const element = audio
  const current = state.current
  if (!element || !current) return
  const code = element.error?.code

  if (current.direct && !attemptedFallback) {
    attemptedFallback = true
    const position = Number.isFinite(element.currentTime) ? element.currentTime : state.currentTime
    pendingSeek = position > 0 ? position : null
    state.loading = true
    state.error = null
    element.src = streamUrl(current.id, true)
    element.load()
    element.play().catch(onPlayRejected)
    return
  }

  state.loading = false
  state.playing = false
  state.error =
    code === MediaError.MEDIA_ERR_SRC_NOT_SUPPORTED
      ? '无法解码该音频，转码播放也失败了'
      : '播放出错，请检查服务器或文件是否可用'
}

function setMediaPlaybackState(value: MediaSessionPlaybackState) {
  if (!('mediaSession' in navigator)) return
  try {
    navigator.mediaSession.playbackState = value
  } catch {
    /* unsupported */
  }
}

function updateMediaSession(track: Track) {
  if (!('mediaSession' in navigator) || typeof MediaMetadata === 'undefined') return
  const artworkUrl = track.hasCover
    ? new URL(coverUrl(track.id, track.mtime), window.location.origin).href
    : new URL('/icons/icon-512.png', window.location.origin).href
  try {
    navigator.mediaSession.metadata = new MediaMetadata({
      title: track.title,
      artist: track.artist || '未知艺术家',
      album: track.album || '',
      artwork: [
        {
          src: artworkUrl,
          sizes: '512x512',
          type: track.hasCover ? 'image/jpeg' : 'image/png',
        },
      ],
    })
  } catch {
    /* ignore malformed metadata */
  }
}

function updatePositionState() {
  if (!('mediaSession' in navigator) || !navigator.mediaSession.setPositionState) return
  const element = audio
  const duration = element?.duration
  if (!element || !Number.isFinite(duration) || !duration || duration <= 0) return
  try {
    navigator.mediaSession.setPositionState({
      duration,
      playbackRate: element.playbackRate,
      position: clamp(element.currentTime, 0, duration),
    })
  } catch {
    /* ignore transient invalid states */
  }
}

function setupMediaSession() {
  if (!('mediaSession' in navigator)) return
  const handlers: Array<[MediaSessionAction, MediaSessionActionHandler]> = [
    ['play', () => playCurrent()],
    ['pause', () => audio?.pause()],
    ['previoustrack', () => previous()],
    ['nexttrack', () => next()],
    [
      'seekto',
      (details) => {
        if (typeof details.seekTime === 'number') seek(details.seekTime)
      },
    ],
    ['seekbackward', (details) => seek(state.currentTime - (details.seekOffset ?? 10))],
    ['seekforward', (details) => seek(state.currentTime + (details.seekOffset ?? 10))],
  ]
  for (const [action, handler] of handlers) {
    try {
      navigator.mediaSession.setActionHandler(action, handler)
    } catch {
      /* unsupported action */
    }
  }
}

export function usePlayer() {
  return {
    state,
    playTrack,
    playAt,
    restoreLast,
    toggle,
    next,
    previous,
    seek,
    setVolume,
    toggleMute,
    toggleShuffle,
    cycleRepeat,
  }
}
