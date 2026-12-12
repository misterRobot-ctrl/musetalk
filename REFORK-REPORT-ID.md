# Laporan Refork — Bahasa Indonesia + VPN/Proxy

Repo upstream: `ldjx7/multi-agent-account-manager` v0.5.1 (Tauri 2 + TypeScript, lisensi Apache-2.0).
Fork ini mempertahankan LICENSE dan atribusi upstream. Branch kerja: `refork-id-vpn`. Tidak ada push ke GitHub dari pengerjaan ini.

## Ringkasan hasil

| Item | Status |
|---|---|
| Locale Bahasa Indonesia (`id`) | Selesai — 1.047/1.047 key diterjemahkan |
| Wiring i18n (frontend + tray native) | Selesai |
| Label UI "VPN / Proxy" (id + en) | Selesai |
| Import WireGuard `.conf` sebagai node pool | Selesai (parser + unit test; belum terverifikasi runtime sing-box karena toolchain Rust tidak tersedia di mesin pengerjaan) |
| TUN / VPN system-wide | **Tidak diimplementasikan** — lihat bagian VPN di bawah |
| Build frontend (`npm run build`) | **Lolos** (tsc + vite build) |
| `cargo check` | Tidak bisa dijalankan (cargo tidak tersedia di mesin pengerjaan) |

## A. Bahasa Indonesia (i18n)

Arsitektur i18n upstream: key = teks Mandarin (Simplified Chinese), value = terjemahan. `t()`/`tHtml()`/`tBackend()` hanya menerjemahkan jika bahasa aktif punya entri; selain itu fallback ke Mandarin.

### File baru
- `src/locales/id.ts` — `export const indonesian`, 1.047 key, urutan sama persis dengan `en.ts`. Diterjemahkan dari value English, placeholder `{0}`/`{1}`/dst dipertahankan (terverifikasi otomatis: 0 mismatch, 0 key hilang, 0 value kosong). Istilah UI konsisten: akun, kuota, grup chat, pool proxy, sinkronisasi, masuk/keluar, pengaturan. Nama brand `叠号` dipertahankan (sama seperti versi English). 46 value identik dengan English adalah kata serapan/nama diri (New York, Edit, Model, Status, dll.).

### File diubah
- `src/i18n.ts`
  - `AppLanguage = "zh-CN" | "en" | "id"`.
  - `loadLanguage()`: menerima `id` tersimpan; deteksi otomatis `/^id/` dari `navigator.language`.
  - Judul jendela untuk `id`: `叠号 · Pengelola Akun AI`.
  - `t()`/`tHtml()` memakai kamus sesuai bahasa aktif (helper `localized()`).
  - `BACKEND_EXACT_ID`: mirror lengkap dari `BACKEND_EXACT_EN` untuk string backend (status kuota, pesan sinkron, error GitHub/Cloudflare/HTTP, dll.).
  - `BACKEND_PATTERN_RULES_ID`: mirror pattern rules dengan output Bahasa Indonesia (mis. `Terpakai 80%`, `Reset dalam ~3 hari`, `Tersinkron: +2 ditambah…`).
  - `tBackend()` bercabang per bahasa (en/id), fallback Mandarin untuk zh-CN.
- `src/main.ts`
  - Opsi `<option value="id">Bahasa Indonesia</option>` di dropdown bahasa (Settings).
  - Guard handler bahasa menerima `"id"`.
  - Mention `@semua` untuk bahasa Indonesia (sebelumnya hanya `all`/`全体成员`).
  - Placeholder/hint proxy diperbarui menyebut WireGuard (key Mandarin baru + entri en/id baru, konsisten tiga bahasa).
  - `maxlength` input langganan 2048 → 8192 agar isi `.conf` WireGuard muat.
- `src/locales/en.ts`
  - Label `代理池` → **"VPN / Proxy"**, `代理池路由` → **"VPN / Proxy routing"**.
  - Dua string hint/placeholder proxy diperbarui (key baru menyebut WireGuard).
