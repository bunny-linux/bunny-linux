# Proposals: four settings from the G16 (December 2026)

Status: **for the maintainer to decide.** Nothing here is built yet. Each one
says the problem (from the roadmap), what the setting would look like in
`bunny.toml`, what bunny would do, the choices to make, and a recommendation.
They're written so each can become one small PR once decided.

They have three things in common, so here they are once:

- **System-wide, not per user.** bunny runs as root and manages the system
  (`/etc`, packages, services). Anything here sets the *default* a new user
  starts with; your own settings in `~/.config` still win.
- **Shown in the plan, undone with the switch.** Like everything else: a
  line in `bunny plan`, files backed up, everything in `/` so a rollback
  takes it away.
- **Off unless asked**, except where the recommendation says it should come
  with something you already turned on (`[desktop]`, `[hardware]`).

---

## 1. A DNS cache on desktop installs

**The problem.** Without a cache, every name lookup goes out to the network.
On the G16 a Steam download made so many that the Pi-hole's limit (1,000
lookups a minute by default) cut the laptop off. A local cache answers repeat
lookups itself: faster, and much gentler on a Pi-hole.

**In bunny.toml:**

```toml
[network]
dns_cache = true
```

**What bunny does.** It depends on what runs the network:

| Network | What bunny sets up |
|---|---|
| NetworkManager | `net-dns/dnsmasq` installed, and `[main] dns=dnsmasq` in `/etc/NetworkManager/conf.d/bunny-dns.conf`. NetworkManager then runs its own small dnsmasq on 127.0.0.1 and points the system at it. Nothing else to start. |
| dhcpcd / iwd (the minimal install) | `net-dns/dnsmasq` as a service listening only on 127.0.0.1, `/etc/resolv.conf` pointing at it, and dhcpcd's name servers passed to dnsmasq instead of written to resolv.conf (through openresolv, which dhcpcd already uses). |

**Choices:**
- **dnsmasq vs unbound.** dnsmasq is small, and NetworkManager supports it
  directly. unbound validates DNSSEC, but it's bigger and NetworkManager only
  supports it through an extra tool. → **dnsmasq.**
- **On by default with `[desktop]`?** A desktop does many lookups (browsers,
  Steam, updates), so it would help everyone. But it changes how names are
  looked up, which is the first thing to suspect when "the internet is
  broken". → **Off by default for now.** The Guide's network page suggests it,
  and we turn it on with `[desktop]` after it has run on the G16 for a while.
- **Tailscale.** MagicDNS (100.100.100.100) has to keep working. With
  NetworkManager, Tailscale's DNS settings reach dnsmasq through
  NetworkManager. On the dhcpcd path it needs a check. → **Test on the G16
  before shipping.**

**Effort:** small for NetworkManager (one file and one package). The dhcpcd
path is medium, because of resolv.conf handling.

---

## 2. Dark by default: `[desktop] dark = true`

**The problem.** Firefox, Signal and Flatpak apps follow the desktop portal's
`color-scheme`, which nothing sets on a new system. nwg-look only sets GTK's
theme, so half the apps were light.

**In bunny.toml:**

```toml
[desktop]
wayland = true
dark = true
```

**What bunny does.** It sets the system-wide defaults that apps and the
portal read:

- **dconf system database** (what `gsettings` reads when you haven't set
  your own): `/etc/dconf/profile/user` (`user-db:user` then
  `system-db:local`) and `/etc/dconf/db/local.d/00-bunny` with
  `org/gnome/desktop/interface` → `color-scheme='prefer-dark'`,
  `gtk-theme='Adwaita-dark'`, then `dconf update`. The portal's Settings
  (from `xdg-desktop-portal-gtk`) reads this and tells Firefox, Signal,
  Flatpak apps and libadwaita apps "dark".
- **GTK 3 and 4 without the portal:** `/etc/gtk-3.0/settings.ini` and
  `/etc/gtk-4.0/settings.ini` with `gtk-application-prefer-dark-theme=1`.
- **Packages:** `gnome-base/dconf`, `sys-apps/xdg-desktop-portal-gtk` (and
  `xdg-desktop-portal`), marked "(from [desktop])" in the plan, like elogind.
- **Qt apps:** Qt 6 follows the portal's color-scheme by itself on Wayland
  (with the portal running). Nothing extra unless testing shows otherwise.

**Choices:**
- **Icons:** `icon-theme` too (Adwaita is fine dark; Papirus-Dark is
  popular)? → **Leave icons alone** until Bunny Linux has its own look
  (phase 9).
- **Light/dark switch later:** the Bunny Desktop island could flip
  `color-scheme` per user (`gsettings set`) for a quick toggle. That's
  separate: this setting is only the default.
- **Hyprland's portal** (`xdg-desktop-portal-hyprland`) doesn't answer
  Settings, so `xdg-desktop-portal-gtk` has to be installed next to it. The
  portal config picks it for Settings (`/usr/share/xdg-desktop-portal/
  hyprland-portals.conf` already does). → **Check on the G16.**

**Recommendation:** build it as above, `dark = false` by default. The Bunny
Desktop later sets it to true in its own defaults.

