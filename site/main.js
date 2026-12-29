const $ = (selector) => document.querySelector(selector)
const repo = 'https://github.com/Southclaws/nighthawk'
const link = repo + '/blob/main/examples/'
const notice = $('#notice')
let timeout
function announce(text) {
  clearTimeout(timeout)
  notice.textContent = text
  timeout = setTimeout(() => {
    notice.textContent = ''
  }, 3200)
}

async function copy(button, text) {
  try {
    await navigator.clipboard.writeText(text)
    const icon = button.querySelector('use')
    icon.setAttribute('href', '#check')
    clearTimeout(button.copyTimer)
    button.copyTimer = setTimeout(() => icon.setAttribute('href', '#copy'), 1800)
    if (!$('#script').open) announce('Install command copied')
  } catch {
    const selection = window.getSelection()
    selection.selectAllChildren(button.querySelector('code') || $('#script pre'))
    if (!$('#script').open) announce('Select Copy to copy the highlighted command.')
  }
}

function platform(windows) {
  $('#windows').setAttribute('aria-pressed', windows)
  $('#unix').setAttribute('aria-pressed', !windows)
  const url = 'https://southclaws.github.io/'
  const first = document.createElement('span')
  const rest = document.createElement('span')
  first.textContent = (windows ? 'irm ' : 'curl -fsSL ') + url
  rest.textContent = windows ? 'nighthawk/install.ps1 | iex' : 'nighthawk/install.sh | bash'
  $('#command code').replaceChildren(first, rest)
}
$('#unix').onclick = () => platform(false)
$('#windows').onclick = () => platform(true)
platform(/Windows/.test(navigator.userAgent))
$('#command').onclick = () => copy($('#command'), $('#command code').textContent)

const canvas = $('#canvas')
const cursor = $('#cursor')
const ctx = canvas.getContext('2d')
const worker = new Worker('renderer.js')
const header = 'nighthawk 1.2\nseed 4217\n'
const marks = []
let current
let pigment = 'vermilion'
let pending = false
let dirty = false

function requestPaint() {
  $('.hero').classList.toggle('painted', !!current || marks.length > 0)
  $('#back').disabled = $('#clearAll').disabled = marks.length === 0
  $('#save').disabled = pending || Boolean(current) || marks.length > 0
  if (pending) {
    dirty = true
    return
  }
  if (!marks.length && !current) {
    ctx.clearRect(0, 0, canvas.width, canvas.height)
    return
  }
  pending = true
  const committed = header + marks.join('')
  // Snapshot through the last completed mark. Only the moving tip changes.
  worker.postMessage({
    source: committed + (current ? stroke(current) : ''),
    through: committed.split('\n').length - 1,
  })
}

worker.onmessage = ({ data }) => {
  pending = false
  if (data.image && (current || marks.length)) {
    ctx.putImageData(new ImageData(new Uint8ClampedArray(data.image), canvas.width, canvas.height), 0, 0)
  }
  if (data.error) announce(data.error)
  $('#save').disabled = !!data.error || dirty
  if (dirty) {
    dirty = false
    requestPaint()
  }
}
worker.onerror = () => {
  pending = false
  announce('The paint engine could not load. Reload to try again.')
}

const pigments = {
  ink: '#0d1c23',
  sea: '#428d8a',
  vermilion: '#d13920',
  gold: '#f5a23e',
  paper: '#fcf7ea',
}
for (const [i, [name, hex]] of Object.entries(pigments).entries()) {
  const button = document.createElement('button')
  button.style.setProperty('--c', hex)
  button.style.setProperty('--turn', i * 53 + 'deg')
  button.title = name[0].toUpperCase() + name.slice(1)
  button.setAttribute('aria-label', button.title)
  button.setAttribute('aria-pressed', name === pigment)
  button.onclick = () => {
    $('.colors [aria-pressed=true]').setAttribute('aria-pressed', false)
    pigment = name
    button.setAttribute('aria-pressed', true)
  }
  $('.colors').append(button)
}

const settings = $('#settings')
function toggleSettings(show) {
  settings.hidden = !show
  $('#brush').setAttribute('aria-expanded', show)
}
$('#brush').onclick = () => toggleSettings(settings.hidden)
document.addEventListener('pointerdown', (event) => {
  if (!event.target.closest('.brush')) toggleSettings(false)
})
document.addEventListener('keydown', (event) => {
  if ($('dialog[open]')) return
  if (event.key === 'Escape') {
    if (!settings.hidden) {
      toggleSettings(false)
      $('#brush').focus()
    } else if ($('.hero').classList.contains('plain')) {
      $('#focus').click()
    }
  }
  if ((event.metaKey || event.ctrlKey) && event.key === 'z' && !current) {
    event.preventDefault()
    $('#back').click()
  }
})
$('#tip').onchange = (event) => {
  const tip = event.target
  $('#brush span').textContent = tip.selectedOptions[0].text
  $('#width').value = { bristle: 54, knife: 72, cloud: 100, tip: 6 }[tip.value]
  $('#width').oninput()
}
for (const slider of settings.querySelectorAll('input')) {
  slider.oninput = () => {
    slider.nextElementSibling.value = slider.value + (slider.id === 'contact' ? '%' : '')
  }
}

function stroke(points) {
  const brush = $('#tip').value
  const lines = [
    'brush ' + brush + ' width ' + $('#width').value,
    'load ' + pigment + ' 1',
    'contact ' + Number($('#contact').value) / 100,
  ]
  if (points.length === 1) {
    lines.push('dab ' + points[0].join(' '))
  } else {
    lines.push('stroke ' + points.map((p) => p.join(' ')).join(' -> '))
  }
  return lines.join('\n') + '\n'
}

