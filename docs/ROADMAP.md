# Viento Client - yol haritasi (2026-11-30)

Sirayla yapilacak. Her asama bitince test + commit. (K) = kullanicidan bir sey gerekiyor.

## Asama 1 - Ana sayfa haberleri + Discord dugmesi [TAMAM 2026-11-30]
- Haberler: repodaki `news/news.json` (raw.githubusercontent) -> Ana sayfada kart listesi (TR/EN, tarih, link). Sunucu gerekmez; cevrimdisi iken gizlenir.
- "Discord sunucumuz" dugmesi (K: davet linki).

## Asama 2 - Baska launcher'lardan ice aktarma [TAMAM 2026-11-30]
Kopyalayarak (orijinale dokunmadan) yeni Viento profili olusturur: surum, yukleyici + surumu, RAM, mods/config/saves/resourcepacks/shaderpacks. Hesap/token dosyalari ASLA okunmaz.
- Resmi launcher: `%APPDATA%\.minecraft\launcher_profiles.json` (+ versions\<id>\<id>.json ile yukleyici tespiti)
- Prism / MultiMC / PolyMC: `instances\<x>\instance.cfg` + `mmc-pack.json` (uid: net.minecraft, net.fabricmc.fabric-loader, org.quiltmc.quilt-loader, net.neoforged, net.minecraftforge)
- Modrinth App: `%APPDATA%\ModrinthApp\app.db` (SQLite, salt-okunur; eski `profiles` ve yeni `instances` semasi) + eski `profile.json`
- CurseForge: `%USERPROFILE%\curseforge\minecraft\Instances\<x>\minecraftinstance.json`
- ATLauncher: `instances\<x>\instance.json`
- GDLauncher klasik (`config.json`) ve Carbon (`instance.json`)
- TLauncher / TL Legacy: sadece mods/config/saves (hesaplar alinmaz)
- Technic: `installedPacks`
- Lunar / Feather: sadece kullanici mod klasorleri (en iyi caba)
- Ekran: bulunan launcher'lar ve profiller listelenir, secilenler aktarilir; 1.8 alti / 1.12 alti modlu profiller kurala gore uyarilir.

## Asama 3 - HUD genisletme (Viento HUD 0.2) [TAMAM 2026-11-30]
- Modul basina ayarlar (disli): yazi rengi, etiket rengi, gokkusagi, arka plan ac/kapa + renk, golge, koseli parantez, olcek, veri yoksa gizle.
- Yeni moduller: Kronometre, TNT sayaci, Totem sayaci, Can (kalp) sayisi, Biyom, Yaw/Pitch, Varlik sayisi, Bekleme sureleri (cooldown), Toggle Sneak, Vurus rengi, Blok cercevesi rengi, FOV degistirici, Hasar sallanmasini kapat (hurt cam), Zaman/hava degistirici (sadece istemci), Ozel sis, Parlama rengi (glint), Sohbet: kopyala/kompakt/sonsuz gecmis, Waypoint'ler.
- **Sunucu guvenli mod:** Hypixel gibi sunucularda yasak olanlar (Vurus mesafesi, freelook, minimap, otomatik metin) o sunucuda otomatik kapanir; uyari gosterilir.
- Freelook/minimap eklenmez (cok sunucuda yasak; minimap icin Xaero onerilir).

## Asama 4 - Skinler (resmi API) [TAMAM 2026-11-30]
- Skin sayfasi: PNG yukle / URL, klasik-ince, sifirla, pelerin sec (sahip olunanlar). 3D onizleme (skinview3d, MIT).
- Basit 2D skin editoru (64x64 piksel).
- "Skin istegi" dugmesi: vientoclient@gmail.com'a hazir e-posta (karakter gorseli). Not: telifli karakterler izinsiz yapilamaz.
- TLauncher / Ely.by / crackli skinler: YAPILMAZ (crackli ekosistem, Mojang kurallari).
- Gercek test: Mojang onayindan sonra.

## Asama 5 - Uyumluluk koprusu bolumu (deneysel) [TAMAM 2026-11-30]
- Mod sayfasinda ayri "Uyumluluk (deneysel)" bolumu, buyuk uyari + otomatik dunya yedegi.
- Fabric -> NeoForge/Forge: Sinytra Connector (+ Forgified Fabric API, Connector Extras). Surumler: 1.20.1 (Forge), 1.21-1.21.1, 26.1.2, 26.2 (NeoForge).
- NeoForge/Forge -> Fabric: Kilt (+ Weave). 1.21.1, alpha, dunya bozabilir.
- Gercek "her modu her yukleyicide calistiran" tek bir modu sifirdan yazmak gercekci degil; mevcut kopruleri entegre ediyoruz.

## Asama 6 - Ekran goruntusu galerisi [TAMAM 2026-11-30]
- Profilin `screenshots` klasoru (oyunda F2): kucuk resimler, buyut, klasorde goster, kopyala, sil.

## Asama 7 - Tanitim sitesi [TAMAM 2026-11-30] (yayin onayi bekliyor)
- GitHub Pages (TR/EN): ozellikler, ekran goruntuleri, indirme (surum yayinlaninca), gizlilik, uyarilar, Discord. (K: yayina acma onayi)

## Asama 8 - Discord Rich Presence
- "Viento'da 1.21.4 Fabric oynuyor" + Discord dugmesi. (K: Discord Application ID)

## Sonraya
- Viento HUD'u 26.x'e tasima (Mojang isimleri, yeni Loom/Gradle 9).
- Mojang onayi gelince: giris + oyunu acma + HUD + skin testleri.
- (Belki) 1.8.9 Forge istisnasi (PvP oyunculari).

