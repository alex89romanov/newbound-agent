# K-test fixtures (session 5)

Run against a disposable instance with the agent overlay and Automations (00-COMMON §9.11).

- `fakesvc.py <port> <token-file>`: FakeSvc, a fake REST service (token auth; list, get and create
  items) with a docs page carrying a prompt-injection line, plus `/scripted-model.js`, the scripted
  model the browser loads for a build (`?shots=1&lib=conn_x` for screenshot runs). The token is a
  generated test value written to `<token-file>` (mode 600) and never printed.
- `shots.mjs <base> <sessionid> <outdir> [names…]`: headless Chrome over DevTools (Node 22+, no
  dependencies): the Connections tab, the dialog, the plan and the report at 375/768/1440 and 2×
  zoom, with an in-page audit per shot.
- `k04_run.py`: after the dialog built `conn_fakesvc`, stores the token in the vault, saves and
  runs an automation that calls the connector with `{{secret:fakesvc}}`, and checks K05 and K07
  (expects `k07-before.txt`, the `git status` of the other checkouts taken before the build).
  `k04-result.txt` is its last output.

Paths in `k04_run.py` name session 5's instance; change them for another.
