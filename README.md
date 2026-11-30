<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/branding/TruckWright-dark.svg">
    <img src="assets/branding/TruckWright-light.svg" alt="TruckWright" width="260">
  </picture>
</p>

# TruckWright

A fast, modern save editor for **Euro Truck Simulator 2** and **American Truck Simulator**, written in Rust (Tauri).

## Features
- Finds your profiles and saves automatically (Steam, non-Steam and any folder you add)
- Reads text, binary and encrypted saves
- **Profile:** level, skills (with icons), saved paint colors, money, XP, loan, HQ city, company name and photo
- **Trucks and trailers:** model, where stored, who drives, per-part repair, refuel, plates, set current, move between garages, copy/paste paint, trailer cargo and damage, parts and tuning editor (swap, remove, copy a setup to another truck)
- **Garages:** buy, upgrade, downgrade, sell, bulk actions
- **Cities:** visited cities with search and filters
- **Drivers:** names and skills, hire from the agencies or the reserve, dismiss hired drivers
- **Cargo market:** see offers, reset or randomize a company's cargo
- **Freight market:** write your own jobs into a company's offers
- **Profiles:** rename, clone, backups, restore, readable copy of a save
- **Profile settings:** copy, export and import game settings between profiles
- **14 languages** with flags, plus a blank translation file you can fill in for your own language
- Display settings (km or miles, currency), Help and About, automatic updates

## Download
Get the installer from the [Releases](../../releases) page.

## Safety
Close the game before editing. A backup is made before every change, but keep your own copy of important saves. Edited saves are written as plain text, which the game reads normally.

## Build from source
Needs [Rust](https://rustup.rs) and Node.js.
```
npm install
npm run dev      # run the app
npm run build    # make the installer
```
Releases are built by GitHub Actions when a tag like `v0.2.0` is pushed.

## License
Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
