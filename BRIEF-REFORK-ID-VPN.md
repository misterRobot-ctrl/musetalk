# BRIEF HANDOFF — Refork multi-agent-account-manager (Bahasa Indonesia + VPN/Proxy)

> Brief ini self-contained: diberikan ke Muse/agent lain yang memegang repo pemilik untuk di-merge. Tidak butuh konteks chat asal.
> Detail lengkap ada di `REFORK-REPORT-ID.md` di root repo (ikut di dalam zip).

## 1. Upstream & lisensi

- Upstream: `ldjx7/multi-agent-account-manager` **v0.5.1** — aplikasi Tauri 2 + TypeScript pengelola banyak akun AI (ChatGPT/Claude/Gemini/dll.) dengan isolasi sesi per akun, grup chat multi-AI, sinkronisasi terenkripsi, dan proxy pool.
- Lisensi: **Apache-2.0**. Refork legal. **Wajib**: pertahankan file `LICENSE`, jangan hapus atribusi upstream di README, dan cantumkan perubahan fork (file ini + `REFORK-REPORT-ID.md` memenuhi itu).
- Branch hasil refork: `refork-id-vpn` (di dalam zip ini source-nya sudah versi refork; `.git` tidak ikut di zip).

## 2. Apa yang diubah (file per file)

### File baru
| File | Isi |
|---|---|
| `src/locales/id.ts` | Locale Bahasa Indonesia: 1.047 key, urutan sama dengan `en.ts`, placeholder `{0}`/`{1}` utuh |
| `REFORK-REPORT-ID.md` | Laporan lengkap (Bahasa Indonesia) |
| `BRIEF-REFORK-ID-VPN.md` | File ini |

### File diubah
| File | Perubahan |
|---|---|
| `src/i18n.ts` | `AppLanguage` tambah `"id"`; deteksi `navigator.language` `/^id/`; judul jendela id; `t()`/`tHtml()` per bahasa; `BACKEND_EXACT_ID` + `BACKEND_PATTERN_RULES_ID` (mirror English); `tBackend()` bercabang en/id |
| `src/main.ts` | Opsi "Bahasa Indonesia" di dropdown bahasa; guard bahasa terima `id`; mention `@semua`; hint/placeholder proxy sebut WireGuard; `maxlength` input langganan 2048→8192 |
| `src/locales/en.ts` | Label `代理池` → "VPN / Proxy", `代理池路由` → "VPN / Proxy routing"; 2 string proxy diperbarui (key baru) |
| `src-tauri/src/lib.rs` | `set_app_language` terima `"id"`; teks tray desktop Bahasa Indonesia; dialog native mobile fallback English untuk `id` |
| `src-tauri/src/singbox_sidecar.rs` | Parser WireGuard `.conf` (`parse_wireguard_conf`), Clash `type: wireguard`, sing-box JSON `wireguard`, unit test `parse_wireguard_conf_builds_singbox_outbound` |

Tidak ada file lain yang disentuh. Tidak ada dependensi baru.

## 3. Cara build

```bash
npm install
npm run build        # frontend: tsc + vite build → dist/   [TERVERIFIKASI LOLOS]
npm run tauri build  # desktop app — butuh Rust 1.85+ (lihat README upstream)
cargo test --manifest-path src-tauri/Cargo.toml parse_wireguard   # verifikasi parser WireGuard
```

- Android: butuh Android SDK + NDK 26+ (README upstream). iOS: macOS + Xcode.
- sing-box sidecar di-fetch oleh `scripts/fetch-sing-box.mjs` (versi 1.11.4) saat build Tauri.
- **Status verifikasi saat handoff**: `npm run build` lolos. `cargo check`/`cargo test` **belum dijalankan** (mesin pengerjaan tidak punya toolchain Rust). Agent penerima: jalankan keduanya dulu sebelum merge/rilis.

## 4. Status VPN — apa yang ditambah, apa gap-nya (jujur)

### Sudah ada dari upstream (jangan dibangun ulang)
- Proxy per-akun HTTP/SOCKS5 (auth via local bridge), proxy pool multi-akun dengan health check + failover + pin node + Resin sticky template.
- Node langganan via sing-box sidecar: Clash YAML / Base64 URI / sing-box JSON; protokol VMess, VLESS, Shadowsocks, Trojan, Hysteria2, TUIC, SOCKS, HTTP.
- Global relay 2-hop (relay → landing IP) di dalam sing-box.
- Bypass-TUN per pool (bind interface fisik, anti double-proxy dengan Clash/Shadowrocket).
- Arsitektur: inbound `mixed` di `127.0.0.1:<port acak>` per node. **Tidak ada inbound TUN.**

