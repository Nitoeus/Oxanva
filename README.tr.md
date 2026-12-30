<div align="center">

<img src="assets/logo.svg" width="96" alt="Oxanva logosu">

<h1>Oxanva</h1>

**Windows'ta oyun, web sitesi ve mobil uygulama arayüzleri tasarlayın**

[İndir](https://github.com/Nitoeus/Oxanva/releases/latest) · [Sürüm geçmişi](CHANGELOG.md) · [GPL-3.0](LICENSE)

[English](README.md) · **Türkçe**

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/design-tr-light.png">
  <img src="docs/images/design-tr-dark.png" alt="Oxanva'da tasarlanan bir mobil uygulama">
</picture>

</div>

Oxanva, Rust ile yazılmış bir masaüstü tasarım programıdır. Ekranları çizin, tekrar eden parçaları bileşene dönüştürün, ekranları birbirine bağlayıp prototip yapın ve dışa aktarın. İnternetsiz ve hesap açmadan çalışır.

## Çizim

- Dikdörtgen, elips, çokgen, yıldız, oklu çizgi ve kalemle serbest yol
- Şekilleri birleştirme, çıkarma, kesiştirme ve dışlama; maske ve gruplar
- Her öğede birden çok dolgu ve çizgi: renk, doğrusal, dairesel ve açısal geçiş, resim
- Dış ve iç gölge, katman ve arka plan bulanıklığı, gren, karışım modları
- Bir metinde farklı stiller, bilgisayarınızdaki yazı tipleri, bul ve değiştir
- Akıllı kılavuzlar, cetveller, sütun ızgarası ve ekranlar için güvenli alan

## Tasarım sistemi

- Üzerine gelme, basılı, devre dışı ve kendi türlerinizi ekleyebildiğiniz bileşenler
- İçeriğini kendi dizen yığın ve ızgaralar, boyutlanma kuralları
- Her yerde birlikte güncellenen ortak renkler, metin ve efekt stilleri

## Prototip

<img src="docs/images/prototype-tr-dark.png" alt="Birbirine bağlanmış oyun menüsü ekranları">

- Öğeleri tıklama, üzerine gelme, tuş, oyun kolu düğmesi veya süreyle ekranlara bağlama
- Üstte açılan ekranlar, kaydırılan alanlar, sabit kalan öğeler ve geçişler
- Önizleme penceresinde, isterseniz oyun koluyla deneme

## Yapay zeka ile çalışma

İsteğe bağlıdır ve istediğiniz yapay zekayla çalışır. Açık projeye çalışma alanı, şekil, metin, bileşen ve bağlantı ekler, sonuca bakar; her adımı geri alınabilir.

- **Yapay zeka programları, MCP ile:** **Asistan** sekmesinde **Program bağla**'ya basıp Claude Code, Claude Desktop, ChatGPT ve Codex, Google Antigravity, Gemini CLI, Cursor veya VS Code'u seçin. API anahtarı gerekmez. Diğer programlar için MCP kaydını kopyalayın; kayıt `oxanva mcp` komutunu çalıştırır.
- **Programın içindeki asistan:** Claude, Gemini, ChatGPT, OpenRouter, DeepSeek, Mistral, Ollama ile yerel modeller veya OpenAI uyumlu herhangi bir servis. **Anahtar ekle**, API anahtarınızı yazacağınız dosyayı açar; ortam değişkenleri de olur, bkz. [.env.example](.env.example). Kullanım ücretini servis alır.

## Dışa aktarma

<img src="docs/images/export-tr-dark.png" alt="Dışa aktarma için çalışma alanı ve biçim seçimi">

| Biçim | Kullanım |
| --- | --- |
| PNG | Farklı boyutlarda resimler |
| SVG, PDF | Vektör çizimler |
| HTML | CSS'iyle birlikte, birbirine bağlı sayfalar; sabitlenen katmanlar pencereye uyar |
| CSS | Web siteleri |
| JSON | Yerleşimi oyun motoruna yükleme |

SVG dosyaları düzenlenebilir şekiller olarak da açılır; Figma, Illustrator veya Inkscape tasarımlarını bu yolla getirebilirsiniz. `.fig` ve `.xd` dosyaları doğrudan okunamaz.

## İndirme

Windows 10 veya 11 (64 bit) için [son sürümü](https://github.com/Nitoeus/Oxanva/releases/latest) indirin.

| Dosya | |
| --- | --- |
| `Oxanva-*-Setup.exe` | Kurulum; yönetici izni istemez, `.rxd` projelerini çift tıklamayla açar |
| `Oxanva-*-Portable.zip` | Taşınabilir, kurulum gerektirmez |

Dosyalar imzalı olmadığı için Windows SmartScreen uyarı gösterebilir. İndirdiğiniz dosyayı denetlemek için değerini `SHA256SUMS.txt` ile karşılaştırın:

```powershell
Get-FileHash .\Oxanva-*-Setup.exe
```

## Kullanım

1. Bir ekran boyutu veya hazır arayüz seti seçin.
2. Soldaki araçlarla çizin, seçili öğeyi sağdaki panelden değiştirin.
3. **Prototip** bölümüne geçip öğenin yuvarlak tutamacını başka bir ekrana sürükleyin.
4. Denemek için <kbd>F5</kbd>'e, resim veya kod kaydetmek için **Dışa aktar**'a basın.

<kbd>F1</kbd> tüm kısayolları gösterir. Dil (İngilizce, Türkçe) ve koyu ya da açık tema üst çubuktadır. Çalışmanız siz tasarlarken yedeklenir ve çökme olursa geri sunulur.

## Güncelleme

Oxanva açılışta ve günde bir kez GitHub'da yeni sürüm arar ve yalnızca haber verir. Siz **Güncelle** düğmesine basmadan hiçbir şey inmez; inen kurulum dosyası çalıştırılmadan önce SHA-256 değeriyle doğrulanır. Taşınabilir sürüm bunun yerine indirme sayfasını açar.

## Güvenlik ve gizlilik

- Hesap ve veri toplama yoktur. Yapay zeka kullanmazsanız tek bağlantı yukarıdaki güncelleme denetimidir.
- Asistan; mesajlarınızı, tasarımı ve önizlemeleri seçtiğiniz servise, yalnızca siz yazdığınızda gönderir. Yerel modelde bunlar bu bilgisayarda kalır.
- Bağlı yapay zeka programları açık projeye yalnızca bu bilgisayardan, her açılışta değişen gizli bir anahtarla ulaşır ve okuduklarını kendi servislerine iletir. **Yardım › Yapay zeka ve MCP** bölümünden kapatabilirsiniz.
- Bir programı bağlamak, dosyanın kopyası alındıktan sonra onun ayarlarına bir kayıt ekler.
- API anahtarları ortam değişkeninden veya şifreli olmayan `%LOCALAPPDATA%\Oxanva\.env` dosyasından okunur ve yalnızca kendi servislerine gönderilir.
- Ayarlar, yedekler ve günlük dosyası `%LOCALAPPDATA%\Oxanva` klasöründe kalır.

## Derleme

[Rust](https://rustup.rs), Visual Studio C++ Build Tools ve Windows SDK gerekir.

```powershell
cargo run --release
cargo test
powershell -ExecutionPolicy Bypass -File scripts/package.ps1
```

Son komut paketleri `releases/` klasörüne koyar. Kurulum dosyası için [Inno Setup 6](https://jrsoftware.org/isinfo.php) gerekir, yoksa atlanır.

`v1.0.0` gibi bir etiket gönderildiğinde GitHub Actions sürümü derler, test eder ve yayımlar.

## Lisans

[GNU GPL v3.0](LICENSE) — © 2026 Nitoeus.
