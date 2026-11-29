# Viento Client

A free, open-source desktop launcher for **Minecraft: Java Edition**, built with Tauri 2 (Rust + React).

> **Status:** early development. No downloadable release yet.

## Planned features

- **Microsoft account sign-in** (Microsoft OAuth -> Xbox Live -> XSTS -> Minecraft Services), multiple accounts
- **Ownership check** before every launch - there is no offline, cracked or demo mode
- **Profiles:** separate game versions, mod loaders (Fabric, Quilt, NeoForge, Forge), memory and Java settings, isolated mods/saves/configs
- **Mod browser inside the launcher:** search and install mods from **Modrinth** and **CurseForge** (official APIs), automatic dependency resolution and update checks
- **Modpacks:** import/export `.mrpack` and CurseForge packs
- Automatic Java runtime download, live game log, crash report viewer
- English and Turkish interface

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