- `src-tauri/src/lib.rs` — `set_app_language` menerima `"id"`; teks tray desktop Bahasa Indonesia ("Tampilkan / Sembunyikan Jendela", "Keluar dari 叠号", tooltip "叠号 · Pengelola Akun AI"). Dialog native mobile (plugin account-session) hanya punya string en/zh; untuk `id` fallback ke English di sisi native — dicatat sebagai gap di bawah.

### Catatan
- Tidak ada string UI baru yang hardcoded Mandarin tanpa key: string baru yang ditambahkan (hint WireGuard) punya key + terjemahan en/id.
- String backend Rust yang belum masuk `BACKEND_EXACT_ID` akan tampil Mandarin apa adanya (perilaku yang sama dengan English upstream untuk string yang belum dipetakan).

## B. VPN / Proxy — audit & implementasi

### Yang sudah ada di upstream (audit)
- **Per-account proxy**: HTTP/SOCKS5 (dengan auth) per akun, via `proxy_bridge.rs` (local bridge untuk proxy ber-auth).
- **Proxy pool (router mode)**: banyak pool, banyak akun berbagi pool, health check + failover otomatis, pin node per akun, template Resin sticky session, port range.
- **Subscription nodes via sing-box sidecar** (`singbox_sidecar.rs`, sing-box 1.11.4): Clash YAML, Base64 URI list, sing-box JSON. Protokol: **VMess, VLESS, Shadowsocks, Trojan, Hysteria2, TUIC**, plus SOCKS/HTTP.
- **Arsitektur sing-box**: inbound `mixed` di `127.0.0.1:<port acak>` per node → outbound node. Route rule per inbound. **Tidak ada inbound TUN** — trafik sistem tidak diarahkan ke sing-box.
- **Global relay (前置线路)**: chain 2-hop relay → landing IP di dalam sing-box, tanpa perlu Clash/Shadowrocket jalan.
- **Bypass TUN**: opsi per-pool untuk bind ke interface fisik agar tidak double-proxy dengan client TUN sistem (Clash/Shadowrocket/Wintun) — deteksi interface virtual utun/tun/wintun/wireguard/vpn sudah ada.
- **Android**: per README upstream, Android tidak bisa per-account proxy karena batasan sistem (WebView MULTI_PROFILE tidak punya API proxy per-profile). Desktop yang mendukung penuh.

### Yang ditambahkan di fork ini
1. **Label UI "VPN / Proxy"** (en + id) menggantikan label "Proxies"/"Proxy" di navigasi, agar fungsi proxy/VPN terlihat jelas bagi pengguna Indonesia/English. Ini label saja — tidak mengubah perilaku.
2. **Import WireGuard `.conf`** sebagai node pool (`parse_wireguard_conf` di `singbox_sidecar.rs`):
   - Parse format INI `[Interface]` (PrivateKey, Address, MTU) + `[Peer]` (PublicKey, PresharedKey, Endpoint, Reserved).
   - Menghasilkan outbound sing-box `{"type":"wireguard", server, server_port, private_key, peer_public_key, pre_shared_key?, local_address, mtu?, reserved?}` — sing-box 1.11.4 masih menerima outbound `wireguard`, jadi node langsung masuk pipeline pool yang ada (mixed inbound → wireguard outbound) tanpa refactor.
   - Tempel isi `.conf` di kolom langganan yang sama (alur `fetch_subscription_nodes` → `parse_subscription_content`), atau host `.conf` di URL https dan pakai sebagai subscription URL.
   - Toleran terhadap paste yang newline-nya hilang (input single-line): jika teks tidak mengandung newline sama sekali, parser menyisipkan ulang pemisah sebelum header/key yang dikenal. File asli (dengan newline) diparse apa adanya.
   - Endpoint IPv6 `[host]:port` didukung.
3. **Clash `type: wireguard`** juga diparse (`convert_clash_proxy_to_node`): `private-key`, `public-key`, `ip`/`ipv6`, `pre-shared-key`, `mtu`, `reserved`.
4. **sing-box JSON** dengan outbound `wireguard` kini diterima di jalur parse JSON.
5. **Unit test** `parse_wireguard_conf_builds_singbox_outbound` (parse normal + parse flattened). Belum bisa dijalankan di mesin pengerjaan karena cargo tidak tersedia — jalankan `cargo test` di mesin build untuk verifikasi.

