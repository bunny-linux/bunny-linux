#!/bin/sh
# Read-only experiments with Portage on the test machine, as the unprivileged
# runner user: a copy of /etc/portage (PORTAGE_CONFIGROOT) that can be changed
# freely, prebuilt-package downloads into a scratch folder, and only
# `emerge --pretend`. Nothing on the machine changes.
#
#   tools/test-box/lab.sh <experiment>
set -u
lab=$(mktemp -d)
trap 'rm -rf "$lab"' EXIT
mkdir -p "$lab/etc" "$lab/binpkgs" "$lab/tmp"
cp -a /etc/portage "$lab/etc/portage" 2>/dev/null || cp -r /etc/portage "$lab/etc/portage"
# The profile link is relative; point the copy at the real profile.
profile=$(realpath /etc/portage/make.profile)
rm -rf "$lab/etc/portage/make.profile"
ln -s "$profile" "$lab/etc/portage/make.profile"
# Prebuilt-package indexes go to a scratch folder too.
for f in "$lab"/etc/portage/binrepos.conf/*.conf; do
	[ -f "$f" ] && sed -i "s|^location *=.*|location = $lab/binhost|" "$f"
done
# Scratch places for what emerge --pretend writes.
cat >> "$lab/etc/portage/make.conf" <<EOT

# lab: scratch folders
PKGDIR="$lab/binpkgs"
PORTAGE_TMPDIR="$lab/tmp"
EOT
export PORTAGE_CONFIGROOT="$lab"
# GURU (where Hyprland, Mango and Quickshell live now), cloned into the
# scratch folder and added only to the copy's repos.conf.
guru() {
	git clone -q --depth 1 https://github.com/gentoo-mirror/guru "$lab/guru"
	mkdir -p "$lab/etc/portage/repos.conf"
	printf '[guru]\nlocation = %s\nmasters = gentoo\nauto-sync = no\n' "$lab/guru" > "$lab/etc/portage/repos.conf/lab-guru.conf"
	cat "$lab/guru/profiles/repo_name" "$lab/guru/metadata/layout.conf" 2>&1; emerge --info 2>&1 | grep -iE -A3 "guru|^Repositories"
	portageq get_repos / 2>&1
}
em() { echo; echo "\$ emerge $*"; emerge --color=n --ask=n "$@" 2>&1; echo "(exit $?)"; }
put() { mkdir -p "$(dirname "$lab/etc/portage/$1")"; printf '%s\n' "$2" >> "$lab/etc/portage/$1"; }

echo "profile: $profile"
grep -E '^(USE|FEATURES|EMERGE_DEFAULT_OPTS|BINPKG|ACCEPT)' "$lab/etc/portage/make.conf"
ls "$lab/etc/portage/binrepos.conf" 2>/dev/null && cat "$lab/etc/portage/binrepos.conf"/* 2>/dev/null

case "${1:-baseline}" in
baseline)
	em --pretend --verbose --update --deep --newuse @world | tail -15
	;;
desktop)
	# What [desktop] wayland = true writes, then a desktop on top.
	put package.use/lab 'sys-auth/pambase elogind'
	put package.use/lab 'sys-auth/seatd elogind'
	guru
	# GURU's packages are testing-only: accept them, as `bunny add` would.
	put package.accept_keywords/lab '*/*::guru ~amd64'
	em --pretend --verbose --autounmask=y sys-auth/elogind sys-apps/dbus \
		gui-wm/mangowm gui-apps/quickshell x11-terms/kitty xfce-base/thunar
	;;
