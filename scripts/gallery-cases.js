// Run against the real file:// gallery. No build directory or web server required.
async function checkGallery() {
  const get = id => document.getElementById(id);
  const click = selector => document.querySelector(selector).click();
  const key = key => document.dispatchEvent(new KeyboardEvent('keydown', {key}));
  function check(ok, message) {
    if (!ok) throw Error(message + ' at ' + location.hash);
  }
  function checkWidth() {
    check(document.documentElement.scrollWidth <= innerWidth, 'page overflow');
    for (const el of document.querySelectorAll('button,strong,small,blockquote,h2,a')) {
      if (el.clientWidth) check(el.scrollWidth <= el.clientWidth + 1, 'overflow in ' + el.innerText);
    }
  }
  const instruments = ['cpu', 'gpu', 'memory', 'power', 'network', 'disk'];
  const reports = ['report', 'report-tasks', 'agents'];
  const screens = ['dashboard', 'guide', 'edit', 'layout', 'compact', ...instruments, ...reports, 'settings'];
  const tiles = [...get('themes').children];
  const heading = document.querySelector('h1').getBoundingClientRect();
  const compare = get('compare').getBoundingClientRect();
  check(heading.top < compare.bottom && compare.top < heading.bottom, 'Compare should stay beside the title');
  check(tiles.length === 5 && get('right-name').length === tiles.length, 'theme count');
  check(tiles.map(tile => tile.dataset.theme).join(' ') === 'night expanse winamp macos studio',
    'gallery shortcuts follow the app catalog');
  for (const [i, tile] of tiles.entries()) {
    key(String(i + 1));
    const theme = tile.dataset.theme;
    const name = tile.querySelector('small').textContent;
    const mark = get('guide-mark');
    check(mark.getAttribute('aria-label') === name &&
      getComputedStyle(mark).backgroundImage === getComputedStyle(tile.querySelector('.art')).backgroundImage,
      'selected guide in header');
    check(tile.getAttribute('aria-pressed') === 'true', 'theme shortcut');
    for (const page of screens) {
      if (instruments.includes(page)) {
        click('#views [data-view=details]');
        click('[data-panel=' + page + ']');
      } else if (reports.includes(page)) {
        click('#views [data-view=report]');
        check(!get('reports').hidden, 'missing report controls');
        click('[data-report=' + page + ']');
      } else if (['guide', 'edit', 'layout'].includes(page)) {
        check(!get('layouts').hidden, 'missing layout controls');
        click('[data-layout=' + page + ']');
      } else {
        click('#views [data-view=' + page + ']');
      }
      const img = get('primary');
      await img.decode();
      const suffix = page === 'guide' ? '' : '-' + page;
      check(location.hash === '#' + theme + '/' + page, 'selection');
      check(img.src.endsWith('/' + theme + suffix + '.webp') && img.src === get('original').href, 'image');
      checkWidth();
    }
    key('c');
    await get('secondary').decode();
    check(!get('divider').hidden && get('right-name').value !== theme, 'compare');
    check(get('secondary').src === get('other-original').href, 'second full-size image');
    get('split').value = 23;
    get('split').dispatchEvent(new Event('input'));
    check(getComputedStyle(get('secondary')).clipPath.includes('23%'), 'divider position');
    click('#views [data-view=companions]');
    check(get('desks').children.length === 2, 'two companions');
    for (const [pose, sample] of ['47.3%', name, '80%', '4.6×', 'At pause'].entries()) {
      click('[data-pose="' + pose + '"]');
      const desk = get('desks').firstChild;
      const art = desk.querySelector('.art');
      check(art.style.backgroundPositionY === pose * 25 + '%' &&
        mark.style.backgroundPositionY === art.style.backgroundPositionY, 'expression');
      check(desk.querySelector('blockquote').textContent.includes(sample), 'example response');
      if (!pose) {
        const sprite = new Image();
        sprite.src = getComputedStyle(art).backgroundImage.slice(5, -2);
        await sprite.decode();
        check(sprite.naturalWidth * 7 === sprite.naturalHeight * 4, 'portrait proportions');
      }
      checkWidth();
    }
    key('Escape');
    check(get('desks').children.length === 1, 'exit comparison');
  }
  function navigate(hash) {
    return new Promise(resolve => {
      window.addEventListener('hashchange', resolve, {once:true});
      location.hash = hash;
    });
  }
  await navigate('#studio/layout/winamp');
  await Promise.all([get('primary').decode(), get('secondary').decode()]);
  check(get('primary').src.endsWith('/studio-layout.webp') &&
    get('secondary').src.endsWith('/winamp-layout.webp') && !get('layouts').hidden, 'layout link');
  get('swap').click();
  check(location.hash === '#winamp/layout/studio', 'swap');
  await navigate('#macos/report/studio');
  await Promise.all([get('primary').decode(), get('secondary').decode()]);
  check(get('primary').src.endsWith('/macos-report.webp') &&
    get('secondary').src.endsWith('/studio-report.webp') && !get('reports').hidden, 'report link');
  click('[data-report=report-tasks]');
  check(location.hash === '#macos/report-tasks/studio', 'report comparison');
  await navigate('#constructor/__proto__/bad');
  check(get('primary').src.endsWith('/night-dashboard.webp') && get('divider').hidden, 'unknown IDs');
  return 'pass';
}
