// The page works without this file. It adds the number of the newest version,
// buttons that stop the films, and a button that copies the commands.

const persian = document.documentElement.lang === 'fa';
const digits = (value) =>
  persian
    ? String(value).replace(/\d/g, (digit) => '۰۱۲۳۴۵۶۷۸۹'[digit])
    : String(value);

// ---- The newest version ----

// If GitHub does not answer, the text of the page stays: "Latest version".
async function showVersion() {
  const answer = await fetch('https://api.github.com/repos/LowLevelLover/barchasb/releases/latest');
  if (!answer.ok) return;
  const { tag_name, assets } = await answer.json();
  const file = assets.find(({ name }) => name === 'barchasb-linux-x86_64.tar.gz');
  if (!file) return;
  const place = document.querySelector('[data-version]');
  place.textContent = place.dataset.version
    .replace('{version}', digits(tag_name.replace(/^v/, '')))
    .replace('{size}', digits(Math.round(file.size / 1e6)));
}
showVersion().catch(() => {});

// ---- The films ----

const still = matchMedia('(prefers-reduced-motion: reduce)');
for (const film of document.querySelectorAll('.film')) {
  // The first source is the still picture. Its `media` says when it is shown.
  const source = film.querySelector('source');
  const button = film.querySelector('button');
  let plays = !still.matches;
  const show = () => {
    source.media = plays ? 'not all' : 'all';
    button.textContent = plays ? button.dataset.pause : button.dataset.play;
  };
  button.addEventListener('click', () => {
    plays = !plays;
    show();
  });
  show();
  button.hidden = false;
}

// ---- The commands ----

const copy = document.querySelector('.commands button');
const copyName = copy.textContent;
let back;
copy.addEventListener('click', async () => {
  await navigator.clipboard.writeText(document.querySelector('.commands code').textContent.trim());
  copy.textContent = copy.dataset.done;
  clearTimeout(back);
  back = setTimeout(() => (copy.textContent = copyName), 2000);
});
copy.hidden = false;
