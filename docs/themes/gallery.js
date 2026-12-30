// Offline previews only. All captures use the same simulated samples.
// The five expressions and example lines follow src/ui/byte/{scene,persona,voice}.rs.
'use strict';

const themes = {
  night: {
    title: 'Night Pixel', guide: 'Byte', role: 'Activity guide',
    lines: [
      'Over 15m 00s, CPU averaged 47.3% and the main GPU averaged 41.1%.',
      'Hi, I’m Byte! I’m checking load, traffic and power. Tap a reading to ask me about it.',
      'CPU held at 80%+ for 4m 00s (through my last check). Prism led for 4m 00s of it.',
      'Download reached 24.6 MiB/s just now, 4.6× the prior average.'
    ]
  },
  expanse: {
    title: 'Expanse', guide: 'Vega', role: 'Flight navigator',
    lines: [
      'Mean load over 15m 00s · CPU 47.3% · main GPU 41.1%.',
      'Vega here. I’m your flight navigator. Select a reading and I’ll brief you on what changed.',
      'Sustained load on CPU. At least 80% for 4m 00s (through my last check). Prism led for 4m 00s of it.',
      'Download burst detected just now. Rate 24.6 MiB/s, 4.6× the prior average.'
    ]
  },
  winamp: {
    title: 'Winamp Classic', guide: 'Riff', role: 'Studio DJ',
    lines: [
      'Here’s the mix over 15m 00s. CPU averaged 47.3% and the main GPU averaged 41.1%.',
      'Hey, I’m Riff, your studio DJ. Want to know which app topped the charts? Try “top apps”.',
      'CPU kept up a heavy beat at 80%+ for 4m 00s (through my last check). Prism led for 4m 00s of it.',
      'Download hit 24.6 MiB/s just now! That’s 4.6× the previous average.'
    ]
  },
  macos: {
    title: 'macOS', guide: 'Mica', role: 'Desk companion',
    lines: [
      'I watched for 15m 00s. On average, CPU used 47.3% and the main GPU used 41.1%.',
      'I’m Mica. I’ll keep an eye on your Mac from my sunny spot. Pick a reading and we’ll take a closer look.',
      'I noticed a busy stretch. CPU stayed at 80% or more for 4m 00s (through my last check). Prism led for 4m 00s of it.',
      'I spotted a jump in Download just now. At 24.6 MiB/s, it was 4.6× the earlier average.'
    ]
  },
  studio: {
    title: 'Studio', guide: 'Quill', role: 'Librarian',
    lines: [
      'In the 15m 00s overview, CPU averaged 47.3% and the main GPU averaged 41.1%.',
      'I’m Quill, your librarian. Pick a reading or ask “top apps” and I’ll find the highlights.',
      'I marked 4m 00s of CPU at 80% or higher (through my last check). Prism led for 4m 00s of it.',
      'I found a Download burst just now. 24.6 MiB/s was 4.6× the prior average.'
    ]
  }
};
const views = {
  dashboard: ['Default dashboard', '1370 × 840', '-dashboard'],
  guide: ['Dashboard with guide', '1370 × 840', ''],
  edit: ['Edit Layout', '1370 × 840', '-edit'],
  layout: ['Rearranged dashboard', '1370 × 840', '-layout'],
  compact: ['Compact dashboard', '740 × 480', '-compact'],
  report: ['Swarm History', '1240 × 820', '-report'],
  'report-tasks': ['Tasks now', '1240 × 820', '-report-tasks'],
  agents: ['Agent Board', '1240 × 820', '-agents'],
  settings: ['Settings', '1240 × 820', '-settings']
};
const id = name => document.getElementById(name);
const keys = Object.keys(themes);
const rightMenu = id('right-name');
const layouts = Array.from(id('layouts').children);
const reports = Array.from(id('reports').children);
const panels = Array.from(id('instruments').children);
const instruments = new Map(panels.map(b => [b.dataset.panel, b.textContent]));
let left, right, view, compare;
let panel = 'cpu';
let pose = 1;

// A link such as #winamp/network/night restores the same split view.
// Only known IDs can be used to construct image paths.
function readSelection() {
  const [first, page, second] = location.hash.slice(1).split('/');
  left = keys.includes(first) ? first : 'night';
  compare = keys.includes(second) && second !== left;
  right = compare ? second : left === 'night' ? 'expanse' : 'night';
  if (instruments.has(page)) {
    panel = page;
    view = 'details';
  } else {
    view = page === 'companions' || Object.hasOwn(views, page) ? page : 'dashboard';
  }
  render(false);
}

function saveSelection() {
  const page = view === 'details' ? panel : view;
  const hash = '#' + left + '/' + page + (compare ? '/' + right : '');
  if (location.hash === hash) return;
  try {
    history.replaceState(null, '', hash);
  } catch {
    // Some browsers restrict the History API on local files.
    location.replace(hash);
  }
}

function label(tag, name) {
  const el = document.createElement(tag);
  el.textContent = name;
  return el;
}

