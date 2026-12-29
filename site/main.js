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
    if (button === $('#copyScript')) editor.select()
    else selection.selectAllChildren(button.querySelector('code'))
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

const panel = $('#script')
const editor = $('#code')
const ground = $('#ground')
const hero = $('.hero')
const canvas = $('#canvas')
const cursor = $('#cursor')
const ctx = canvas.getContext('2d')
const header = 'nighthawk 1.2\nseed 4217\n'
const revisions = []
let current
let pigment = 'vermilion'
let count = 0
let editStart
let debounce
let worker
let active
let queued
let watchdog

editor.value = header

function feedback(message, error = false) {
  $('#feedback').textContent = message
  editor.setAttribute('aria-invalid', error)
  $('#source').classList.toggle('invalid', error)
  $('#save').disabled = error || !!active || !!debounce
  if (error && !panel.open) announce(message)
}

function render() {
  clearTimeout(debounce)
  debounce = null
  const source = editor.value.trimEnd()
  const blank = !source || source === header.trimEnd()
  hero.classList.toggle('painted', !!current || !blank)
  $('#back').disabled = revisions.length === 0
  $('#clearAll').disabled = blank
  $('#copyScript').disabled = blank
  queued = {
    source: current ? append(stroke(current)) : source,
    through: source.split('\n').length,
    wet: ground.value === 'wet',
    moving: !!current,
    blank: blank && !current,
  }
  if (!active) send()
}

function send() {
  const job = queued
  queued = null
  if (job.blank) {
    ctx.clearRect(0, 0, canvas.width, canvas.height)
    count = 0
    feedback('Draw on the canvas or try the wet mix.')
    return
  }
  if (job.source.length > editor.maxLength) {
    feedback('This script is too long for the studio. Try the CLI.', true)
    return
  }
  if (!worker) {
    worker = new Worker('renderer.js')
    worker.onmessage = ({ data }) => finish(data)
    worker.onerror = () => restart('Could not load the renderer. Reload to retry.')
  }
  active = job
  $('#save').disabled = true
  watchdog = setTimeout(() => restart('Render timed out. Try fewer repeats or a shorter stroke.'), 8000)
  worker.postMessage(job)
}

function restart(error) {
  worker.terminate()
  worker = null
  finish({ error })
}

function finish({ image, error, count: marks }) {
  clearTimeout(watchdog)
  const job = active
  active = null
  // A partial stroke may show while the next points queue. An obsolete
  // program must never replace the last valid preview during typing.
  if (!debounce && (!queued || (job.moving && queued.moving))) {
    if (error) {
      feedback(error, true)
    } else {
      ctx.putImageData(new ImageData(new Uint8ClampedArray(image), canvas.width, canvas.height), 0, 0)
      count = marks
      feedback('Live · ' + count + ' / 50 marks · 1600 × 940')
    }
  }
  if (queued && !debounce) send()
}

function remember(previous) {
  if (revisions.length >= 60) revisions.shift()
  revisions.push(previous)
}

function replaceScript(text) {
  remember(editor.value)
  editor.value = text
  render()
}

function append(text) {
  return (editor.value.trimEnd() || header.trimEnd()) + '\n\n' + text
}

// Keep one toolbar undo point per editing session. The textarea itself
// retains the browser's normal character-level undo while it has focus.
editor.onfocus = () => {
  editStart = editor.value
}
editor.oninput = () => {
  if (editStart !== undefined) {
    remember(editStart)
    editStart = undefined
  }
  clearTimeout(debounce)
  debounce = setTimeout(render, 160)
  feedback('Painting…')
}

const pigments = {
  ink: '#0d1c23',
  ultramarine: '#073398',
  sea: '#428d8a',
  vermilion: '#d13920',
  gold: '#f5a23e',
  lemon: '#ffea00',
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
    if ($('#tip').value === 'smudge') {
      $('#tip').value = 'oil'
      chooseBrush()
    }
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
  if ($('#viewer').open || event.target === editor) return
  if (event.key === 'Escape') {
    if (!settings.hidden) {
      event.preventDefault()
      toggleSettings(false)
      $('#brush').focus()
    } else if (!panel.open && hero.classList.contains('plain')) {
      $('#focus').click()
    }
  }
  if ((event.metaKey || event.ctrlKey) && event.key === 'z' && !current) {
    event.preventDefault()
    $('#back').click()
  }
})
$('#tip').onchange = chooseBrush
function chooseBrush() {
  const tip = $('#tip')
  $('#brush span').textContent = tip.selectedOptions[0].text
  $('#width').value = { oil: 96, smudge: 124, bristle: 54, knife: 72, cloud: 100, tip: 6 }[tip.value]
  $('#width').oninput()
  const clean = tip.value === 'smudge'
  if (clean && !count && !$('#wet').checked) {
    announce(
      panel.open
        ? 'Choose Wet Eyrie to smudge the landscape.'
        : 'Enable Lift landscape colour to smudge the scenery.',
    )
  }
  for (const id of ['load', 'contact']) $('#' + id).parentElement.hidden = clean
  $('.colors').classList.toggle('clean', clean)
  $('#load').value = tip.value === 'oil' ? 83 : 100
  $('#load').oninput()
}
for (const slider of settings.querySelectorAll('input[type="range"]')) {
  slider.oninput = () => {
    slider.nextElementSibling.value = slider.value + (slider.id === 'width' ? '' : '%')
  }
}