### Ditambah fork ini
1. Label UI **"VPN / Proxy"** (en + id).
2. **Import WireGuard `.conf`** → node pool sing-box outbound `wireguard` (PrivateKey, Address, MTU, PublicKey, PresharedKey, Endpoint incl. IPv6, Reserved). Cara pakai: tempel isi `.conf` di kolom langganan pool, atau host `.conf` di URL https sebagai subscription URL. Clash `type: wireguard` dan sing-box JSON `wireguard` juga diterima.

### Gap (belum/tidak dikerjakan — jangan klaim sudah ada)
- **TUN / VPN system-wide: TIDAK ada.** Butuh inbound TUN + route table + admin/root (desktop), `VpnService` (Android), NetworkExtension (iOS) — plugin native besar, di luar scope refork ini. "VPN" di sini = trafik akun AI di dalam aplikasi lewat node proxy/WireGuard, bukan seluruh perangkat.
- **OpenVPN: tidak didukung** (sing-box tidak punya OpenVPN; butuh engine terpisah).
- **WireGuard belum terverifikasi runtime** — parser + unit test ada, tapi `cargo test` + `sing-box check` + test node asli belum dijalankan. Lakukan sebelum mengklaim fitur ini jalan.
- **Dialog native mobile** untuk `id` fallback English (plugin `account-session` hanya en/zh). UI webview full Indonesia.
- **Android per-account proxy** terbatas sistem (batasan upstream).

## 5. Cara merge ke repo pemilik

Zip ini adalah snapshot source refork (tanpa `.git`, `node_modules`, `target`, `dist`). Pilihan merge:

**Opsi A — jadikan repo baru dari zip:**
```bash
unzip multi-agent-account-manager-refork-id-vpn.zip -d repo-baru && cd repo-baru
git init && git add -A && git commit -m "Refork: Bahasa Indonesia + VPN/Proxy (WireGuard import)"
git remote add origin <url-repo-pemilik> && git push -u origin main
```

**Opsi B — cherry-pick file ke repo yang sudah ada** (repo pemilik sudah clone upstream):
```bash
# salin file baru + file yang diubah dari zip ke repo, lalu:
git add src/locales/id.ts src/i18n.ts src/main.ts src/locales/en.ts \
        src-tauri/src/lib.rs src-tauri/src/singbox_sidecar.rs \
        REFORK-REPORT-ID.md BRIEF-REFORK-ID-VPN.md
git commit -m "Add Indonesian locale + WireGuard import + VPN/Proxy labels"
```
Jika repo pemilik sudah divergen dari v0.5.1, merge manual per file — perubahan terisolasi di 5 file di atas + 1 file baru, konflik seharusnya kecil (paling rawan: `src/main.ts` dan `src/locales/en.ts` jika upstream menambah string baru; untuk string baru, tambahkan entri padanannya di `id.ts`).

**Setelah merge, wajib:**
1. `npm install && npm run build` — harus lolos.
2. `cargo check` + `cargo test parse_wireguard` di `src-tauri` — harus lolos.
3. Jalankan app, ganti bahasa ke Bahasa Indonesia, cek UI utama tidak ada Mandarin bocor.
4. Impor satu `.conf` WireGuard asli ke pool, jalankan test node (测速), pastikan exit IP berubah.
5. Pertahankan `LICENSE` + atribusi upstream. Opsional: PR locale `id` ke upstream.

## 6. English summary

Fork of `ldjx7/multi-agent-account-manager` v0.5.1 (Apache-2.0, Tauri 2 + TypeScript). Adds: full Indonesian locale (`src/locales/id.ts`, 1,047 keys, wired through `t`/`tHtml`/`tBackend` + native tray), "VPN / Proxy" UI labels (en/id), and WireGuard `.conf` import as a sing-box pool node (plus Clash `type: wireguard` and sing-box JSON `wireguard`), with a unit test. Frontend build verified (`npm run build` passes); Rust not compiled on the authoring machine — run `cargo check`/`cargo test` before release. No system-wide TUN VPN and no OpenVPN (out of scope; per-account proxy + pools + 2-hop relay already cover in-app traffic). Keep `LICENSE` and upstream attribution.
