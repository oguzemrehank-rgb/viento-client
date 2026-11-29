// Turkish UI strings (user-facing, UTF-8).
export const tr = {
  nav: {
    home: "Ana Sayfa",
    profiles: "Profiller",
    mods: "Modlar",
    accounts: "Hesaplar",
    settings: "Ayarlar",
  },
  home: {
    welcome: "Tekrar hoş geldin",
    play: "OYNA",
    selectedProfile: "Seçili profil",
    lastPlayed: "Son oynama",
    recent: "Son profiller",
    noAccount: "Oynamak için bir Microsoft hesabı ekle",
  },
  profiles: {
    title: "Profiller",
    subtitle: "Her profilin kendi sürümü, modları ve kayıtları vardır.",
    create: "Yeni profil",
    mods: "mod",
    ram: "RAM",
    never: "Hiç oynanmadı",
  },
  mods: {
    title: "Mod Tarayıcı",
    search: "Mod ara...",
    source: "Kaynak",
    install: "Kur",
    installed: "Kurulu",
    downloads: "indirme",
    forProfile: "Hedef profil",
    curseforgePending: "CurseForge API anahtarı onay bekliyor",
  },
  accounts: {
    title: "Hesaplar",
    subtitle: "Microsoft hesabınla giriş yap. Şifren yalnızca Microsoft'un sayfasına yazılır.",
    add: "Microsoft hesabı ekle",
    pending: "Mojang onayı bekleniyor - giriş henüz etkin değil",
  },
  settings: {
    title: "Ayarlar",
    general: "Genel",
    language: "Dil",
    dataDir: "Veri klasörü",
    java: "Java",
    javaAuto: "Java'yı otomatik indir",
    memory: "Varsayılan bellek",
    about: "Hakkında",
    developer: "Geliştirici",
    contact: "İletişim",
    version: "Sürüm",
    license: "Lisans",
    disclaimerEn:
      "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.",
    disclaimerTr:
      "RESMİ BİR MINECRAFT ÜRÜNÜ DEĞİLDİR. MOJANG VEYA MICROSOFT TARAFINDAN ONAYLANMAMIŞTIR VE MOJANG VEYA MICROSOFT İLE İLİŞKİLİ DEĞİLDİR.",
    telemetry: "Viento hiçbir telemetri veya kullanım verisi toplamaz.",
  },
  common: {
    soon: "Yakında",
  },
};

export type Strings = typeof tr;
