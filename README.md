# Truck Save Editor

A fast, modern save editor for **Euro Truck Simulator 2** and **American Truck Simulator**, written in Rust (Tauri).

## Features
- Finds your profiles and saves automatically (Steam and non-Steam)
- Reads encrypted and plain-text saves
- **Profile:** money, experience, loan limit, all skills
- **Trucks & trailers:** repair, refuel, license plates
- **Garages:** upgrade to a bigger size
- **Cities:** mark visited cities, or visit them all
- **Drivers:** edit hired drivers' skills
- **Profiles:** rename, clone, change company name
- **Backups:** a backup is made before every change, and any backup can be restored
- Updates itself when a new version is released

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
