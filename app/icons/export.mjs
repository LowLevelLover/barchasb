// Writes the icon files from icon.html:
//   node app/icons/export.mjs
// It needs Chrome or Chromium. CHROME names the program, if it is not google-chrome.
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const here = import.meta.dirname
const page = join(here, 'icon.html')

// Chrome draws every PNG inside the page, and prints the page with them in it.
function draw() {
  const profile = mkdtempSync(join(tmpdir(), 'barchasb-icon-'))
  try {
    const printed = execFileSync(
      process.env.CHROME ?? 'google-chrome',
      [
        '--headless',
        `--user-data-dir=${profile}`,
        '--virtual-time-budget=20000',
        '--dump-dom',
        `${pathToFileURL(page)}#export`,
      ],
      { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] },
    )
    const json = printed.match(/<pre id="export">(.*?)<\/pre>/s)?.[1]
    if (!json) throw new Error('Chrome did not draw the icons')
    const decode = (urls) =>
      Object.fromEntries(
        Object.entries(urls).map(([size, url]) => [size, Buffer.from(url.split(',')[1], 'base64')]),
      )
    const { usual, mac } = JSON.parse(json)
    return { usual: decode(usual), mac: decode(mac) }
  } finally {
    rmSync(profile, { recursive: true, force: true, maxRetries: 5 })
  }
}

// The large drawing as a file of its own.
function svg() {
  const [drawing] = readFileSync(page, 'utf8').match(/<svg id="icon".*?<\/svg>/s)
  return drawing.replace(/ id="icon" data-sizes="[^"]*"/, '').replaceAll('\n        ', '\n') + '\n'
}

// Windows: a header, 16 bytes for each picture, then the pictures.
function ico(pngs) {
  const header = Buffer.alloc(6 + 16 * pngs.length)
  header.writeUInt16LE(1, 2) // an icon, not a cursor
  header.writeUInt16LE(pngs.length, 4)
  let offset = header.length
  pngs.forEach(([size, png], index) => {
    const at = 6 + 16 * index
    header.writeUInt8(size % 256, at) // 0 means 256
    header.writeUInt8(size % 256, at + 1)
    header.writeUInt16LE(1, at + 4)
    header.writeUInt16LE(32, at + 6) // bits of a pixel
    header.writeUInt32LE(png.length, at + 8)
    header.writeUInt32LE(offset, at + 12)
    offset += png.length
  })
  return Buffer.concat([header, ...pngs.map(([, png]) => png)])
}

// macOS: every picture with a type of four letters and its length in front.
function icns(pngs) {
  const chunk = (type, data) => {
    const head = Buffer.alloc(8)
    head.write(type, 'latin1')
    head.writeUInt32BE(8 + data.length, 4)
    return Buffer.concat([head, data])
  }
  return chunk('icns', Buffer.concat(pngs.map(([type, png]) => chunk(type, png))))
}

const { usual, mac } = draw()
const files = {
  'icon.svg': svg(),
  '32x32.png': usual[32],
  '128x128.png': usual[128],
  '128x128@2x.png': usual[256],
  'icon.png': usual[512],
  // Tauri wants the picture of 32 pixels first.
  'icon.ico': ico([32, 16, 24, 48, 64, 256].map((size) => [size, usual[size]])),
  'icon.icns': icns([
    ['ic11', mac[32]], // 16 points, twice as sharp
    ['ic12', mac[64]], // 32 points, twice as sharp
    ['ic07', mac[128]],
    ['ic13', mac[256]], // 128 points, twice as sharp
    ['ic08', mac[256]],
    ['ic14', mac[512]], // 256 points, twice as sharp
    ['ic09', mac[512]],
    ['ic10', mac[1024]], // 512 points, twice as sharp
  ]),
}
for (const [name, data] of Object.entries(files)) {
  writeFileSync(join(here, name), data)
  console.log(name, data.length)
}