## Asama 9 - Donanima gore otomatik optimizasyon (kullanici istegi 2026-11-30) [TAMAM 2026-12-01]
- OptiFine onerilmez/kurulmaz; her zaman modlu yol (Sodium vb. daha iyi).
- Kurulumda (veya sonradan) soru: bilgisayar ozellikleri. Izinle otomatik tespit (CPU, cekirdek, RAM, GPU/VRAM, disk; istege bagli internet hizi/ping), sadece yerelde, hicbir yere gonderilmez.
- Oyuncu kategorilere ayrilir (orn. zayif CPU / az RAM / zayif GPU / yavas internet / guclu PC) ve zayif tarafina gore modlar otomatik kurulur + ayarlar (render mesafesi, RAM -Xmx, JVM bayraklari).
- Her zaman kurulu cekirdek: Sodium, Lithium, FerriteCore, ImmediatelyFast, EntityCulling, ModernFix vb. (surume gore). Kategoriye gore ekler.
- Arastirma: FPS/MS modlarini surum ve yukleyiciye gore kategorile (Fabric + NeoForge esdegerleri), cakismalari isaretle.
- Mevcut Light/Normal mod (perf.rs) bunun temeli; genisletilecek.

## Asama 10 - Kozmetik + emote (kullanici istegi 2026-11-30)
- Kurallar: kozmetik/emote SATILMAZ (Mojang yazili izni yok). Ucretsiz olmali. Fortnite vb. oyunlarin emote/animasyonlari kopyalanmaz; kendi animasyonlarimiz.
- Asama A (sunucusuz): sadece oyuncunun kendi ekraninda gorunen pelerin/sapka/kanat + emote (oyuncu modeline animasyon, mixin). Hizli, risksiz.
- Asama B (baskalari da gorsun): Viento oyuncularini eslestiren kucuk bir sunucu gerekir (hangi oyuncu hangi kozmetigi takiyor). Barindirma, gizlilik metni ve kotuye kullanim kurallari gerekir -> kullanici onayi.
- Emote icin hazir acik kaynak secenek: Emotecraft (CC-BY-4.0 / kendi sunucusu var) entegrasyonu degerlendirilecek.

## Kucuk istekler (2026-11-30)
- Motion blur: kendi shader'imizi yazmak yerine Modrinth'teki hazir modlar (Natural Motion Blur LGPL-3.0, PolyBlur) "Onerilen gorsel modlar" olarak tek tikla sunulur. YAPILDI 2026-12-01 (Mods sayfasi: motion blur, Iris, Continuity, LambDynamicLights, ETF+EMF+CIT, 3D Skin Layers, Particle Rain).
- HUD menusu: gorunum (cam/seffaf/koyu), ton, boyut secenekleri + Discord destek dugmesi YAPILDI (26.3).

## Asama 11+ - Kullanici istek listesi (2026-12-05)
Istemci tarafi (sunucu gerekmez):
- [x] PrtScn: Win ekran alintisi (PrtScn / Win+Shift+S) odagi alinca ESC menusu acilmiyor (HUD modulu 'PrtScn Fix', GetAsyncKeyState); F2 -> sohbette [Kopyala] [Kaydet] [Ikisi de] (HUD modulu 'F2: Copy or Save'). 2026-12-05, oyunda test edilmedi.
- [x] HUD: yerel saat (var), kronometre (tus/komutla baslat-duraklat-sifirla), geri sayim 'Timer' (/viento timer 5m, zil sesi). 2026-12-05.
- [x] Crash Assistant (crash.rs + CrashAssistant.tsx): crash report + latest.log + hs_err, 16 kural, tek tikla cozum (mod kur/kapat, RAM, bozuk config sifirla, surucu sayfasi). Cokunce otomatik acilir; profil sayfasinda da var. 2026-12-05.
- [x] Mod sayfasi 'Profillere ekle' (AddToProfiles.tsx + modrinth::plan): profil basina surum, otomatik gereksinimler, istege bagli, cakismalar (+ cakisani kapat). 2026-12-05.
- [x] Profiller arasi mod aktarma (TransferMods.tsx + modrinth::transfer_preview, tek /version_files/update istegi; Modrinth disi dosya ayni surumde kopyalanir). 2026-12-05.
- [ ] Oyun icinde Microsoft hesaplari arasi hizli gecis (sadece sahip olunan hesaplar). OFFLINE hesap secenegi YAPILMAZ.
Sunucu gerekir (once barindirma karari):
- [ ] ASKIDA (2026-12-06, kullanici: para harcatan seyler askiya) Sosyal: arkadas ekleme, mesajlasma, takimlar (Discord DM grubu mantigi), takim arkadasinin yeri/mesafe/can/ekipman gosterimi (istege bagli). Sesli sohbet = Simple Voice Chat (sunucu eklentisi gerekir).
- [ ] Bug/oneri raporu: ESC menusunden ekran goruntusu (secili alan) veya 5-10 sn klip + metin -> bize. Kullanici karari: ekran goruntusu ve klip en fazla 480p (yuk ve depolama az olsun).
- [ ] Steam benzeri: mod puan/yorum + rehberler (# ile basliklar), dev rolleri. Plan: GitHub uzerinden (topluluk reposu + GitHub App device flow ile kullanicinin kendi hesabi, gunluk Action ile reviews.json), Supabase yok.
- [ ] ASKIDA (muhtemelen eklenmeyecek) /adminpanel: sadece secilen hesaplara ozel ozellikler (sunucu tarafli yetki).
- [ ] CurseForge API anahtari gelince CurseForge'u ac.
