// Runs before the scripts of the page, in all its frames.
(address, entries) => {
  if (window !== top || location.origin !== new URL(address).origin) return;
  for (const [name, value] of entries) sessionStorage.setItem(name, value);
}
