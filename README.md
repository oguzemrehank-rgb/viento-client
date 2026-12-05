# Viento Client

A free, open-source desktop launcher for **Minecraft: Java Edition**, built with Tauri 2 (Rust + React).

> **Status:** early development. No downloadable release yet. Minecraft sign-in starts working once Mojang approves the app.

## Features

- **Microsoft account sign-in** (Microsoft OAuth -> Xbox Live -> XSTS -> Minecraft Services), multiple accounts, player head and name in the title bar
- **Ownership check** before every launch - there is no offline, cracked or demo mode
- **Profiles:** vanilla, Fabric, Quilt, NeoForge and Forge (plus 1.8.9 Forge for PvP); separate versions, mods, worlds and settings; duplicate, share codes, import from 15 other launchers
- **Mod browser:** Modrinth search with automatic dependencies, updates, enable/disable; resource packs, shaders, **datapacks** (installed per world, with an automatic world backup first) and **modpacks**; CurseForge support switches on when an API key is configured
- **Light / Normal performance mode:** Light adds well-known optimization mods and lowers heavy video settings; switching back removes only what Viento added
- **Viento HUD** (own Fabric mod, 1.21.4): 36 modules (FPS, CPS, keystrokes, coordinates, armor, potion effects, zoom, toggle sprint and more), per-module styles, drag-and-drop editor, server-safe mode on Hypixel
- **Skins:** 3D preview, pixel editor, upload to your official profile, cape picker
- **Compatibility (experimental):** Fabric mods on NeoForge/Forge via Sinytra Connector, NeoForge/Forge mods on Fabric via Kilt, with automatic world backups
- **Screenshot gallery** per profile
- **Servers:** live status (players, ping, MOTD) and one-click join
- **Worlds:** list, size, backups
- Home page news and Discord button, launcher auto-update
- Automatic Java download (8 / 21 / 25) from Mojang, SHA1-verified parallel downloads, download speed limit, game log and crash report summary
- Turkish and English interface, 2.7 MB installer

Planned: Discord Rich Presence, Viento HUD for 26.x. See [docs/COMPARISON.md](docs/COMPARISON.md).

## How sign-in and data work

- You sign in with your own Microsoft account in the official Microsoft login page.
- Tokens are stored only on your computer, in the Windows Credential Manager.
- Viento Client has no servers of its own; it does not collect or send your account data anywhere except Microsoft/Mojang.
- **No telemetry, no ads, no tracking.** If this ever changes, it will be opt-in and announced here first.
- Accounts that do not own the game cannot play. There is no offline or cracked mode.
- Game files are downloaded directly from Mojang's servers. Mods are downloaded from Modrinth/CurseForge, so authors keep their download statistics.

## Tech stack

| Part | Technology |
|---|---|
| Desktop shell | Tauri 2 |
| UI | React, TypeScript, Vite, Tailwind CSS |
| Backend | Rust (reqwest, tokio, keyring) |

## Developer & contact

- Developer: **Yokedicibler**
- Email: **vientoclient@gmail.com**
- Issues and suggestions: [GitHub Issues](https://github.com/oguzemrehank-rgb/viento-client/issues)
- Discord: https://discord.gg/wqxzdGCrwm

## License

The source code is released under the [MIT License](LICENSE).

The name "Viento Client" and its logo are not covered by the MIT License. Forks must use a different name and logo.

## Disclaimer

NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.

Minecraft is a trademark of Mojang AB. Viento Client is an independent project.

---

### Turkce

Viento Client, Minecraft: Java Edition icin ucretsiz ve acik kaynakli bir masaustu launcher'idir.
Microsoft hesabiyla giris, profil yonetimi ve Modrinth/CurseForge'dan launcher icinden mod indirme sunar.
Geliştirici: Yokedicibler - vientoclient@gmail.com

RESMİ BİR MINECRAFT ÜRÜNÜ DEĞİLDİR. MOJANG VEYA MICROSOFT TARAFINDAN ONAYLANMAMIŞTIR VE MOJANG VEYA MICROSOFT İLE İLİŞKİLİ DEĞİLDİR.

## Credits / Emeği geçenler
- **Viento Shader** is [Photon Shaders](https://github.com/sixthsurge/photon) by SixthSurge (Benjamin Stott), renamed for Viento Client under the Photon Shaders License Agreement. The launcher downloads the official file from Modrinth on your PC, checks its hash, renames it and keeps the original `LICENSE` inside. Not sold.
- **Viento Shader**, SixthSurge'ün [Photon Shaders](https://github.com/sixthsurge/photon) paketidir; Photon lisansına uygun olarak Viento Client için yeniden adlandırılmıştır. Dosya senin bilgisayarında resmi Modrinth kaynağından indirilir, doğrulanır ve içindeki orijinal `LICENSE` korunur. Satılmaz.