profile-desktop|minimal-loop)
	guru
	put package.use/lab 'sys-auth/pambase elogind'
	put package.use/lab 'sys-auth/seatd elogind'
	put package.accept_keywords/lab '*/*::guru ~amd64'
	want="sys-auth/elogind sys-apps/dbus gui-wm/mangowm gui-apps/quickshell x11-terms/kitty xfce-base/thunar"
	if [ "$1" = profile-desktop ]; then
		rm "$lab/etc/portage/make.profile"
		ln -s /var/db/repos/gentoo/profiles/default/linux/amd64/23.0/desktop "$lab/etc/portage/make.profile"
	fi
	# emerge's own fix-up loop: accept every change it suggests, in the
	# copy only, and try again, up to 12 rounds. Shows what each round asks.
	round=1
	while [ $round -le 12 ]; do
		echo; echo "######## round $round"
		# shellcheck disable=SC2086
		out=$(CONFIG_PROTECT="-*" emerge --color=n --ask=n --pretend --verbose \
			--autounmask=y --autounmask-write=y --autounmask-continue=n $want 2>&1)
		status=$?
		echo "$out" | grep -E '^(=|>=|<|~)?[a-z0-9-]+/[^ ]+ [-a-zA-Z0-9_ ]+$|USE changes|keyword|REQUIRED_USE|any-of|conflict|slot|!!!|required by' | head -40
		if echo "$out" | grep -q '^\[ebuild\|^\[binary'; then
			if [ $status -eq 0 ]; then
				echo "== resolved: $(echo "$out" | grep -c '^\[binary') prebuilt, $(echo "$out" | grep -c '^\[ebuild') to compile"
				echo "$out" | grep '^\[ebuild' | head -40
				break
			fi
		fi
		round=$((round + 1))
	done
	echo; echo "== what the fix-ups wrote:"
	cat "$lab"/etc/portage/package.use/* "$lab"/etc/portage/package.accept_keywords/* 2>/dev/null | grep -v '^#' | sort -u
	;;
helper-resolve|helper-resolve-desktop)
	# bunny's resolver (the helper's `resolve`), on a minimal or desktop profile.
	guru
	if [ "$1" = helper-resolve-desktop ]; then
		rm "$lab/etc/portage/make.profile"
		ln -s /var/db/repos/gentoo/profiles/default/linux/amd64/23.0/desktop "$lab/etc/portage/make.profile"
	fi
	put package.use/zz-bunny 'sys-auth/pambase elogind'
	put package.use/zz-bunny 'sys-auth/seatd elogind'
	put package.accept_keywords/lab '*/*::guru ~amd64'
	python3 "$(dirname "$0")/../../crates/bunny/src/helper/bunny-portage.py" resolve \
		sys-auth/elogind sys-apps/dbus gui-wm/mangowm gui-apps/quickshell x11-terms/kitty xfce-base/thunar \
		| tail -1 | python3 -m json.tool
	;;
conflict)
	# The state the resolver reached on the minimal profile just before it
	# matched Qt's flags, without --autounmask: emerge's own messages.
	guru
	put package.use/lab 'sys-auth/pambase elogind'
	put package.use/lab 'sys-auth/seatd elogind'
	put package.accept_keywords/lab '*/*::guru ~amd64'
	for line in 'xfce-base/libxfce4ui wayland' 'xfce-base/xfce4-panel wayland' 'x11-libs/gtk+ wayland' \
		'xfce-base/libxfce4windowing wayland' 'dev-libs/libdbusmenu gtk3' 'media-libs/mesa wayland' \
		'dev-qt/qtbase opengl vulkan wayland' 'dev-cpp/cpptrace unwind' 'x11-libs/cairo X' \
		'media-libs/libglvnd X' 'media-libs/freetype harfbuzz' 'x11-libs/libxkbcommon X' \
		'net-wireless/wpa_supplicant dbus'; do
		put package.use/lab "$line"
	done
	put package.accept_keywords/lab 'dev-cpp/cpptrace ~amd64'
	put package.accept_keywords/lab 'dev-libs/libdwarf ~amd64'
	em --pretend --verbose sys-auth/elogind sys-apps/dbus gui-wm/mangowm gui-apps/quickshell \
		x11-terms/kitty xfce-base/thunar
	;;
