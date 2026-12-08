import { reactive } from 'vue'

import { errorMessage, api } from '../lib/api'
import type { LibraryStats, Track } from '../lib/types'

interface LibraryState {
  tracks: Track[]
  stats: LibraryStats
  scannedAt: number
  loading: boolean
  initialized: boolean
  scanning: boolean
  error: string | null
}

const emptyStats: LibraryStats = {
  tracks: 0,
  artists: 0,
  albums: 0,
  totalBytes: 0,
  totalDuration: 0,
}

const state = reactive<LibraryState>({
  tracks: [],
  stats: emptyStats,
  scannedAt: 0,
  loading: true,
  initialized: false,
  scanning: false,
  error: null,
})

let pollTimer: number | null = null
let pollBusy = false

async function load() {
  if (!state.initialized) state.loading = true
  try {
    const data = await api.library()
    state.tracks = data.tracks
    state.stats = data.stats
    state.scannedAt = data.scannedAt
    state.scanning = data.scanning
    state.error = null
    if (data.scanning) startPolling()
  } catch (error) {
    state.error = errorMessage(error)
  } finally {
    state.loading = false
    state.initialized = true
  }
}

function startPolling() {
  if (pollTimer != null) return
  pollTimer = window.setInterval(pollScan, 1600)
}

function stopPolling() {
  if (pollTimer != null) {
    window.clearInterval(pollTimer)
    pollTimer = null
  }
}

async function pollScan() {
  if (pollBusy) return
  pollBusy = true
  try {
    const status = await api.status()
    state.scanning = status.scanning
    if (!status.scanning) {
      stopPolling()
      await load()
    }
  } catch {
    /* transient network issue, try again next tick */
  } finally {
    pollBusy = false
  }
}

async function checkStatus() {
  try {
    const status = await api.status()
    state.scanning = status.scanning
    if (status.scanning) startPolling()
  } catch {
    /* library call will surface connectivity errors */
  }
}

async function scan() {
  if (state.scanning) return
  state.scanning = true
  state.error = null
  try {
    await api.scan()
    startPolling()
  } catch (error) {
    state.scanning = false
    state.error = errorMessage(error)
  }
}

async function init() {
  if (state.initialized) return
  await Promise.all([load(), checkStatus()])
}

export function useLibrary() {
  return { state, init, load, scan }
}
