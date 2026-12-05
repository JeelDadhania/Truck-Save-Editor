# Changelog

Notes for each release. The release page on GitHub shows the section for its version.
When you work on something, add a line under **Unreleased**. `npm run release patch` moves those lines under the new version.

## Unreleased

## 0.9.8 (2026-12-05)
- Vehicles: **Refuel everything** fills every tank at once.
- The **Trucks & trailers** tab is now called **Vehicles**.
- Buses show their maker's logo from your game, or a bus icon when the game has none.
- Vehicles: separate **Buses** filter and section for your coaches and bus mods, with repair, fuel, plates, paint copy and Parts & tuning. Bus mods can also be moved between garages and set as current.
- Coaches: make your own **coach job** by choosing the start and the stops in order (up to 10, so the game does not crash), the type, departure time and expiry. Distances come from your save, or are estimated from the map. New and not yet checked in the game.
- Update notices arrive sooner: the program looks every 3 minutes, tries again within seconds if the first look fails or the network comes back, and notes each look in the log.
- Smoother: the window no longer freezes while a save, the markets or a list is being read, an opened save is kept in memory so tabs open faster, and long truck lists scroll more lightly.
- New **Coaches** tab: coach experience and skills, passengers and distance, make every passenger happy, discover all bus stops, and the log of your services. Coaches you own show under Buses in Vehicles. New and not yet checked in the game.
- License plates: pick a **text color** and a **plate color** next to the plate text, with a preview. New and not yet checked in the game, so try it on a copy of your save.
- Vehicles: a search box finds a truck or trailer by its name or license plate.

## 0.9.7 (2026-12-05)
- **For testers:** Teleport, unlocking dealers and recruitment agencies, and the new freight jobs have not been checked in the game yet. Please try them on a copy of your save and report what happens (Help, then Report a problem).
- Freight market: the distance is filled in for you. It uses what your save knows about the route or the two cities, and otherwise gives a rough estimate from your installed map.
- Company and truck brand logos, read from your own installed game (nothing from the game is shipped with the program). They show on truck cards, the cargo and freight markets and the Teleport tab; without the game, lettered tiles stay.
- Updates are noticed while the program is open: it looks at start, then every 10 minutes and when you come back to the window, so you no longer have to close and reopen it.
- New **Teleport** tab: search for a city (with its flag), then choose the city itself, one of its companies or its garage, and your truck is put there. The places are read from your installed game, including your map DLCs. Or ask the game for its free quick travel when the save loads. Not possible during a job or with a trailer attached.
- Cities tab: new buttons to **unlock all truck dealers** and **all recruitment agencies**, so you do not have to drive to each one. Nothing changes until you press Save changes. The game still opens online buying only after you have bought five trucks.

## 0.9.6 (2026-12-01)
- The save list shows proper names: the name you gave a save in the game, or a clear name such as "Autosave · driving 2" and "Quick save", with the money of that save underneath.
- The time of a save is now the time the game itself saved it, not the time the file was last touched. Other programs and sync tools change files on disk, which made old saves look like "11 min ago". The full date and time fits on its own line, and the tooltip also shows when the file last changed.
- Each save shows its date and time in your own language and time zone. The header of the open save shows the exact time with seconds, the time zone and its region, and the save list shows its real name there too.
- New **Show autosaves** checkbox above the save list hides or shows the autosaves. The choice is remembered.
- Times in the save list read "5 min ago", "3 h ago" and "2 d ago", so "1m" is no longer mistaken for a month.

## 0.9.5 (2026-11-30)
- The update pop-up now shows a **What's new** list taken from the release notes, so you can read what changed before updating.
- A pop-up tells you when a new version is ready, with **Update and restart**, **Later** and **Skip this version**. The "Update to ..." button stays in the top bar.
- Settings has one **Check for updates** button that shows the result right there. The duplicate in Help is gone.
- Development builds only: a button in Settings previews the update pop-up.

## 0.9.4 (2026-11-30)
- A pop-up now tells you when a new version is ready, with **Update and restart**, **Later** and **Skip this version**. The "Update to ..." button stays in the top bar.
- Settings has one **Check for updates** button that shows the result right there. The duplicate in Help is gone.
- Development builds only: a button in Settings previews the update pop-up.

## 0.9.3 (2026-11-30)
- New TruckWright logo and app icon, also shown in the top bar and in dialogs.
- The window no longer flashes white when the program opens.
- Dialog headers and the Help tabs have a cleaner look.
- Added a one-command release script for the project.

## 0.9.2 (2026-11-30)
- First release with automatic updates: the program checks for a newer version and installs it with one click.
- Includes everything so far: profile, trucks and trailers, parts and tuning, garages, cities, drivers, cargo and freight markets, backups, profile settings copy, 14 languages, dark and light themes, and a Report a problem page that gathers a log you can copy.
