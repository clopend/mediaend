import { ref } from 'vue'

type Theme = 'light' | 'dark'

const STORAGE_KEY = 'mediaend-theme'
const media = window.matchMedia('(prefers-color-scheme: dark)')

function readStored(): Theme | null {
  try {
    const value = localStorage.getItem(STORAGE_KEY)
    return value === 'light' || value === 'dark' ? value : null
  } catch {
    return null
  }
}

const stored = readStored()
const theme = ref<Theme>(stored ?? (media.matches ? 'dark' : 'light'))

function apply(value: Theme) {
  const root = document.documentElement
  root.dataset.theme = value
  root.style.colorScheme = value
  const meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]')
  if (meta) {
    meta.content = value === 'dark' ? '#08080b' : '#f6f5f9'
  }
}

apply(theme.value)

media.addEventListener('change', (event) => {
  if (!readStored()) {
    theme.value = event.matches ? 'dark' : 'light'
    apply(theme.value)
  }
})

export function useTheme() {
  function setTheme(value: Theme) {
    theme.value = value
    apply(value)
    try {
      localStorage.setItem(STORAGE_KEY, value)
    } catch {
      /* private mode */
    }
  }

  function toggleTheme() {
    setTheme(theme.value === 'dark' ? 'light' : 'dark')
  }

  return { theme, setTheme, toggleTheme }
}
