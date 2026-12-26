// On the sites that the user chose, no film starts before a press.
"use strict";

addEventListener(
  "play",
  ({ target }) => navigator.userActivation.hasBeenActive || target.pause(),
  true,
);
