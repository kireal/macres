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
  const screens = ['dashboard', 'edit', 'layout', 'compact', ...instruments, 'settings'];
  const tiles = [...get('themes').children];
  check(tiles.length === 5 && get('right-name').length === tiles.length, 'theme count');
  for (const [i, tile] of tiles.entries()) {
    key(String(i + 1));
    const theme = tile.dataset.theme;
    check(tile.getAttribute('aria-pressed') === 'true', 'theme shortcut');
    for (const page of screens) {
      if (instruments.includes(page)) {
        click('#views [data-view=details]');
        click('[data-panel=' + page + ']');
      } else if (page === 'edit' || page === 'layout') {
        check(!get('layouts').hidden, 'missing layout controls');
        click('[data-layout=' + page + ']');
      } else {
        click('#views [data-view=' + page + ']');
      }
      const img = get('primary');
      await img.decode();
      const suffix = page === 'dashboard' ? '' : '-' + page;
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
    const name = tile.querySelector('small').textContent;
    for (const [pose, sample] of ['47.3%', name, '80%', '4.6×', 'At pause'].entries()) {
      click('[data-pose="' + pose + '"]');
      const desk = get('desks').firstChild;
      const art = desk.querySelector('.art');
      check(art.style.backgroundPositionY === pose * 25 + '%', 'expression');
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
  await navigate('#terminal/layout/winamp');
  await Promise.all([get('primary').decode(), get('secondary').decode()]);
  check(get('primary').src.endsWith('/terminal-layout.webp') &&
    get('secondary').src.endsWith('/winamp-layout.webp') && !get('layouts').hidden, 'layout link');
  get('swap').click();
  check(location.hash === '#winamp/layout/terminal', 'swap');
  await navigate('#constructor/__proto__/bad');
  check(get('primary').src.endsWith('/night.webp') && get('divider').hidden, 'unknown IDs');
  return 'pass';
}
