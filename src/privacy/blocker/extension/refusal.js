// "Global Privacy Control": the page can read that its user refuses that what it learns is sold or shared. It runs in the
// world of the page, before its scripts.
Object.defineProperty(Navigator.prototype, "globalPrivacyControl", {
  get: () => true,
  configurable: true,
  enumerable: true,
});
