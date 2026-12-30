# Changelog · Sürüm geçmişi

## Oxanva 1.3.0

### English

- Export to HTML: every artboard becomes a page with its CSS, and clicks that open another exported artboard become links
- CSS uses variables for shared colors
- Calmer look: panels, cards, menus and windows are told apart by their surface instead of thin lines, in both themes
- The top bar and **AI and MCP** show which AI programs are really connected, and what they did last
- **Test** starts the MCP server and checks that it reaches the open project
- What an AI changes is outlined on the canvas for a moment, and all changes of a connected program can be undone at once
- AI programs and the assistant can anchor layers, so the screens they draw fit other sizes too
- With several windows open, **Use this window** decides where AI programs work; when that window is closed, another one takes over
- HTML pages follow the window: anchored layers keep their place, backgrounds fill the page, and pages without anchors are centered
- **Repair** fixes programs that point to another copy of Oxanva, and a program that has to be restarted says so

### Türkçe

- HTML olarak dışa aktarma: her çalışma alanı CSS'iyle birlikte bir sayfa olur, dışa aktarılan başka bir ekranı açan tıklamalar bağlantıya dönüşür
- CSS, ortak renkler için değişken kullanır
- Daha sakin görünüm: iki temada da paneller, kartlar, menüler ve pencereler ince çizgiler yerine yüzey farkıyla ayrılır
- Üst çubuk ve **Yapay zeka ve MCP** penceresi hangi yapay zeka programının gerçekten bağlı olduğunu ve en son ne yaptığını gösterir
- **Test et**, MCP sunucusunu başlatıp açık projeye ulaştığını denetler
- Yapay zekanın değiştirdikleri tuvalde kısa süre çerçevelenir; bağlı bir programın tüm değişiklikleri tek seferde geri alınabilir
- Yapay zeka programları ve asistan katmanları sabitleyebilir; çizdikleri ekranlar başka boyutlara da uyar
- Birden fazla pencere açıkken yapay zeka programlarının nerede çalışacağını **Bu pencereye bağla** belirler; o pencere kapanınca başka biri devralır
- HTML sayfaları pencereye uyar: sabitlenen katmanlar yerini korur, arka planlar sayfayı doldurur, sabitlenmemiş sayfalar ortalanır
- **Onar**, başka bir Oxanva kopyasını gösteren programları düzeltir; yeniden başlatılması gereken program bunu belirtir

`Setup`: installer / kurulum · `Portable`: no installation / kurulumsuz · `SHA256SUMS.txt`: checksums / doğrulama değerleri

## Oxanva 1.2.0

### English

- New look: floating panels with soft edges and clearer depth, in the dark and light theme
- The assistant lists what it did in one card; undo a whole answer at once, or show what changed
- The assistant shows which AI is ready, and what is selected
- Simpler window for connecting an AI: use your own program, or chat in Oxanva
- The bar at the top shows whether an AI program is connected

### Türkçe

- Yeni görünüm: yumuşak kenarlı, aralıklı paneller ve daha belirgin derinlik, koyu ve açık temada
- Asistan yaptıklarını tek kartta listeler; cevabın tamamını tek seferde geri alın veya değişenleri gösterin
- Asistan hangi yapay zekanın hazır olduğunu ve neyin seçili olduğunu gösterir
- Yapay zeka bağlamak için daha sade pencere: kendi programınızı kullanın veya Oxanva içinde sohbet edin
- Üst çubuk bir yapay zeka programının bağlı olup olmadığını gösterir

`Setup`: installer / kurulum · `Portable`: no installation / kurulumsuz · `SHA256SUMS.txt`: checksums / doğrulama değerleri

## Oxanva 1.1.0

### English

- Assistant in the left panel: describe a screen and Claude, Gemini, ChatGPT, a local model through Ollama or any OpenAI-compatible service builds it from normal layers
- Connect AI programs such as Claude Code, Codex, Gemini CLI or Cursor with one click through MCP; they work in the open project, and every step can be undone
- Names below the tools, and sections on the right as cards that stay folded
- The properties panel can be hidden
- Buttons next to the selection: duplicate, create component, show selection, delete

### Türkçe

- Sol panelde asistan: ekranı tarif edin; Claude, Gemini, ChatGPT, Ollama ile yerel bir model veya OpenAI uyumlu herhangi bir servis onu normal katmanlardan kursun
- Claude Code, Codex, Gemini CLI, Cursor gibi yapay zeka programlarını MCP ile tek tıkla bağlama; açık projede çalışırlar ve her adım geri alınabilir
- Araçların altında adları, sağda katlı kalan kart biçiminde bölümler
- Gizlenebilen özellikler paneli
- Seçimin yanında düğmeler: çoğalt, bileşen oluştur, seçimi göster, sil

`Setup`: installer / kurulum · `Portable`: no installation / kurulumsuz · `SHA256SUMS.txt`: checksums / doğrulama değerleri

## Oxanva 1.0.0

### English

First release.

- Shapes, pen paths, lines with arrows, masks and boolean operations
- Several fills and strokes, gradients, pictures, shadows, blurs and blend modes
- Text with mixed styles, find and replace
- Components with states and your own variants, stacks, grids and shared styles
- Prototypes with overlays, scrolling, timed links, keys and gamepad
- Export to PNG, SVG, PDF, CSS and game JSON; SVG import as editable shapes
- Ready-made UI kits for games, websites and mobile apps
- Automatic backups, recovery after a crash and recent projects
- English and Turkish, dark and light theme, update check

### Türkçe

İlk sürüm.

- Şekiller, kalemle yollar, oklu çizgiler, maske ve şekil birleştirme
- Birden çok dolgu ve çizgi, renk geçişleri, resim, gölge, bulanıklık ve karışım modları
- Bir metinde farklı stiller, bul ve değiştir
- Durumları ve kendi türleriniz olan bileşenler, yığın, ızgara ve ortak stiller
- Üstte açılan ekran, kaydırma, süreli bağlantı, tuş ve oyun kolu destekli prototip
- PNG, SVG, PDF, CSS ve oyun JSON'ı olarak dışa aktarma; SVG'yi düzenlenebilir şekil olarak içe aktarma
- Oyun, web sitesi ve mobil uygulama için hazır arayüz setleri
- Otomatik yedek, çökme sonrası kurtarma ve son projeler
- İngilizce ve Türkçe, koyu ve açık tema, güncelleme denetimi

`Setup`: installer / kurulum · `Portable`: no installation / kurulumsuz · `SHA256SUMS.txt`: checksums / doğrulama değerleri