**Effort:** small (four files, three packages, one command).

---

## 3. Video decoding with the graphics card

**The problem.** `video_cards = ["intel"]` doesn't bring hardware video
decoding. The G16 needed `media-libs/libva-intel-media-driver` and `vaapi` on
ffmpeg and dev-qt/qtmultimedia before the island's video wallpaper played
(FFmpeg had tried Vulkan decoding, which Intel's driver doesn't offer).
Playing a video then used the CPU instead of the GPU.

**In bunny.toml:** nothing new by default. It comes with `[hardware]`:

```toml
[hardware]
video_cards = ["intel", "nvidia"]
video_decoding = true   # the default; false leaves it out
```

**What bunny does,** per card:

| Card | Packages | USE |
|---|---|---|
| `intel` (Broadwell, 2014, and newer) | `media-libs/libva-intel-media-driver` (the "iHD" driver) | `vaapi` on `media-video/ffmpeg`, `media-libs/mesa` |
| `intel` (older) | `media-libs/libva-intel-driver` ("i965") | the same |
| `amdgpu` / `radeonsi` | none (Mesa has it) | `vaapi` on `media-libs/mesa`, `media-video/ffmpeg` |
| `nvidia` | `media-libs/nvidia-vaapi-driver` | `vaapi` on `media-video/ffmpeg` |

Plus `vaapi` on `dev-qt/qtmultimedia` when it's installed (the island), and
`media-video/libva-utils` so `vainfo` can show it works. bunny tells Intel
generations apart with the CPU model `bunny hardware` already reads.

**Choices:**
- **Global `vaapi` USE vs per package.** A global flag is simpler, but it
  changes many packages and makes prebuilt ones not match (compiles). → **Per
  package**, only the ones above, which Gentoo's prebuilt packages mostly
  already have.
- **Two cards (the G16: Intel + NVIDIA).** Both drivers are installed. Apps
  use the one on the screen's card (Intel) unless told otherwise. → **Fine as
  is**, with a Guide note on `LIBVA_DRIVER_NAME`.

**Recommendation:** on by default with `[hardware] video_cards`, since
everyone with a card wants it.

**Effort:** small to medium (a table in `hardware.rs`, tests, the Intel
generation check).

---

## 4. Files you manage yourself: `[files]`

**The problem.** Some things only exist as a file: the greetd service and the
island's folder, NetworkManager's Wi-Fi power setting, Firefox's
`policies.json`. Today they have to be copied by hand on every machine, and
a rollback doesn't know about them. The roadmap item and DESIGN.md's
"Version 1 scope" ("managed config files") both say this belongs in bunny.

**In bunny.toml:**

```toml
[files]
"/etc/NetworkManager/conf.d/wifi-powersave.conf" = "files/wifi-powersave.conf"
"/usr/lib/firefox/distribution/policies.json" = "files/firefox-policies.json"
"/etc/greetd/config.toml" = { source = "files/greetd.toml", mode = "0644" }
```

The source is a path next to `bunny.toml` (in `/etc/bunny/files/`, so it's
in the same git repository and goes to every machine). The target is where
it goes on the system.

**What bunny does:**
- **Plan:** `+ /etc/greetd/config.toml (new)`, `~ … (changed: 3 lines)`,
  with `bunny diff` showing the lines.
- **Switch:** the old file goes to the backup folder, then the new one is
  copied in with the mode given (0644 by default, owned by root).
- **Rollback:** the targets are in `/`, so the snapshot covers them.
- **Taking a line out** of `[files]` leaves the file as it is (like a service
  left out of `services`), and the plan says so once. It doesn't delete
  anything you might still need.

**Choices:**
- **Only under `/etc` and `/usr/local` at first?** Writing anywhere in
  `/usr` competes with packages (Firefox's policies.json is under
  `/usr/lib`). → **Allow `/etc`, `/usr/local` and a short list of known
  places** (Firefox's `distribution/` folder). Refuse anything a package
  owns, and say which package does.
- **Folders** (the island's folder): one line per folder, copied as a whole?
  → **Later.** Start with files only. Your dotfiles repo covers the island
  for now.
- **Files in your home** (`~/.config`): that's home-manager's job in NixOS.
  → **Not in bunny for now.** System files only. Your dotfiles stay in their
  own repo.
- **Templates** (`{{ hostname }}`): → **No.** Plain copies only. Different
  machines can use their host file (`hosts/<name>.toml`) to list a
  different source.

**Recommendation:** plain file copies under `/etc` and `/usr/local`
first, as above. It's the most useful of the four: it also covers Wi-Fi
power saving (no `[network] wifi_powersave` needed), the greetd config and
"things to redo after a package update" for simple cases.

**Effort:** medium (a new section, plan and diff output, backups, tests, a
Guide page).

---

## Suggested order

1. **`[files]`.** It unblocks several roadmap items at once.
2. **Video decoding.** Small, and everyone with a card benefits.
3. **`dark = true`.** Small, but best done once the Bunny Desktop's look is
   being worked out.
4. **DNS cache.** Try it by hand on the G16 first (NetworkManager's
   `dns=dnsmasq`), then build it.
