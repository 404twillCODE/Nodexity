## Contributing to Nodexity

Thanks for wanting to help.

### Before you start
- Check existing issues (or ask in Discord): `https://discord.gg/rFJeUQ6CbE`
- Keep PRs small and focused.

### Project structure
- `App/Minecraft/` — Minecraft Electron + React desktop app (AGPL-3.0)
- `App/ARK/` — ARK desktop app (AGPL-3.0)
- `Website/` — Next.js marketing site (MIT)
- `archive/` — Inactive prototypes retained for reference
- `assets/branding/` — Shared brand artwork and editable source files

### Development (App)
```bash
cd App/Minecraft
npm ci
npm run dev
```

Run `npm test`, `npm run build`, and `npm run lint` from `App/Minecraft` before submitting Minecraft changes.
Java is required to start Minecraft servers; the required Java version depends on the Minecraft version.
Use `NODEXITY_DATA_DIR` to isolate development data from your regular servers and settings.

### Development (Website)
```bash
cd Website
npm install
npm run dev
```

### Reporting bugs
Open a GitHub issue with:
- What you expected vs what happened
- Steps to reproduce
- Screenshots/logs if applicable
- OS version and app version