function stroke(points) {
  const brush = $('#tip').value
  const clean = brush === 'smudge'
  const lines = ['brush ' + (clean ? 'oil' : brush) + ' width ' + $('#width').value]
  if (clean) {
    lines.push('smudge')
  } else {
    lines.push('load ' + pigment + ' ' + Number($('#load').value) / 100)
    lines.push('contact ' + Number($('#contact').value) / 100)
  }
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
  if (editor.getAttribute('aria-invalid') === 'true' || debounce) {
    announce('Check the code before adding a stroke.')
    return false
  }
  if (count < 50) return true
  announce('50 strokes reached. Save your painting or undo a mark to keep going.')
  return false
}
canvas.onpointerdown = (event) => {
  if (!event.isPrimary || event.button !== 0 || current || !canDraw()) return
  canvas.setPointerCapture(event.pointerId)
  current = [point(event)]
  render()
}
canvas.onpointermove = (event) => {
  if (event.pointerType !== 'touch') {
    const box = canvas.getBoundingClientRect()
    const diameter = Math.max(6, ($('#width').value * box.width) / 1600)
    cursor.style.left = event.clientX - box.left + 'px'
    cursor.style.top = event.clientY - box.top + 'px'
    cursor.style.width = diameter + 'px'
    cursor.style.background = $('#tip').value === 'smudge' ? 'transparent' : pigments[pigment] + '55'
  }
  if (!current || !canvas.hasPointerCapture(event.pointerId)) return
  const next = point(event)
  const last = current.at(-1)
  if (Math.hypot(next[0] - last[0], next[1] - last[1]) < 5) return
  if (current.length >= 160) current = current.filter((_, i) => i % 2 === 0)
  current.push(next)
  render()
}
canvas.onlostpointercapture = (event) => {
  if (!current || !event.isPrimary) return
  const text = stroke(current)
  current = null
  addStroke(text)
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
function addStroke(text) {
  replaceScript(append(text))
  editor.scrollTop = editor.scrollHeight
}
$('#sample').onclick = () => {
  if (!canDraw()) return
  addStroke(sampleStroke(count))
  toggleSettings(false)
}
$('#clearAll').onclick = () => replaceScript(header)
$('#back').onclick = () => {
  if (!revisions.length) return
  editor.value = revisions.pop()
  render()
}
$('#focus').onclick = () => {
  const pressed = hero.classList.toggle('plain')
  $('#focus').setAttribute('aria-pressed', pressed)
}

function setGround(value) {
  ground.value = value
  $('#wet').checked = value === 'wet'
  panel.classList.toggle('paper', value === 'paper')
  render()
}
ground.onchange = () => setGround(ground.value)
$('#wet').onchange = () => setGround($('#wet').checked ? 'wet' : 'dry')

let starter
async function wetStudy(preview = false) {
  const previous = editor.value
  try {
    const response = await fetch('wet.nh')
    if (!response.ok) throw new Error()
    const text = await response.text()
    if (editor.value !== previous || !panel.open) return
    if (preview) starter = text
    replaceScript(text)
    editor.scrollTop = 0
  } catch {
    announce('Could not load the wet mix. Draw a stroke to start.')
  }
}
$('#demo').onclick = () => wetStudy()

// Reuse the live canvas and toolbar so coordinates, undo and mixed pigment
// always belong to the same painting, including when the dialog closes.
const landscape = $('.landscape')
const tools = $('.tools')
$('#source').onclick = () => {
  toggleSettings(false)
  $('.frame').append(landscape)
  $('.dock').append(tools, notice)
  panel.classList.toggle('paper', ground.value === 'paper')
  panel.showModal()
  if ($('#clearAll').disabled) {
    if (!$('#wet').checked) setGround('paper')
    wetStudy(true)
  }
}
panel.onclose = () => {
  toggleSettings(false)
  // Opening an untouched example should not paint over the homepage.
  if (starter && editor.value === starter) {
    editor.value = header
    if (revisions.at(-1) === header) revisions.pop()
    render()
  }
  starter = null
  if (ground.value === 'paper') ground.value = 'dry'
  hero.prepend(landscape)
  hero.insertBefore(tools, $('.explore'))
  hero.append(notice)
  $('#source').focus({ preventScroll: true })
}
$('#copyScript').onclick = () => copy($('#copyScript'), editor.value)
$('#save').onclick = () => {
  const merged = document.createElement('canvas')
  const art = $('.landscape img')
  merged.width = art.naturalWidth
  merged.height = art.naturalHeight
  const output = merged.getContext('2d')
  if (ground.value === 'paper') {
    output.fillStyle = pigments.paper
    output.fillRect(0, 0, merged.width, merged.height)
  } else {
    output.drawImage(art, 0, 0)
  }
  output.drawImage(canvas, 0, 0, merged.width, merged.height)
  merged.toBlob((blob) => {
    const anchor = document.createElement('a')
    anchor.href = URL.createObjectURL(blob)
    anchor.download = ground.value === 'paper' ? 'study.png' : 'Eyrie.png'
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

render()
function openEditorLink() {
  if (location.hash === '#editor' && !panel.open) $('#source').click()
}
window.addEventListener('hashchange', openEditorLink)
openEditorLink()
