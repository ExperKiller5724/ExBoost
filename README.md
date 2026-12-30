# ⚡ ExBoost — Donanıma Özel Rust Optimizasyon & Sistem Aracı

**🇹🇷 Türkçe** | [🇬🇧 English](README.en.md)

![Version](https://img.shields.io/badge/version-1.0.0-10b981)
![Language](https://img.shields.io/badge/Rust-1.101-orange?logo=rust)
![Platform](https://img.shields.io/badge/platform-Windows-0078d4)
![License](https://img.shields.io/badge/license-MIT-3b82f6)

**ExBoost**, saf **Rust** (`eframe` / `egui`) ile yazılmış, tek portable `.exe` halinde çalışan, **donanımını algılayıp gerçek benchmark verilerine göre rehberlik eden** Windows oyun ve sistem optimizasyon aracıdır.

Sahte "RAM temizleyici" veya tehlikeli kayıt defteri silme hileleri içermez; yapılan her değişiklik yedeklenir (`exboost_backup.json`) ve **tek tıkla geri alınabilir**.

---

## Özellikler

- **🔍 Donanıma Özel Akıllı Rehber (Guided Optimizer):**
  - **Laptop / Masaüstü Ayrımı:** Laptoplarda aşırı ısınma (*thermal throttling*) yaratan güç planları yerine **Dengeli** planı önerir.
  - **AMD X3D Desteği:** X3D işlemcilerde V-Cache çekirdek park mekanizmasını korumak için **Dengeli** planı önerir.
  - **GPU-Bilinçli HAGS:** RTX 20/30/40/50 ve RX 6000+ kartlarda Frame Generation için HAGS'i önerir; eski/iGPU kartlarda varsayılanı korur.
  - **Gerçek FPS Katilleri vs Efsaneler:** Game DVR kapatma (`🟢 Gerçek Etki`), Game Mode açık tutma (`🔵 Doğru Ayar`), Raw Mouse Aim (`🟢 Espor`), SysMain efsane kontrolü (`⚪ Dokunma`) ve VBS/Bellek Bütünlüğü (`🟡 İsteğe Bağlı — Güvenlik Notlu`).
  - **Tek Tıkla Yedek & Rollback:** `Tümünü Geri Al` ile tüm ayarları ilk haline döndürür.
- **📊 Canlı Sistem Panosu:** CPU & RAM sparkline grafikleri, Disk durumu, CPU/GPU/RAM/OS özeti ve optimizasyon skoru.
- **🧹 Güvenli Temizleyici:** Önce `Tara` ile açılacak alanı gör; `%TEMP%`, `Windows\Temp`, DirectX/NVIDIA shader önbellekleri, tarayıcı cache (şifre/çerez silmez) ve Geri Dönüşüm Kutusu temizliği.
- **🚀 Başlangıç Yöneticisi:** Windows Görev Yöneticisi ile aynı `StartupApproved` yöntemini kullanarak başlangıç programlarını güvenle açıp kapatır.
- **🌐 Ağ & DNS:** Tek tıkla `ipconfig /flushdns` ve Cloudflare/Google/Quad9/özel sunucu ping testi.
- **💾 Hızlı Disk Analizi:** Rust hızında tarama ile seçilen klasördeki en büyük 25 dosyayı bulur.
- **🛡 Güvenlik & Raporlama:** Sistem Geri Yükleme Noktası oluşturma ve `.txt` rapor dışa aktarma (`TR / EN` arayüz).

---

## İndirme

Hazır portable sürümü [**Releases**](https://github.com/ExperKiller5724/ExBoost/releases/latest) sayfasından indirip doğrudan çalıştırabilirsiniz.

## Kaynak Koddan Derleme

```bash
git clone https://github.com/ExperKiller5724/ExBoost.git
cd ExBoost
cargo test
cargo build --release
```

Çıktı: `target/release/exboost.exe`

## Lisans

[MIT](LICENSE)
