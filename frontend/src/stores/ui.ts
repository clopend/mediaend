import { reactive } from 'vue'

const state = reactive({ nowPlaying: false })

export function useUi() {
  return {
    state,
    openNowPlaying() {
      state.nowPlaying = true
    },
    closeNowPlaying() {
      state.nowPlaying = false
    },
    toggleNowPlaying() {
      state.nowPlaying = !state.nowPlaying
    },
  }
}
