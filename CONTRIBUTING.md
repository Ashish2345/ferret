# Contributing to Ferret

Thanks for helping. Ferret is a proprietary product (see [LICENSE](LICENSE)), but bug
reports, ideas and small fixes are welcome.

## Before you start

- For anything bigger than a small fix, open an issue first so we can agree on it.
- Read [`apps/window/DESIGN.md`](apps/window/DESIGN.md). Ferret is black and white, has one
  main action per screen, and uses plain words. No jargon in the app.

## Set up

```powershell
cd apps/window
npm ci
npx tauri dev
```

Before you send a pull request:

```powershell
cargo test --workspace
cd apps/window; npm run build
```

## Rules of thumb

- Never delete a user's file outright. Use the Recycle Bin, and log moves so they can be undone.
- Nothing leaves the PC unless the user turned it on (today that's only AI photo matching).
- Keep Tauri commands small and typed; screens call them through `src/lib/api.js`.
