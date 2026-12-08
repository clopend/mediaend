/**
 * Tiny dependency-free PNG icon generator.
 * Renders the Mediaend equalizer mark with a violet→pink gradient.
 */
import { deflateSync } from 'node:zlib'
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const outDir = join(here, '..', 'public', 'icons')
mkdirSync(outDir, { recursive: true })

const BARS = [0.26, 0.45, 0.62, 0.45, 0.26]

function smoothstep(edge0, edge1, value) {
  const t = Math.min(1, Math.max(0, (value - edge0) / (edge1 - edge0)))
  return t * t * (3 - 2 * t)
}

function insideRoundedSquare(x, y, radius) {
  if (radius <= 0) return true
  const dx = Math.max(radius - x, 0, x - (1 - radius))
  const dy = Math.max(radius - y, 0, y - (1 - radius))
  if (dx <= 0 || dy <= 0) return true
  return dx * dx + dy * dy <= radius * radius
}

function insideCapsule(x, y, cx, top, bottom, width) {
  const radius = width / 2
  const y0 = top + radius
  const y1 = bottom - radius
  const clampedY = Math.min(Math.max(y, y0), y1)
  const dx = x - cx
  const dy = y - clampedY
  return dx * dx + dy * dy <= radius * radius
}

function sample(x, y, maskable) {
  const rounded = !maskable
  if (rounded && !insideRoundedSquare(x, y, 0.23)) {
    return [0, 0, 0, 0]
  }

  const t = Math.min(1, Math.max(0, x * 0.62 + y * 0.42))
  let r = 124 + (255 - 124) * t
  let g = 92 + (92 - 92) * t
  let b = 255 + (138 - 255) * t

  // Soft top-left glow.
  const glow = Math.max(
    0,
    1 - Math.hypot(x - 0.22, y - 0.12) / 0.72,
  ) * 0.16
  r += (255 - r) * glow
  g += (255 - g) * glow
  b += (255 - b) * glow

  // Bottom vignette for depth.
  const vignette = smoothstep(0.5, 1.05, y) * 0.16
  r *= 1 - vignette
  g *= 1 - vignette
  b *= 1 - vignette

  const scale = maskable ? 0.82 : 1
  const barWidth = 0.083 * scale
  const gap = 0.047 * scale
  const total = BARS.length * barWidth + (BARS.length - 1) * gap
  const start = 0.5 - total / 2
  let bar = false
  for (let index = 0; index < BARS.length; index += 1) {
    const left = start + index * (barWidth + gap)
    const height = BARS[index] * scale
    const top = 0.5 - height / 2
    const bottom = 0.5 + height / 2
    if (insideCapsule(x, y, left + barWidth / 2, top, bottom, barWidth)) {
      bar = true
      break
    }
  }

  if (bar) {
    return [255, 255, 255, 248]
  }
  return [r, g, b, 255]
}

function render(size, { maskable = false, fullBleed = false } = {}) {
  const scale = 4
  const inner = size * scale
  const buffer = Buffer.alloc(size * size * 4)
  for (let py = 0; py < size; py += 1) {
    for (let px = 0; px < size; px += 1) {
      let r = 0
      let g = 0
      let b = 0
      let a = 0
      for (let sy = 0; sy < scale; sy += 1) {
        for (let sx = 0; sx < scale; sx += 1) {
          const x = (px * scale + sx + 0.5) / inner
          const y = (py * scale + sy + 0.5) / inner
          const pixel = sample(x, y, maskable || fullBleed)
          const alpha = pixel[3] / 255
          r += pixel[0] * alpha
          g += pixel[1] * alpha
          b += pixel[2] * alpha
          a += pixel[3]
        }
      }
      const count = scale * scale
      const offset = (py * size + px) * 4
      if (a === 0) {
        buffer[offset] = 0
        buffer[offset + 1] = 0
        buffer[offset + 2] = 0
        buffer[offset + 3] = 0
      } else {
        const alphaAverage = a / count
        const opacity = alphaAverage / 255
        buffer[offset] = Math.round(r / count / opacity)
        buffer[offset + 1] = Math.round(g / count / opacity)
        buffer[offset + 2] = Math.round(b / count / opacity)
        buffer[offset + 3] = Math.round(alphaAverage)
      }
    }
  }
  return buffer
}

const CRC_TABLE = (() => {
  const table = new Uint32Array(256)
  for (let n = 0; n < 256; n += 1) {
    let c = n
    for (let k = 0; k < 8; k += 1) {
      c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1
    }
    table[n] = c >>> 0
  }
  return table
})()

function crc32(buffer) {
  let crc = 0xffffffff
  for (const byte of buffer) {
    crc = CRC_TABLE[(crc ^ byte) & 0xff] ^ (crc >>> 8)
  }
  return (crc ^ 0xffffffff) >>> 0
}

function chunk(type, data) {
  const typeBuffer = Buffer.from(type, 'ascii')
  const length = Buffer.alloc(4)
  length.writeUInt32BE(data.length, 0)
  const crc = Buffer.alloc(4)
  crc.writeUInt32BE(crc32(Buffer.concat([typeBuffer, data])), 0)
  return Buffer.concat([length, typeBuffer, data, crc])
}

function encodePng(size, rgba) {
  const stride = size * 4
  const raw = Buffer.alloc((stride + 1) * size)
  for (let y = 0; y < size; y += 1) {
    raw[y * (stride + 1)] = 0
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride)
  }
  const header = Buffer.alloc(13)
  header.writeUInt32BE(size, 0)
  header.writeUInt32BE(size, 4)
  header[8] = 8
  header[9] = 6
  header[10] = 0
  header[11] = 0
  header[12] = 0
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ])
}

function writeIcon(name, size, options) {
  const png = encodePng(size, render(size, options))
  writeFileSync(join(outDir, name), png)
  console.log(`  ${name} (${size}x${size}, ${(png.length / 1024).toFixed(1)} KB)`)
}

console.log('Generating PWA icons…')
writeIcon('icon-192.png', 192)
writeIcon('icon-512.png', 512)
writeIcon('icon-maskable-512.png', 512, { maskable: true })
writeIcon('apple-touch-icon.png', 180, { fullBleed: true })
console.log('Done.')
