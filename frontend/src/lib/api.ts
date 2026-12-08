import type { LibraryResponse, Lyrics, StatusResponse } from './types'

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, {
    headers: { Accept: 'application/json' },
    ...init,
  })
  if (!response.ok) {
    let message = `请求失败 (${response.status})`
    try {
      const data = (await response.json()) as { error?: string }
      if (data.error) message = data.error
    } catch {
      /* non-json error */
    }
    throw new Error(message)
  }
  return (await response.json()) as T
}

export const api = {
  library: () => request<LibraryResponse>('/api/library'),
  status: () => request<StatusResponse>('/api/status'),
  scan: () => request<{ status: string }>('/api/scan', { method: 'POST' }),
  lyrics: (id: string, signal?: AbortSignal) =>
    request<Lyrics>(`/api/tracks/${encodeURIComponent(id)}/lyrics`, { signal }),
}

export function streamUrl(id: string, forceTranscode = false): string {
  const url = `/api/tracks/${encodeURIComponent(id)}/stream`
  return forceTranscode ? `${url}?force=transcode` : url
}

export function coverUrl(id: string, mtime: number): string {
  return `/api/tracks/${encodeURIComponent(id)}/cover?v=${mtime}`
}

export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message
  if (typeof error === 'string') return error
  return '发生未知错误'
}
