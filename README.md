# Crystal Client 2.3

## Start (Windows 10/11)
1. Once: install Rust (https://rustup.rs) and Visual Studio Build Tools with "Desktop development with C++".
2. Unzip into a NEW folder.
3. Double-click `START-SERVER.bat` (needs Python, https://python.org) and leave that window open.
4. Double-click `START.bat`.

## The in-game mod (Fabric, Minecraft 26.4)
1. Once: install Java 25 (JDK) from https://adoptium.net and tick "Set JAVA_HOME".
2. Double-click `BUILD-MOD.bat`, then `START.bat`. The mod is built into the .exe and installed at every
   launch of a Fabric 26.4 installation. If the build fails, send `mod\build-log.txt`.
3. Start the launcher, pick a Fabric 26.4 installation and press Launch.

Right Shift opens the mod menu, C zooms. On the pause screen (Esc) use the **Crystal Mods** button at
the top left. Press F5 to see your own name tag with its crystal (gold with Crystal+). Other players'
crystals show when they use Crystal Client with the same server.

The menus, HUD mods and server connection are tested outside Minecraft. The part that talks to
Minecraft itself (including the vanilla panorama behind the title screen) has not been run in the game.

## Owner and Mod
| Player | Role |
|---|---|
| itsscapy | Owner |
| itsdka321 | Mod |

Both get a **Staff** page in the launcher to give crystals or Crystal+ for free (to one player or to
everyone playing right now) and to send an announcement to everyone. Announcements show at the top of
the launcher and in game, and stop after 10 minutes.

- The server decides who is staff, after Mojang has confirmed the account. Editing the launcher or
  mod does not give anyone a role.
- A role is locked to the first account that signs in with that name. Keep `server/cookie.db`.
- To change the names, edit `STAFF` at the top of `server/server.py` and restart the server.
- A player must have signed in once before you can give them something.

## The server
Crystals, Crystal+, the pass, codes, friends, badges and announcements go through `server/server.py`.
On `127.0.0.1` this works **only on your own PC**. To reach other players, host it with **https**:

1. Put `server.py` on a VPS or host and run `python server.py serve --host 127.0.0.1` behind an https
   proxy (for example Caddy). On a host with its own proxy use `--host 0.0.0.0` and set
   `TRUST_PROXY=1`. Back up `cookie.db`.
2. Build the launcher with the address inside, so players set up nothing:
   `set COOKIE_SERVER=https://your-address` and then `START.bat`.

Make a code (on the server): `python server.py code WELCOME --cookies 50 --plus-days 0 --uses 100`

Rules: 1 crystal per 30 minutes, at most 8 a day. Crystal+ costs 50 crystals for 30 days.
Pass: 1 XP per minute, 30 tiers of 120 XP, runs in 2027. To test before January 1, set
`PASS_ALWAYS=1` before starting the server.

Some internal names still say "cookie" (folders, `cookie.db`, `--cookies`) so that existing accounts
and installations keep working.

This is not an official Minecraft product and is not endorsed by Mojang or Microsoft.

## Development
`cargo test`, `python server/test_server.py`, `mod/test-core.sh` (Linux/macOS).
