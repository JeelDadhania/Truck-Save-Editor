<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/branding/TruckWright-dark.svg">
    <img src="assets/branding/TruckWright-light.svg" alt="TruckWright" width="260">
  </picture>
</p>

# TruckWright

A fast, modern save editor for **Euro Truck Simulator 2** and **American Truck Simulator**, written in Rust (Tauri).

<p align="center">
  <img src="assets/screenshots/3-Trucks-and-Trailers.jpg" alt="TruckWright showing trucks and trailers" width="900">
</p>

## Screenshots
<table>
  <tr>
    <td><img src="assets/screenshots/2-Profile.jpg" alt="Profile: level, skills and saved colors"><br><sub>Profile</sub></td>
    <td><img src="assets/screenshots/10-Parts-and-Tuning.jpg" alt="Parts and tuning editor"><br><sub>Parts and tuning</sub></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/5-Cities.jpg" alt="Cities with flags"><br><sub>Cities</sub></td>
    <td><img src="assets/screenshots/7-Cargo-Market.jpg" alt="Cargo market"><br><sub>Cargo market</sub></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/13-Update.jpg" alt="Update dialog"><br><sub>Updates inside the app</sub></td>
    <td><img src="assets/screenshots/11-Settings.jpg" alt="Settings with language and theme"><br><sub>Settings: language, theme and units</sub></td>
  </tr>
</table>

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
- Dark, light or system theme; display settings (km or miles, currency)
- Update notice with a one-click update, and a **Report a problem** page that gathers a log you can copy into an issue (nothing is sent by itself)
- Help and About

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
Releases are built by GitHub Actions when a tag like `v0.2.0` is pushed. To raise the version, commit, tag and push in one step:
```
npm run release patch     # or minor, major, or an exact version like 1.0.0
```

## Credits
- The interface look is inspired by [ArtCraft Launcher](https://github.com/storytold/craft-launcher). No code or artwork from it is used.
- Inspired by [TS SE Tool](https://github.com/LIPtoH/TS-SE-Tool) by LIPtoH. TruckWright is a new program written from scratch; see [NOTICE](NOTICE).
- Euro Truck Simulator 2 and American Truck Simulator are trademarks of SCS Software. This project is not affiliated with or endorsed by SCS Software.

## License
Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
