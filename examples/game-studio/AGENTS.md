# Game studio rules

- Everything the studio ships lives under `/shared/arcade/`. Each game is one folder, `/shared/arcade/<slug>/index.html`, and the front page is `/shared/arcade/index.html`.
- A game is a single self-contained HTML file: inline CSS and JavaScript, no external scripts, fonts, images or network requests. It must work when opened straight from the file system.
- Games are original. Do not copy or imitate a specific existing game, its name, characters or look.
- Every game must be playable with the keyboard, show the controls on screen, show a score or a clear win/lose state, and let the player restart without reloading the page. It should fit a 960×640 area and also be usable on a narrow screen.
- Before you say a game is done, extract its `<script>` and run `node --check` on it, and open the file with `node` to make sure the HTML is not truncated (a browser silently skips a script cut off at the end of the file). Then open the game with `browse` and press the keys that start, play and restart it. Fix every error you find, and make sure the score or state text changes the way the on-screen controls say.
- Do not touch another worker's game folder.