g16-full)
	# The whole G16 config (claude/G16-BUNNY-TOML.md), desktop profile:
	# every name resolves, and what compiles.
	guru
	for r in "hyproverlay https://codeberg.org/hyproverlay/hyproverlay.git" \
		"steam-overlay https://github.com/anyc/steam-overlay.git" \
		"bunny https://github.com/bunnyos-dev/bunny-overlay.git -b daily/hyprshot"; do
		set -- $r
		name=$1 url=$2; shift 2
		git clone -q --depth 1 "$@" "$url" "$lab/$name"
		printf '[%s]\nlocation = %s\nmasters = gentoo\nauto-sync = no\n' "$name" "$lab/$name" \
			> "$lab/etc/portage/repos.conf/lab-$name.conf"
		put package.accept_keywords/lab "*/*::$name ~amd64"
	done
	put package.use/zz-bunny 'sys-auth/pambase elogind gnome-keyring'
	put package.use/zz-bunny 'sys-auth/seatd elogind'
	put package.use/zz-bunny 'x11-drivers/nvidia-drivers kernel-open abi_x86_32'
	put package.use/zz-bunny 'gui-apps/quickshell hyprland'
	put package.use/zz-bunny 'gnome-base/gnome-keyring pam'
	put package.use/00-video '*/* VIDEO_CARDS: -* intel nvidia'
	put package.license/lab '*/* *'
	rm "$lab/etc/portage/make.profile"
	ln -s /var/db/repos/gentoo/profiles/default/linux/amd64/23.0/desktop "$lab/etc/portage/make.profile"
	pkgs="
		gui-wm/hyprland gui-libs/xdg-desktop-portal-hyprland gui-apps/hyprlock \
		gui-apps/hypridle gui-apps/quickshell gui-libs/greetd x11-terms/kitty \
		gnome-extra/nemo gnome-extra/polkit-gnome gnome-base/gnome-keyring \
		gnome-base/gvfs app-crypt/seahorse sys-apps/xdg-desktop-portal \
		sys-apps/xdg-desktop-portal-gtk x11-themes/papirus-icon-theme \
		x11-themes/adw-gtk3 app-misc/nwg-look gui-apps/nwg-displays \
		media-fonts/dejavu media-fonts/noto-cjk gui-apps/hyprshot gui-apps/grim \
		gui-apps/slurp gui-apps/wf-recorder gui-apps/wl-clipboard \
		gui-apps/wl-mirror gui-apps/wlr-randr gui-apps/wlsunset gui-apps/wtype \
		app-misc/brightnessctl media-video/pipewire media-video/wireplumber \
		sys-auth/rtkit media-sound/pavucontrol media-sound/playerctl \
		media-sound/cava media-sound/spotify media-video/mpv \
		media-video/obs-studio media-video/ffmpegthumbnailer media-gfx/swayimg \
		media-gfx/blender-bin x11-drivers/nvidia-drivers dev-util/vulkan-tools \
		media-gfx/vkBasalt games-util/steam-launcher net-misc/networkmanager \
		net-wireless/wpa_supplicant net-wireless/iw net-wireless/bluez \
		net-vpn/tailscale net-p2p/syncthing kde-misc/kdeconnect net-firewall/ufw \
		net-firewall/nftables net-misc/chrony net-misc/curl net-misc/freerdp:3 \
		net-fs/cifs-utils net-analyzer/nmap net-analyzer/speedtest-cli \
		net-analyzer/tcpdump net-misc/iperf www-client/firefox \
		net-im/signal-desktop-bin app-admin/doas app-admin/sysklogd \
		app-editors/nano app-editors/neovim app-misc/fastfetch app-misc/fetch \
		app-misc/khal app-misc/trash-cli app-misc/cmatrix app-arch/7zip \
		app-arch/unrar app-arch/unzip app-benchmarks/stress-ng app-portage/eix \
		app-portage/gentoolkit app-portage/cpuid2cpuflags \
		app-shells/bash-completion app-text/wgetpaste dev-debug/strace \
		dev-lang/rust-bin dev-libs/libratbag dev-util/github-cli dev-vcs/git \
		sys-apps/fd sys-apps/flatpak sys-apps/gnome-disk-utility sys-apps/gptfdisk \
		sys-apps/lm-sensors sys-apps/mlocate sys-apps/usbutils sys-fs/btrfs-progs \
		sys-fs/cryptsetup sys-fs/exfatprogs sys-fs/fuse:0 sys-fs/ntfs3g \
		sys-fs/udiskie sys-fs/udisks sys-firmware/sof-firmware \
		sys-kernel/linux-firmware sys-process/btop sys-process/cronie \
		sys-apps/bunny-release x11-terms/kitty-terminfo sys-auth/elogind \
		sys-apps/dbus
	"
	echo "== names that no repository has:"
	for a in $pkgs; do
		[ -n "$(portageq best_visible / "$a" 2>/dev/null)" ] || [ -n "$(portageq match / "$a" 2>/dev/null)" ] \
			|| { portageq has_version / "$a" 2>/dev/null || echo "  ? $a ($(portageq best_version / "$a" 2>&1 | head -1))"; }
	done
	echo "== resolve:"
	python3 "$(dirname "$0")/../../crates/bunny/src/helper/bunny-portage.py" resolve $pkgs \
		| tail -1 > "$lab/resolved.json"
	python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print({k: d[k] for k in ("ok","resolved","rounds","compile")}); print(len(d.get("use",{})), "packages with flags,", len(d.get("keywords",{})), "testing-only")' "$lab/resolved.json"
	# Write what it worked out, as bunny would, and ask emerge again.
	python3 - "$lab/resolved.json" "$lab/etc/portage" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
