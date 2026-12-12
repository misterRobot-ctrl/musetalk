# Muse Talk (Multi-Agent Account Manager)

[![LINUX DO](https://img.shields.io/badge/Community-LINUX%20DO-0064e0?style=flat-square)](https://linux.do/)

## Gabung Grup Diskusi AI 叠号

<p>
  <img src="public/community-qr.jpg" alt="Kode QR grup QQ 叠号" width="220" />
  <img src="public/community-wechat-qr.jpg" alt="Kode QR grup WeChat 叠号" width="220" />
</p>

> Laporan masalah · Permintaan adaptasi platform AI baru · Diskusi trik multi-akun｜Nomor grup QQ **`1134249277`** · Pindai kode QR untuk gabung grup WeChat · [Grup Telegram](https://t.me/+MvesIGdQFGxiODk9)

Aplikasi lintas platform (macOS / Windows / Android / iOS) berbasis Tauri 2 untuk isolasi multi-akun asisten AI dan perpindahan cepat antar akun; setelah diinstal, nama aplikasinya adalah **Muse Talk**.

## Layanan yang Didukung & Fitur Utama

| Layanan | Status | Keterangan |
| --- | --- | --- |
| **Muse · Meta** | Aktif | Isolasi sesi mandiri, kanal protokol native Noise/Protobuf (termasuk pengembalian rich media), pengenalan email, detail kuota & sinkronisasi kuota tambahan, pratinjau Space |
| **Hark** | Aktif | Isolasi sesi mandiri, kirim-terima protokol native dan login PKCE tanpa tempel lewat browser sistem, pengenalan email, sinkronisasi kuota batas ganda harian/bulanan |
| **Cue (`cue.im`)** | Aktif | Protokol streaming RPC native + Socket.IO, login Google OAuth tanpa tempel, multi-peran (sinkronisasi Agent resmi + peran kustom dengan sesi mandiri dan ikatan grup chat), sinkronisasi poin harian/tambahan |
| **Xiaodou (kanal native Doubao)** | Aktif | Obrolan tunggal & kolaborasi grup chat murni lewat protokol native streaming, mendukung kode verifikasi nomor ponsel, scan kode QR ponsel, dan Cookie — tiga cara masuk tanpa membuka halaman web |
| **ChatGPT · Dot** | Aktif | OAuth PKCE resmi OpenAI (callback otomatis `localhost:1455`), koneksi langsung protokol native `aeon` untuk obrolan tunggal/grup, sinkronisasi real-time batas 5 jam/mingguan dan saldo Credits |
| **API Eksternal / CLI / Situs Kustom** | Tersedia untuk obrolan tunggal/grup | API kompatibel OpenAI & CLI lokal mendukung kolaborasi grup chat; mendukung penambahan situs web terisolasi kustom seperti ChatGPT / Claude / Gemini |

- **Tata letak tiga kolom gaya WeChat di desktop & tampilan kuota ringkas**:
  - Bilah atas mendukung **"Navigasi"** dan **"Daftar"** yang bisa dilipat masing-masing, dan kolom kiri yang bisa diseret akan terlipat otomatis saat dipersempit.
  - Daftar akun menampilkan **bilah progres kuota ringkas & hitung mundur reset singkat** di sisi kiri; arahkan kursor untuk memunculkan kartu detail melayang **kuota lengkap / kuota tambahan / Credits** tanpa menutupi konten.
  - Bilah alat atas dilengkapi **"Ganti Akun Cerdas"** (sekali klik pindah ke akun seplatform dengan sisa kuota terbanyak), **"Urutkan Kuota"**, **"Perbarui Kuota"**, **"Ringkasan"**, dan **"+ Situs Kustom"**.
- **Isolasi multi-akun tingkat native**: macOS & iOS (iOS 17+) memakai `WKWebsiteDataStore` UUID terpisah, Windows memakai `UserDataFolder` WebView2 terpisah, Android memakai `MULTI_PROFILE` WebView terpisah.
- **Obrolan tunggal ringan native & kanal koneksi langsung protokol (semua platform)**:
  - **Muse**: dialog & pengembalian multimedia langsung via gateway GraphQL dengan WebSocket terenkripsi `Noise_XX_25519_AESGCM_SHA256` + protokol Protobuf; otomatis kembali ke WebView saat dibatasi atau bermasalah.
  - **Hark**: kirim-terima & pengambilan lampiran native via `/api/conversations/main`, `/api/sync/poll`, `/api/messages/send`; mendukung peluncuran browser default sistem untuk menyelesaikan otorisasi otomatis PKCE + Loopback OAuth dan menulis Cookie `.hark.com`.
  - **Cue (`cue.im`)**: obrolan tunggal, grup chat & sinkronisasi poin native via RPC `UserService` / `SessionService` dan kanal streaming Socket.IO; mendukung **bilah peran** di atas (sekali klik **"Sinkronkan Agent"** untuk mengambil Agent resmi dari cloud, atau klik **"+ Peran"** untuk membuat peran kustom lokal dengan riwayat terpisah agar percakapan tidak tercampur).
  - **Xiaodou / ChatGPT Dot**: kanal koneksi langsung murni protokol native (Dot mendukung callback OAuth resmi `localhost:1455` & sinkronisasi batas real-time `/backend-api/wham/usage`), kirim-terima & ikut grup chat tanpa perlu membuka halaman web terkait.
  - **Kartu obrolan tunggal ringan (sekali klik untuk Hark / Muse)**: dapat diaktifkan dari ikon ⚡ di baris akun atau **"Pengaturan Akun"** (dialog langsung, kartu otorisasi interaktif & persetujuan otomatis, tautan Markdown yang membuka di luar, ekspor percakapan & pencarian teks penuh), membebaskan memori WebView samping/latar; untuk operasi web yang kompleks, sekali klik kembali ke tampilan web.
- **Font & skala antarmuka & peralihan bahasa**:
  - Mendukung pilihan **"Bahasa Antarmuka"** di pengaturan (Mandarin Sederhana / English / Bahasa Indonesia, langsung berlaku).
  - Mendukung **"Font & Skala Antarmuka"** (`70%–150%`, tingkat umum `80% / 90% / 100% / 110% / 125%`), pratinjau real-time dan otomatis kembali jika dibatalkan, antarmuka utama & halaman web bawaan di kanan membesar/mengecil serentak tanpa jeda; desktop juga mendukung pintasan zoom `Cmd/Ctrl + +/-/0` dan `Ctrl + roda mouse` untuk penyesuaian halus di halaman kanan.
- **Pengingat pesan & efek suara notifikasi**:
  - Mendukung balasan AI di obrolan langsung & grup chat protokol berupa **notifikasi sistem pop-up**, **bunyi pengingat**, **volume bunyi pengingat (10%–100%)**, dan **peringatan hanya saat jendela di latar atau sesi lain yang aktif**.
  - Dilengkapi **4 set bunyi pengingat orisinal bebas royalti** (**Kaca Jernih / Gelembung Ceria / Gambang Hangat / Piano Lembut**), serta dukungan unggah audio kustom `MP3 / WAV / M4A / OGG` (maks. `2MB`) dan uji dengar sekali klik.
- **Tata letak gaya WeChat / QQ di perangkat seluler (iOS / Android)**:
  - Navigasi tiga tab di bawah: **"Pesan"**, **"Kontak"**, **"Saya"**, dengan menu cepat `+` di kanan atas; tab **"Kontak"** memakai grup lipat gaya QQ (Grup chat saya / Muse / Hark / Cue / Xiaodou / Dot / anggota API·CLI / situs kustom) plus pencarian instan; obrolan tunggal & grup memakai tata letak imersif layar penuh, avatar simetris kiri-kanan dan penanda waktu terpusat tiap 5 menit / pergantian hari; sinkronisasi global, pengaturan, tema, pengelolaan proxy pool & pemeriksaan pembaruan semuanya terkumpul di halaman **"Saya"**.
- **Kolaborasi grup chat multi-akun (semua platform)**:
  - Desktop mendukung campuran anggota web & protokol, sedangkan seluler (iOS / Android) ikut grup chat via koneksi langsung protokol native & OpenAI API; mendukung **ikatan peran Cue** dan `@anggota(saluran)` untuk menghilangkan ambiguitas akun bernama sama di saluran berbeda, serta tampilan & unduhan langsung lampiran multimedia dari saluran protokol.
  - Mendukung tiga mode kolaborasi: **diskusi paralel**, **aliran peninjauan**, dan **estafet A2A**; mendukung penyebutan `@anggota`, `@saluran`, dan `@semua` untuk perutean; pemilihan akun otomatis per saluran didasarkan pada sisa kuota secara cerdas, dengan peralihan otomatis saat gagal (cooldown).
  - Mendukung kemampuan orkestrasi lanjutan seperti **konteks & Skills bersama**, **pengaturan peran anggota**, **perangkum kesimpulan ronde ini**, **topik baru**, dan **override kustom adaptor pemilih situs**; WebView2 di Windows mendukung seret-letakkan file & pengambilalihan unduhan.
- **Sinkronisasi terenkripsi ujung-ke-ujung multi-perangkat (empat platform saling terhubung)**:
  - **Mendukung pilihan sinkronisasi/ekspor per akun** dan sakelar terpisah **"Sertakan konfigurasi proxy akun"** (default mati, disarankan tetap mati untuk lintas perangkat).
  - **Transfer langsung LAN via scan kode QR**: otomatis menyaring proxy TUN / kartu jaringan virtual dan mengenali IP LAN fisik asli, memakai enkripsi ujung-ke-ujung `AES-256-GCM`, otomatis tertutup setelah 3 menit atau maks. 3 kali penarikan; iOS / Android mendukung scan kamera native untuk penarikan & penggabungan sekali sentuh.
  - **Saluran relay terenkripsi zero-knowledge Cloudflare opsional (default mati)**: dapat diaktifkan manual saat lintas jaringan atau saat proxy menyulitkan koneksi LAN langsung (default terhubung ke `https://sync.ldjx7.qzz.io`, atau bangun sendiri [`relay-worker/`](relay-worker)); kunci sekali pakai 256-bit dibuat secara lokal dan hanya ada di dalam kode QR / string sinkronisasi, server hanya menyimpan sementara ciphertext dan langsung menghapusnya setelah 3 menit atau setelah penarikan.
  - **Sinkronisasi cloud terenkripsi otomatis multi-backend**: mendukung **WebDAV** (Jianguoyun/Nextcloud/AList/NAS), **GitHub Gist privat** (kosongkan untuk dibuat otomatis), **slot persisten Cloudflare Worker self-hosted** (`relay-worker/` `/v1/cloud/:slot`), dan **endpoint HTTP kustom** (presigned S3/R2 atau `GET/PUT` self-hosted); mendukung **unggah otomatis 3 detik setelah login**, **penarikan & pemulihan otomatis saat kembali ke foreground / saat terputus** (berdasarkan stempel waktu login per akun agar tidak menimpa), serta **kode QR konfigurasi (`maam-cloud-cfg://`) untuk pengikatan lintas perangkat sekali sentuh**.
  - **File cadangan terenkripsi `.maam`**: mendukung ekspor & impor konfigurasi akun, proxy, zona waktu, grup chat, dan status login Cookie wadah terisolasi; penyimpanan memakai penggabungan inkremental yang hanya menambah (tidak pernah menghapus), sehingga data lokal yang ada tetap terjaga.
- **Keep-alive & pembatasan frekuensi deteksi anti-rate-limit untuk proxy yang sama (desktop)**:
  - Mendukung "proxy yang sama hanya menjaga akun aktif saat ini" dan interval kustom "keep-alive senyap di latar / pemeriksaan kuota" (`0–120` menit; `0` berarti hanya penyegaran manual).
- **Persetujuan otomatis izin alat & pemulihan verifikasi status login (semua platform)**:
  - Otomatis mengenali permintaan otorisasi baca/tulis yang aman di koneksi langsung protokol & halaman keep-alive, sekaligus memblokir operasi berisiko tinggi seperti hapus / hapus akun / keluar / pembayaran; otomatis mendeteksi halaman terputus atau terbatas yang abnormal dan menyediakan tombol **bersihkan & login ulang** sekali klik.
- **Proxy pool lanjutan & relay dua tingkat via jalur depan global**:
  - Mendukung proxy HTTP / SOCKS5 mandiri per akun, serta **proxy pool router lintas saluran** (mendukung parsing langganan airport Clash/Base64 dan node `vmess / vless / ss / trojan / hysteria2 / tuic`, filter wilayah, uji kecepatan nyata berdasarkan pintu masuk platform target, **melewati TUN sistem untuk koneksi langsung ke node**, node tetap per akun, template Resin `{account}`, dan peralihan otomatis saat gagal).
  - Baru di desktop: **proxy jalur depan global (relay dua tingkat)**: dapat diaktifkan di proxy pool atau per akun sebagai proxy rantai ganda `jalur depan → IP landing`, sehingga perangkat tidak perlu menyalakan proxy sistem Clash / Shadowrocket untuk mengakses proxy landing lewat node depan.
- **Pintasan ganti akun, tray & pembaruan**:
  - Mendukung pintasan ganti akun `⌘1~9` / `Ctrl+1~9` serta `⌘↑`/`⌘↓`/`⌘[`/`⌘]`, pintasan global untuk memunculkan/menyembunyikan, tutup untuk meminimalkan ke tray sistem, tampilan masa berlaku Cookie & salin sekali klik, serta pembaruan dalam aplikasi dengan verifikasi `SHA-256` dari GitHub Releases.

---

## Panduan Penggunaan Fitur Inti

### 1. Ringkasan Pengaturan Aplikasi (desktop / seluler)

Di desktop, klik **"Pengaturan"** di kiri bawah (di seluler buka **"Saya → Pengaturan Aplikasi"**) untuk mengonfigurasi antarmuka, protokol, notifikasi & strategi keep-alive dalam satu tempat:

| Item Pengaturan | Nilai Default / Opsi | Keterangan |
| --- | --- | --- |
| **Bahasa Antarmuka** | `Mandarin Sederhana` / `English` / `Bahasa Indonesia` | Berlaku langsung setelah diganti, antarmuka lengkap dalam tiga bahasa. |
| **Font & Skala Antarmuka** | `70%–150%` (umum `80/90/100/110/125%`) | Pratinjau ukuran huruf antarmuka utama & halaman web bawaan secara real-time (terhubung tanpa jeda); desktop mendukung `Cmd/Ctrl + +/-/0`, halaman web kanan mendukung `Ctrl + roda mouse` untuk penyesuaian halus, klik "Batal" untuk kembali otomatis. |
| **Minimalkan ke tray sistem saat jendela utama ditutup** (desktop) | Aktif | Menutup jendela utama tidak mengakhiri proses, ikon tray & pengiriman/penerimaan pesan protokol di latar tetap berjalan; keluar sepenuhnya bisa lewat menu tray. |
| **Setujui permintaan izin secara otomatis** | Aktif | Otomatis mengizinkan otorisasi baca/tulis yang aman di obrolan tunggal/grup protokol & halaman web keep-alive, memblokir operasi berisiko tinggi seperti hapus, hapus akun, keluar, pembayaran, dan ubah kata sandi. |
| **Proxy yang sama hanya menjaga akun aktif saat ini** (desktop) | Aktif | Akun seplatform yang belum punya proxy mandiri atau berbagi proxy yang sama hanya mempertahankan jendela yang sedang aktif; ganti akun otomatis melepas jendela lama untuk mencegah pembatasan IP; jika masing-masing sudah punya proxy keluar mandiri, matikan opsi ini untuk mengembalikan pemanasan latar penuh. |
| **Aktifkan akselerasi koneksi langsung protokol** | Aktif | Mencakup Hark / Muse / Cue / Xiaodou (Dot selalu memakai protokol native); saat abnormal atau dibatasi, otomatis kembali ke WebView kanan. |
| **Pengingat pesan & bunyi pengingat** | Notifikasi + `Kaca Jernih` (volume `85%`) | Mencakup balasan AI di obrolan langsung & grup chat protokol; mendukung "peringatan hanya saat jendela di latar atau sesi lain aktif", 4 set efek suara bawaan (Kaca Jernih / Gelembung Ceria / Gambang Hangat / Piano Lembut), pengaturan volume, unggah audio kustom (maks. `2MB`), dan "Uji Notifikasi / Uji Dengar". |
| **Interval keep-alive senyap latar / pemeriksaan kuota** (desktop) | `15 menit` (`0–120`) | Pintasan `5 menit / 15 menit / 30 menit / Hanya manual (0)`; membatasi frekuensi kembali ke jendela & polling terjadwal. |
| **Pintasan global tampil / sembunyikan** (desktop) | `CommandOrControl+Shift+M` | Memunculkan/menyembunyikan jendela utama dengan cepat dari aplikasi apa pun; preset mendukung `Alt+Space`, `Cmd/Ctrl+Alt+A`, atau nonaktif. |
| **Proxy pool mandiri multi-akun** | Pintasan | Langsung membuka pengelolaan proxy pool router & jalur relay depan global. |
| **Diagnostik penangkapan paket antarmuka protokol** (desktop) | Nonaktif | Untuk men-debug pop-up izin & antarmuka unggah file; klik "Ekspor Penangkapan" untuk otomatis menyamarkan Cookie & kunci. |

<p align="center">
  <img src="docs/screenshots/desktop-v05-settings-general.png" alt="Pengaturan desktop: bahasa, font & skala antarmuka, keep-alive & koneksi langsung protokol" width="49%" />
  <img src="docs/screenshots/desktop-v05-settings-notify.png" alt="Pengaturan desktop: pengingat pesan & bunyi pengingat bawaan/kustom, interval keep-alive & pintasan" width="49%" />
</p>

### 2. Menghubungkan ChatGPT Dot & Protokol Native Xiaodou

1. **ChatGPT · Dot**: klik `+ Tambah` di samping `ChatGPT · Dot`, pilih **Login OAuth Resmi** untuk membuka browser sistem dan menyelesaikan otorisasi OpenAI, lalu callback otomatis ke `localhost:1455` dan terhubung ke kanal native `aeon`; kolom akun otomatis menyinkronkan **batas 5 jam, batas mingguan & saldo Credits** (arahkan kursor ke baris akun untuk melihat detail lengkap), dan mendukung obrolan tunggal langsung atau bergabung ke grup chat multi-AI.
2. **Xiaodou (kanal native Doubao)**: klik `+ Tambah` lalu masuk lewat **kode verifikasi nomor ponsel (membuka jendela autentikasi keamanan resmi)**, **scan kode QR lewat aplikasi Douyin / Doubao / Xiaodou**, atau **tempel Cookie**; koneksi langsung murni protokol tanpa perlu memuat halaman web Doubao.

### 3. Multi-Peran Cue (Sinkronisasi Agent + Peran Kustom) & Ikatan Grup Chat

1. **Agent resmi vs peran kustom**: buka sesi Cue apa pun, di bagian atas akan terlihat **bilah peran**:
   - **"Sinkronkan Agent"**: mengambil daftar Agent resmi yang dikonfigurasi di bawah akun dari cloud Cue (setiap Agent resmi memakai percakapan cloud mandiri masing-masing).
   - **"+ Peran"**: membuat peran kustom lokal (tentukan nama & pengaturan sistem/persona). Setiap peran kustom memiliki **riwayat pesan & Topik lokal yang sepenuhnya terisolasi**; berpindah peran tidak akan mencampur percakapan dengan sesi utama atau peran lain.
2. **Ikatan peran grup chat**: saat membuat atau mengedit grup chat multi-AI, anggota Cue yang sudah login dapat mengikat Agent resmi atau peran kustom tertentu di pengaturan peran anggota, sehingga satu akun Cue yang sama dapat berpartisipasi dalam kolaborasi paralel/peninjauan/A2A dengan identitas profesional tertentu.

<p align="center">
  <img src="docs/screenshots/desktop-v05-cue-roles.png" alt="Bilah multi-peran Cue: Agent resmi & peran kustom lokal dengan sesi mandiri (privasi sudah disamarkan)" width="84%" />
</p>

### 4. Kolaborasi Grup Chat Multi-Akun

1. Di desktop, klik **"Grup Chat Kolaborasi Multi-AI +"** di kolom kiri (di seluler, buka **"Kontak → Grup Chat Saya +"** atau mulai dari menu `+` di atas), centang anggota web atau protokol (termasuk Cue / Xiaodou / Dot / Hark / Muse) atau tambahkan model eksternal **"API/CLI"**.
2. Di bilah alat atas, Anda dapat mengatur **konteks & Skills bersama**, mengedit peran anggota & mengikat peran Cue, **merangkum kesimpulan ronde ini**, membuka **topik baru**, atau mengonfigurasi **adaptor situs**.
3. Di bawah kotak input, pilih mode **paralel / aliran peninjauan / estafet A2A**, ketik pesan, lalu ajukan pertanyaan kolaboratif dengan `@anggota`, `@saluran`, atau `@semua`.

### 5. Proxy Pool, Uji Kecepatan Langganan & Relay Dua Tingkat Global (desktop / seluler)

#### Cara 1: "Proxy Pool Router" bawaan (disarankan, mendukung parsing langganan, uji kecepatan & ikatan banyak-ke-banyak)

1. Beralih ke **"Proxy Pool"** di kolom kiri atau buka pop-up dari **Pengaturan → Kelola Proxy Pool**, klik **"+ Pool Baru"**; ada dua sumber node:
   - **Node langganan (desktop)**: tempel langsung tautan langganan airport (Clash YAML / Base64) atau tautan node `vmess://` / `vless://` / `ss://` / `trojan://` / `hysteria2://` / `tuic://` lalu klik **"Tarik & Parsing"**; mendukung filter kata kunci/wilayah (mis. `Amerika|Jepang|Singapura`), centang node untuk mengaktifkannya, dan penerusan terisolasi lewat port lokal acak bawaan tanpa mengubah proxy sistem.
   - **Node manual**: mendukung satu node HTTP / SOCKS5 per baris, perluasan rentang port, dan template sesi sticky Resin `{account}`:

     ```text
     http://{account}:TOKEN@127.0.0.1:2260
     http://127.0.0.1:17891-17895
     socks5://user:pass@1.2.3.4:1080
     ```

2. Klik **"Uji Kecepatan"** untuk mengukur latensi nyata berdasarkan pintu masuk layanan yang dipilih saat ini; hasil bisa diurutkan berdasarkan latensi atau disaring ke "hanya yang tersedia"; centang **"Lewati TUN sistem, hubungkan langsung ke node"** untuk menghindari proxy ganda berlapis yang berputar dengan Shadowrocket/Clash di perangkat ini; centang akun yang akan diikat secara massal di sisi kanan dan opsional **"Ikutkan zona waktu default"**.
3. Akun juga dapat dikunci ke node tertentu di dalam pool lewat **"Pengaturan Akun → Node Tertentu di Pool"**, atau mengaktifkan pengalihan otomatis saat gagal di dalam pool; dikombinasikan dengan template `http://{account}:TOKEN@host:port` dari [Resin](https://github.com/Resinat/Resin), Anda mendapatkan alokasi IP sticky tanpa perlu mengelola port.

#### Cara 2: Proxy jalur depan global (proxy rantai dua tingkat: jalur depan → IP landing)

1. Saat Anda ingin IP landing dari broadband rumah / IP residensial statis diakses lewat jalur transit cepat tanpa menyalakan proxy global sistem di perangkat ini, centang **"Proxy jalur depan global (relay dua tingkat, tanpa perlu menyalakan proxy sistem perangkat)"** di bagian atas **"Proxy Pool Router"**.
2. Pilih satu pool transit (atau node tertentu di dalam pool) atau isi langsung alamat node depan (mis. `http://127.0.0.1:7890` / `socks5://...`), centang **"Lewati TUN sistem, hubungkan langsung ke node"** bila perlu, lalu klik **"Simpan Jalur Depan"**.
3. Buka **"Pengaturan Akun"** untuk akun terkait, centang **"Lewat relay jalur depan global (proxy rantai dua tingkat: jalur depan → IP landing)"**; Muse Talk akan otomatis membangun terowongan berantai secara lokal untuk menyelesaikan akses dua lapis "jalur depan → IP landing".

<p align="center">
  <img src="docs/screenshots/desktop-v05-proxy-pool.png" alt="Pengaturan proxy pool router & relay dua tingkat jalur depan global (privasi langganan & node sudah disamarkan)" width="84%" />
</p>

#### Cara 3: Mengikat satu akun ke multi-port Clash Verge (Windows / macOS)

1. **Tambahkan skrip ekstensi global**: buka **Clash Verge**, masuk ke halaman **"Langganan"** di kiri, temukan **"Skrip Ekstensi Global"**, klik kanan dan pilih **"Edit File"**, lalu tulis skrip berikut:

   <p align="center">
     <img src="docs/screenshots/clash-verge-script.jpg" alt="Edit klik kanan skrip ekstensi global Clash Verge" width="76%" />
   </p>

   ```js
   function main(config) {
     const count = 5;          // 代理数量可自行更改
     const startPort = 17891;  // 起始端口号可自行更改
     const allNames = (config.proxies || []).map(p => p.name);

     const accGroups = [];
     const accListeners = [];
     for (let i = 1; i <= count; i++) {
       const name = `账号${i}出口`;
       accGroups.push({ name, type: "select", proxies: [...allNames] });
       accListeners.push({
         name: `acc${i}`,
         type: "http",
         port: startPort + i - 1,
         listen: "127.0.0.1",
         proxy: name,
       });
     }

     config["proxy-groups"] = [...accGroups, ...(config["proxy-groups"] || [])];
     config.listeners = [...(config.listeners || []), ...accListeners];
     return config;
   }
   ```

2. **Pilih node untuk setiap grup keluar**: setelah menyimpan & mengaktifkan skrip, halaman **"Proxy"** di kiri Clash Verge akan menampilkan grup strategi seperti `账号1出口`、`账号2出口` dst.; pilih node proxy yang berbeda untuk masing-masing grup.

   <p align="center">
     <img src="docs/screenshots/clash-verge-groups.jpg" alt="Pilih node berbeda untuk setiap grup strategi akun di Clash Verge" width="76%" />
   </p>
3. **Ikat port di Muse Talk dan uji**: buka **"Pengaturan Akun"** untuk akun terkait di Muse Talk, isi alamat proxy lokal yang sesuai di **"Proxy Mandiri (HTTP / SOCKS5)"** (mis. `http://127.0.0.1:17891` s.d. `http://127.0.0.1:17895`), klik **"Uji Kecepatan & Cek IP"** untuk memverifikasi IP keluar; Anda juga dapat mengombinasikannya dengan **"Zona Waktu Kustom"** di bawah.

> **Catatan tambahan per platform**: Android belum mendukung konfigurasi proxy mandiri tingkat bawah per akun karena keterbatasan sistem; di macOS / iOS, Shadowrocket tidak dapat membagi lalu lintas berdasarkan port — gunakan proxy pool "node langganan" bawaan atau klien sejenis Clash yang mendukung banyak inbound `listeners`.

<p align="center">
  <img src="docs/screenshots/proxy-muse1.jpg" alt="Konfigurasi proxy mandiri Muse1" width="240" />
  <img src="docs/screenshots/proxy-muse2.jpg" alt="Konfigurasi proxy mandiri Muse2" width="240" />
  <img src="docs/screenshots/proxy-muse3.jpg" alt="Konfigurasi proxy mandiri Muse3" width="240" />
</p>

### 6. Login dengan Impor Cookie (solusi saat login Google OAuth tidak bisa di dalam aplikasi)

1. **Perbedaan dua cara impor Cookie (Muse · Meta)**:
   - **Hanya mengimpor Cookie `muse.ai`** (mis. menyalin header permintaan `Cookie:` atau hanya mengekspor domain tunggal `muse.ai`): Anda tetap dapat **login normal dan memakai dialog Muse, Space, serta sinkronisasi kuota**; tetapi karena halaman `muse.ai` sendiri tidak mengembalikan alamat email dan tidak memiliki kredensial `.meta.com`, aplikasi **tidak dapat mengenali email secara otomatis** (menu "Akun Meta" di pengaturan Muse juga akan tampil belum login). Akun akan tampil sebagai "Akun yang sudah login"; Anda dapat mengisi nama catatan saat menambah akun, atau mengklik **"Ubah Nama Manual"** di bawah kartu untuk menamainya sendiri.
   - **Mengimpor Cookie `muse.ai` + `meta.com` sekaligus (disarankan)**: selain dapat memakai Muse secara normal, aplikasi juga akan **otomatis mengenali & memperbarui email asli dari Pusat Akun Meta (`accountscenter.meta.com`)**, dan menu "Akun Meta" tetap dalam status login.
2. **Cara mengekspor Cookie multi-domain**: disarankan memakai ekstensi Chrome **Get cookies.txt LOCALLY**, klik **Export All Cookies** (atau klik **Copy** di kanan atas halaman `muse.ai` dan `accountscenter.meta.com` masing-masing, lalu gabungkan) untuk mendapatkan `cookies.txt` format Netscape atau array JSON, lalu tempel langsung; aplikasi otomatis menyaring dan hanya mengimpor Cookie dari domain yang diizinkan layanan saat ini (`.muse.ai`, `.meta.com`, dll.), jadi tidak perlu khawatir tercampur Cookie situs lain.
3. **Tempat melakukan impor**: klik **"+ Tambah"** di kanan atas bilah layanan, tempel di **"Impor Cookie (opsional)"** lalu klik **"Buat & Buka"** untuk langsung masuk dalam status login; atau pada akun yang sudah ada, tempel di **"Pengaturan Akun (ikon edit)"** lalu klik **"Impor Cookie"** untuk menimpa & memperbarui.

### 7. Sinkronisasi Terenkripsi Multi-Perangkat (desktop ↔ iOS / Android)

1. **Kontrol cakupan sinkronisasi**: di bagian atas panel sinkronisasi, buka **"Pilih Akun"** untuk mencentang anggota yang akan disinkronkan, dan centang **"Sertakan konfigurasi proxy akun saat sinkronisasi / ekspor"** bila diperlukan (default mati untuk lintas perangkat).
2. **Transfer langsung LAN via scan kode QR (default)**:
   - Di perangkat pengirim, klik **"Mulai Berbagi"** di **"Sinkronisasi"** (desktop) atau **"Saya → Sinkronisasi Terenkripsi Multi-Perangkat"** (seluler); aplikasi otomatis menyaring kartu jaringan TUN/virtual dan membuat kode QR (tertutup setelah 3 menit atau maks. 3 kali penarikan).
   - Di iOS / Android yang berada di LAN yang sama, klik **"Scan untuk Sinkronisasi Langsung"** untuk menyelesaikan penarikan, dekripsi & penggabungan inkremental; di desktop Anda juga dapat menempel string sinkronisasi `maam-sync://...` secara langsung.
3. **Saluran relay terenkripsi resmi / Cloudflare (default mati, aktifkan bila perlu)**:
   - Saat lintas jaringan atau proxy menghalangi koneksi LAN langsung, centang **"Aktifkan saluran relay terenkripsi resmi / Cloudflare"** di perangkat pengirim (saluran bawaan `https://sync.ldjx7.qzz.io`, atau bangun sendiri `relay-worker/`).
   - Setiap sinkronisasi membuat kunci sekali pakai 256-bit secara acak di perangkat lokal untuk enkripsi ujung-ke-ujung `AES-256-GCM`; kunci hanya terdapat di fragmen `#` pada kode QR / string sinkronisasi dan tidak pernah diunggah ke server, lalu dihapus sepenuhnya setelah 3 menit atau setelah batas penarikan.
4. **Sinkronisasi cloud otomatis multi-backend (WebDAV / GitHub Gist privat / Cloudflare self-hosted / HTTP kustom)**:
   - Beralih ke tab **"Sinkronisasi Cloud Otomatis"** dan pilih backend penyimpanan privat apa pun (`WebDAV`, PAT `GitHub Gist` yang dikosongkan untuk membuat Gist privat otomatis, slot persisten `Cloudflare Worker` self-hosted, atau endpoint HTTP/S3/R2 kustom yang mendukung `GET/PUT`); masukkan kata sandi enkripsi ujung-ke-ujung minimal 4 karakter untuk mengunggah atau menarik.
   - Di **"Sinkronisasi Otomatis Tanpa Gangguan"**, Anda dapat mengaktifkan **penarikan otomatis saat startup**, **dorongan otomatis segera setelah login akun / impor Cookie**, **penarikan & pemulihan otomatis saat kembali ke foreground / beralih ke akun yang kedaluwarsa**, dan **dorongan terjadwal di latar** (penggabungan berdasarkan stempel waktu login per akun agar data lama tidak menimpa yang baru); mendukung pembuatan kode QR konfigurasi `maam-cloud-cfg://` agar perangkat lain dapat mengikat dengan sekali scan.
5. **File cadangan terenkripsi `.maam`**:
   - Beralih ke tab **"File Cadangan Terenkripsi"**, atur kata sandi untuk mengekspor/mengimpor paket terenkripsi `.maam`; penyimpanan memakai penggabungan yang hanya menambah (tidak pernah menghapus), sehingga data yang sudah ada di perangkat penerima tetap terjaga.

---

## Pratinjau Antarmuka

### Pratinjau desktop asli (v0.5, informasi sensitif sudah disamarkan)

<p align="center">
  <img src="docs/screenshots/desktop-v05-overview.png" alt="Antarmuka utama desktop v0.5: tata letak tiga kolom gaya WeChat, daftar semua platform & baris kuota ringkas" width="90%" />
</p>

<p align="center">
  <img src="docs/screenshots/desktop-v05-settings-general.png" alt="Pengaturan desktop: bahasa, font & skala antarmuka, tray, persetujuan otomatis & koneksi langsung protokol" width="49%" />
  <img src="docs/screenshots/desktop-v05-settings-notify.png" alt="Pengaturan desktop: pengingat pesan & bunyi pengingat, interval keep-alive & pintasan" width="49%" />
</p>

<p align="center">
  <img src="docs/screenshots/desktop-v05-proxy-pool.png" alt="Proxy pool router: parsing node langganan & relay dua tingkat jalur depan global" width="49%" />
  <img src="docs/screenshots/desktop-v05-cue-roles.png" alt="Bilah multi-peran Cue: sinkronisasi Agent resmi & sesi mandiri peran kustom" width="49%" />
</p>

### Grup Chat & Login Impor (desktop)

<p align="center">
  <img src="docs/screenshots/desktop-group-chat.png" alt="Kolaborasi grup chat multi-akun (estafet A2A & Agent eksternal)" width="49%" />
  <img src="docs/screenshots/desktop-cookie-import.png" alt="Tambah akun dengan impor Cookie langsung" width="49%" />
</p>

### macOS

<p align="center">
  <img src="docs/screenshots/macos-muse.png" alt="Pengelolaan multi-akun Muse & sinkronisasi kuota di macOS" width="49%" />
  <img src="docs/screenshots/macos-hark.png" alt="Akun Hark & kuota batas ganda di macOS" width="49%" />
</p>

### Windows

<p align="center">
  <img src="docs/screenshots/windows-muse.png" alt="Pengelolaan multi-akun Muse & sinkronisasi kuota di Windows" width="49%" />
  <img src="docs/screenshots/windows-hark.png" alt="Akun Hark & kuota batas ganda di Windows" width="49%" />
</p>

### Android

<p align="center">
  <img src="docs/screenshots/android-muse-accounts.png" alt="Multi-akun & kuota Muse di Android" width="210" />
  <img src="docs/screenshots/android-hark-accounts.png" alt="Akun Hark & kuota batas ganda di Android" width="210" />
  <img src="docs/screenshots/android-muse-chat.png" alt="Antarmuka isolasi sesi mandiri di Android" width="210" />
  <img src="docs/screenshots/android-update-modal.png" alt="Pemeriksaan pembaruan dalam aplikasi di Android" width="210" />
</p>

---

## Unduh & Instalasi

Buka [GitHub Releases](https://github.com/sam666-byte/multi-agent-account-manager-refork-id-vpn/releases) untuk mengunduh paket instalasi sesuai platform:

| Platform | File Unduhan | Arsitektur / Persyaratan Sistem |
| --- | --- | --- |
| macOS | `account-manager-macos-universal.dmg` | Apple Silicon & Intel (macOS 14.0+) |
| Windows | `account-manager-windows-x64-setup.exe` | x64 (Windows 10 / 11) |
| Android | `account-manager-android-universal-release.apk` | ABI universal (Android 7.0+) |
| iOS | `account-manager-ios-unsigned.ipa` | Paket arm64 tanpa tanda tangan (iOS 17.0+, perlu self-sign) |

> `account-manager-macos-universal.app.tar.gz` hanya dipakai untuk pembaruan otomatis di dalam aplikasi macOS; untuk instalasi pertama, unduh file `.dmg`.

### Catatan Instalasi macOS

1. **Seret ke folder Aplikasi**: setelah membuka `account-manager-macos-universal.dmg`, pastikan menyeret `Muse Talk.app` ke folder `/Applications` (Aplikasi) sebelum menjalankannya. Jangan menjalankannya langsung dari image DMG yang ter-mount; jika tidak, aplikasi tidak dapat menimpa dirinya sendiri dan pembaruan otomatis di dalam aplikasi akan beralih ke membuka folder hasil ekstrak dan meminta penggantian manual.
2. **Pesan "“Muse Talk” rusak, tidak dapat dibuka" atau "Tidak dapat memverifikasi developer"**:
   - Karena aplikasi tidak ditandatangani dengan sertifikat developer berbayar Apple dan tidak melalui Notarization, Gatekeeper macOS menambahkan atribut karantina `com.apple.quarantine` pada aplikasi yang diunduh lewat browser, sehingga memicu pesan pemblokiran "rusak".
   - **Solusi 1 (disarankan, hapus atribut karantina lewat Terminal)**:

     ```bash
     xattr -rd com.apple.quarantine /Applications/Muse\ Talk.app
     ```

     Jika muncul pesan izin tidak cukup, gunakan:

     ```bash
     sudo xattr -rd com.apple.quarantine /Applications/Muse\ Talk.app
     ```

   - **Solusi 2 (izinkan lewat Pengaturan Sistem)**: klik "Batal" sekali, lalu buka "Pengaturan Sistem → Privasi & Keamanan", temukan pesan pemblokiran di bagian bawah halaman dan klik "Tetap Buka".
   - Jika membuka `.dmg` langsung juga memunculkan pesan abnormal, jalankan sekali di Terminal untuk file `.dmg` tersebut: `xattr -d com.apple.quarantine ~/Downloads/account-manager-macos-universal.dmg`.
3. **Data tetap terjaga**: konfigurasi akun tersimpan di `~/Library/Application Support/com.ldjx.accountmanager/`, sedangkan status login web tersimpan di `WKWebsiteDataStore` sistem. Instalasi timpa berikutnya maupun pembaruan dalam aplikasi tidak akan menghilangkan akun yang sudah login.

### Catatan Instalasi Windows

1. **Pemblokiran keamanan SmartScreen ("Windows melindungi PC Anda")**:
   - Karena paket instalasi tidak ditandatangani dengan sertifikat penandatanganan kode EV/OV berbayar, saat pertama kali menjalankan `account-manager-windows-x64-setup.exe`, Microsoft Defender SmartScreen dapat menampilkan jendela pemblokiran.
   - Klik **"Info selengkapnya"** di jendela tersebut, lalu klik **"Tetap jalankan"** untuk melanjutkan instalasi secara normal.
2. **Kesalahan deteksi antivirus & verifikasi**:
   - Jika antivirus salah mendeteksi dan memblokir, periksa hash resmi `platforms.windows.sha256` di `latest.json` pada halaman Release, lalu bandingkan dengan paket lokal; jika cocok, izinkan:

     ```powershell
     Get-FileHash .\account-manager-windows-x64-setup.exe -Algorithm SHA256
     ```

3. **Dependensi runtime WebView2**:
   - Membutuhkan Microsoft Edge WebView2 Runtime bawaan sistem. Windows 11 sudah menyertakannya secara default; pada sebagian Windows 10 versi ringkas atau lama, jika pertama kali dibuka tampil kosong atau gagal dijalankan, kunjungi [halaman unduhan resmi Microsoft Edge WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) dan instal "Penginstal mandiri Evergreen (x64)".
4. **Izin instalasi & data tetap terjaga**:
   - Menginstal ke direktori yang dilindungi sistem memerlukan otorisasi UAC. Konfigurasi akun dan direktori data WebView2 mandiri tiap akun tersimpan di `%APPDATA%\com.ldjx.accountmanager\`; instalasi timpa maupun pembaruan dalam aplikasi tidak akan menghapus status login yang ada.

### Catatan Instalasi Android

1. **Izinkan instalasi aplikasi dari sumber tak dikenal**: saat pertama kali menginstal `.apk` maupun saat memakai pembaruan dalam aplikasi, sistem akan meminta izin "Izinkan instalasi aplikasi dari sumber tak dikenal"; setelah diizinkan, kembali untuk memanggil penginstal sistem dan melakukan pembaruan timpa.
2. **Persyaratan kernel WebView**: isolasi multi-akun bergantung pada kemampuan `MULTI_PROFILE` dari Android System WebView; jika muncul pesan tidak didukung, perbarui Android System WebView (atau Chrome) lewat toko aplikasi atau pembaruan sistem.
3. **Keterangan konsistensi tanda tangan**: semua APK Release ditandatangani dengan kunci rilis tetap yang sama, sehingga dapat langsung ditimpa untuk upgrade dengan status login multi-akun yang tetap utuh.

### Catatan Instalasi iOS

1. **Instalasi self-sign**: `account-manager-ios-unsigned.ipa` adalah build tanpa tanda tangan; gunakan **Sideloadly / SideStore / AltStore** dengan Apple ID pribadi untuk self-sign dan menginstal ke iPhone (membutuhkan iOS 17.0+).
2. **Percayai sertifikat saat pertama dibuka**: jika setelah instalasi, pertama kali dibuka muncul pesan "Developer tidak tepercaya", buka **"Pengaturan → Umum → VPN & Manajemen Perangkat"** dan percayai sertifikat developer terkait (di iOS 16+, jika diminta mengaktifkan Mode Developer, buka **"Pengaturan → Privasi & Keamanan → Mode Developer"**, aktifkan, lalu mulai ulang).
3. **Perpanjangan 7 hari & data tetap terjaga**: tanda tangan Apple ID pribadi gratis berlaku 7 hari; sebelum kedaluwarsa, tanda tangani ulang / perpanjang di tempat dengan alat dan akun yang sama untuk mempertahankan akun lokal & status login (dapat juga diperpanjang nirkabel via SideStore).
4. **Keterangan izin**: saat memakai fitur sinkronisasi transfer langsung via scan kode QR, berikan izin "Kamera" dan "Jaringan Lokal" sesuai pop-up sistem.

---

## Pembaruan Dalam Aplikasi & Rilis

- **Pemeriksaan pembaruan di klien**: di desktop, klik tombol "Pembaruan" di bagian bawah kolom kiri; di seluler, buka **"Saya → Periksa Pembaruan"** untuk memeriksa versi terbaru — unduh, verifikasi & instal sekali klik (iOS akan diarahkan ke halaman rilis untuk mengunduh IPA terbaru); aplikasi juga memeriksa secara senyap sekali saat startup dan menampilkan pengingat titik merah.
- **Penerbitan versi baru oleh maintainer**:
  1. Perbarui nomor versi aplikasi secara serentak di `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, dan `src-tauri/tauri.conf.json`.
  2. Commit dan push tag `v*` (GitHub Actions akan otomatis mengompilasi paket instalasi keempat platform (macOS / Windows / Android / iOS), menghasilkan `latest.json`, dan membuat Release):

     ```bash
     git tag v0.5.0
     git push origin v0.5.0
     ```

---

## Pengembangan Lokal

Persyaratan lingkungan: Node.js 22+, Rust 1.85+; build Android memerlukan Android SDK & NDK 26+; build iOS memerlukan Xcode di macOS.

```bash
npm ci
npm run tauri -- dev
npm run tauri -- build
bash scripts/build-ios-ipa.sh
cd relay-worker && npx wrangler deploy
```

---

## Referensi & Ucapan Terima Kasih

- [qybaihe/botark](https://github.com/qybaihe/botark): mengacu pada ide workbench koneksi langsung protokol native-nya, untuk menyempurnakan Muse (Noise + Protobuf), kirim-terima sesi native Hark, serta kemampuan pengembalian protokol rich media.
- [Resinat/Resin](https://github.com/Resinat/Resin): mengacu pada desain perutean sticky (Sticky Session) gateway proxy pool dan pemisahan sesi `{account}`-nya, untuk membangun proxy pool router bawaan Muse Talk beserta mekanisme pengalihan otomatis saat gagal.
- Proyek ini telah bergabung dan berterima kasih kepada komunitas open-source [LINUX DO](https://linux.do/), dirilis di bawah lisensi [Apache-2.0](LICENSE).