function portrait(sheet, theme, expression) {
  sheet.style.backgroundImage = 'url(' + themes[theme].guide.toLowerCase() + '.webp)';
  if (expression !== undefined) sheet.style.backgroundPositionY = expression * 25 + '%';
}

function art(theme, expression) {
  const sheet = document.createElement('span');
  sheet.className = 'art';
  portrait(sheet, theme, expression);
  return sheet;
}

function desk(key) {
  const { guide, role, lines } = themes[key];
  const article = document.createElement('article');
  article.dataset.theme = key;
  const heading = label('h2', guide);
  heading.append(label('span', role));
  const line = pose === 4 ? 'At pause • ' + lines[0] : lines[pose];
  article.append(heading, art(key, pose), label('blockquote', line));
  return article;
}

function selectTheme(key) {
  if (right === key) right = left;
  left = key;
  render();
}

keys.forEach((key, i) => {
  const { title, guide } = themes[key];
  const tile = document.createElement('button');
  tile.dataset.theme = key;
  tile.setAttribute('aria-keyshortcuts', i + 1);
  tile.append(art(key), label('strong', title), label('small', guide));
  tile.onclick = () => selectTheme(key);
  id('themes').append(tile);
  rightMenu.add(new Option(title, key));
});
for (const b of id('views').children) b.onclick = () => {
  view = b.dataset.view;
  render();
};
for (const b of layouts) b.onclick = () => {
  view = b.dataset.layout;
  render();
};
for (const b of reports) b.onclick = () => {
  view = b.dataset.report;
  render();
};
for (const b of panels) b.onclick = () => {
  panel = b.dataset.panel;
  render();
};
for (const b of id('situations').children) b.onclick = () => {
  pose = Number(b.dataset.pose);
  render();
};
id('compare').onclick = () => {
  compare = !compare;
  render();
};
id('swap').onclick = () => selectTheme(right);
rightMenu.onchange = () => {
  right = rightMenu.value;
  render();
};
id('split').oninput = () => {
  const pct = id('split').value;
  id('screen').style.setProperty('--pos', pct + '%');
  id('split').setAttribute('aria-valuetext', pct + '% ' + themes[left].title + ', ' + (100 - pct) + '% ' + themes[right].title);
};
document.addEventListener('keydown', e => {
  if (e.metaKey || e.altKey || e.ctrlKey || e.repeat || e.target === rightMenu) return;
  if (e.key.toLowerCase() === 'c' || (e.key === 'Escape' && compare)) id('compare').click();
  if (/^[1-9]$/.test(e.key) && Number(e.key) <= keys.length) selectTheme(keys[Number(e.key) - 1]);
});

function render(save = true) {
  if (save) saveSelection();
  const people = view === 'companions';
  const name = themes[left].title;
  const mark = id('guide-mark');
  mark.dataset.theme = left;
  mark.setAttribute('aria-label', themes[left].guide);
  portrait(mark, left, people ? pose : 0);
  const dashboard = layouts.some(b => b.dataset.layout === view);
  const reporting = reports.some(b => b.dataset.report === view);
  const section = dashboard ? 'dashboard' : reporting ? 'report' : view;
  id('layouts').hidden = !dashboard;
  id('reports').hidden = !reporting;
  for (const b of reports) b.setAttribute('aria-pressed', b.dataset.report === view);
  for (const b of layouts) b.setAttribute('aria-pressed', b.dataset.layout === view);
  for (const tile of id('themes').children) tile.setAttribute('aria-pressed', tile.dataset.theme === left);
  for (const b of id('views').children) b.setAttribute('aria-pressed', b.dataset.view === section);
  for (const b of panels) b.setAttribute('aria-pressed', b.dataset.panel === panel);
  for (const b of id('situations').children) b.setAttribute('aria-pressed', Number(b.dataset.pose) === pose);
  id('compare').setAttribute('aria-pressed', compare);
  id('pair').hidden = !compare;
  id('left-name').textContent = name;
  for (const option of rightMenu.options) option.disabled = option.value === left;
  rightMenu.value = right;
  id('companions').hidden = !people;
  id('screens').hidden = people;
  if (people) {
    id('desks').replaceChildren(...(compare ? [left, right] : [left]).map(desk));
    return;
  }
  id('instruments').hidden = view !== 'details';
  const [title, size, suffix] = view === 'details'
    ? [instruments.get(panel) + ' detail', '1240 × 820', '-' + panel]
    : views[view];
  const source = key => key + suffix + '.webp';
  id('screens').dataset.view = view;
  id('primary').src = id('original').href = source(left);
  id('primary').alt = name + ' · ' + title;
  id('secondary').hidden = id('divider').hidden = id('other-original').hidden = !compare;
  if (compare) {
    id('secondary').src = id('other-original').href = source(right);
    id('secondary').alt = themes[right].title + ' · ' + title;
    id('other-original').textContent = 'Full size · ' + themes[right].title;
    id('split').oninput();
  }
  id('caption').textContent = compare ? title + ' · Drag the divider to compare.' : name + ' · ' + title + ' · ' + size;
  id('original').textContent = compare ? 'Full size · ' + name : 'Full size';
}
window.addEventListener('hashchange', readSelection);
readSelection();