function point(event) {
  const rect = canvas.getBoundingClientRect()
  const pressure = event.pointerType === 'pen' ? Math.max(0.1, event.pressure) : 0.82
  return [
    Math.round((1600 * (event.clientX - rect.left)) / rect.width),
    Math.round((940 * (event.clientY - rect.top)) / rect.height),
    +pressure.toFixed(2),
  ]
}
function canDraw() {
  if (marks.length < 50) return true
  announce('50 strokes reached. Save your painting or undo a mark to keep going.')
  return false
}
canvas.onpointerdown = (event) => {
  if (!event.isPrimary || event.button !== 0 || current || !canDraw()) return
  canvas.setPointerCapture(event.pointerId)
  current = [point(event)]
  requestPaint()
}
canvas.onpointermove = (event) => {
  if (event.pointerType !== 'touch') {
    const box = canvas.getBoundingClientRect()
    const diameter = Math.max(6, ($('#width').value * box.width) / 1600)
    cursor.style.cssText =
      'left:' +
      (event.clientX - box.left) +
      'px;top:' +
      (event.clientY - box.top) +
      'px;width:' +
      diameter +
      'px;background:' +
      pigments[pigment] +
      '55'
  }
  if (!current || !canvas.hasPointerCapture(event.pointerId)) return
  const next = point(event)
  const last = current.at(-1)
  if (Math.hypot(next[0] - last[0], next[1] - last[1]) < 5) return
  if (current.length >= 160) current = current.filter((_, i) => i % 2 === 0)
  current.push(next)
  requestPaint()
}
canvas.onlostpointercapture = (event) => {
  if (!current || !event.isPrimary) return
  marks.push(stroke(current))
  current = null
  requestPaint()
}
function sampleStroke(index) {
  const y = 358 + (index % 6) * 47
  return stroke([
    [830, y, 0.08],
    [1035, y - 93, 0.98],
    [1260, y - 66, 0.65],
    [1460, y - 115, 0.08],
  ])
}
$('#sample').onclick = () => {
  if (!canDraw()) return
  marks.push(sampleStroke(marks.length))
  toggleSettings(false)
  requestPaint()
}
$('#clearAll').onclick = () => {
  marks.length = 0
  requestPaint()
}
$('#back').onclick = () => {
  marks.pop()
  requestPaint()
}
$('#focus').onclick = () => {
  const active = $('.hero').classList.toggle('plain')
  $('#focus').setAttribute('aria-pressed', active)
}
$('#source').onclick = () => {
  $('#script-title').textContent = marks.length ? 'Your strokes' : 'Sample stroke'
  $('#script pre').textContent = header + (marks.join('') || '# Try a stroke\n' + sampleStroke(0))
  $('#script').showModal()
}
$('#copyScript').onclick = () => copy($('#copyScript'), $('#script pre').textContent)
$('#save').onclick = () => {
  const merged = document.createElement('canvas')
  const art = $('.landscape img')
  merged.width = art.naturalWidth
  merged.height = art.naturalHeight
  const output = merged.getContext('2d')
  output.drawImage(art, 0, 0)
  output.drawImage(canvas, 0, 0, merged.width, merged.height)
  merged.toBlob((blob) => {
    const anchor = document.createElement('a')
    anchor.href = URL.createObjectURL(blob)
    anchor.download = 'Eyrie.png'
    anchor.click()
    setTimeout(() => URL.revokeObjectURL(anchor.href), 2000)
  })
}

const pieces = [
  ['Skyways', 'skyways/Skyways.nh', 'skyways/nighthawk.toml', true],
  ['Alpenglow', 'alpenglow/Alpenglow.nh', 'alpenglow/nighthawk.toml', true],
  ['Headland', 'marks/headland.nh', 'marks/oils.toml'],
  ['Lochan', 'lochan.nh', 'lochan.toml'],
  ['Sirocco', 'tiles/sirocco.nh', 'tiles/sirocco.toml'],
  ['Current', 'pigment/current.nh', 'pigment/oils.toml'],
]
const viewer = $('#viewer')
for (const [name, script, palette, film] of pieces) {
  const figure = document.createElement('figure')
  const file = film ? name : name.toLowerCase()
  figure.innerHTML = `<button aria-label="${film ? 'Play speedpaint' : 'View painting'} — ${name}">
      <img src="${file}.webp" loading="lazy" alt="${name}">
      ${film ? '<span><svg><use href="#play"/></svg> Watch speedpaint</span>' : ''}
    </button>
    <figcaption><strong>${name}</strong><a href="${link + script}">View strokes <svg><use href="#external"/></svg></a></figcaption>`
  figure.querySelector('button').onclick = () => {
    $('#art-title').textContent = name
    $('.art-caption a').href = link + script
    $('.art-caption a:last-child').href = link + palette
    const media = document.createElement(film ? 'video' : 'img')
    if (film) {
      media.controls = true
      media.playsInline = true
      media.autoplay = true
      media.poster = file + '.webp'
      media.src = file + '.mp4'
    } else {
      media.alt = name
      media.src = file + '.webp'
    }
    $('.media').replaceChildren(media)
    viewer.showModal()
  }
  $('#works').append(figure)
}
viewer.onclose = () => $('.media').replaceChildren()
for (const dialog of document.querySelectorAll('dialog')) {
  dialog.querySelector('.close').onclick = () => dialog.close()
  dialog.onclick = (event) => {
    if (event.target === dialog) dialog.close()
  }
}