### Gap jujur (tidak diimplementasikan)
- **TUN / VPN system-wide TIDAK ada dan tidak ditambahkan.** Membuat VPN system-wide butuh: inbound TUN sing-box + perubahan route table + hak admin/root (desktop), `VpnService` (Android), NetworkExtension (iOS). Itu plugin native besar di luar scope refork aman ini. Yang tersedia sebagai gantinya (sudah ada di upstream): per-account proxy + proxy pool + global relay 2-hop + bypass-TUN agar koeksis dengan client VPN sistem yang sudah terpasang (Clash/Shadowrocket/WireGuard app). Jadi "VPN" di fork ini = trafik akun AI di dalam aplikasi lewat node proxy/WireGuard, **bukan** seluruh trafik perangkat.
- **OpenVPN tidak ditambahkan.** sing-box tidak mendukung OpenVPN sama sekali; menambahkannya butuh engine terpisah (openvpn binary/plugin) — di luar scope.
- **WireGuard belum terverifikasi runtime.** Parser + config generation mengikuti skema outbound sing-box 1.11, dan ada unit test, tapi `cargo test` + `sing-box check` pada config hasil generate belum dijalankan (toolchain tidak tersedia di sini). Verifikasi yang disarankan sebelum rilis: `cargo test parse_wireguard` lalu impor satu `.conf` asli dan jalankan "测速" (test node) di UI.
- **Mobile native dialogs** untuk `id` fallback ke English (plugin `account-session` hanya punya en/zh). UI webview sudah full Indonesia.
- **Android per-account proxy** tetap terbatas oleh sistem (batasan upstream, bukan fork ini).

## C. Verifikasi

- `npm install` → OK.
- `npm run build` (`tsc && vite build`) → **lolos**, output `dist/` ter-generate (chunk JS ~605 kB, warning ukuran chunk adalah bawaan upstream).
- Validasi locale otomatis: 1.047 key en = 1.047 key id, 0 placeholder mismatch, 0 value kosong, value CJK tersisa hanya nama brand `叠号` (sama seperti English).
- `cargo check` / `cargo test`: **tidak dijalankan** — cargo/rustc tidak tersedia di mesin pengerjaan. Perubahan Rust dibuat minimal dan mengikuti pola kode yang ada, tapi tetap perlu `cargo check` di mesin build.
- Test manual ganti bahasa ke `id` di aplikasi berjalan: tidak dilakukan di mesin ini (tidak ada display/Tauri runtime). Yang terverifikasi: build lolos + kamus lengkap, sehingga tidak ada key UI utama yang bocor Mandarin saat bahasa `id` aktif (kecuali string backend yang belum dipetakan, perilaku sama dengan English).

## D. Cara build

```bash
npm install
npm run build          # frontend saja (tsc + vite)
npm run tauri build    # aplikasi desktop (butuh Rust 1.85+, lihat README upstream)
# Android/iOS: ikuti README upstream (Android SDK + NDK 26+ / Xcode di macOS)
```

## E. Langkah push ke GitHub (dilakukan pemilik repo)

1. Fork `ldjx7/multi-agent-account-manager` ke akun GitHub sendiri, atau buat repo baru.
2. Di clone ini: `git remote add fork <url-repo-kamu>` lalu `git push fork refork-id-vpn`.
3. Pertahankan file `LICENSE` (Apache-2.0) dan atribusi upstream di README.
4. Opsional: buka PR ke upstream untuk locale `id` + WireGuard import.

## File yang disentuh (ringkas)

- Baru: `src/locales/id.ts`, `REFORK-REPORT-ID.md`, `BRIEF-REFORK-ID-VPN.md`
- Diubah: `src/i18n.ts`, `src/main.ts`, `src/locales/en.ts`, `src-tauri/src/lib.rs`, `src-tauri/src/singbox_sidecar.rs`
