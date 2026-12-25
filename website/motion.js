// Runs before the page is drawn. Without it the page is complete and still.
if (matchMedia('(prefers-reduced-motion: no-preference)').matches) {
  document.documentElement.classList.add('motion');
}
