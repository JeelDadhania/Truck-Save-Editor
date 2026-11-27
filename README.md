# Truck Save Editor

A fast, modern save editor for **Euro Truck Simulator 2** and **American Truck Simulator**, written in Rust (Tauri).

## Features
- Finds your profiles and saves automatically (Steam, non-Steam and any folder you add)
- Reads text, binary and encrypted saves
- **Profile:** level, skills (with icons), saved paint colors, money, XP, loan, HQ city, company name and photo
- **Trucks and trailers:** model, where stored, who drives, per-part repair, refuel, plates, set current, move between garages, copy/paste paint
- **Garages:** buy, upgrade, downgrade, sell, bulk actions
- **Cities:** visited cities with search and filters
- **Drivers:** names and skills of hired drivers and the driver pool
- **Cargo market:** see offers, reset or randomize a company's cargo
- **Freight market:** write your own jobs into a company's offers
- **Profiles:** rename, clone, backups, restore, readable copy of a save
- Display settings (km or miles, currency) and automatic updates

## Download
Get the installer from the [Releases](../../releases) page.

## Safety
Close the game before editing. Binary-format saves (`g_save_format 1`) are not supported yet; the app offers to switch the game to readable saves. Keep your own backup of important saves.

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
