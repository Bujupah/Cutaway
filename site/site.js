const menu = document.querySelector('#menu');
const nav = document.querySelector('#nav');

function setMenu(open) {
  menu.setAttribute('aria-expanded', String(open));
  if (open) nav.querySelector('a').focus();
}

menu.addEventListener('click', () => setMenu(menu.getAttribute('aria-expanded') !== 'true'));
document.addEventListener('click', event => {
  if (!menu.contains(event.target)) setMenu(false);
});
document.addEventListener('focusin', event => {
  if (!nav.contains(event.target) && event.target !== menu) setMenu(false);
});
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && menu.getAttribute('aria-expanded') === 'true') {
    setMenu(false);
    menu.focus();
  }
});

const guide = document.querySelector('#instructions');
const downloads = document.querySelector('#downloads');
document.querySelector('#get').addEventListener('click', () => downloads.showModal());
document.querySelector('#guide').addEventListener('click', () => guide.showModal());
document.querySelector('#done').addEventListener('click', () => guide.close());
for (const button of downloads.querySelectorAll('[aria-controls]')) {
  const help = document.getElementById(button.getAttribute('aria-controls'));
  button.addEventListener('click', () => help.showModal());
}
for (const dialog of document.querySelectorAll('dialog')) {
  dialog.addEventListener('click', event => {
    if (event.target !== dialog) return;
    const bounds = dialog.getBoundingClientRect();
    if (event.clientX < bounds.left || event.clientX > bounds.right ||
        event.clientY < bounds.top || event.clientY > bounds.bottom) dialog.close();
  });
}

function setupSwitch(selector, select, initial = 0) {
  const buttons = document.querySelectorAll(selector + ' .switch button');
  function choose(index) {
    buttons.forEach((button, i) => button.setAttribute('aria-pressed', String(i === index)));
    select(index);
  }
  buttons.forEach((button, index) => button.addEventListener('click', () => choose(index)));
  choose(initial);
}

const keys = [...guide.querySelectorAll('dd')].map(entry => entry.textContent);
const touch = ['Tap', 'Touch and hold', 'Drag', 'Pinch'];
setupSwitch('#instructions', index => {
  guide.querySelectorAll('dd').forEach((entry, i) => {
    entry.textContent = (index ? touch : keys)[i];
  });
}, matchMedia('(pointer: coarse)').matches ? 1 : 0);

const rooms = [
  { file: 'study', name: 'The Study' },
  { file: 'tower', name: 'The Clocktower' },
  { file: 'obs', name: 'The Observatory' }
];
const scene = document.querySelector('#scene');
let room = 0;
let era;

function showRoom(delta = 0) {
  room = (room + delta + rooms.length) % rooms.length;
  const { file, name } = rooms[room];
  scene.alt = name + (era ? ' in 1994' : ' in 1924');
  // Change the version here and in index.html with the pictures, or browsers mix old and new files.
  scene.src = 'art/' + file + (era ? '-b' : '-a') + '.webp?v=0.2.0';
  document.querySelector('.caption h3').textContent = name;
}

setupSwitch('#gallery', index => {
  era = index;
  showRoom();
});
document.querySelector('.prev').addEventListener('click', () => showRoom(-1));
document.querySelector('.next').addEventListener('click', () => showRoom(1));

const goose = document.querySelector('.goose');
const speech = goose.querySelector('span');
let honks = 0;
let timer;
goose.addEventListener('click', () => {
  honks++;
  clearTimeout(timer);
  speech.textContent = honks % 20 === 0 ? 'Grievance filed. In triplicate.'
    : honks % 5 === 0 ? 'Please stop. I’m on the payroll.'
    : honks % 2 ? 'Honk!' : 'Honk honk!';
  timer = setTimeout(() => { speech.textContent = ''; }, 2200);
});