with open(sys.argv[2] + "/package.use/zz-bunny", "a") as f:
    for cp, flags in d.get("use", {}).items():
        f.write(cp + " " + " ".join(n if on else "-" + n for n, on in flags.items()) + "\n")
with open(sys.argv[2] + "/package.accept_keywords/lab", "a") as f:
    for cp, kw in d.get("keywords", {}).items():
        f.write(cp + " " + kw + "\n")
PY
	echo; echo "== emerge with those settings:"
	em --pretend --newuse $pkgs > "$lab/emerge.txt" 2>&1
	grep -E '^Total' "$lab/emerge.txt"
	echo "compiles:"; grep -E '^\[ebuild' "$lab/emerge.txt" | head -60
	echo "compiles in all: $(grep -c '^\[ebuild' "$lab/emerge.txt")"
	echo "problems (everything that isn't a package line):"
	grep -v -E '^    =|^\[(ebuild|binary)' "$lab/emerge.txt" | grep -v '^$' | tail -60
	;;
g16|g16-desktop)
	# The laptop's desktop: Hyprland (from hyproverlay, since Gentoo removed
	# it in 2026), the Quickshell island (GURU), kitty, NVIDIA's driver.
	guru
	git clone -q --depth 1 https://codeberg.org/hyproverlay/hyproverlay.git "$lab/hyproverlay"
	printf '[hyproverlay]\nlocation = %s\nmasters = gentoo\nauto-sync = no\n' "$lab/hyproverlay" \
		> "$lab/etc/portage/repos.conf/lab-hyproverlay.conf"
	put package.use/zz-bunny 'sys-auth/pambase elogind'
	put package.use/zz-bunny 'sys-auth/seatd elogind'
	put package.use/00-video '*/* VIDEO_CARDS: -* nvidia'
	put package.accept_keywords/lab '*/*::guru ~amd64'
	put package.accept_keywords/lab '*/*::hyproverlay ~amd64'
	if [ "$1" = g16-desktop ]; then
		rm "$lab/etc/portage/make.profile"
		ln -s /var/db/repos/gentoo/profiles/default/linux/amd64/23.0/desktop "$lab/etc/portage/make.profile"
	fi
	python3 "$(dirname "$0")/../../crates/bunny/src/helper/bunny-portage.py" resolve \
		sys-auth/elogind sys-apps/dbus gui-wm/hyprland gui-apps/quickshell x11-terms/kitty \
		x11-drivers/nvidia-drivers media-video/pipewire \
		| tail -1 | python3 -m json.tool
	echo; echo "== what emerge would do then (prebuilt vs compile):"
	em --pretend sys-auth/elogind sys-apps/dbus gui-wm/hyprland gui-apps/quickshell x11-terms/kitty \
		x11-drivers/nvidia-drivers media-video/pipewire | grep -E '^Total|^\[ebuild' | head -60
	;;
binhost)
	# Which flags Gentoo's prebuilt packages were built with (its index).
	curl -fsSL -o "$lab/Packages" https://distfiles.gentoo.org/releases/amd64/binpackages/23.0/x86-64/Packages
	python3 - "$lab/Packages" <<'PY'
import re, sys
text = open(sys.argv[1]).read()
blocks = text.split("\n\n")
print("header:", "; ".join(l for l in blocks[0].splitlines() if l.split(":")[0] in ("PROFILE","USE","ARCH","PACKAGES","TIMESTAMP")))
want = ["xfce-base/libxfce4ui","x11-libs/gtk+","gui-libs/gtk","dev-qt/qtbase","dev-qt/qtdeclarative",
        "media-libs/mesa","x11-libs/cairo","media-libs/freetype","gui-libs/wlroots",
        "x11-libs/libxkbcommon","net-wireless/wpa_supplicant","media-video/ffmpeg","dev-qt/qtwayland"]
for w in want:
    print("==", w)
    for b in blocks[1:]:
        f = dict(l.split(": ",1) for l in b.splitlines() if ": " in l)
        cpv = f.get("CPV","")
        if re.match(re.escape(w)+r"-\d", cpv):
            print("  ", cpv, "| USE:", f.get("USE",""))
PY
	;;
search)
	guru
	for p in hyprland mangowm quickshell sway; do
		echo "== $p"; ls -d /var/db/repos/*/*/"$p" "$lab"/guru/*/"$p" 2>/dev/null
	done
	echo "== tree date: $(cat /var/db/repos/gentoo/metadata/timestamp.chk 2>/dev/null)"
	;;
esac
