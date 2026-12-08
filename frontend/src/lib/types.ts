export interface Track {
  id: string
  title: string
  artist?: string | null
  album?: string | null
  albumArtist?: string | null
  trackNo?: number | null
  year?: string | null
  genre?: string | null
  duration: number
  format: string
  codec: string
  size: number
  mtime: number
  direct: boolean
  hasCover: boolean
  hasLyrics: boolean
}

export interface LibraryStats {
  tracks: number
  artists: number
  albums: number
  totalBytes: number
  totalDuration: number
}

export interface LibraryResponse {
  scannedAt: number
  scanning: boolean
  tracks: Track[]
  stats: LibraryStats
}

export interface StatusResponse {
  scanning: boolean
  tracks: number
  scannedAt: number
  uptimeSeconds: number
  version: string
}

export interface LyricLine {
  time: number
  text: string
}

export interface Lyrics {
  synced: boolean
  lines: LyricLine[]
  plain: string | null
}

export interface Album {
  key: string
  title: string
  artist: string
  year?: string | null
  tracks: Track[]
  coverTrack: Track
}
